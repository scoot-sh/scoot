#!/usr/bin/env bash
# network.sh DIR: both bars' network module on links of its own: a private
# network namespace, so nothing of the machine's is touched. WiFi has no
# stand-in there; the tests of nets.blood play the kernel for that.
set -u
[ "$(id -u)" = 0 ] || exec unshare -Urn bash $0 "$@"
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
RUST=~/bar-rust-target/release/scootbar-twelve; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
ip link set lo up
$S --headless --width 1280 --height 120 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
clear_links() { for l in $(ls /sys/class/net); do [ $l = lo ] || ip link del $l 2> /dev/null; done; }
conf() { printf 'left = ["network"]\nright = ["workspaces"]\n[network]\nicon-ethernet = "e"\nicon-vpn = "v"\nicon-offline = "x"\nicon = "n"\nmenu-command = ["true"]\n%b' "$1" > $C; }
run() { # NAME BAR
  B=$([ $2 = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$2-$1; k=0; ev=0
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .6
  ( $B msg subscribe module & echo $! > $T.pid; wait ) 2>&1 | grep --line-buffered '"network"' > $T.events & sleep .1
  step() { k=$((k+1)); echo "$k: ${*//$B/bar}" >> $T.said; "$@" >> $T.said 2>&1; sleep .15; $B msg query network >> $T.said 2>&1; $S msg screenshot --no-cursor --out $T-$k.png > /dev/null 2>&1; }
  step true
  step ip addr add 10.0.0.2/24 dev eth0
  step ip route add default via 10.0.0.1 metric 100
  step ip addr add 10.0.0.3/24 dev eth0
  step ip link add wg0 type wireguard
  step ip addr add 10.9.0.1/24 dev wg0
  step ip link set wg0 up
  step ip route add default dev wg0 table 51820
  step ip route del default dev wg0 table 51820
  step ip link del wg0
  step ip tuntap add tun0 mode tun
  step ip link set tun0 up
  step ip addr add 10.8.0.1 peer 10.8.0.2 dev tun0
  step ip link del tun0
  step ip route del default
  step ip -6 addr add fd00::2/64 dev eth0 nodad
  step ip -6 route add default via fd00::1
  step ip link set eth0 name "lan.7"
  step ip link add eth1 type veth peer name eth2
  step ip link set eth1 up
  step ip route add default via 10.0.0.1
  step ip link del lan.7
  step $B msg invoke network menu
  step $B msg invoke network menu 1
  step $B msg invoke network connect
  step $B msg invoke network connect 0
  step $B msg invoke network scan
  kill $(cat $T.pid) 2> /dev/null; $B msg kill > /dev/null; wait $BP; rm $T.pid
}
links() { clear_links; ip link add eth0 type dummy; ip link set eth0 up; ip -6 addr flush dev eth0; }
# With no link but the loopback: before any tunnel leaves the kernel's own behind.
for bar in rust blood again; do B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
  conf ''; $B daemon --font $FONT > $DIR/$bar-nothing.log 2>&1 & BP=$!; sleep .5; $B msg query > $DIR/$bar-nothing.said 2>&1; $B msg kill > /dev/null; wait $BP
done
for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
  links; conf ''; run plain $bar
  links; conf 'show-text = false\ninterface = "eth0"\n'; run pinned $bar
done
# Where they are meant to differ: what is true, and what each says.
for bar in rust blood; do B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); say() { sleep .3; echo "$bar: $1: $($B msg query network | grep -o '"text":"[^"]*"' | head -1)" >> $DIR/differ; }
  links; conf ''; ip link add eth1 type dummy; ip link set eth1 up; ip addr add 10.0.0.2/24 dev eth0; ip addr add 10.0.1.2/24 dev eth1; ip route add default via 10.0.0.1 metric 100; ip route add default via 10.0.1.1 metric 600
  $B daemon --font $FONT > /dev/null 2>&1 & BP=$!; say "two defaults, the traffic takes $(ip route get 1.1.1.1 | grep -o 'dev [a-z0-9]*')"
  ip route del default via 10.0.1.1; say "the worse route gone, the traffic takes $(ip route get 1.1.1.1 | grep -o 'dev [a-z0-9]*')"
  ip addr add 10.0.7.3/24 dev eth0; ip addr del 10.0.7.3/24 dev eth0; say "the second of two addresses gone, the traffic takes $(ip route get 1.1.1.1 | grep -o 'dev [a-z0-9]*')"
  ip addr add 10.0.0.2/24 dev eth0 2> /dev/null; ip link set eth0 down; ip link set eth0 up; say "off and on, routes: $(ip route | grep -c default)"
  # A flood larger than the socket holds.
  ip route add default via 10.0.0.1; for i in $(seq 1 60); do echo "link add f$i type dummy"; echo "link set f$i up"; echo "link del f$i"; done > $XDG_RUNTIME_DIR/flood; for i in $(seq 1 4000); do echo "addr add 10.77.$((i/250)).$((i%250+1))/32 dev eth0"; done >> $XDG_RUNTIME_DIR/flood
  kill -STOP $BP; ip -batch $XDG_RUNTIME_DIR/flood > /dev/null 2>&1; ip link del eth1; kill -CONT $BP; sleep 1; say "after a flood, the traffic takes $(ip route get 1.1.1.1 | grep -o 'dev [a-z0-9]*')"
  $B msg kill > /dev/null; wait $BP
done
kill $SP
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); d=$(magick $f $o -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'); [ $d = 0 ] || { bad=$((bad+1)); echo "$with: ${f#rust-}: $d pixels differ"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-260 | head -40; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done; cat differ
