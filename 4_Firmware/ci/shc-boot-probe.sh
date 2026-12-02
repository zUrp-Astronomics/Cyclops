#!/bin/sh
# A hook of the boot check of the hand controller's image under qemu-system (ci/shc-boot-check.py,
# #404), never in the image: injected into a copy of its root filesystem as
# /etc/init.d/S99zz-qemu-probe, the last of the start. It reads what the boot left — the data
# partition, the wifi, the live camera view and its saving — does what its scenario asks (cyclopscheck= and
# cyclopstoken= on the kernel's command line), writes key=value lines to /root/qemu-probe.txt,
# syncs, says `cyclops-qemu-probe: done` on the console, and reboots the guest. The host reads the
# file in the disk's copy and judges; this script judges nothing.

[ "$1" = start ] || exit 0
OUT=/root/qemu-probe.txt
scenario=""
token=""
for arg in $(cat /proc/cmdline); do
	case "$arg" in
	cyclopscheck=*) scenario="${arg#cyclopscheck=}" ;;
	cyclopstoken=*) token="${arg#cyclopstoken=}" ;;
	esac
done

put() {
	printf '%s=%s\n' "$1" "$(printf '%s' "$2" | tr '\n' ' ' | sed 's/ *$//')" >>"$OUT"
}

df_kb() { # $1: mount point; $2: column (2 total, 4 available)
	df -k "$1" 2>/dev/null | awk -v c="$2" 'NR == 2 { print $c }'
}

data_state() { # $1: a suffix for the keys
	put "data_source$1" "$(awk '$2 == "/data" { print $1 }' /proc/mounts | tail -n 1)"
	put "data_kb_total$1" "$(df_kb /data 2)"
	put "data_kb_avail$1" "$(df_kb /data 4)"
	put "root_kb_avail$1" "$(df_kb / 4)"
}

view() { # $1: the address; 60 s at most for the page to answer
	code=""
	waited=0
	while [ "$waited" -lt 60 ]; do
		code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 "http://$1:808/" 2>/dev/null)"
		[ "$code" = 200 ] && break
		sleep 2
		waited=$((waited + 2))
	done
	echo "${code:-none}"
}

# The view's saving asked, as the page's « save » asks it (POST /save), at $1. No camera under qemu:
# no frame, so the saving is refused; what the page shows of it is the status's save_message, which
# its script writes in its element #savemsg.
save_refusal() {
	code="$(curl -s -X POST -o /tmp/qemu-save.txt -w '%{http_code}' --max-time 10 "http://$1:808/save" 2>/dev/null)"
	put save_code "${code:-none}"
	put save_body "$(cat /tmp/qemu-save.txt 2>/dev/null)"
	curl -s --max-time 5 -o /tmp/qemu-status.json "http://$1:808/status.json" 2>/dev/null
	put save_message "$(grep -o '"save_message":"[^"]*"' /tmp/qemu-status.json 2>/dev/null |
		sed 's/^"save_message":"//; s/"$//')"
	curl -s --max-time 5 -o /tmp/qemu-page.html "http://$1:808/" 2>/dev/null
	put page_savemsg "$(grep -c 'id="savemsg"' /tmp/qemu-page.html 2>/dev/null)"
	put page_shows_save_message "$(grep -c 'textContent = s.save_message' /tmp/qemu-page.html 2>/dev/null)"
	put saved_frames "$(find /data/camview -name '*.cyraw' 2>/dev/null | wc -l)"
}

