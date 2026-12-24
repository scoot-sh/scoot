#!/usr/bin/env bash
# try.sh PROGRAM OUT: opens the panel on a headless scoot of its own, types,
# steps, points and scrolls, and keeps a screenshot of each.
set -u
PROG=$(readlink -f "$1") OUT=$2; mkdir -p "$OUT"; rm -f "$OUT"/*
S=${SCOOT:-~/bar-rust-target/release/scoot}
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-launch-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-launch-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
export PANEL_FONT=${PANEL_FONT:-$(fc-match -f '%{file}' 'DejaVu Sans')}
$S --headless --width 1000 --height 700 --socket $XDG_RUNTIME_DIR/ipc.sock > "$OUT/scoot.log" 2>&1 & SP=$!
trap 'kill $SP ${P:-} 2>/dev/null; wait 2>/dev/null; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME' EXIT
until [ -S $XDG_RUNTIME_DIR/ipc.sock ]; do sleep .05; done; sleep .5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
m() { $S msg "$@" > /dev/null 2>> "$OUT/msg.log" || echo "failed: $*"; }
shot() { sleep .35; m screenshot --no-cursor --out "$OUT/$1.png"; }
"$PROG" ${ARGS:-} 2> "$OUT/err.log" & P=$!
sleep ${SETTLE:-1}; shot open
m type imvi; shot typed
for i in 1 2 3; do m key BackSpace; done; shot erased
m key Down; m key Down; shot stepped
m pointer move 500 400; m pointer scroll 0 45; shot scrolled
m pointer click 500 400; shot clicked
grep -E '^(Pss|Private_Dirty):' /proc/$P/smaps_rollup | tr '\n' ' '; echo
m key Escape; sleep .3; kill -0 $P 2>/dev/null && echo "still there" || { wait $P; echo "left with $?"; }
cat "$OUT/err.log" | head -20; cat "$OUT/msg.log" | head
