#!/usr/bin/env bash
# Runs one compositor through a fixed set of windows and actions and leaves
# what it showed and said in OUT, for compositor-compare.sh.
#
#   compositor-run.sh SCOOT_BINARY OUT_DIR BAR_BINARY
#
# CONFIG names a config.toml for it.
set -u
scoot=$1 out=$2 bar=$3
msg=${MSG:-$HOME/bar-rust-target/release/scoot}
font=${FONT:-/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf}
rm -rf "$out"; mkdir -p "$out"
XDG_RUNTIME_DIR=$(mktemp -d "${TMPDIR:-/tmp}/blood-run.XXXXXX") || exit 1; export XDG_RUNTIME_DIR
XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config; export XDG_CONFIG_HOME
mkdir -p "$XDG_CONFIG_HOME/scoot" "$XDG_CONFIG_HOME/foot"
# A clock that reads the same in every run.
printf '[clock]\nformat = "%%Y"\n' > "$XDG_CONFIG_HOME/scoot/bar.toml"
cat "${CONFIG:-/dev/null}" > "$XDG_CONFIG_HOME/scoot/config.toml"
printf 'font=DejaVu Sans Mono:size=11\n' > "$XDG_CONFIG_HOME/foot/foot.ini"
export SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
mine=()
finish() { for p in "${mine[@]}"; do kill "$p" 2> /dev/null; done; wait 2> /dev/null; rm -rf "$XDG_RUNTIME_DIR"; }
trap finish EXIT
"$scoot" --headless --width 1280 --height 800 --socket "$SCOOT_SOCKET" > "$out/log" 2>&1 & mine+=($!); pid=$!
for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done
sleep .3
export WAYLAND_DISPLAY=wayland-1
say() { timeout 10 "$msg" msg "$@"; }
still() { say wait-idle --quiet-ms 250 --timeout-ms 5000 > /dev/null 2>&1 || sleep .6; }
n=0
# One step: do it, wait until nothing moves, keep the picture and the words.
step() {
    local name=$1; shift
    [ $# -gt 0 ] && { say "$@" > "$out/$name.said" 2>&1; }
    still
    say screenshot --no-cursor --out "$out/$name.png" > /dev/null 2>> "$out/errors"
    say windows > "$out/$name.windows" 2>&1
}
term() { foot -a "$1" -T "$1" sh -c "printf '\033]2;%s\007' '$1'; for i in 1 2 3 4 5 6 7 8; do echo \"$1 line \$i: the quick brown fox\"; done; exec cat" > /dev/null 2> "$out/$1.err" & mine+=($!); still; }
term one
step 01-one
term two
step 02-two
term three
step 03-three
step 04-left action focus-column left
step 05-left action focus-column left
step 06-stack action consume-or-expel right
step 07-out action consume-or-expel left
step 08-width action cycle-column-width
step 09-full action toggle-fullscreen
step 10-unfull action toggle-fullscreen
step 11-float action toggle-floating
step 12-unfloat action toggle-floating
step 13-max action toggle-maximize
step 14-unmax action toggle-maximize
step 15-down action focus-workspace down
term four
step 16-four
step 17-typed type 'hello, World! 123'
step 18-enter key Return
step 19-up action focus-workspace up
step 20-moved action move-window-to-workspace down
step 21-click pointer click 200 300
step 22-scale output-scale 1 1.5
step 23-scale output-scale 1 2
step 24-scale output-scale 1 1.25
step 25-scale output-scale 1 1
"$bar" daemon --font "$font" > /dev/null 2> "$out/bar.err" & mine+=($!); barpid=$!
sleep 1.2
step 26-bar
step 27-bar-up action focus-workspace up
step 28-bar-scale output-scale 1 1.5
step 29-bar-scale output-scale 1 1
step 30-bar-click pointer click 45 26
step 31-bar-scroll pointer scroll 0 3
step 32-popup pointer click 1220 26
step 33-popup-away pointer click 400 500
step 34-popup pointer click 1160 26
step 35-popup-key key Escape
say outputs > "$out/outputs" 2>&1
say version > "$out/version" 2>&1
kill -0 $barpid 2> /dev/null && echo "bar lives" > "$out/bar.state"
grep -E 'VmHWM|VmRSS' "/proc/$pid/status" > "$out/memory"; awk '/^Pss:/ {s+=$2} END {print "Pss " s}' "/proc/$pid/smaps" >> "$out/memory"
awk '{print "cpu ticks " $14+$15}' "/proc/$pid/stat" >> "$out/memory"
kill -0 $pid && echo "compositor lives" >> "$out/bar.state"
