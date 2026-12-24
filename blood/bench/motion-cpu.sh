#!/usr/bin/env bash
# What it costs each compositor to move things: processor time in milliseconds,
# from the scheduler's own count, and wakeups, of 40 focus changes that scroll the columns,
# 20 changes of workspace, 10 new looks whose colors take a second, and of rest.
#   motion-cpu.sh BLOOD_SCOOT RUST_SCOOT DIR [ROUNDS]
set -u
blood=$1 rust=$2 base=$3 rounds=${4:-3}
msg=$rust
one() { # name binary
    local dir; dir=$(mktemp -d "$base/cpu.XXXXXX") || exit 1
    export XDG_RUNTIME_DIR=$dir XDG_CONFIG_HOME=$dir/config XDG_STATE_HOME=$dir/state SCOOT_SOCKET=$dir/ipc.sock NO_COLOR=1
    mkdir -p "$dir/config/scoot" "$dir/config/foot" "$dir/look"
    printf '[animation]\nenabled = true\nduration_ms = 200\n[appearance]\ncorner_radius = 12\nwindow_shadow = "soft"\nfocus_ring_glow = 0.3\n' > "$dir/config/scoot/config.toml"
    printf 'font=DejaVu Sans Mono:size=11\n' > "$dir/config/foot/foot.ini"
    unset WAYLAND_DISPLAY
    "$2" --headless --width 1280 --height 800 --socket "$SCOOT_SOCKET" > "$dir/log" 2>&1 & local pid=$!
    for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done; sleep .5
    export WAYLAND_DISPLAY=wayland-1
    spent() { cat /proc/$pid/task/*/schedstat | awk '{s += $1} END {printf "%d", s / 1000}'; }
    local last line=$1 mine=()
    for i in 1 2 3; do foot sh -c "ls /; exec cat" > /dev/null 2>&1 & mine+=($!); sleep .5; done
    sleep 1; last=$(spent)
    # How often it woke says that nobody saves by drawing fewer frames.
    woke() { awk '/^voluntary/ {print $2}' /proc/$pid/status; }
    local slept; slept=$(woke)
    mark() { local d=$(($(spent) - last)); line="$line $1=$((d / 1000)).$((d % 1000 / 100))/$(($(woke) - slept))"; last=$(spent); slept=$(woke); }
    for i in $(seq 40); do "$msg" msg action focus-column $([ $((i / 2 % 2)) = 0 ] && echo left || echo right) > /dev/null; sleep .25; done; mark 40-scrolls
    for i in $(seq 20); do "$msg" msg action focus-workspace $([ $((i % 2)) = 1 ] && echo down || echo up) > /dev/null; sleep .25; done; mark 20-workspaces
    ln -s "$dir/look" "$dir"/scoot-look-wayland-1/look
    for i in $(seq 10); do
        printf '[appearance]\nfocus_ring_active_color = "%s"\nfocus_ring_inactive_color = "#404040"\n[wallpaper]\ntransition = "fade"\nduration-ms = "1000"\n' $([ $((i % 2)) = 1 ] && echo '#ff8800' || echo '#0088ff') > "$dir/look/scoot.toml"
        "$msg" msg reload --look > /dev/null 2> "$dir/err" || echo "$1: $(cat "$dir/err")"; sleep 1.2
    done; mark 10-looks
    sleep 5; mark rest-5s
    line="$line pss=$(awk '/^Pss:/ {print $2}' /proc/$pid/smaps_rollup) wakeups=$(a=$(awk '/^voluntary/ {print $2}' /proc/$pid/status); sleep 3; b=$(awk '/^voluntary/ {print $2}' /proc/$pid/status); echo $((b - a)))/3s"
    echo "$line"
    kill "${mine[@]}" $pid; wait "${mine[@]}" $pid 2> /dev/null; rm -rf "$dir"
}
for _ in $(seq "$rounds"); do one rust "$rust"; one blood "$blood"; done
cut -d' ' -f1-3 /proc/loadavg | sed 's/^/load: /'
