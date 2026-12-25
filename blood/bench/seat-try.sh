#!/usr/bin/env bash
# Tries scoot on a real screen for a while and collects what it left. Run it on a
# free text terminal of a machine nobody needs just then: see HARDWARE.md.
#   seat-try.sh SCOOT SECONDS [ARGS OF SCOOT...]
# It always ends after SECONDS, whatever the screen shows. OUT names the folder
# for the logs; it holds what the kernel says of the screens, and no keys.
set -u
[ $# -ge 2 ] || { sed -n '2,7s/^# //p' "$0"; exit 2; }
scoot=$1 seconds=$2; shift 2
[ -z "${WAYLAND_DISPLAY:-}${DISPLAY:-}" ] || { echo "a desktop runs here; go to a free text terminal first (Ctrl+Alt+F3)"; exit 2; }
out=${OUT:-$HOME/scoot-try-$(date +%m%d-%H%M%S)}
mkdir -p "$out" || exit 2
facts() {
    echo "== $1, $(date)"
    cat /sys/class/tty/tty0/active 2> /dev/null
    for c in /sys/class/drm/card*-*; do
        [ -e "$c/status" ] && echo "$(basename "$c"): $(cat "$c/status"), $(cat "$c/dpms" 2> /dev/null), $(head -1 "$c/modes" 2> /dev/null)"
    done
    ls -l /dev/dri 2> /dev/null
}
{ uname -srm; sha256sum "$scoot"; for d in /sys/class/drm/card*/device; do echo "$d: $(basename "$(readlink -f "$d/driver")"), first: $(cat "$d/boot_vga" 2> /dev/null)"; done; facts before; } > "$out/facts" 2>&1
since=$(date '+%Y-%m-%d %H:%M:%S')
# To its end by itself, and by force ten seconds later.
timeout --foreground -k 10 "$seconds" "$scoot" --tty "$@" > "$out/log" 2>&1 &
guard=$!
trap 'kill "$guard" 2> /dev/null' INT TERM HUP
( while kill -0 "$guard" 2> /dev/null; do
    for p in $(cat "/proc/$guard/task/$guard/children" 2> /dev/null); do
        echo "$(date +%T) descriptors $(ls "/proc/$p/fd" 2> /dev/null | wc -l), $(grep -s '^Pss:' "/proc/$p/smaps_rollup" | tr -s ' '), ticks $(cut -d' ' -f14,15 "/proc/$p/stat" 2> /dev/null)"
    done
    sleep 2
done ) > "$out/grows" 2>&1 &
wait "$guard"; code=$?
wait
{ echo "it ended with $code (124: its time was over, 137: by force)"; facts after; } >> "$out/facts"
journalctl -k --since "$since" --no-pager 2> /dev/null | grep -i 'drm\|amdgpu\|i915\|xe \|nouveau\|nvidia\|vc4\|apple\|input:' > "$out/kernel"
journalctl --since "$since" --no-pager -t systemd-logind -t seatd 2> /dev/null > "$out/seat"
tar -C "$(dirname "$out")" -czf "$out.tar.gz" "$(basename "$out")" && echo "it ended with $code; send $out.tar.gz"
