#!/usr/bin/env bash
# bar-cpu.sh ROUNDS NAME=BAR...: what a workspace switch costs each bar, in
# processor time, taking turns so that a busy machine slows all alike. Prints
# each round and the medians. BAR_TOML: a config for all of them.
set -u
ROUNDS=$1; shift
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-barcore-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-barcore-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
[ -n "${BAR_TOML:-}" ] && cp "$BAR_TOML" $XDG_CONFIG_HOME/scoot/bar.toml
S=~/bar-rust-target/release/scoot
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
$S --headless --width 1920 --height 1080 --socket $XDG_RUNTIME_DIR/ipc.sock > /dev/null 2>&1 & SP=$!
sleep 1.5; export WAYLAND_DISPLAY=wayland-1 SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
foot -e sleep 3000 > /dev/null 2>&1 & F=$!
sleep 1
cpu() { cat /proc/$1/task/*/schedstat | awk '{s+=$1} END {print s}'; }
echo "load $(cat /proc/loadavg)"
for r in $(seq $ROUNDS); do for b in "$@"; do
  ${b#*=} daemon --font $FONT > /dev/null 2>&1 & P=$!; sleep 1; c=$(cpu $P)
  for k in $(seq 50); do $S msg action focus-workspace down > /dev/null; sleep .02; $S msg action focus-workspace up > /dev/null; sleep .02; done
  sleep .2; echo "${b%%=*} $(( ($(cpu $P) - c) / 100 )) $(awk '/^Pss:/{print $2}' /proc/$P/smaps_rollup)"; kill $P; wait $P 2> /dev/null
done; done | tee $XDG_RUNTIME_DIR/all
for b in "$@"; do n=${b%%=*}; echo "median $n: $(grep "^$n " $XDG_RUNTIME_DIR/all | cut -d' ' -f2 | sort -n | awk '{a[NR]=$1} END {print a[int((NR+1)/2)]}') ns a switch, $(grep "^$n " $XDG_RUNTIME_DIR/all | cut -d' ' -f3 | sort -n | awk '{a[NR]=$1} END {print a[int((NR+1)/2)]}') KB PSS"; done
echo "load $(cat /proc/loadavg)"
kill $F $SP; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME
