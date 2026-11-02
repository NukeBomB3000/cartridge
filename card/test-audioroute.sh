#!/bin/sh
set -eu

HERE="$(cd "$(dirname "$0")" && pwd)"
SCRIPT="$HERE/System/audioroute.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP:?}"' EXIT HUP INT TERM

fail() {
	echo "audioroute: $*" >&2
	exit 1
}

setup() {
	rm -rf "${TMP:?}/asound" "${TMP:?}/sys" "${TMP:?}/rc" "${TMP:?}/bin"
	mkdir -p "$TMP/asound/card0" "$TMP/asound/card1" "$TMP/sys" "$TMP/bin"
	echo audiocodec > "$TMP/asound/card0/id"
	echo ahubhdmi > "$TMP/asound/card1/id"
	# no Bluetooth: bluealsa-aplay lists nothing; no HDMI: hdmi.sh is not there
	printf '#!/bin/sh\nexit 0\n' > "$TMP/bin/bluealsa-aplay"
	# timeout, without the waiting: it takes its number and runs the rest
	printf '#!/bin/sh\nshift\nexec "$@"\n' > "$TMP/bin/timeout"
	chmod 755 "$TMP/bin/bluealsa-aplay" "$TMP/bin/timeout"
}

run() {
	CARTRIDGE_ROOT="$TMP" AGS_ROUTE="$TMP/route" AGS_SYS="$TMP/sys" AGS_ASOUNDRC="$TMP/rc" AGS_ASOUND="$TMP/asound" \
		AGS_BLUEALSA_APLAY="$TMP/bin/bluealsa-aplay" AGS_TIMEOUT="$TMP/bin/timeout" sh "$SCRIPT" "$@"
}

usb_card() {
	mkdir -p "$TMP/asound/card3"
	echo KA11 > "$TMP/asound/card3/id"
	echo 2972:0081 > "$TMP/asound/card3/usbid"
}

setup
[ "$(run where)" = speaker ] || fail "no card but the handheld's: $(run where)"
run sync
head -n 1 "$TMP/rc" | grep -q "written by cartridge: audioroute.sh" || fail "no marker for the speaker"
grep -q "pcm.!default" "$TMP/rc" && fail "the speaker's file redirects the default"

usb_card
[ "$(run where)" = "usb:KA11" ] || fail "a USB card is not found: $(run where)"
run sync
grep -q 'card "KA11"' "$TMP/rc" || fail "the default does not go to the USB card by its id"
grep -q "type plug" "$TMP/rc" || fail "no plug in front of the card, which takes only its own formats"

[ "$(cat "$TMP/route")" = "usb:KA11" ] || fail "the route is not written for the volume: $(cat "$TMP/route" 2>/dev/null)"

# the card is gone with the cable: the file says speaker again, and is not removed
rm -rf "$TMP/asound/card3"
run sync
[ -f "$TMP/rc" ] || fail "the file was removed"
grep -q "pcm.!default" "$TMP/rc" && fail "the file still redirects to a card that is gone"
[ "$(cat "$TMP/route")" = "speaker" ] || fail "the route did not go back to the speaker"

# an HDMI monitor is passed over for a USB card, and Bluetooth goes before both
setup
usb_card
printf '#!/bin/sh\n[ "$1" = active ] && exit 0\nexit 1\n' > "$TMP/sys/hdmi.sh"
[ "$(run where)" = "usb:KA11" ] || fail "HDMI took the sound from the USB card"
printf '#!/bin/sh\necho "  /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink DEV=AA:BB:CC:DD:EE:FF,PROFILE=a2dp"\n' > "$TMP/bin/bluealsa-aplay"
[ "$(run where)" = "bluetooth:AA:BB:CC:DD:EE:FF" ] || fail "the USB card took the sound from Bluetooth: $(run where)"

# a file somebody else wrote is theirs
setup
usb_card
echo "pcm.!default { type hw card 9 }" > "$TMP/rc"
run sync
grep -q "card 9" "$TMP/rc" || fail "a file that is not ours was written over"

echo "audioroute: ok"
