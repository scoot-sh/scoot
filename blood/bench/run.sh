#!/usr/bin/env bash
# run.sh: interleaved A/B of the Rust and Blood bars. One line per run: metric bar values.
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
# BAR_TOML: a config file for both bars; without one both use their built-in look.
[ -n "${BAR_TOML:-}" ] && cp $BAR_TOML $XDG_CONFIG_HOME/scoot/bar.toml
cd ~; S=~/bar-rust-target/release/scoot
$S --headless --width 1920 --height 1080 --socket $XDG_RUNTIME_DIR/ipc.sock > /dev/null 2>&1 & SP=$!
sleep 1.5; export WAYLAND_DISPLAY=wayland-1 SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
foot -e sleep 3000 >/dev/null 2>&1 & F=$!
sleep 1
# BARS: which to run; any other name than rust and blood is a Rust build at /tmp/sb-NAME.
BARS=${BARS:-rust blood}
start() { if [ $1 != rust ] && [ $1 != blood ]; then /tmp/sb-$1 daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf >/dev/null 2>&1 & elif [ $1 = rust ]; then ~/bar-rust-target/release/scootbar daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf >/dev/null 2>&1 & else /tmp/scootbar-blood daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf >/dev/null 2>&1 & fi; B=$!; }
cpu() { cat /proc/$B/task/*/schedstat | awk '{s+=$1} END {print s}'; }
sw() { cat /proc/$B/task/*/status | awk '/^(non)?voluntary/{s+=$2} END {print s}'; }
mem() { awk '/^(Rss|Pss|Pss_Anon|AnonHugePages):/{print $2}' /proc/$B/smaps_rollup | tr '\n' ' '; }
shm() { awk '/memfd:/ {split($1,a,"-"); s+=strtonum("0x" a[2])-strtonum("0x" a[1])} END {print s/1024}' /proc/$SP/maps; }
base=$(shm)
echo "load $(cat /proc/loadavg)"
for scale in 1 1.5; do $S msg output-scale 1 $scale >/dev/null; sleep .5
  for i in 1 2 3 4 5 6 7 8 9 10; do for bar in $BARS; do
    start $bar; sleep .8; echo "start$scale $bar $(mem) $(cpu) $(( $(shm | cut -d. -f1) - ${base%.*} ))"; kill $B; wait $B 2>/dev/null
  done; done; done
$S msg output-scale 1 1 >/dev/null; sleep .5
[ -n "${START_ONLY:-}" ] && { kill $F $SP; exit; }
for i in 1 2 3 4 5; do for bar in $BARS; do
  start $bar; sleep 1; c=$(cpu); s=$(sw)
  for k in $(seq 100); do $S msg action focus-workspace down >/dev/null; sleep .02; $S msg action focus-workspace up >/dev/null; sleep .02; done
  sleep .3; echo "switch200 $bar $(( ($(cpu)-c)/200 )) $(( $(sw)-s )) $(mem)"; kill $B; wait $B 2>/dev/null
done; done
[ -n "${NO_IDLE:-}" ] && { kill $F $SP; exit; }
for i in 1 2 3; do for bar in $BARS; do
  start $bar; sleep 5; c=$(cpu); s=$(sw); sleep 120; echo "idle120 $bar $(( $(cpu)-c )) $(( $(sw)-s )) $(mem)"; kill $B; wait $B 2>/dev/null
done; done
echo "load $(cat /proc/loadavg)"
kill $F $SP
