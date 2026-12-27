#!/usr/bin/env bash
# Starts each program in FOLDER with its standard input, output and error closed,
# as "scootbar daemon <&- >&- 2>&-" does, and looks at what lies there once it is
# up: /dev/null, never a socket or a file of its own.
#   closed.sh FOLDER      (with scoot, scootbar, scootbg, scootnotify, ...)
set -u
[ -x "${1:-}/scoot" ] || { echo "no scoot in ${1:-FOLDER}" >&2; exit 2; }
bin=$1 bad=0 mine=()
home=$(mktemp -d); export HOME=$home XDG_RUNTIME_DIR=$home/run XDG_CONFIG_HOME=$home/config XDG_STATE_HOME=$home/state DBUS_SESSION_BUS_ADDRESS=unix:path=$home/none DBUS_SYSTEM_BUS_ADDRESS=unix:path=$home/none
mkdir -m 700 "$home/run"
trap 'kill "${mine[@]}" 2> /dev/null; wait 2> /dev/null; rm -rf "$home"' EXIT
unset WAYLAND_DISPLAY; export SCOOT_SOCKET=$home/run/scoot.sock
try() {
    "$bin/$1" "${@:2}" <&- >&- 2>&- & mine+=($!)
    sleep 1
    local at; at=$(for n in 0 1 2; do readlink "/proc/$!/fd/$n" || echo gone; done | sort -u)
    if [ "$at" = /dev/null ]; then echo "ok   $*"; else echo "BAD  $*: "$at; bad=$((bad + 1)); fi
}
try scoot --headless
for f in "$home"/run/wayland-*; do case $f in *.lock) ;; *) export WAYLAND_DISPLAY=${f##*/} ;; esac; done
[ -n "${WAYLAND_DISPLAY:-}" ] || { echo "the compositor made no socket" >&2; exit 1; }
try scoot record
try scootbar daemon
try scootbg daemon
try scootlaunch
[ $bad = 0 ]
