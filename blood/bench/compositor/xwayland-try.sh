#!/usr/bin/env bash
# A headless compositor of its own with X switched on, for a script to play in.
#
#   xwayland-try.sh SCOOT_BINARY OUT_DIR SCRIPT
#
# SCRIPT is sourced: `say` talks to the compositor, `shot NAME` takes a
# picture, `bg COMMAND...` starts something that ends with this. DISPLAY is the
# compositor's own. CONFIG names a config.toml; ARGS are more arguments.
set -u
scoot=$1 out=$2 script=$3
msg=${MSG:-$HOME/bar-rust-target/release/scoot}
rm -rf "$out"; mkdir -p "$out"
XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-xwayland-run.XXXXXX) || exit 1; export XDG_RUNTIME_DIR
export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
mkdir -p "$XDG_CONFIG_HOME/scoot" "$XDG_CONFIG_HOME/foot"
cat "${CONFIG:-/dev/null}" > "$XDG_CONFIG_HOME/scoot/config.toml"
printf 'font=DejaVu Sans Mono:size=11\n' > "$XDG_CONFIG_HOME/foot/foot.ini"
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY
mine=()
finish() { for p in "${mine[@]}"; do kill "$p" 2> /dev/null; done; wait 2> /dev/null; rm -rf "$XDG_RUNTIME_DIR"; }
trap finish EXIT
bg() { "$@" > "$out/bg.${#mine[@]}" 2>&1 & last=$!; mine+=($last); }
say() { timeout 10 "$msg" msg "$@"; }
still() { say wait-idle --quiet-ms 250 --timeout-ms 5000 > /dev/null 2>&1 || sleep .6; }
shot() { still; say screenshot --no-cursor --out "$out/$1.png" > /dev/null 2>> "$out/errors"; say windows > "$out/$1.windows" 2>&1; }
"$scoot" --headless --width 1280 --height 800 ${XWAYLAND---xwayland} --socket "$SCOOT_SOCKET" ${ARGS:-} -- sh -c 'echo "$DISPLAY" > "$XDG_RUNTIME_DIR/display"' > "$out/log" 2>&1 & pid=$!; mine+=($pid)
for _ in $(seq 200); do [ -s "$XDG_RUNTIME_DIR/display" ] && break; sleep .05; done
DISPLAY=$(cat "$XDG_RUNTIME_DIR/display" 2> /dev/null) WAYLAND_DISPLAY=wayland-1
export DISPLAY WAYLAND_DISPLAY
. "$script"
kill -0 "$pid" 2> /dev/null && echo "compositor lives" > "$out/state" || echo "compositor is gone" > "$out/state"
