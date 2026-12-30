#!/usr/bin/env bash
# wifi.sh OUT RUST_BAR BLOOD_BAR SCOOT: the network popup of both bars on made-up
# WiFi (air.py), by popups.py. Needs sudo for a kernel module and two network
# namespaces, both gone at the end; the machine's own network is never touched.
# iw, wpa_supplicant and hostapd come from nixpkgs unless they are on PATH.
# KINDS=N instead adds N runs of popup-kinds.py to OUT/kinds.json: what the list costs.
# TURN is a command that waits for a place on the machine and may cut off what it runs;
# the radios are made and removed outside it, or a cut would leave them.
set -eu
at=$(cd "$(dirname "$0")"; pwd)
command -v iw hostapd wpa_supplicant > /dev/null || exec nix shell nixpkgs#iw nixpkgs#hostapd nixpkgs#wpa_supplicant nixpkgs#python3 -c "$0" "$@"
if grep -q '^mac80211_hwsim ' /proc/modules; then echo "someone uses mac80211_hwsim already"; exit 1; fi
[ ! -e /sys/devices/virtual/mac80211_hwsim ] || { echo "radios of an earlier run were not removed: this needs a restart of the machine"; exit 1; }
root() { sudo -n env PATH="$PATH" "$@"; }
air() { root python3 "$at/air.py" "$@"; }
# The module stays if a radio does: see air.py.
end() { air down || true; [ -e /sys/devices/virtual/mac80211_hwsim ] || root modprobe -r mac80211_hwsim; }
trap end EXIT
trap 'exit 130' INT TERM HUP
root modprobe mac80211_hwsim radios=0
air up
inside() { root ip netns exec blood-air-bar sudo -n -u "$(id -un)" env PATH="$PATH" HOME="$HOME" SCALES="${SCALES:-1 1.5 2}" BARS="${BARS:-rust blood again}" ROUNDS="${ROUNDS:-4}" ${FONT:+FONT="$FONT"} ${SHIPPED:+SHIPPED="$SHIPPED"} PYTHONDONTWRITEBYTECODE=1 AIR=1 ${TURN:-} python3 "$@"; }
if [ -n "${KINDS:-}" ]; then
    for _ in $(seq "$KINDS"); do inside "$at/popup-kinds.py" "$@"; done
else
    inside "$at/popups.py" "$@" wifi
fi
