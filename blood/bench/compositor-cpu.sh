#!/usr/bin/env bash
# What each compositor costs, one kind of work at a time: processor time in
# milliseconds, from the scheduler's own count, and memory at the end.
#   compositor-cpu.sh BLOOD_SCOOT RUST_SCOOT [ROUNDS]
set -u
blood=$1 rust=$2 rounds=${3:-3}
export MSG=$rust
one() { # name binary
    local dir; dir=$(mkdir -p /tmp/blood-compositor && mktemp -d /tmp/blood-compositor/cpu.XXXXXX) || exit 1
    export XDG_RUNTIME_DIR=$dir XDG_CONFIG_HOME=$dir/config SCOOT_SOCKET=$dir/ipc.sock
    mkdir -p "$dir/config/scoot" "$dir/config/foot"; : > "$dir/config/scoot/config.toml"
    printf 'font=DejaVu Sans Mono:size=11\n' > "$dir/config/foot/foot.ini"
    unset WAYLAND_DISPLAY
    "$2" --headless --width 1280 --height 800 --socket "$SCOOT_SOCKET" > "$dir/log" 2>&1 & local pid=$!
    for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done; sleep .5
    export WAYLAND_DISPLAY=wayland-1
    # All its threads: nanoseconds spent running.
    spent() { cat /proc/$pid/task/*/schedstat | awk '{s += $1} END {printf "%d", s / 1000}'; }
    local last; last=$(spent); local line="$1 start=$((last / 1000)).$((last % 1000 / 100))"
    mark() { local now; now=$(spent); local d=$((now - last)); line="$line $1=$((d / 1000)).$((d % 1000 / 100))"; last=$(spent); }
    foot sh -c 'sleep 1.5; for i in $(seq 1 300); do echo "line $i of the quick brown fox and the lazy dog"; sleep .01; done; exec cat' > /dev/null 2>&1 & local f=$!
    sleep 1.2; mark window
    sleep 5; mark 300-lines
    sleep 3; mark idle
    for i in $(seq 100); do "$MSG" msg pointer move $((i * 10)) $((i * 6)) > /dev/null; done; mark 100-moves
    for i in $(seq 50); do "$MSG" msg windows > /dev/null; done; mark 50-questions
    for i in $(seq 20); do "$MSG" msg screenshot --out "$dir/s.png" > /dev/null; done; mark 20-pictures
    for i in $(seq 20); do "$MSG" msg output-scale 1 1.5 > /dev/null; sleep .03; "$MSG" msg output-scale 1 1 > /dev/null; sleep .03; done; mark 40-scales
    line="$line rss=$(awk '/VmRSS/ {print $2}' /proc/$pid/status) pss=$(awk '/^Pss:/ {print $2}' /proc/$pid/smaps_rollup)"
    echo "$line"
    kill $f $pid; wait $f $pid 2> /dev/null; rm -rf "$dir"
}
for _ in $(seq "$rounds"); do one rust "$rust"; one blood "$blood"; done
