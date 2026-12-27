#!/usr/bin/env bash
# Runs SCOOT as a window in a headless Rust scoot of its own, uses it through
# that host with keys and a pointer, and leaves pictures and words in OUT.
#
#   nested-run.sh SCOOT_BINARY OUT_DIR
# HOST=scoot HOST_RENDERER=gpu RENDERER=gpu: another host, and who draws there
# and here.
set -u
scoot=$1 out=$2
rust=${RUST:-$HOME/bar-rust-target/release/scoot}
rm -rf "$out"; mkdir -p "$out"
XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-screens-n.XXXXXX); export XDG_RUNTIME_DIR
export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config
mkdir -p "$XDG_CONFIG_HOME/scoot" "$XDG_CONFIG_HOME/foot"
: > "$XDG_CONFIG_HOME/scoot/config.toml"
printf 'font=DejaVu Sans Mono:size=11\n[cursor]\nblink=no\n' > "$XDG_CONFIG_HOME/foot/foot.ini"
mine=()
finish() { for p in "${mine[@]}"; do kill "$p" 2> /dev/null; done; wait 2> /dev/null; rm -rf "$XDG_RUNTIME_DIR"; }
trap finish EXIT
H=$XDG_RUNTIME_DIR/host.sock I=$XDG_RUNTIME_DIR/in.sock
up() { for _ in $(seq 200); do timeout 5 "$rust" msg version > /dev/null 2>&1 && return; sleep .02; done; echo "never up: $SCOOT_SOCKET"; exit 1; }
SCOOT_RENDERER=${HOST_RENDERER:-cpu} "${HOST:-$rust}" --headless --width 1280 --height 800 --socket "$H" > "$out/host.log" 2>&1 & mine+=($!)
SCOOT_SOCKET=$H up
SCOOT_RENDERER=${RENDERER:-auto} WAYLAND_DISPLAY=wayland-1 "$scoot" --nested --width 700 --height 400 --socket "$I" > "$out/log" 2>&1 & mine+=($!); pid=$!
SCOOT_SOCKET=$I up
host() { SCOOT_SOCKET=$H timeout 10 "$rust" msg "$@"; }
inside() { SCOOT_SOCKET=$I timeout 10 "$rust" msg "$@"; }
still() { inside wait-idle --quiet-ms 250 --timeout-ms 5000 > /dev/null 2>&1; host wait-idle --quiet-ms 250 --timeout-ms 5000 > /dev/null 2>&1; }
step() {
    local name=$1; shift
    [ $# -gt 0 ] && { host "$@" > "$out/$name.said" 2>&1; }
    still
    host screenshot --no-cursor --out "$out/$name.host.png" > /dev/null 2>> "$out/errors"
    inside screenshot --no-cursor --out "$out/$name.in.png" > /dev/null 2>> "$out/errors"
    inside windows > "$out/$name.windows" 2>&1
    inside outputs > "$out/$name.outputs" 2>&1
}
term() { WAYLAND_DISPLAY=$1 foot -T "$2" sh -c "printf '\033]2;%s\007' '$2'; for i in 1 2 3 4 5 6 7 8; do echo \"$2 line \$i: the quick brown fox\"; done; exec ${3:-cat}" > /dev/null 2> "$out/$2.err" & mine+=($!); still; }
inner=${INNER:-wayland-2}
step 01-empty
term $inner one
step 02-one
term $inner two "cat -v"
step 03-two
step 04-typed type 'hello, World! 123'
step 05-enter key Return
# Where the window is in the host, from its own words.
read -r X Y W HH < <(host windows | tr ',{' '\n\n' | sed -n 's/.*"\(x\|y\|width\|height\)": *\(-\{0,1\}[0-9]*\).*/\2/p' | head -4 | tr '\n' ' ')
echo "$X $Y $W $HH" > "$out/where"
step 06-click pointer click $((X + 60)) $((Y + 60))
step 07-typed type 'to the first'
step 08-wheel pointer scroll 0 30
step 09-width action cycle-column-width
step 10-width action cycle-column-width
step 11-full action toggle-fullscreen
step 12-unfull action toggle-fullscreen
term wayland-1 beside
step 13-away
step 14-elsewhere type 'not for you'
step 15-back action focus-column left
step 16-typed type 'back'
grep -E 'VmHWM|VmRSS' "/proc/$pid/status" > "$out/memory"; awk '/^Pss:/ {s+=$2} END {print "Pss " s}' "/proc/$pid/smaps" >> "$out/memory"
awk '{print "cpu ticks " $14+$15}' "/proc/$pid/stat" >> "$out/memory"
host action close > /dev/null 2>&1
for _ in $(seq 100); do kill -0 $pid 2> /dev/null || break; sleep .05; done
if kill -0 $pid 2> /dev/null; then echo "still there" > "$out/end"; else wait $pid; echo "closed, exit $?" > "$out/end"; fi
