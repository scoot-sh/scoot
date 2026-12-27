#!/bin/bash
# fade-perf.sh SCOOT SCOOTBG PICTURES_DIR [KIND] [SECONDS]: where the time of a
# transition at 1920x1080 goes: how much is the program's and how much the
# kernel's, for how many frames, and which functions it is, by perf ($PERF).
S=$1; P=$2; PICS=$3; KIND=${4:-fade}; MS=$((${5:-2} * 1000)); HZ=$(getconf CLK_TCK); T=$(mktemp -d /tmp/blood-looks-perf.XXXXXX)
export XDG_RUNTIME_DIR=$T XDG_CONFIG_HOME=$T/c XDG_STATE_HOME=$T/s; mkdir $T/c $T/s
$S --headless --width 1920 --height 1080 --socket $T/ipc.sock > /dev/null 2>&1 & SP=$!
until ls $T/wayland-* > /dev/null 2>&1; do sleep .05; done
export WAYLAND_DISPLAY=$(basename "$(ls $T/wayland-? | head -1)")
if [ -n "$PERF" ]; then $PERF record -q -e task-clock:u -F 1999 -o $T/perf.data $P daemon --no-restore 2> /dev/null & else $P daemon --no-restore 2> /dev/null & fi
until [ -S $T/scootbg-$WAYLAND_DISPLAY.sock ]; do sleep .01; done
DP=$(pgrep -f "^$P daemon" | while read -r p; do grep -qz "XDG_RUNTIME_DIR=$T" /proc/$p/environ && echo $p; done | tail -1)
use() { awk -v hz=$HZ '{print ($14+$16)*1000/hz, ($15+$17)*1000/hz}' /proc/$DP/stat; }
$P set $PICS/a8.png; $P set $PICS/e.png; $P set $PICS/a8.png; sleep .3
a=$(use); $P set $PICS/e.png; sleep .3; b=$(use); $P set $PICS/a8.png; sleep .3
c=$(use); $P set $PICS/e.png --transition $KIND --easing linear --duration-ms $MS; sleep .3; d=$(use)
echo "$a $b $c $d" | awk '{printf "$KIND: %d ms of its own, %d ms of the kernel\n", ($7-$5)-($3-$1), ($8-$6)-($4-$2)}' | sed "s/\$KIND/$KIND/"
$P kill; sleep .3
if [ -n "$PERF" ]; then $PERF report -i $T/perf.data --stdio --percent-limit 1 --sort comm,dso,symbol 2> /dev/null | grep -v '^#' | grep . | head -30; fi
kill $SP; wait 2> /dev/null; rm -rf $T
