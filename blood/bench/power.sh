#!/usr/bin/env bash
# power.sh DIR: both bars' power menu against a pretended logind on a bus of
# its own. The machine's own bus is hidden first: nothing here can reach it.
set -u
[ "$(id -u)" = 0 ] || exec unshare -rm bash $0 "$@"
mount -t tmpfs none /run/dbus && [ ! -e /run/dbus/system_bus_socket ] || { echo "cannot hide the real bus: not going on"; exit 1; }
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
RUST=${RUST:-$HOME/bar-rust-target/release/scootbar-thirteen}; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot; PROBE=/tmp/dbus-probe-blood
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
A=$XDG_RUNTIME_DIR/answers; mkdir $A; BUS=$XDG_RUNTIME_DIR/bus; export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$BUS
scoot_up() { rm -f $XDG_RUNTIME_DIR/wayland-*; $S --headless --width 1280 --height 120 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!; sleep 1.5; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1); }
export SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock; scoot_up
bus_up() { rm -f $BUS; dbus-daemon --session --nofork --address=unix:path=$BUS 2> /dev/null & DP=$!; sleep .3; $PROBE logind $BUS $A >> $1 & LP=$!; sleep .2; }
bus_down() { kill $DP; wait $DP $LP 2> /dev/null; rm -f $BUS; }
say() { echo "$2" > $A/$1; }
all() { for m in CanSuspend CanReboot CanPowerOff; do say $m "$1"; done; for m in Suspend Reboot PowerOff; do say $m "$2"; done; }
conf() { printf 'left = ["power"]\nright = ["workspaces"]\n[power]\n%b' "$1" > $C; }
run() { # NAME BAR
  B=$([ $2 = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$2-$1; k=0
  all yes nothing; bus_up $T.asked
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .5
  $B msg subscribe module 2> /dev/null | grep --line-buffered '"power"' > $T.events & sleep .1
  step() { k=$((k+1)); echo "$k: ${*//$B/bar}" >> $T.said; echo "$k:" >> $T.asked; "$@" >> $T.said 2>&1; sleep .2; $B msg query power >> $T.said 2>&1; $S msg screenshot --no-cursor --out $T-$k.png > /dev/null 2>&1; }
  press() { step $B msg invoke power "$@"; }
  step true
  press lock; press suspend; press suspend; press reboot; press poweroff; press poweroff
  say Reboot "error org.freedesktop.DBus.Error.AccessDenied"
  press reboot; press reboot; press suspend; press suspend
  say Suspend number
  press suspend; press suspend; press reboot
  step sleep 5.2
  press reboot
  # A bus that went and came back knows nothing any more.
  step bus_down
  press suspend; press suspend
  all no nothing; say CanPowerOff na
  step bus_up $T.asked
  step sleep .5
  press poweroff; press poweroff; press poweroff
  bus_down; all perhaps nothing; say CanSuspend number; say CanReboot silence
  step bus_up $T.asked
  step sleep .5
  press reboot; press reboot; press lock 3; press reboot 3; press hibernate; press logout
  mv $SCOOT_SOCKET $SCOOT_SOCKET.off
  $B msg query power >> $T.said 2>&1; $B msg invoke power logout >> $T.said 2>&1
  mv $SCOOT_SOCKET.off $SCOOT_SOCKET
  $B msg kill > /dev/null; wait $BP; bus_down
}
own() { echo "poweroff-command = [\"sh\", \"-c\", \"echo off >> $XDG_RUNTIME_DIR/ran\"]\nlock-command = [\"sh\", \"-c\", \"echo lock >> $XDG_RUNTIME_DIR/ran\"]\n"; }
for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
  conf ""; run plain $bar
  conf 'icon = "P"\nrows = ["suspend", "poweroff"]\n'; run few $bar
  : > $XDG_RUNTIME_DIR/ran; conf "$(own)"; run own $bar; cp $XDG_RUNTIME_DIR/ran $DIR/$bar-own.ran
  # No bus from the start.
  rm -f $BUS; conf ""; $B daemon --font $FONT > $DIR/$bar-none.log 2>&1 & BP=$!; sleep .5
  for w in suspend suspend reboot; do $B msg invoke power $w >> $DIR/$bar-none.said 2>&1; $B msg query power >> $DIR/$bar-none.said 2>&1; done
  $B msg kill > /dev/null; wait $BP
done
# Last, as it ends the compositor: the second press of logging out.
for bar in rust blood; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); kill -0 $SP 2> /dev/null || scoot_up
  $B daemon --font $FONT > $DIR/$bar-logout.log 2>&1 & BP=$!; sleep .5
  $B msg invoke power logout > /dev/null; sleep .1; kill -0 $SP && echo "$bar: one press leaves scoot running"; $B msg invoke power logout > /dev/null; sleep .7
  if kill -0 $SP 2> /dev/null; then echo "$bar: scoot STILL RUNS after two"; kill $SP; else echo "$bar: scoot is gone after two"; fi; wait $BP
done
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do [ $f = rust-logout.log ] && continue; o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); d=$(magick $f $o -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'); [ $d = 0 ] || { bad=$((bad+1)); echo "$with: ${f#rust-}: $d pixels differ"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-300 | head -40; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done
rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME
