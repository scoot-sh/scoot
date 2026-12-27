#!/usr/bin/env bash
# notify-cost.sh RUST BLOOD: what each daemon needs at rest and for notifications
# from senders that come and go. A private bus and private directories.
set -u
RUST=$(realpath "$1") BLOOD=$(realpath "$2") COUNT=${COUNT:-400}
kids=(); end() { for p in "${kids[@]}"; do kill "$p" 2>/dev/null; done; }; trap end EXIT
cpu() { awk '{printf "%.1f", $1/1e6}' /proc/$1/schedstat; }
pss() { awk '/^Pss:/{p=$2}/^Private_Dirty/{d=$2}END{printf "pss %d KB, private dirty %d KB", p, d}' /proc/$1/smaps_rollup; }
for round in $(seq ${ROUNDS:-2}); do for who in RUST BLOOD; do
  dir=$(mktemp -d /tmp/blood-notify-cost-XXXXXX); mkdir -p "$dir/run" "$dir/cfg"; kids=()
  export XDG_RUNTIME_DIR=$dir/run XDG_CONFIG_HOME=$dir/cfg XDG_STATE_HOME=$dir HOME=$dir WAYLAND_DISPLAY=nowhere SCOOT_SOCKET=$dir/none DBUS_SESSION_BUS_ADDRESS=unix:path=$dir/bus
  printf '<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' "$dir" >"$dir/bus.conf"
  dbus-daemon --nofork --config-file "$dir/bus.conf" 2>/dev/null & kids+=($!); until [ -S "$dir/bus" ]; do sleep .02; done; sleep .1
  a=$(date +%s%N); "${!who}" daemon 2>/dev/null & pid=$!; kids+=($pid)
  until [ -S "$dir/run/scootnotify-nowhere.sock" ]; do kill -0 $pid || exit 1; sleep .002; done; b=$(date +%s%N); sleep 1
  start=$(cpu $pid); rest=$(pss $pid); w0=$(awk '/^voluntary/{print $2}' /proc/$pid/status); sleep 3; w1=$(awk '/^voluntary/{print $2}' /proc/$pid/status)
  c0=$(cpu $pid)
  for i in $(seq $COUNT); do busctl --address="$DBUS_SESSION_BUS_ADDRESS" call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify 'susssasa{sv}i' -- "app$((i%9))" 0 "" "Summary $i" "A <b>body</b> of some length &amp; more" 2 default Open 1 urgency y 1 0 >/dev/null; done
  sleep .2; c1=$(cpu $pid); full=$(pss $pid)
  for i in $(seq 200); do "${!who}" msg list --json >/dev/null; done; c2=$(cpu $pid)
  echo "$who: up in $(((b-a)/1000000)) ms with $start ms of CPU; at rest $rest, $((w1-w0)) wakeups in 3 s; $COUNT notifications: $(awk -v a=$c0 -v b=$c1 -v n=$COUNT 'BEGIN{printf "%.0f", (b-a)*1000/n}') us each, then $full; a list: $(awk -v a=$c1 -v b=$c2 'BEGIN{printf "%.0f", (b-a)*5}') us"
  end; wait 2>/dev/null; rm -rf "$dir"
done; done
