#!/usr/bin/env bash
# How long the first call takes that makes the bus start the daemon, for two programs in turns.
#   notify-start-cost.sh SCOOT RUST BLOOD [ROUNDS]
set -euo pipefail
[ $# -ge 3 ] || { sed -n '2,3s/^# \{0,1\}//p' "$0" >&2; exit 2; }
scoot=$1 rust=$2 blood=$3 rounds=${4:-15}
# In memory, as a runtime folder is.
dir=$(mktemp -d /dev/shm/blood-start.XXXXXX); pids=()
finish() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; rm -rf "$dir"; }
trap finish EXIT
export XDG_RUNTIME_DIR=$dir/run XDG_CONFIG_HOME=$dir/config XDG_STATE_HOME=$dir/state; unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS
mkdir -m 700 "$XDG_RUNTIME_DIR"; mkdir "$XDG_CONFIG_HOME" "$XDG_STATE_HOME"
"$scoot" --headless >"$dir/scoot.log" 2>&1 & pids+=($!)
for _ in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/wayland-1" ] && break; sleep .05; done
[ -S "$XDG_RUNTIME_DIR/wayland-1" ] || { echo "scoot did not start" >&2; tail "$dir/scoot.log" >&2; exit 1; }
export WAYLAND_DISPLAY=wayland-1
for who in rust blood; do
    mkdir "$dir/$who"
    printf '[D-BUS Service]\nName=org.freedesktop.Notifications\nExec=%s daemon\n' "${!who}" >"$dir/$who/org.freedesktop.Notifications.service"
    cat >"$dir/$who.conf" <<E
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:path=$dir/$who/bus</listen><servicedir>$dir/$who</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
E
done
once() { # WHO: one line of microseconds
    local who=$1 from to pid answer
    dbus-daemon --config-file="$dir/$who.conf" --nofork 2>/dev/null & local bus=$!
    for _ in $(seq 100); do [ -S "$dir/$who/bus" ] && break; sleep .01; done
    export DBUS_SESSION_BUS_ADDRESS=unix:path=$dir/$who/bus
    from=${EPOCHREALTIME/./}
    answer=$(timeout 10 dbus-send --session --print-reply --reply-timeout=5000 --dest=org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications.GetServerInformation) || true
    to=${EPOCHREALTIME/./}
    grep -q scootnotify <<<"$answer" || { echo "$who did not answer" >&2; return 1; }
    pid=$(dbus-send --session --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.GetConnectionUnixProcessID string:org.freedesktop.Notifications | awk '/uint32/{print $2}')
    kill "$pid" "$bus"; wait "$bus" 2>/dev/null || true; rm -f "$dir/$who/bus"
    echo $((to - from)) >>"$dir/$who.times"
}
for ((i = 0; i < rounds; i++)); do once rust; once blood; done
for who in rust blood; do
    sort -n "$dir/$who.times" | awk -v who=$who '{t[NR]=$1} END {print who ": first answer after " t[int((NR+1)/2)] " us (" t[1] " to " t[NR] ")"}'
done
