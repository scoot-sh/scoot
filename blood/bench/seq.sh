#!/usr/bin/env bash
# seq.sh: both bars through the same switches, a click and a minute tick; compares every frame.
set -u
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
cd ~; S=~/bar-rust-target/release/scoot
$S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=wayland-1 SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
$S msg output-scale 1 ${1:-1} >/dev/null
sleep 300 & Z=$!
foot -e sleep 1000 >/dev/null 2>&1 & F1=$!
sleep 1
shot() { $S msg screenshot --no-cursor --out /tmp/seq-$1-$2.png >/dev/null; }
for bar in rust blood; do
  $S msg action focus-workspace up >/dev/null 2>&1; $S msg pointer move 600 150 >/dev/null; sleep .5
  if [ $bar = rust ]; then ~/bar-rust-target/release/scootbar daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf > /tmp/seq-$bar.log 2>&1 & else /tmp/scootbar-blood daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf > /tmp/seq-$bar.log 2>&1 & fi
  B=$!
  # start just after a minute so the shots before the tick agree
  sleep 1; shot $bar 0
  $S msg action focus-workspace down 2>&1 | head -2; sleep .4; shot $bar 1
  $S msg action focus-workspace up >/dev/null; sleep .4; shot $bar 2
  for i in 1 2 3 4 5 6 7; do $S msg action focus-workspace down >/dev/null; $S msg action focus-workspace up >/dev/null; done
  $S msg action focus-workspace down >/dev/null; sleep .4; shot $bar 3
  $S msg pointer click 35 26 >/dev/null; sleep .4; $S msg pointer move 600 150 >/dev/null; sleep .2; shot $bar 4
  $S msg pointer click 57 26 >/dev/null; sleep .4; $S msg pointer move 600 150 >/dev/null; sleep .2; shot $bar 5
  grep -E "AnonHuge|^Rss|^Pss_Anon" /proc/$B/smaps_rollup | tr '\n' ' '; echo
  kill -0 $B && echo $bar alive
  eval PID_$bar=$B
  kill $B; wait $B 2>/dev/null; cat /tmp/seq-$bar.log; sleep .3
done
for i in 0 1 2 3 4 5; do echo "frame $i: $(compare -metric AE /tmp/seq-rust-$i.png /tmp/seq-blood-$i.png null: 2>&1)"; done
echo "4 vs 5 (must differ): $(compare -metric AE /tmp/seq-blood-4.png /tmp/seq-blood-5.png null: 2>&1)"
echo "frames 0 vs 1 (must differ): $(compare -metric AE /tmp/seq-blood-0.png /tmp/seq-blood-1.png null: 2>&1)"
kill $F1 $Z $SP
