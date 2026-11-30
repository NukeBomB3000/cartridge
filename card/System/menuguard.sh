#!/bin/sh
# A watcher apart from cartridge: MENU held five seconds always brings the handheld back to the
# shelf. A program cartridge handed the screen to (PPSSPP, DinguxCommander) is ended; with none,
# cartridge itself is ended if it still has a game in the slot by then, as MENU held a second
# ejects one in cartridge and one that has not has hung. Its game is taken out of the slot first,
# so cartridge, started again by the session, comes up on the shelf and not in that game.
#
#   menuguard.sh loop    follow MENU until killed
set -u

SD="${CARTRIDGE_ROOT:-/mnt/sdcard}"
STATE="${AGS_STATE:-$SD/Config/cartridge.state}"
TRACE="${AGS_TRACE:-$SD/cartridge-session.log}"
DEVICES="${AGS_DEVICES:-/proc/bus/input/devices}"
EVTEST="${AGS_EVTEST:-evtest}"
HOLD_S="${AGS_MENUGUARD_S:-5}"
PROGRAMS="${AGS_MENUGUARD_PROGRAMS:-PPSSPPSDL DinguxCommander}"

log() {
	(echo "$(date '+%H:%M:%S') menuguard: $*" >> "$TRACE") 2>/dev/null
}

# The input node with the handheld's MENU (BTN_MODE 316 on the GKD 350H Ultra's pad, 312 on the
# H700 handhelds' keys) and its A button (304), as psp.sh finds it.
find_menu() {
	awk '
	function bit(words, n,    h, p, c, v) {
		h = words[int(n / 64) + 1]
		p = int((n % 64) / 4)
		if (p >= length(h)) return 0
		c = substr(h, length(h) - p, 1)
		v = index("0123456789abcdef", tolower(c)) - 1
		return int(v / (2 ^ (n % 4))) % 2
	}
	function done_block(    i, f, words) {
		if (node != "" && nkeys > 0) {
			split(keys, f, " ")
			for (i = 1; i <= nkeys; i++) words[i] = f[nkeys - i + 1]
			if (bit(words, 304) && (bit(words, 312) || bit(words, 316))) { print node; found = 1; exit }
		}
		node = ""; keys = ""; nkeys = 0
	}
	/^$/ { done_block(); next }
	/^H: Handlers=/ { for (i = 1; i <= NF; i++) if ($i ~ /^event[0-9]+$/) node = "/dev/input/" $i }
	/^B: KEY=/ { sub(/^B: KEY=/, ""); keys = $0; nkeys = split($0, g, " ") }
	END { if (!found) done_block() }
	' "$DEVICES" 2>/dev/null
}

# Ends `name`: asked first, made to two seconds later.
end_program() {
	pkill "$1" 2>/dev/null || return 1
	i=0
	while pgrep "$1" > /dev/null 2>&1 && [ $i -lt 4 ]; do sleep 0.5; i=$((i + 1)); done
	pkill -9 "$1" 2>/dev/null
	return 0
}

# MENU has been held five seconds.
held() {
	for p in $PROGRAMS; do
		if pgrep "$p" > /dev/null 2>&1; then
			log "MENU held ${HOLD_S}s: ending $p"
			end_program "$p"
			return
		fi
	done
	if grep -q '^cart=..*' "$STATE" 2>/dev/null; then
		log "MENU held ${HOLD_S}s with a game still in the slot: cartridge has hung, ending it"
		sed -i -e 's/^cart=.*/cart=/' -e 's/^cart_platform=.*/cart_platform=/' "$STATE"
		sync
		pkill -9 -f "System/cartridge" 2>/dev/null
	fi
}

loop() {
	node=""
	# the pad may come up after this does
	i=0
	while [ -z "$node" ] && [ $i -lt 30 ]; do
		node="${AGS_MENU_NODE:-$(find_menu)}"
		[ -n "$node" ] || sleep 1
		i=$((i + 1))
	done
	[ -n "$node" ] || { log "no MENU to follow"; return 1; }
	timer=""
	$EVTEST "$node" 2>/dev/null | while read -r line; do
		case "$line" in
		*"code 312 "*"value 1" | *"code 316 "*"value 1")
			[ -n "$timer" ] && kill "$timer" 2>/dev/null
			( sleep "$HOLD_S"; held ) &
			timer=$!
			;;
		*"code 312 "*"value 0" | *"code 316 "*"value 0")
			[ -n "$timer" ] && kill "$timer" 2>/dev/null
			timer=""
			;;
		esac
	done
}

case "${1:-}" in
loop) loop ;;
*)
	echo "usage: menuguard.sh loop" >&2
	exit 2
	;;
esac
