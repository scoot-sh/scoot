#!/usr/bin/env bash
# lock-nested.sh LOCKER RUST_SCOOT BLOOD_SCOOT: the Blood compositor as a window
# of the Rust one, locked and opened there; how soon the locker hears that
# nothing of the session is seen, and that it opens again.
cd "$(dirname "$0")"; . ../lock-session.sh
there "$1" "$2" "$3"; pretended "$1"; S=$2; session 1000 700 1; outer=$WAYLAND_DISPLAY
$3 --nested --socket $XDG_RUNTIME_DIR/inner.sock > $XDG_RUNTIME_DIR/inner.log 2>&1 & I=$!
for _ in $(seq 100); do W=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | grep -v "^$outer$" | head -1); [ -n "$W" ] && [ -S $XDG_RUNTIME_DIR/inner.sock ] && break; sleep .05; done
sleep .5; export WAYLAND_DISPLAY=$W SCOOT_SOCKET=$XDG_RUNTIME_DIR/inner.sock
mkfifo $XDG_RUNTIME_DIR/ready; a=$(date +%s%N)
lock $1 --ready-fd 7 7<> $XDG_RUNTIME_DIR/ready
read -r -t 5 < $XDG_RUNTIME_DIR/ready; b=$(date +%s%N); shut=$(locked); echo "ready after $(((b - a) / 1000000)) ms: $shut"
sleep .6; m type right > /dev/null; m key Return > /dev/null; ended; open=$(locked); echo "then: $open"
L=; kill $I; wait $I 2>/dev/null; close
[[ $shut == *true* ]] && [[ $open == *false* ]] || { echo "it was not locked, or did not open"; exit 1; }
