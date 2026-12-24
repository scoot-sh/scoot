#!/usr/bin/env bash
# How many frames each screen came to show in SECONDS, whichever compositor
# feeds it: the kernel says so to who asked for the flip. As root; it listens
# in a corner of its own (a trace instance) and changes nothing else.
#   shown.sh SECONDS [PID]     with PID also that program's CPU, in ticks
set -eu
t=/sys/kernel/tracing/instances/blood-shown-$$
mkdir "$t"
trap 'echo 0 > "$t/events/drm/drm_vblank_event_delivered/enable"; rmdir "$t"' EXIT
pid=${2:-}
ticks() { [ -z "$pid" ] || awk '{print $14 + $15}' "/proc/$pid/stat"; }
echo 1 > "$t/events/drm/drm_vblank_event_delivered/enable"
a=$(ticks); sleep "$1"; b=$(ticks)
# Controllers are numbered for each card anew: two cards with screens look like one.
awk -v s="$1" '/drm_vblank_event_delivered:/ { match($0, /crtc=[0-9]+/); n[substr($0, RSTART, RLENGTH)]++ }
    END { for (c in n) printf "%s: %d frames in %d s\n", c, n[c], s; if (!length(n)) print "no frame was shown" }' "$t/trace"
[ -z "$pid" ] || echo "pid $pid: $((b - a)) ticks"
