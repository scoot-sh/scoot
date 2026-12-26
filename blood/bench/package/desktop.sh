#!/usr/bin/env bash
# The whole desktop at once, headless and with no settings: the
# compositor, two terminals, the bar, the wallpaper and the launcher. Leaves a
# picture of each step and every program's log in OUT. It sees no D-Bus.
# SCOOT names another compositor to run them in. The bar shows the time: to
# compare two runs, make them in one minute.
#   desktop.sh DIR_AND_PREFIX OUT      programs: DIR_AND_PREFIXscoot, ...scootbar, ...
set -u
at=$1 out=$2 scoot=${SCOOT:-${1}scoot}
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$scoot" "$at"{scoot,scootbg,scootbar,scootlaunch}
rm -rf "$out"; mkdir -p "$out"
XDG_RUNTIME_DIR=$(mktemp -d "${TMPDIR:-/tmp}/blood-desktop.XXXXXX") || exit 1; export XDG_RUNTIME_DIR
export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config XDG_STATE_HOME=$XDG_RUNTIME_DIR/state XDG_CACHE_HOME=$XDG_RUNTIME_DIR/cache SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/none DBUS_SYSTEM_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/none
mkdir -p "$XDG_CONFIG_HOME/scoot"
unset WAYLAND_DISPLAY DISPLAY
mine=()
finish() { for p in "${mine[@]}"; do kill "$p" 2> /dev/null; done; wait 2> /dev/null; rm -rf "$XDG_RUNTIME_DIR"; }
trap finish EXIT
run() { local name=$1; shift; "$@" > "$out/$name.log" 2>&1 & mine+=($!); }
run scoot "$scoot" --headless --width 1280 --height 800 --socket "$SCOOT_SOCKET"; pid=$!
for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done
export WAYLAND_DISPLAY=wayland-1
say() { timeout 10 "${at}scoot" msg "$@" >> "$out/said" 2>&1 || echo "failed: $*" >> "$out/said"; }
shot() { say wait-idle --quiet-ms 300 --timeout-ms 5000; say screenshot --out "$out/$1.png"; }
run scootbg "${at}scootbg" daemon; sleep 1
"${at}scootbg" set "${WALL:-#335577}" > "$out/scootbg-set.log" 2>&1 || echo "scootbg set failed"
run scootbar "${at}scootbar" daemon ${FONT:+--font "$FONT"}; sleep 1
for i in 1 2; do run "foot$i" foot sh -c "ls /; exec cat"; sleep .7; done
shot 1-desktop
run scootlaunch "${at}scootlaunch" ${FONT:+--font "$FONT"}; sleep 1.5; shot 2-launcher
say type foo; shot 3-typed
say key Escape; shot 4-closed
say action focus-column left; shot 5-left
gone=0; i=0; names=(scoot scootbg scootbar foot1 foot2 scootlaunch)
for p in "${mine[@]}"; do
    # Escape ends the launcher; anything else gone makes the pictures worth nothing.
    if kill -0 "$p" 2> /dev/null; then echo "${names[i]} lives"; else echo "${names[i]} ended"; [ "${names[i]}" = scootlaunch ] || { gone=1; echo "${names[i]} did not live: see $out/${names[i]}.log" >&2; }; fi
    i=$((i + 1))
done > "$out/lives"
kill "$pid"; wait "$pid"; echo "scoot ended with $?" >> "$out/lives"
seen "$out"/{1-desktop,2-launcher,3-typed,4-closed,5-left}.png || gone=1
exit $gone
