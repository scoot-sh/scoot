#!/usr/bin/env bash
# calls.sh: the system calls each bar makes for 100 workspace switches.
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
[ -n "$BAR_TOML" ] && cp "$BAR_TOML" $XDG_CONFIG_HOME/scoot/bar.toml
S=~/bar-rust-target/release/scoot
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
$S --headless --width 1920 --height 1080 --socket $XDG_RUNTIME_DIR/ipc.sock > /dev/null 2>&1 & SP=$!
sleep 1.5; export WAYLAND_DISPLAY=wayland-1 SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
foot -e sleep 3000 > /dev/null 2>&1 & F=$!
sleep 1
for bar in ~/bar-rust-target/release/scootbar /tmp/scootbar-blood; do
  # The bar is strace's own child: attaching to a running one needs root here.
  strace -f -ttt -o /tmp/calls.log $bar daemon --font $FONT > /dev/null 2>&1 & T=$!
  sleep 2; from=$(date +%s.%N)
  for k in $(seq 50); do $S msg action focus-workspace down > /dev/null; sleep .02; $S msg action focus-workspace up > /dev/null; sleep .02; done
  echo "== $bar"
  awk -v from=$from '$2 >= from { sub(/\(.*/, "", $3); if ($3 ~ /^[a-z_0-9]+$/) n[$3]++ } END { for (c in n) printf "%7.2f a switch  %s\n", n[c] / 100, c }' /tmp/calls.log | sort -rn | head -12
  pkill -P $T; wait $T 2> /dev/null
done
kill $F $SP
