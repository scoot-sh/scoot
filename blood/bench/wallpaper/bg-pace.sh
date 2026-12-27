#!/bin/bash
# bg-pace.sh SCOOT RUST BLOOD PICTURES_DIR: a transition of two seconds
# between two pictures at 1920x1080, by each program: what it shows halfway,
# the memory it holds then and the processor time it takes; and how often it
# sends to the compositor in one second of it.
S=$1; PICS=$4; HZ=$(getconf CLK_TCK); T=$(mktemp -d /tmp/blood-bg-pace.XXXXXX)
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-bg-run.XXXXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-bg-conf.XXXXXX)
$S --headless --width 1920 --height 1080 --socket $XDG_RUNTIME_DIR/ipc.sock > /dev/null 2>&1 & SP=$!
sleep 1.5; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
SOCK=$XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.sock
all() { for p in $DP $(pgrep -P $DP); do cat /proc/$p/smaps_rollup 2> /dev/null; done | awk '/^Pss:/{p+=$2} /^Pss_Shmem:/{s+=$2} END{printf "PSS %d KiB, %d of it shared memory", p, s}'; }
cpu() { awk -v hz=$HZ '{print ($14+$15+$16+$17)*1000/hz}' /proc/$DP/stat; }
sent() { grep -cE 'sendmsg\(|sendto\(|write' $T/trace; }
for round in rust blood rust blood; do
  [ $round = rust ] && P=$2 || P=$3
  export XDG_STATE_HOME=$XDG_CONFIG_HOME/$round
  $P daemon --no-restore 2> /dev/null & DP=$!; until [ -S $SOCK ]; do sleep .001; done
  for kind in ${KINDS:-fade wipe bloom}; do
    $P set $PICS/a8.png; $P set $PICS/e.png; c=$(cpu); $P set $PICS/a8.png; d=$(cpu); sleep .3; $P set $PICS/e.png; c2=$(cpu); $P set $PICS/a8.png; sleep .3; e=$(cpu)
    $P set $PICS/e.png --transition $kind --easing linear --duration-ms 2000 & CP=$!
    sleep 1; m=$(all); q=$($P query | grep -o '"transition":"[a-z]*"'); $S msg screenshot --no-cursor --out $T/shot.png > /dev/null; wait $CP; sleep .3
    echo "$round: $kind: halfway $q, mean $(magick $T/shot.png -colorspace Gray -format '%[fx:mean]' info:), $m; $(awk -v a=$e -v b=$(cpu) -v c=$d -v d=$c2 'BEGIN{print (b-a)-(d-c)}') ms of processor but for the drawing"
  done
  $P kill; wait $DP
  strace -f -e trace=network,write,writev -o $T/trace $P daemon --no-restore 2> /dev/null & TP=$!; until [ -S $SOCK ]; do sleep .01; done
  for kind in fade wipe; do
    $P set '#ffffff'; n=$(sent); $P set $PICS/a8.png --transition $kind --easing linear --duration-ms 1000; echo "$round: 1 s $kind: $(($(sent) - n)) messages to the compositor"
  done
  $P kill; wait $TP
done
kill $SP; wait $SP 2> /dev/null; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME $T
