#!/bin/sh
# Live check: a floating bar (exclusive = false) over two windows. A click
# between the capsules must reach the window under it (focus moves there);
# with shape = "span" the bar takes the click (focus stays).
# Usage: sh clickthrough.sh SHAPE   (span | islands | island)
set -eu
SHAPE=$1
BIN=/tmp/wt-bar-shape-target/debug
RT=$(mktemp -d /tmp/scoot-click-XXXXXX); chmod 700 "$RT"
export XDG_RUNTIME_DIR=$RT HOME=$RT/home XDG_CONFIG_HOME=$RT/home/.config XDG_STATE_HOME=$RT/home/.local/state
mkdir -p "$XDG_CONFIG_HOME/scoot" "$XDG_STATE_HOME"
export SCOOT_SOCKET=$RT/scoot.sock PATH="$BIN:$PATH"
cat >"$XDG_CONFIG_HOME/scoot/bar.toml" <<EOF
left = ["workspaces"]
right = ["clock"]
[bar]
exclusive = false
margin = "12"
height = 30
radius = 15
shape = "$SHAPE"
chrome = "${CHROME:-none}"
EOF
cleanup() { [ -n "${BAR:-}" ] && kill "$BAR" 2>/dev/null; scoot msg action quit >/dev/null 2>&1 || true; wait 2>/dev/null || true; rm -rf "$RT"; }
trap cleanup EXIT
scoot --headless >"$RT/scoot.log" 2>&1 &
i=0; until scoot msg version >/dev/null 2>&1; do i=$((i+1)); [ $i -lt 100 ] || { echo "no scoot"; cat "$RT/scoot.log"; exit 1; }; sleep 0.1; done
scoot msg action spawn foot >/dev/null; sleep 1.5
scoot msg action spawn foot >/dev/null; sleep 1.5
WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' "$RT/scoot.log" | head -1); export WAYLAND_DISPLAY
scootbar daemon >"$RT/bar.log" 2>&1 & BAR=$!
sleep 2
focused() { scoot msg windows | python3 -c 'import json,sys; w=json.load(sys.stdin); w=w.get("windows",w); print([x.get("id") for x in w if x.get("focused")], [ (x.get("id"), x.get("geometry", x.get("rect"))) for x in w])'; }
scoot msg action focus-column left >/dev/null; sleep 0.3
echo "before: $(focused)"
# The middle of the output's top: between the left capsule and the right
# one (islands), or beside the one capsule (island): both over a window.
scoot msg pointer click 1100 27 left >/dev/null; sleep 0.5
echo "after click (1100,27) shape=$SHAPE: $(focused)"
scoot msg screenshot --out "/tmp/click-$SHAPE.png" >/dev/null 2>&1 || true
scoot msg pointer move 5 900 >/dev/null; sleep 1
c0=$(awk '/ctxt_switches/ {s+=$2} END {print s}' /proc/$BAR/status)
sleep 10
c1=$(awk '/ctxt_switches/ {s+=$2} END {print s}' /proc/$BAR/status)
echo "idle: scootbar context switches over 10 s: $((c1 - c0)) (shape=$SHAPE chrome=${CHROME:-none})"
echo "bar log:"; cat "$RT/bar.log"
