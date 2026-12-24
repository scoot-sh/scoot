#!/usr/bin/env bash
# tick.sh: both bars side by side on their own scoots across a minute, then the Blood bar on sway.
cd ~; S=~/bar-rust-target/release/scoot; P=()
for bar in rust blood; do
  export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX); mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
  $S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock >/dev/null 2>&1 & P+=($!); sleep 1.5; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1)
  if [ $bar = rust ]; then ~/bar-rust-target/release/scootbar daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf >/dev/null 2>&1 & else /tmp/scootbar-blood daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf & fi; P+=($!); eval D_$bar=$XDG_RUNTIME_DIR
done
while [ $(date +%-S) -gt 50 ] || [ $(date +%-S) -lt 3 ]; do sleep .5; done
shot() { for bar in rust blood; do d=D_$bar; $S msg --socket ${!d}/ipc.sock screenshot --no-cursor --out /tmp/tick-$bar-$1.png >/dev/null 2>&1 || SCOOT_SOCKET=${!d}/ipc.sock $S msg screenshot --no-cursor --out /tmp/tick-$bar-$1.png >/dev/null; done; }
shot a; while [ $(date +%-S) -gt 2 ]; do sleep .3; done; sleep .7; shot b
echo "before: $(compare -metric AE /tmp/tick-rust-a.png /tmp/tick-blood-a.png null: 2>&1)  after: $(compare -metric AE /tmp/tick-rust-b.png /tmp/tick-blood-b.png null: 2>&1)  tick itself (must differ): $(compare -metric AE /tmp/tick-blood-a.png /tmp/tick-blood-b.png null: 2>&1)"
kill ${P[@]}; sleep .5
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX); echo 'output * resolution 1280x200' > $XDG_RUNTIME_DIR/sway.conf
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 sway -c $XDG_RUNTIME_DIR/sway.conf >/tmp/ab-sway.log 2>&1 & Q=$!; sleep 2
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1); /tmp/scootbar-blood daemon --font /nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf & B=$!; sleep 1; grim /tmp/ab-sway.png; kill -0 $B && echo sway: alive; kill $B $Q
rm -rf /tmp/ab-run.* /tmp/ab-cfg.*