# The station on wlan1 joins the image's access point with the README's credentials, and takes
# an address from its DHCP.
station() {
	cat >/tmp/qemu-station.conf <<'EOF'
ctrl_interface=/var/run/wpa_supplicant-station
network={
    ssid="la_campagne"
    key_mgmt=WPA-PSK
    psk="1234567890"
}
EOF
	cat >/tmp/qemu-lease.sh <<'EOF'
#!/bin/sh
[ "$1" = bound ] && echo "$ip $router $subnet" >/tmp/qemu-lease.txt
exit 0
EOF
	chmod 0755 /tmp/qemu-lease.sh
	rm -f /tmp/qemu-lease.txt
	wpa_supplicant -B -i wlan1 -D nl80211 -c /tmp/qemu-station.conf -P /tmp/qemu-station.pid \
		>/tmp/qemu-station.log 2>&1
	udhcpc -i wlan1 -n -q -t 30 -T 1 -s /tmp/qemu-lease.sh >/tmp/qemu-udhcpc.log 2>&1
	put station_lease "$(cat /tmp/qemu-lease.txt 2>/dev/null)"
	[ -s /tmp/qemu-station.pid ] && kill "$(cat /tmp/qemu-station.pid)" 2>/dev/null
}

: >"$OUT"
put scenario "$scenario"
put uptime "$(cut -d' ' -f1 /proc/uptime)"
put kernel "$(uname -r)"
data_state ""
put journal_data "$(grep -E ' data: ' /var/log/messages | sed 's/^.* data: //' | paste -sd '|')"
put journal_wifi "$(grep -E ' S41wifi: ' /var/log/messages | sed 's/^.* S41wifi: //' | paste -sd '|')"
put journal_radios "$(grep -E ' qemu-radios: ' /var/log/messages | sed 's/^.* qemu-radios: //' | paste -sd '|')"
# What runs on the image's wlan0, before the station of this probe starts its own wpa_supplicant.
put pid_hostapd_wlan0 "$(cat /var/run/hostapd.wlan0.pid 2>/dev/null)"
put pid_udhcpd_wlan0 "$(cat /var/run/udhcpd.wlan0.pid 2>/dev/null)"
put pid_wpa_supplicant "$(pidof wpa_supplicant)"
put pid_udhcpc_wlan0 "$(cat /var/run/udhcpc.wlan0.pid 2>/dev/null)"
if [ "$scenario" = client ]; then
	# The client's udhcpc, after its first three discovers (sent before the WPA handshake ends),
	# waits 20 s between rounds: 90 s at most for its lease from the network home.
	waited=0
	while [ "$waited" -lt 90 ] && ! ip -4 addr show dev wlan0 2>/dev/null | grep -q 'inet 10\.9\.0\.'; do
		sleep 2
		waited=$((waited + 2))
	done
	put client_lease_wait_s "$waited"
fi
put wlan0_inet "$(ip -4 addr show dev wlan0 2>/dev/null | awk '$1 == "inet" { print $2 }' | paste -sd ' ')"
put listen "$(netstat -ltn 2>/dev/null | awk 'NR > 2 { print $4 }' | sort -u | paste -sd ' ')"
put view_local "$(view 127.0.0.1)"
[ "$scenario" = client ] || put view_ap "$(view 192.168.4.1)"
[ "$scenario" = client ] || station

case "$scenario" in
first)
	save_refusal 127.0.0.1
	if [ -n "$token" ] && echo "$token" >/data/token; then
		put token_written "$token"
	fi
	;;
second)
	put token_read "$(cat /data/token 2>/dev/null)"
	# /data filled to its last block: what is left to the system.
	dd if=/dev/zero of=/data/fill bs=1M 2>/tmp/qemu-fill.log
	sync
	put fill_status "$(tail -n 1 /tmp/qemu-fill.log)"
	data_state "_after_fill"
	;;
full)
	put token_read "$(cat /data/token 2>/dev/null)"
	put fill_kb "$(du -k /data/fill 2>/dev/null | cut -f1)"
	;;
foreign | client)
	# Where the bench's data would go: /data of the system's filesystem.
	put data_written "$(echo "$token" >/data/token && df -k /data | awk 'NR == 2 { print $6 }')"
	;;
esac

put done yes
sync
echo "cyclops-qemu-probe: done" >/dev/console
echo "<3>cyclops-qemu-probe: done" >/dev/kmsg
sleep 2
reboot -f
