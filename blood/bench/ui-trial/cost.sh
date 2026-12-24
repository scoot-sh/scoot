#!/usr/bin/env bash
# cost.sh NAME=PROGRAM...: what each panel needs to open, for a typed key, a
# step down the list, a notch of the wheel and a key that does nothing, and at rest. CPU is of all the
# program's threads. Each runs on a headless scoot of its own.
set -u
S=${SCOOT:-~/bar-rust-target/release/scoot}; ROUNDS=${ROUNDS:-5} COUNT=${COUNT:-60}
export PANEL_FONT=${PANEL_FONT:-$(fc-match -f '%{file}' 'DejaVu Sans')}
D=$(mktemp -d /tmp/blood-launch-cost.XXXX)
export XDG_RUNTIME_DIR=$D/run XDG_CONFIG_HOME=$D/cfg XDG_DATA_HOME=$D/data XDG_DATA_DIRS=$D/none XDG_STATE_HOME=$D/state XDG_CACHE_HOME=$D/cache HOME_=$HOME
mkdir -p $D/run $D/cfg/scoot $D/data/applications $D/state $D/cache; chmod 700 $D/run; : > $D/cfg/scoot/config.toml
# The same 200 programs and eight pictures for scootlaunch.
n=0; for a in Image Text Music Video System Network Disk Font Color Screen Mail Photo Web Game Map Note Code Voice Paint Print; do for b in Viewer Editor Player Monitor Settings Browser Manager Recorder Studio Tools; do
  k=$((n % 8)); [ -f $D/icon$k.png ] || magick -size 32x32 xc:none -fill "hsl($((k*45)),60%,60%)" -draw 'circle 15.5,15.5 15.5,0' $D/icon$k.png
  printf '[Desktop Entry]\nType=Application\nName=%s %s\nExec=true\nIcon=%s\n' $a $b $D/icon$k.png > $D/data/applications/p$(printf %03d $n).desktop; n=$((n+1)); done; done
$S --headless --width 1000 --height 700 --socket $D/run/ipc.sock > $D/log 2>&1 & SP=$!
trap 'kill $SP ${P:-} 2>/dev/null; wait 2>/dev/null; rm -rf $D' EXIT
until [ -S $D/run/ipc.sock ]; do sleep .05; done; sleep .5
export WAYLAND_DISPLAY=$(ls $D/run | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$D/run/ipc.sock
m() { $S msg "$@" > /dev/null 2>&1; }
cpu() { cat /proc/$P/task/*/schedstat | awk '{n+=$1} END {printf "%d", n/1000}'; }
pss() { awk '/^Pss:/{print $2}' /proc/$P/smaps_rollup; }
each() { local n=$1 a b; shift; a=$(cpu); for i in $(seq $n); do "$@"; done; sleep .3; b=$(cpu); echo $(((b-a)/n)); }
type_() { m type a; m key BackSpace; }
mid() { sort -n | awk '{v[NR]=$1} END {print v[int((NR+1)/2)]}'; }
m pointer move 500 400; m screenshot --no-cursor --out $D/none.png
printf '%-10s %9s %9s %8s %8s %8s %8s %8s %8s %8s %7s\n' "" "seen ms" "open us" "none us" "key us" "step us" "wheel us" "rest KB" "used KB" "own KB" "wakes/s"
for arg in "$@"; do name=${arg%%=*}; prog=${arg#*=}; rm -f $D/r.*
  for r in $(seq $ROUNDS); do
    t0=$(date +%s%N); $prog > $D/out 2>&1 & P=$!
    while :; do t=$(date +%s%N); m screenshot --no-cursor --out $D/now.png; cmp -s $D/none.png $D/now.png || break; kill -0 $P 2>/dev/null || { echo "$name died: $(head -c 300 $D/out)"; continue 3; }; done
    echo $(((t-t0)/1000000)) >> $D/r.seen; sleep 1.5; cpu >> $D/r.open; echo >> $D/r.open; pss >> $D/r.rest
    v0=$(cat /proc/$P/task/*/status | awk '/^voluntary/{n+=$2} END {print n}'); sleep 2; v1=$(cat /proc/$P/task/*/status | awk '/^voluntary/{n+=$2} END {print n}'); echo $(((v1-v0)/2)) >> $D/r.wakes
    # A key that means nothing: what being woken costs.
    each $COUNT m key F9 >> $D/r.none; m pointer move $((490+r)) 400; sleep .2
    echo $(($(each $COUNT type_)/2)) >> $D/r.key; each $COUNT m key Down >> $D/r.step; each $COUNT m pointer scroll 0 15 >> $D/r.wheel
    pss >> $D/r.used; awk '/^Private_Dirty:/{print $2}' /proc/$P/smaps_rollup >> $D/r.own
    m key Escape; for i in 1 2 3 4 5 6 7 8 9 10; do kill -0 $P 2>/dev/null || break; sleep .1; done; kill $P 2>/dev/null; wait $P 2>/dev/null; sleep .3
  done
  f() { grep -v '^$' $D/r.$1 | mid; }
  printf '%-10s %9s %9s %8s %8s %8s %8s %8s %8s %8s %7s\n' $name $(f seen) $(f open) $(f none) $(f key) $(f step) $(f wheel) $(f rest) $(f used) $(f own) $(f wakes)
done
