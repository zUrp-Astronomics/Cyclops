#!/bin/sh
# A hook of the boot check of the hand controller's image under qemu-system (ci/shc-boot-check.py,
# #404), never in the image: injected into a copy of its root filesystem as
# /etc/init.d/S40zz-qemu-radios, after S40network and before S41wifi. qemu's raspi3b has no wifi
# chip: the kernel's own simulated radios (mac80211_hwsim, a module of the image's kernel) stand for
# it — wlan0, where the image's S41wifi starts its access point or its client as on the card, and
# wlan1, the other end: the iPad that joins the access point, or the house's network that the
# client joins (cyclopscheck=client on the kernel's command line: an access point `home` started
# here on wlan1, 10.9.0.1/24, with its DHCP). Everything it does is logged under the tag qemu-radios.

log() {
	echo "qemu-radios: $*"
	logger -t qemu-radios -- "$*" 2>/dev/null || true
}

[ "$1" = start ] || exit 0
scenario=""
for arg in $(cat /proc/cmdline); do
	case "$arg" in cyclopscheck=*) scenario="${arg#cyclopscheck=}" ;; esac
done

if ! out="$(modprobe mac80211_hwsim radios=2 2>&1)"; then
	log "FAIL: modprobe mac80211_hwsim radios=2: $out"
	exit 0
fi
waited=0
while [ ! -e /sys/class/net/wlan0 ] || [ ! -e /sys/class/net/wlan1 ]; do
	if [ "$waited" -ge 20 ]; then
		log "FAIL: no wlan0 and wlan1 after 20 s"
		exit 0
	fi
	sleep 1
	waited=$((waited + 1))
done
log "mac80211_hwsim: wlan0 (the image's), wlan1 (the other end)"

if [ "$scenario" = client ]; then
	cat >/tmp/qemu-home.conf <<'EOF'
interface=wlan1
driver=nl80211
ssid=home
hw_mode=g
channel=1
wpa=2
wpa_key_mgmt=WPA-PSK
rsn_pairwise=CCMP
wpa_passphrase=house-network
EOF
	cat >/tmp/qemu-home-dhcp.conf <<'EOF'
interface wlan1
start 10.9.0.10
end 10.9.0.20
lease_file /tmp/qemu-home.leases
pidfile /tmp/qemu-home-dhcp.pid
opt subnet 255.255.255.0
opt router 10.9.0.1
EOF
	touch /tmp/qemu-home.leases
	ip addr add 10.9.0.1/24 dev wlan1
	hostapd -B -P /tmp/qemu-home-hostapd.pid /tmp/qemu-home.conf >/tmp/qemu-home-hostapd.log 2>&1 ||
		log "FAIL: the house's access point on wlan1: $(tr '\n' ' ' </tmp/qemu-home-hostapd.log)"
	udhcpd /tmp/qemu-home-dhcp.conf || log "FAIL: the house's DHCP on wlan1"
	log "the house's network on wlan1: ssid home, 10.9.0.1/24, DHCP 10.9.0.10 to 10.9.0.20"
fi
exit 0
