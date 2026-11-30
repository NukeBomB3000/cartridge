#!/bin/sh
# BaseOS mounts the card at /mnt/sdcard, BasedOS (the GKD 350H Ultra) at /mnt/SDCARD
CARD=/mnt/sdcard
[ -d "$CARD" ] || [ ! -d /mnt/SDCARD ] || CARD=/mnt/SDCARD
SD="${CARTRIDGE_ROOT:-$CARD}"
SYS="$SD/System"
RUN="${AGS_RUN:-/run}"
LOADER="${AGS_LOADER:-/lib/ld-linux-aarch64.so.1}"
TMPDIR_RO="${AGS_TMP:-/tmp}"
export CARTRIDGE_ROOT="$SD"
# a file TRACE at the card's root has cartridge say what the audio and the pacing are doing, once
# a second or so, in cartridge.log
[ -f "$SD/TRACE" ] && export CARTRIDGE_TRACE=1

log() {
	(echo "$(date '+%H:%M:%S') $*" >> "$SD/cartridge-session.log") 2>/dev/null
}

# BasedOS (the GKD 350H Ultra) leaves Wi-Fi and SSH to the frontend: both come up here, in the
# background, so the handheld can be reached while cartridge is being brought up on it. A key in
# System/authorized_keys is let in as root.
if [ -d /mnt/SDCARD ]; then
	grep -q ' /sys/kernel/debug ' /proc/mounts || mount -t debugfs debugfs /sys/kernel/debug 2>/dev/null
	if [ -f "$SYS/authorized_keys" ]; then
		mkdir -p /root/.ssh 2>/dev/null && cp "$SYS/authorized_keys" /root/.ssh/authorized_keys 2>/dev/null &&
			chmod 700 /root/.ssh && chmod 600 /root/.ssh/authorized_keys
	fi
	[ -f /run/sshd.pid ] || /etc/init.d/sshd start > /dev/null 2>&1 || /etc/init.d/sshd > /dev/null 2>&1
	(
		i=0
		while [ ! -e /sys/class/net/wlan0 ] && [ $i -lt 25 ]; do sleep 1; i=$((i + 1)); done
		sh "$SYS/wifi.sh" up
	) > /dev/null 2>&1 &
	# the DAC's own attenuation at 0 dB, as it boots: its mixer reads 127 (-64 dB) without the
	# chip having been told so, and the first write of it would take the sound nearly away
	amixer -c0 sset Digital 255 > /dev/null 2>&1
	log "basedos: $BASEOS_MODEL $BASEOS_VERSION"
	# while cartridge is brought up on the GKD: what the system looks like, on the card, and the
	# handheld reachable over USB as a network device (NCM, 10.55.0.1) where the kernel can
	if [ -f "$SD/GKD_DIAG" ]; then
		(
			D="$SD/gkd-diag.txt"
			{
				date; cat /etc/baseos-release; uname -a; echo "== mounts"; cat /proc/mounts
				echo "== net"; ls -la /sys/class/net; ip addr 2>&1; echo "== rfkill"
				for r in /sys/class/rfkill/*; do echo "$r $(cat $r/type) $(cat $r/state) $(cat $r/soft) $(cat $r/hard)"; done
				echo "== modules"; lsmod 2>&1; ls /lib/modules/*/ 2>&1 | head
				echo "== which"; for c in wpa_supplicant wpa_cli udhcpc ip iw dropbear sshd adbd; do echo "$c: $(command -v $c)"; done
				ls -la /etc/init.d 2>&1; echo "== usb"; ls /sys/class/udc 2>&1
				grep -q configfs /proc/filesystems && echo configfs yes; ls /sys/kernel/config 2>&1
				echo "== usb functions"; ls /sys/module | grep -iE 'usb_f|gadget|composite'; zcat /proc/config.gz 2>/dev/null | grep -E 'USB_CONFIGFS|USB_F_|FUNCTIONFS'
			} > "$D" 2>&1
			sleep 20
			{ echo "== wifi up"; sh -x "$SYS/wifi.sh" up 2>&1 | tail -60; cat /run/cartridge-wifi-start.log; echo "== wifi status"; sh "$SYS/wifi.sh" status 2>&1
			  ip addr 2>&1; echo "== dmesg"; dmesg | tail -150; echo "== sshd"; ps 2>&1 | grep -E 'ssh|wpa|udhcp'; } >> "$D" 2>&1
		) &
		(
			G=/sys/kernel/config/usb_gadget/cartridge
			grep -q ' /sys/kernel/config ' /proc/mounts || mount -t configfs none /sys/kernel/config
			UDC=$(ls /sys/class/udc | head -n1)
			[ -n "$UDC" ] && [ ! -d $G ] || exit
			mkdir -p $G/strings/0x409 $G/configs/c.1 || exit
			F=
			for f in ncm ecm rndis eem; do mkdir $G/functions/$f.usb0 2>/dev/null && F=$f.usb0 && break; done
			ls /sys/kernel/config/usb_gadget/*/functions 2>&1; ls /sys/module | grep -iE 'usb_f|gadget|libcomposite'
			[ -n "$F" ] || { echo "usb gadget: no network function in this kernel"; exit; }
			echo 0x1d6b > $G/idVendor; echo 0x0104 > $G/idProduct
			echo Cartridge > $G/strings/0x409/manufacturer; echo GKD > $G/strings/0x409/product
			ln -s $G/functions/$F $G/configs/c.1/
			echo "$UDC" > $G/UDC
			sleep 1
			IF=$(cat $G/functions/$F/ifname)
			ip addr add 10.55.0.1/24 dev "$IF" && ip link set "$IF" up
			echo "usb gadget: $UDC $IF" >> "$SD/gkd-diag.txt"
		) >> "$SD/gkd-usb.txt" 2>&1 &
	fi
fi

pid="$(cat "$RUN/cartridge-led.pid" 2>/dev/null)"
if [ -z "$pid" ] || [ ! -d "/proc/$pid" ]; then
	sh "$SYS/led.sh" once
	sh "$SYS/led.sh" loop > /dev/null 2>&1 &
	echo $! > "$RUN/cartridge-led.pid"
fi

pid="$(cat "$RUN/cartridge-battery.pid" 2>/dev/null)"
if [ -z "$pid" ] || [ ! -d "/proc/$pid" ]; then
	sh "$SYS/battery.sh" once
	sh "$SYS/battery.sh" loop > /dev/null 2>&1 &
	echo $! > "$RUN/cartridge-battery.pid"
fi

pid="$(cat "$RUN/cartridge-lid.pid" 2>/dev/null)"
if [ -z "$pid" ] || [ ! -d "/proc/$pid" ]; then
	sh "$SYS/lid.sh" loop > /dev/null 2>&1 &
	echo $! > "$RUN/cartridge-lid.pid"
fi

# MENU held five seconds ends whatever runs and brings back the shelf (menuguard.sh)
pid="$(cat "$RUN/cartridge-menuguard.pid" 2>/dev/null)"
if [ -z "$pid" ] || [ ! -d "/proc/$pid" ]; then
	sh "$SYS/menuguard.sh" loop > /dev/null 2>&1 &
	echo $! > "$RUN/cartridge-menuguard.pid"
fi

# where the sound goes follows Bluetooth headphones and the HDMI cable; the file it writes is there
# before cartridge starts, as ALSA only watches the files it found
sh "$SYS/audioroute.sh" sync
pid="$(cat "$RUN/cartridge-audioroute.pid" 2>/dev/null)"
if [ -z "$pid" ] || [ ! -d "/proc/$pid" ]; then
	sh "$SYS/audioroute.sh" loop > /dev/null 2>&1 &
	echo $! > "$RUN/cartridge-audioroute.pid"
fi

(echo "|/bin/sh $SYS/coresave.sh %p %s %e %t" > /proc/sys/kernel/core_pattern) 2>/dev/null

if [ -f "$SD/RUN_PROBE" ]; then
	rm -f "$SD/RUN_PROBE"
	log "probe $(AGS_PROBE_NET_WAIT_S=15 sh "$SYS/probe.sh" 2>&1)"
fi

# a card the kernel made read-only after an error takes no log, and the shell would refuse to
# start cartridge over a log it cannot open: cartridge then logs to /tmp instead and still
# starts, so it can say the card is read-only and offer to repair it
out="$SD/cartridge.log"
[ -f "$out" ] && mv -f "$out" "$out.1" 2>/dev/null
if ! (: > "$out") 2>/dev/null; then
	out="$TMPDIR_RO/cartridge.log"
fi
# the output follows the cable, HDMI with one in and the LCD without; it is switched here, with
# no EGL surface up, as the GPU driver latches the framebuffer's size as cartridge starts
if [ -f "$SYS/hdmi.sh" ]; then
	sh "$SYS/hdmi.sh" sync > /dev/null 2>&1
	if sh "$SYS/hdmi.sh" active; then
		log "output hdmi"
		# a 16:9 canvas, drawn 1:1 into the 960x540 framebuffer the engine doubles
		export CARTRIDGE_CANVAS=960x540
	else
		log "output lcd"
	fi
fi
log "exec $SYS/cartridge"

# cartridge ends when a game is run by a program of its own (PSP, by PPSSPP), leaving the
# program's name and then the game's in $RUN/cartridge-handoff, one to a line; the program runs
# on the game and cartridge starts again, on the shelf where it left off. Ending otherwise ends
# the session, which init starts afresh.
request="$RUN/cartridge-handoff"
rm -f "$request"

# a cartridge that has run a while is kept as System/cartridge.prev; a new one that dies within
# its first seconds is put aside as cartridge.broken and the kept one started in its place, so a
# bad build costs a restart and not the session, which the OS would end after a few crashes;
# one ended on purpose (SIGTERM, 143) is no crash
run_cartridge() {
	start=$(date +%s)
	# the binary as it starts, kept aside: a new one copied over it meanwhile is not the one
	# that proved itself
	cp -f "$SYS/cartridge" "$RUN/cartridge.running" 2>/dev/null
	"$LOADER" "$SYS/cartridge" >> "$out" 2>&1 &
	pid=$!
	(
		sleep 20
		kill -0 $pid 2>/dev/null && [ -f "$RUN/cartridge.running" ] &&
			! cmp -s "$RUN/cartridge.running" "$SYS/cartridge.prev" &&
			cp -f "$RUN/cartridge.running" "$SYS/cartridge.prev.new" &&
			mv -f "$SYS/cartridge.prev.new" "$SYS/cartridge.prev"
	) &
	wait $pid
	status=$?
	ran=$(($(date +%s) - start))
	if [ $ran -lt 20 ] && [ $status -ne 0 ] && [ $status -ne 143 ] && [ ! -f "$request" ] &&
		[ -f "$SYS/cartridge.prev" ] && ! cmp -s "$SYS/cartridge" "$SYS/cartridge.prev"; then
		log "cartridge died after ${ran}s ($status): back to the one that ran before"
		mv -f "$SYS/cartridge" "$SYS/cartridge.broken" && cp -f "$SYS/cartridge.prev" "$SYS/cartridge" && sync
		run_cartridge
	fi
}
run_cartridge
while [ -f "$request" ]; do
	{
		read -r program
		read -r game
	} < "$request"
	rm -f "$request"
	case "$program" in
	psp)
		log "psp $game"
		start=$(date +%s)
		sh "$SYS/psp.sh" run "$game" > "$SD/psp.log" 2>&1
		log "psp ended: $?"
		# the time played, for cartridge to add to Config/playtime.ini when it starts again
		echo "PSP,$start,$(date +%s),$game" >> "$SD/Config/playtime-handoff.csv"
		;;
	files)
		log "files"
		sh "$SYS/files.sh" run > "$SD/files.log" 2>&1
		log "files ended: $?"
		;;
	*) log "handoff to $program: no such program" ;;
	esac
	run_cartridge
done
