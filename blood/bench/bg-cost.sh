#!/bin/bash
# bg-cost.sh SCOOT RUST BLOOD PICTURES_DIR: what each wallpaper program costs
# on a headless scoot at 1920x1080: how long a command takes until the answer
# (the picture is on the screen by then), the processor time the daemon and
# its helpers used for it, and the memory held afterwards.
S=$1; PICS=$4; HZ=$(getconf CLK_TCK)
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-bg-run.XXXXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-bg-conf.XXXXXX)
$S --headless --width 1920 --height 1080 --socket $XDG_RUNTIME_DIR/ipc.sock > /dev/null 2>&1 & SP=$!
sleep 1.5; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1)
SOCK=$XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.sock
ms() { echo $((($(date +%s%N) - $1) / 10000)) | sed -E 's/(..)$/.\1/'; }
cpu() { awk -v hz=$HZ '{print ($14+$15+$16+$17)*1000/hz}' /proc/$DP/stat; }
mem() { awk '/^Pss:/{p=$2} /^Private_Dirty:/{d=$2} /^Pss_Shmem:/{s=$2} END{printf "PSS %d KiB (shared memory %d), private dirty %d KiB", p, s, d}' /proc/$DP/smaps_rollup; }
for round in rust blood rust blood; do
  [ $round = rust ] && P=$2 || P=$3
  export XDG_STATE_HOME=$XDG_CONFIG_HOME/$round
  t=$(date +%s%N); $P daemon --no-restore 2> /dev/null & DP=$!; until [ -S $SOCK ]; do sleep .001; done
  echo "$round: up in $(ms $t) ms"
  sleep .5; echo "$round: idle, nothing shown: $(mem)"
  for what in "#224466" $PICS/a8.png $PICS/a.jpg $PICS/e.png; do
    best=999999; c=$(cpu)
    for i in 1 2 3 4 5 6; do $P set '#000000'; t=$(date +%s%N); $P set "$what" || echo failed; n=$((($(date +%s%N) - t) / 1000)); [ $n -lt $best ] && best=$n; done
    sleep 2; echo "$round: set ${what##*/}: best $best us, $(awk -v a=$c -v b=$(cpu) 'BEGIN{print (b-a)/6}') ms of processor each; after: $(mem)"
  done
  c=$(cpu); t=$(date +%s%N); for i in $(seq 200); do $P query > /dev/null; done; echo "$round: 200 queries: $(ms $t) ms, daemon $(awk -v a=$c -v b=$(cpu) 'BEGIN{print b-a}') ms of processor"
  c=$(cpu); sleep 5; echo "$round: 5 s idle: $(awk -v a=$c -v b=$(cpu) 'BEGIN{print b-a}') ms of processor"
  $P kill; wait $DP
done
kill $SP; wait $SP 2> /dev/null; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME
