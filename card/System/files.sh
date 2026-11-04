#!/bin/sh
# Runs DinguxCommander, the file manager the Apps shelf's Files diskette hands the screen over to,
# on the SDL in System/psp/ (the handhelds' Mali video driver), its buttons read as a game pad
# through padmap, as PPSSPP's are. MENU held leaves it, as it leaves a game.
#
#   files.sh run     runs it, until it is left
#   files.sh keys    follows MENU, for run
set -u

SD="${AGS_SD:-/mnt/sdcard}"
SYS="${AGS_SYS:-$SD/System}"
PSP="${AGS_PSP:-$SYS/psp}"
HERE="${AGS_COMMANDER:-$SYS/commander}"
EVTEST="${AGS_EVTEST:-evtest}"
DEVICES="${AGS_DEVICES:-/proc/bus/input/devices}"
FB="${AGS_FB:-/dev/fb0}"
HOLD_S="${AGS_HOLD_S:-1}"

# The /dev/input node with the handheld's A button (BTN_SOUTH, 304) and the volume keys.
find_keys() {
	awk '
	/^$/ { if (node != "" && keys ~ /[0-9a-f]/) { print node; exit } node = ""; keys = "" }
	/^H: Handlers=/ { for (i = 1; i <= NF; i++) if ($i ~ /^event[0-9]+$/) node = "/dev/input/" $i }
	/^N: Name=.*-keys"/ { named = 1 }
	/^B: KEY=/ { if (named) keys = $0; named = 0 }
	' "$DEVICES" 2>/dev/null
}

keys_loop() {
	node="${AGS_KEYS:-$(find_keys)}"
	[ -n "$node" ] || { echo "files.sh: no keys to follow" >&2; return 1; }
	timer=""
	$EVTEST "$node" 2>/dev/null | while read -r line; do
		case "$line" in
		*"code 312 "*"value 1")
			( sleep "$HOLD_S"; pkill DinguxCommander ) &
			timer=$!
			;;
		*"code 312 "*"value 0")
			[ -n "$timer" ] && kill "$timer" 2>/dev/null
			timer=""
			;;
		esac
	done
}

run() {
	[ -x "$HERE/DinguxCommander" ] || { echo "files.sh: no DinguxCommander in $HERE" >&2; exit 1; }
	sh "$0" keys &
	keys=$!
	(
		cd "$HERE" || exit 1
		export SDL_VIDEODRIVER=mali LD_LIBRARY_PATH="$PSP:/usr/lib"
		export SDL_JOYSTICK_DEVICE=/dev/input/js0 HOME="$SD"
		if [ -x "$PSP/padmap" ] && [ -e /dev/input/js0 ]; then
			mapping="$("$PSP/padmap" /dev/input/js0 2>/dev/null)"
			[ -n "$mapping" ] && export SDL_GAMECONTROLLERCONFIG="$mapping"
		fi
		./DinguxCommander
	)
	status=$?
	kill "$keys" 2>/dev/null
	pkill -f "$EVTEST" 2>/dev/null
	# what it last drew would stay on the screen until cartridge's first frame
	head -c 33554432 /dev/zero > "$FB" 2>/dev/null
	return $status
}

case "${1:-}" in
run) run ;;
keys) keys_loop ;;
*)
	echo "usage: files.sh run | keys" >&2
	exit 2
	;;
esac
