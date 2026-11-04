#!/bin/sh
# The battery tracker's log: one line to Config/battery.csv at boot and then every few minutes,
#
#   epoch,event,percent,millivolts,status,activity
#
# `event` is boot or tick here; the frontend adds an `off` line as it powers off, so the drop
# between an off and the next boot is what the handheld lost while it was off. `activity` is
# what the frontend last wrote to $RUN/cartridge-activity (shelf, sleep, a platform playing).
#
#   battery.sh once     one boot line
#   battery.sh loop     a tick line every AGS_BATTERY_INTERVAL seconds (300)
set -u

PSY="${AGS_PSY:-/sys/class/power_supply/axp2202-battery}"
RUN="${AGS_RUN:-/run}"
LOG="${AGS_BATTERY_LOG:-/mnt/sdcard/Config/battery.csv}"
INTERVAL="${AGS_BATTERY_INTERVAL:-300}"

read_or() {
	if [ -r "$1" ]; then
		cat "$1" 2>/dev/null
	else
		echo "$2"
	fi
}

line() {
	pct=$(read_or "$PSY/capacity" "")
	uv=$(read_or "$PSY/voltage_now" "")
	st=$(read_or "$PSY/status" "")
	act=$(read_or "$RUN/cartridge-activity" "")
	mv=""
	[ -n "$uv" ] && mv=$((uv / 1000))
	echo "$(date +%s),$1,$pct,$mv,$st,$act" >> "$LOG"
}

case "${1:-}" in
once) line boot ;;
loop)
	while :; do
		sleep "$INTERVAL"
		line tick
	done
	;;
*)
	echo "usage: battery.sh once|loop" >&2
	exit 2
	;;
esac
