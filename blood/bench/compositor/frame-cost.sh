#!/usr/bin/env bash
# frame-cost.sh MSG SCOOT [SCOOT...]: processor time of whole frames, in
# milliseconds, from the scheduler's own count: a terminal that scrolls 300 lines,
# then five floating windows, raised and moved 200 times. ROUNDS (5) rounds, the
# programs in turns, each headless with a folder of its own; then the medians.
# MSG is a scoot that can say `msg`. Needs foot.
set -euo pipefail
msg=$1; shift
all=$(mktemp -d /tmp/frame-cost.XXXXXX)
kids=()
trap 'kill ${kids[@]+"${kids[@]}"} 2>/dev/null || true; rm -rf "$all"' EXIT
one() { # PROGRAM
    local dir pid
    dir=$(mktemp -d "$all/XXXXXX")
    export XDG_RUNTIME_DIR=$dir XDG_CONFIG_HOME=$dir/config XDG_STATE_HOME=$dir/state SCOOT_SOCKET=$dir/ipc.sock
    mkdir -p "$dir/config/scoot" "$dir/config/foot"
    : >"$dir/config/scoot/config.toml"
    printf 'font=DejaVu Sans Mono:size=11\n' >"$dir/config/foot/foot.ini"
    unset WAYLAND_DISPLAY
    "$1" --headless --width 1280 --height 800 --socket "$SCOOT_SOCKET" >"$dir/log" 2>&1 & pid=$!
    kids=("$pid")
    for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done
    export WAYLAND_DISPLAY=wayland-1
    spent() { cat /proc/$pid/task/*/schedstat | awk '{s += $1} END {printf "%d", s / 1000}'; }
    windows() { "$msg" msg windows | grep -oE '"id": *[0-9]+' | grep -oE '[0-9]+' | sort -un; }
    foot sh -c 'sleep 1.5; for i in $(seq 300); do echo "line $i of the quick brown fox and the lazy dog"; sleep .01; done; exec cat' >/dev/null 2>&1 & kids+=($!)
    sleep 1.2
    local from text moves
    from=$(spent); sleep 5; text=$(($(spent) - from))
    for _ in 1 2 3 4; do foot cat >/dev/null 2>&1 & kids+=($!); sleep .3; done
    sleep 1
    mapfile -t ids < <(windows)
    [ ${#ids[@]} = 5 ] || { echo "$1: ${#ids[@]} windows, not 5" >&2; return 1; }
    for id in "${ids[@]}"; do "$msg" msg action set-floating "$id" on >/dev/null; "$msg" msg action resize-floating "$id" 500 300 >/dev/null; done
    sleep .5
    from=$(spent)
    for i in $(seq 200); do
        id=${ids[$((i % 5))]}
        "$msg" msg action focus-window-id "$id" >/dev/null
        "$msg" msg action move-floating "$id" $((i * 37 % 700)) $((i * 53 % 450)) >/dev/null
        sleep .005
    done
    sleep .2
    moves=$(($(spent) - from))
    echo "$1 $((text / 1000)).$((text % 1000 / 100)) $((moves / 1000)).$((moves % 1000 / 100))"
    kill "${kids[@]}" 2>/dev/null || true
    wait "${kids[@]}" 2>/dev/null || true
    kids=()
}
# Every other round goes backwards, so that none always comes after the same one.
back=()
for p in "$@"; do back=("$p" ${back[@]+"${back[@]}"}); done
for r in $(seq "${ROUNDS:-5}"); do
    if [ $((r % 2)) = 1 ]; then now=("$@"); else now=("${back[@]}"); fi
    for p in "${now[@]}"; do one "$p" | tee -a "$all/said"; done
done
for p in "$@"; do
    for f in 2 3; do awk -v p="$p" -v f=$f '$1 == p {print $f}' "$all/said" | sort -n | awk '{v[NR] = $1} END {printf "%s ", v[int((NR + 1) / 2)]}'; done
    echo "median ms, 300 lines and 200 moves: $p"
done
