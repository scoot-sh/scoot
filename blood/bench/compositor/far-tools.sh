#!/usr/bin/env bash
# Real programs that are pointers and keyboards: wayvnc with a VNC client at the
# other end, wtype and wlrctl. foot has the window, and what comes out of its
# terminal is compared byte for byte, Rust against Blood and against itself.
#   far-tools.sh RUST_SCOOT BLOOD_SCOOT
set -u
[ -n "${INSIDE:-}" ] || exec env INSIDE=1 nix shell nixpkgs#wayvnc nixpkgs#wtype nixpkgs#wlrctl nixpkgs#foot nixpkgs#python3Packages.vncdotool nixpkgs#python3 -c bash "$0" "$@"
here=$(cd "$(dirname "$0")" && pwd)
rust=$1 blood=$2 out=$(mktemp -d /tmp/blood-vinput-tools.XXXXXX)
[ -x "$rust" ] && [ -x "$blood" ] || { echo "no such program: not run"; exit 9; }
pids=()
trap 'kill "${pids[@]}" 2> /dev/null; rm -rf "$out"' EXIT
play() ( # NAME SCOOT
    dir=$out/$1; mkdir -p "$dir/config/scoot" "$dir/config/foot" "$dir/run"; chmod 700 "$dir/run"; pids=()
    trap 'kill "${pids[@]}" 2> /dev/null; wait 2> /dev/null' EXIT
    printf '[virtual_input]\nenabled = true\n%s' "${CONFIG:-}" > "$dir/config/scoot/config.toml"
    printf 'font=DejaVu Sans Mono:size=11\n[cursor]\nblink=no\n' > "$dir/config/foot/foot.ini"
    export XDG_RUNTIME_DIR=$dir/run XDG_CONFIG_HOME=$dir/config SCOOT_SOCKET=$dir/ipc.sock
    unset WAYLAND_DISPLAY DISPLAY
    "$2" --headless --width 800 --height 600 --socket "$SCOOT_SOCKET" > "$dir/log" 2>&1 & scoot=$!; pids+=($scoot)
    for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done
    export WAYLAND_DISPLAY=wayland-1
    # Every event of the mouse, in cells, and every byte as it comes.
    foot sh -c 'stty raw -echo; printf "\033[?1003h\033[?1006hready\r\n"; exec cat > "$1"' sh "$dir/typed" > /dev/null 2>&1 & pids+=($!)
    sleep 1.5
    port=$((20000 + RANDOM % 20000))
    wayvnc -L warning 127.0.0.1 $port > "$dir/wayvnc" 2>&1 & vnc=$!; pids+=($vnc)
    sleep 1
    part() { sleep .4; printf '\n--%s--\n' "$1" >> "$dir/said"; dd if="$dir/typed" bs=1 skip="${seen:-0}" 2> /dev/null | od -An -c >> "$dir/said"; seen=$(stat -c %s "$dir/typed"); }
    vnc() { timeout 30 vncdo -s 127.0.0.1::$port "$@" >> "$dir/vncdo" 2>&1 || echo "vncdo $1 failed" >> "$dir/said"; }
    vnc pause .3 type 'hello far' key enter; part 'vnc types'
    vnc pause .3 key shift-a key ctrl-c key alt-x key f5 key up key esc; part 'vnc keys'
    vnc pause .3 move 200 150 pause .1 click 1 pause .1 click 3; part 'vnc clicks'
    vnc pause .3 move 300 200 pause .1 click 4 pause .1 click 5; part 'vnc wheel'
    vnc pause .3 move 100 100 pause .1 mousedown 1 pause .1 move 260 220 pause .1 mouseup 1; part 'vnc drags'
    timeout 30 python3 "$here/far-vnc-look.py" $port >> "$dir/said" 2>&1
    wtype 'Hello, World! ~{}'; part 'wtype'
    wtype -M ctrl c -m ctrl -k Left -k F1 -P Return -p Return; part 'wtype keys'
    wtype 'äß€'; part 'wtype what has no key'
    wlrctl pointer move -3000 -3000; wlrctl pointer move 200 300; part 'wlrctl moves'
    wlrctl pointer click left; wlrctl pointer click right; part 'wlrctl clicks'
    wlrctl pointer scroll 15 0; part 'wlrctl scrolls'
    wlrctl keyboard type 'abC 1'; wlrctl keyboard type x modifiers CTRL; part 'wlrctl types'
    kill -0 $scoot 2> /dev/null && kill -0 $vnc 2> /dev/null && echo 'all alive' >> "$dir/said"
)
play rust "$rust"; play blood "$blood"; play again "$rust"
[ -z "${SHOW:-}" ] || cat "$out/blood/said"
grep -q 'all alive' "$out/rust/said" && grep -q 'all alive' "$out/blood/said" || { echo "a program died"; tail -5 "$out"/*/log "$out"/*/wayvnc "$out"/*/vncdo; exit 1; }
diff "$out/rust/said" "$out/again/said" > /dev/null && echo "Rust is the same twice" || echo "Rust differs from itself"
if diff "$out/rust/said" "$out/blood/said"; then echo "same: $(grep -c '^--' "$out/blood/said") steps, $(stat -c %s "$out/blood/typed") bytes"; else exit 1; fi
