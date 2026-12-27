#!/usr/bin/env bash
# power.sh DIR: both bars' power menu against a pretended logind on a bus of
# its own. The machine's own bus is hidden first: nothing here can reach it.
# BRIEF: only the menu as it comes, none of those that a config makes.
set -u
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../fonts.sh"
[ "$(id -u)" = 0 ] || exec unshare -rm bash $0 "$@"
mount -t tmpfs none /run/dbus && [ ! -e /run/dbus/system_bus_socket ] || { echo "cannot hide the real bus: not going on"; exit 1; }
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
RUST=${RUST:?a scootbar}; BLOOD=${BLOOD:?the other scootbar}; S=${SCOOT:?scoot}; PROBE=${PROBE:?dbus-probe}
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../verdict.sh"; there "$RUST" "$BLOOD" "$S" "$PROBE"
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
A=$XDG_RUNTIME_DIR/answers; mkdir $A; BUS=$XDG_RUNTIME_DIR/bus; export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$BUS
scoot_up() { rm -f $XDG_RUNTIME_DIR/wayland-*; $S --headless --width 1280 --height 120 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!; sleep 1.5; export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1); }
export SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock; scoot_up; bars
# Its socket is seen once somebody listens there: at one that is there too early Rust's gives up for
# good (RUST-BUGS.md, A13).
bus_up() { rm -f $BUS $BUS.own; dbus-daemon --session --nofork --address=unix:path=$BUS.own 2> /dev/null & DP=$!; sleep .3; ln -s $BUS.own $BUS; $PROBE logind $BUS $A >> $1 & LP=$!; sleep .2; }
# Until the bar has a connection to the new bus: how long each waits before it tries again is luck.
back() { sleep .3; local had=$(links); bus_up $T.asked; soon linked $had; sleep .5; }
links() { ls -l /proc/$BP/fd 2> /dev/null | grep -c socket; }
linked() { [ "$(links)" -gt $1 ]; }
bus_down() { kill $DP; wait $DP $LP 2> /dev/null; rm -f $BUS $BUS.own; }
say() { echo "$2" > $A/$1; }
all() { for m in CanSuspend CanReboot CanPowerOff; do say $m "$1"; done; for m in Suspend Reboot PowerOff; do say $m "$2"; done; }
conf() { printf 'left = ["power"]\nright = ["workspaces"]\n[power]\n%b' "$1" > $C; }
run() { # NAME BAR
  B=$([ $2 = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$2-$1; k=0
  all yes nothing; bus_up $T.asked
  $S msg screenshot --no-cursor --out $T-0.png > /dev/null 2>&1
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .5
  $B msg subscribe module 2> /dev/null | grep --line-buffered '"power"' > $T.events & sleep .6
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
  step back
  press poweroff; press poweroff; press poweroff
  bus_down; all perhaps nothing; say CanSuspend number; say CanReboot silence
  step back
  press reboot; press reboot; press lock 3; press reboot 3; press hibernate; press logout
  mv $SCOOT_SOCKET $SCOOT_SOCKET.off
  $B msg query power >> $T.said 2>&1; $B msg invoke power logout >> $T.said 2>&1
  mv $SCOOT_SOCKET.off $SCOOT_SOCKET
  $B msg kill > /dev/null; gone $BP; bus_down
}
own() { echo "poweroff-command = [\"sh\", \"-c\", \"echo off >> $XDG_RUNTIME_DIR/ran\"]\nlock-command = [\"sh\", \"-c\", \"echo lock >> $XDG_RUNTIME_DIR/ran\"]\n"; }
for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
  conf ""; run plain $bar
  [ -n "${BRIEF:-}" ] || {
  conf 'icon = "P"\nrows = ["suspend", "poweroff"]\n'; run few $bar
  : > $XDG_RUNTIME_DIR/ran; conf "$(own)"; run own $bar; cp $XDG_RUNTIME_DIR/ran $DIR/$bar-own.ran; }
  # No bus from the start.
  rm -f $BUS; conf ""; $B daemon --font $FONT > $DIR/$bar-none.log 2>&1 & BP=$!; sleep .5
  for w in suspend suspend reboot; do $B msg invoke power $w >> $DIR/$bar-none.said 2>&1; $B msg query power >> $DIR/$bar-none.said 2>&1; done
  $B msg kill > /dev/null; gone $BP
done
# Last, as it ends the compositor: the second press of logging out.
for bar in rust blood; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); kill -0 $SP 2> /dev/null || scoot_up
  $B daemon --font $FONT > $DIR/$bar-logout.log 2>&1 & BP=$!; sleep .5
  $B msg invoke power logout > /dev/null; sleep .1; kill -0 $SP && echo "$bar: one press leaves scoot running"; $B msg invoke power logout > /dev/null; sleep .7
  if kill -0 $SP 2> /dev/null; then echo "$bar: scoot STILL RUNS after two"; kill $SP; else echo "$bar: scoot is gone after two"; fi; wait $BP
done
# What the bar tells unasked, Rust's tells twice or late; what it is asked after each step counts.
CUT='s,/[^ ]*/(rust|blood|again)-,,; s/no system bus \([^)]*(\([^)]*\))?\)/no system bus/' DIFF=40 alike $DIR 10 '^logout\.log$|\.events$'; said=$?
rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME
exit $said
