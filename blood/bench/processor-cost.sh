#!/usr/bin/env bash
# processor-cost.sh DEFAULT GENERIC [ROUNDS]: what BLOOD_CPU=generic costs. Each
# folder has scoot, scootbg and scootnotify, built with either. Processor time of
# each program in turn, medians: whole frames of a desktop with a terminal and a
# window list (a change of scale draws everything), pictures of it, a fade of a
# wallpaper of 1920x1080, and what notify-frost-cost.sh says of the blur.
set -euo pipefail
here=$(dirname "$(realpath "$0")") default=$(realpath "$1") generic=$(realpath "$2") rounds=${3:-9}
command -v foot >/dev/null && command -v magick >/dev/null || { echo "needs foot and magick" >&2; exit 2; }
out=$(mktemp -d /tmp/blood-processor.XXXXXX); pids=() hot=()
finish() { for p in "${pids[@]}" "${hot[@]}"; do kill "$p" 2>/dev/null || true; done; rm -rf "$out"; }
trap finish EXIT
for i in 1 2; do magick -seed $i -size 1920x1080 plasma:tomato-steelblue -strip "$out/$i.png"; done
spent() { cat /proc/"$1"/task/*/schedstat | awk '{s += $1} END {printf "%d", s / 1000}'; }
soon() { for _ in $(seq 200); do ! "$@" >/dev/null 2>&1 || return 0; sleep .05; done; echo "not in time: $*" >&2; exit 1; }
one() { # NAME FOLDER
    local bin=$2 dir a b i id; dir=$(mktemp -d "$out/run.XXXX")
    export XDG_RUNTIME_DIR=$dir XDG_CONFIG_HOME=$dir/c XDG_STATE_HOME=$dir/s SCOOT_SOCKET=$dir/ipc.sock; unset WAYLAND_DISPLAY
    mkdir "$dir/c" "$dir/s"
    "$bin/scoot" --headless --width 1920 --height 1080 --socket "$SCOOT_SOCKET" >"$dir/log" 2>&1 & local scoot=$!; pids=("$scoot")
    soon "$bin/scoot" msg version; export WAYLAND_DISPLAY=wayland-1
    "$bin/scootbg" daemon --no-restore >"$dir/bg" 2>&1 & local bg=$!; pids+=("$bg")
    soon "$bin/scootbg" query; "$bin/scootbg" set "$out/1.png" >/dev/null
    foot sh -c 'seq 100; exec cat' >/dev/null 2>&1 & local foot=$!; pids+=("$foot"); sleep 1.5
    a=$(spent $scoot)
    for i in $(seq 40); do "$bin/scoot" msg output-scale 1 1.5 >/dev/null; sleep .04; "$bin/scoot" msg output-scale 1 1 >/dev/null; sleep .04; done
    b=$(spent $scoot); echo $(((b - a) / 80)) >>"$out/$1.frame"
    a=$(spent $scoot); for i in $(seq 40); do "$bin/scoot" msg screenshot --out "$dir/p.png" >/dev/null; done; b=$(spent $scoot); echo $(((b - a) / 40)) >>"$out/$1.picture"
    a=$(spent $bg); b=$(spent $scoot)
    "$bin/scootbg" set "$out/2.png" --transition fade --duration-ms 2000 >/dev/null; sleep 2.5
    echo $(($(spent $bg) - a)) >>"$out/$1.fade"; echo $(($(spent $scoot) - b)) >>"$out/$1.fade-shown"
    kill $foot $bg $scoot; wait $foot $bg $scoot 2>/dev/null || true; pids=(); rm -rf "$dir"
}
# A processor with little to do slows down and makes all times longer and uneven.
for i in 1 2 3; do nice -n 19 bash -c 'while kill -0 '$$' 2>/dev/null; do for ((i = 0; i < 99999; i++)); do :; done; done' & hot+=($!); done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
for i in $(seq "$rounds"); do
    if [ $((i % 2)) = 1 ]; then one default "$default"; one generic "$generic"; else one generic "$generic"; one default "$default"; fi
done
for what in "frame:a whole frame" "picture:a picture" "fade:scootbg for a fade of 2 s" "fade-shown:scoot for the same"; do for who in default generic; do
    sort -n "$out/$who.${what%%:*}" | awk -v n="$who, ${what#*:}" '{a[NR] = $1} END {printf "%s: %d us (%d to %d)\n", n, a[int((NR + 1) / 2)], a[1], a[NR]}'
done; done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
