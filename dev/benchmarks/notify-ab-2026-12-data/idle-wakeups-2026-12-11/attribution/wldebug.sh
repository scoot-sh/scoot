#!/usr/bin/env bash
BIN=${BIN:?set BIN}; mkdir -p out; FONT=$(fc-match 'DejaVu Sans' --format='%{file}\n')
RT=$(mktemp -d /dev/shm/wld.XXXXXX); chmod 700 $RT; mkdir -p $RT/cfg/scoot
export XDG_RUNTIME_DIR=$RT XDG_CONFIG_HOME=$RT/cfg XDG_STATE_HOME=$RT/st XDG_CACHE_HOME=$RT/c SCOOT_SOCKET=$RT/s.sock
echo "pause_when_idle_secs = 5" > $RT/cfg/scoot/notify.toml
$BIN/scoot --headless --width 800 --height 600 --socket $SCOOT_SOCKET --config /dev/null >$RT/comp.log 2>&1 & C=$!
for i in $(seq 100); do [ -S $SCOOT_SOCKET ] && break; sleep 0.1; done
export WAYLAND_DISPLAY=$(grep -o 'wayland="[a-z0-9-]*"' $RT/comp.log | head -1 | cut -d'"' -f2)
WAYLAND_DEBUG=1 $BIN/scootnotify daemon --font "$FONT" </dev/null > out/wldebug.log 2>&1 & D=$!
sleep 8; kill $D; sleep 0.2; kill $C; wait; rm -rf $RT
