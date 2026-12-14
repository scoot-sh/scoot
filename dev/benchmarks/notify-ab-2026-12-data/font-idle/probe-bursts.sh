# probe.sh (size-rss/) with the one-card step repeated CARDS times (bursts).
#!/usr/bin/env bash
# probe.sh BIN_DIR OUTFILE [cards]: start scoot --headless and scootnotify on a
# private bus, wait idle, dump per-mapping smaps of the daemon.
# Run under dbus-run-session.
set -euo pipefail
BIN=$1 OUTF=$2 CARDS=${3:-0}
FONT=${FONT:-$(fc-match "DejaVu Sans" --format="%{file}\n")}
RT=$(mktemp -d /dev/shm/probe.XXXXXX); chmod 700 "$RT"
mkdir -p "$RT/cfg" "$RT/state" "$RT/cache"
export XDG_RUNTIME_DIR=$RT XDG_CONFIG_HOME=$RT/cfg XDG_STATE_HOME=$RT/state XDG_CACHE_HOME=$RT/cache SCOOT_SOCKET=$RT/s.sock
"$BIN/scoot" --headless --width 800 --height 600 --socket "$SCOOT_SOCKET" --config /dev/null >"$RT/comp.log" 2>&1 &
COMP=$!
for _ in $(seq 1 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(grep -o 'wayland="[a-z0-9-]*"' "$RT/comp.log" | head -1 | cut -d'"' -f2)
"$BIN/scootnotify" daemon --font "$FONT" </dev/null >"$RT/d.log" 2>&1 &
D=$!
for _ in $(seq 1 500); do busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus NameHasOwner s org.freedesktop.Notifications 2>/dev/null | grep -q true && break; sleep 0.01; done
for _b in $(seq 1 $CARDS); do
  id=$(busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify susssasa{sv}i bench 0 "" "hello summary" "body text here" 0 0 0 | awk '{print $2}')
  sleep 1
  "$BIN/scootnotify" msg dismiss "$id" >/dev/null; sleep 1
done
sleep 2
{ echo "## smaps_rollup"; cat /proc/$D/smaps_rollup; echo "## smaps"; cat /proc/$D/smaps; echo "## status"; grep -E 'Vm|Rss' /proc/$D/status; } >"$OUTF"
kill $D; kill $COMP; wait 2>/dev/null || true
rm -rf "$RT"
