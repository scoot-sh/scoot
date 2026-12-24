#!/usr/bin/env bash
# The screen reader's side of a screen, Blood's against Rust's: a pretended
# registry shows both the same screens, keys and calls, on a private bus.
# usage: a11y.sh BLOOD_PROBE RUST_PROBE [STORIES] [STEPS] [KEYS]
set -euo pipefail
blood=$(realpath "$1") rust=$(realpath "$2") stories=${3:-6} steps=${4:-400} keys=${5:-3000}
[ -x "$blood" ] && [ -x "$rust" ]
dir=$(mktemp -d /tmp/blood-small-a11y-XXXXXX)
end() { for p in $(jobs -rp); do kill "$p" 2>/dev/null || true; done; wait 2>/dev/null || true; rm -rf "$dir"; }
trap end EXIT
cd "$dir"
cat >bus.conf <<END
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$dir/bus</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
play() { # WHO BINARY OUT WHAT...
    local who=$1 app=$2 out=$3; shift 3
    rm -f bus input; mkfifo input
    dbus-daemon --nofork --config-file bus.conf 2>>daemon.log & local bus=$!
    until [ -S bus ]; do sleep 0.02; done
    export DBUS_SESSION_BUS_ADDRESS=unix:path=$dir/bus
    exec 9<>input
    "$blood" "$@" >"$out" 2>time.$who & local story=$!
    until grep -qs ready "$out"; do sleep 0.02; done
    "$app" screen <input 9<&- 2>>said.$who & local screen=$!
    if [ "$1" = type ]; then
        sleep 0.3; wait $story || echo "story ended with $?"
        echo "$who: $(cat time.$who), $(awk '{ print $14 + $15 }' /proc/$screen/stat) ticks for $keys keys; $(awk '/^Pss:|^Private_Dirty:/ { printf "%s %s kB ", $1, $2 }' /proc/$screen/smaps_rollup)"
    else wait $story; fi
    exec 9>&-
    kill $screen $bus 2>/dev/null || true; wait $screen $bus 2>/dev/null || true
}
# When a step was taken is the machine's business: what was said, and in which
# order, is ours.
same() { sed -i "/^> /d" "$2" "$3"; if cmp -s "$2" "$3"; then echo "same: $1 ($(wc -l <"$2") lines)"; else echo "DIFFERENT: $1"; diff "$2" "$3" | head -${LINES_SHOWN:-12} | cut -c1-300 || true; fi; }
for s in $(seq "$stories"); do
    play blood "$blood" b.$s story input $((s * 7919)) "$steps"; play rust "$rust" r.$s story input $((s * 7919)) "$steps"
    [ $s = 1 ] && { play rust "$rust" again story input 7919 "$steps"; same "Rust and Rust, story 1" again r.1; }
    same "Blood and Rust, story $s" b.$s r.$s
done
echo "of these: $(cat b.* | grep -c ^answer) answers, $(cat b.* | grep -c ^refusal) refusals, $(cat b.* | grep -c ^signal) signals, $(cat b.* | grep -c Notify) keys"
for w in blood rust blood rust; do play $w "${!w}" t type input "$keys"; done
[ -n "${KEEP:-}" ] && cp b.* r.* "$KEEP"
exit 0
