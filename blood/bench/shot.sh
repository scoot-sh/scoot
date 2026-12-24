#!/usr/bin/env bash
# shot.sh SCALE: screenshots each bar on one headless scoot, same state.
set -u
SCALE=$1
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
S=~/bar-rust-target/release/scoot
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
$S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
echo display=$WAYLAND_DISPLAY; ls $XDG_RUNTIME_DIR
$S msg output-scale 1 $SCALE 2>&1 | head -2
foot > /dev/null 2>&1 & F1=$!
sleep 1
$S msg action focus-workspace 2 2>&1 | head -3
foot > /dev/null 2>&1 & F2=$!
sleep 1
for bar in rust blood; do
  if [ $bar = rust ]; then ~/bar-rust-target/release/scootbar daemon --font $FONT > /tmp/ab-$bar.log 2>&1 & else WAYLAND_DEBUG= /tmp/scootbar-blood daemon --font $FONT > /tmp/ab-$bar.log 2>&1 & fi
  B=$!
  sleep 1.5
  $S msg screenshot --no-cursor --out /tmp/ab-$bar-$SCALE.png 2>&1 | head -2
  kill -0 $B && echo "$bar alive"; grep -E "^(Rss|Pss|Private_Dirty|Shared)" /proc/$B/smaps_rollup | tr '\n' ' '; echo
  kill $B; wait $B 2>/dev/null; cat /tmp/ab-$bar.log | head
  sleep .5
done
kill $F1 $F2 $SP
tail -5 $XDG_RUNTIME_DIR/scoot.log
