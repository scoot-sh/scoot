#!/usr/bin/env bash
# attr.sh STATE MODE: one idle stack; MODE=watch samples per-thread voluntary
# switches every 0.5 s for 65 s; MODE=strace runs strace -f on the daemon.
set -u
STATE=$1 MODE=$2 BIN=${BIN:?set BIN to a dir with scoot and scootnotify} OUTD=${OUTD:-$PWD/out}
mkdir -p "$OUTD"; tag=$STATE-$MODE
FONT=$(fc-match 'DejaVu Sans' --format='%{file}\n')
RT=$(mktemp -d /dev/shm/attr.XXXXXX); chmod 700 $RT
export XDG_RUNTIME_DIR=$RT XDG_CONFIG_HOME=$RT/cfg XDG_STATE_HOME=$RT/state XDG_CACHE_HOME=$RT/cache SCOOT_SOCKET=$RT/s.sock
mkdir -p $RT/cfg/scoot $RT/state $RT/cache; [ -n "${CONF:-}" ] && printf "%s\n" "$CONF" > $RT/cfg/scoot/notify.toml; tag=$tag${TAGX:-}
$BIN/scoot --headless --width 800 --height 600 --socket $SCOOT_SOCKET --config /dev/null >$OUTD/$tag-comp.log 2>&1 & COMP=$!
for i in $(seq 100); do [ -S $SCOOT_SOCKET ] && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(grep -o 'wayland="[a-z0-9-]*"' $OUTD/$tag-comp.log | head -1 | cut -d'"' -f2)
T0=$(date +%s.%N)
if [ "$MODE" = strace ]; then
  strace -f -tt -T -y -o $OUTD/$tag-strace.txt $BIN/scootnotify daemon --font "$FONT" </dev/null >$OUTD/$tag-daemon.log 2>&1 & SPID=$!
  sleep 0.3; DPID=$(pgrep -P $SPID scootnotify)
else
  $BIN/scootnotify daemon --font "$FONT" </dev/null >$OUTD/$tag-daemon.log 2>&1 & DPID=$!
fi
until busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus NameHasOwner s org.freedesktop.Notifications 2>/dev/null | grep -q true; do :; done
echo "owned at +$(echo "$(date +%s.%N) - $T0" | bc)" > $OUTD/$tag-events.txt
sleep 1
$BIN/scoot msg screenshot --out $RT/base.png --no-cursor >/dev/null 2>&1
if [ "$STATE" = closed ]; then
  id=$(busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify susssasa{sv}i bench 0 "" "hello summary" "body text here" 0 0 0 | awk '{print $2}')
  echo "notify id=$id at +$(echo "$(date +%s.%N) - $T0" | bc)" >> $OUTD/$tag-events.txt
  sleep 0.5
  $BIN/scootnotify msg dismiss $id
  echo "dismissed at +$(echo "$(date +%s.%N) - $T0" | bc)" >> $OUTD/$tag-events.txt
  for i in $(seq 200); do $BIN/scoot msg screenshot --out $RT/shot.png --no-cursor >/dev/null 2>&1; cmp -s $RT/base.png $RT/shot.png && break; sleep 0.02; done
  echo "clear at +$(echo "$(date +%s.%N) - $T0" | bc)" >> $OUTD/$tag-events.txt
fi
sleep 2
echo "window1 start at +$(echo "$(date +%s.%N) - $T0" | bc)" >> $OUTD/$tag-events.txt
if [ "$MODE" = watch ]; then
  for i in $(seq 1 130); do
    printf '%s ' "$(echo "$(date +%s.%N) - $T0" | bc)"
    for t in /proc/$DPID/task/*; do printf '%s:%s:%s ' "${t##*/}" "$(cat $t/comm)" "$(awk '/^voluntary/ {print $2}' $t/status)"; done
    echo
    sleep 0.5
  done > $OUTD/$tag-watch.txt
else
  sleep 65
fi
echo "window1 end at +$(echo "$(date +%s.%N) - $T0" | bc)" >> $OUTD/$tag-events.txt
kill $DPID; sleep 0.3; kill $COMP; wait 2>/dev/null; rm -rf $RT
