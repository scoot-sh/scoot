#!/usr/bin/env bash
# order-age.sh PROGRAMS [NAME...]: are the lists in blood/order as good as new ones? Traces this code
# anew, builds it with the lists that are there and with the new ones, and has both play in turns.
# Bad when a program at rest holds more with the old list by more than BOUND percent and ROOM KB.
# Changes nothing in blood/order; with KEEP=DIR what it built and traced stays there, the new lists
# in DIR/lists. PROGRAMS has the desktop to play them on: scoot, scootbar and the others, of Rust or
# of Blood. ROUNDS, and what order.sh needs. The login screen is not among them: lock/greet-cost.sh.
set -euo pipefail
[ $# -gt 0 ] || { sed -n '2,8s/^# //p' "$0"; exit 2; }
on=$(realpath "$1"); shift; cd "$(dirname "$0")/../.."; names=("$@")
[ $# -gt 0 ] || names=(scoot scootbar scootbg scootlaunch scootlock scootnotify scoot-globalshortcuts-portal)
D=${KEEP:-$(mktemp -d)}; [ -n "${KEEP:-}" ] || trap 'rm -rf "$D"' EXIT; mkdir -p "$D/lists"
export -n KEEP # The scenes would put their pictures there.
at=$PWD/bench/package
TO=$D/lists BUILT=$D/plain "$at/order.sh" "$on" "${names[@]}"
LISTS=$PWD/order BUILT=$D/old "$at/order.sh" "$on" "${names[@]}"
LISTS=$D/lists BUILT=$D/new "$at/order.sh" "$on" "${names[@]}"
scenes=(); for n in "${names[@]}"; do scenes+=("${n/scoot-globalshortcuts-portal/portal}"); done
SAVE=$D/rounds.json unshare -rm "$(command -v python3)" "$at/order-cost.py" "$on" "$D/old" "$D/new" "${ROUNDS:-5}" "${scenes[@]}"
python3 - "$D/rounds.json" "${BOUND:-10}" "${ROOM:-128}" "${#scenes[@]}" <<'E'
import json, statistics, sys
bound, room, want = map(int, sys.argv[2:]); bad = seen = 0
for (scene, what), v in json.load(open(sys.argv[1])):
    if what != "memory, KB": continue
    seen += 1; old, new = statistics.median(v["old"]), statistics.median(v["new"]); more = old - new
    late = more > room and more * 100 > bound * new; bad |= late
    print("%s %s at rest: %d KB with its list, %d with a new one" % ("FAILED" if late else "ok    ", scene, old, new))
if seen != want: sys.exit("FAILED: %d of %d programs were measured" % (seen, want))
if bad: sys.exit("blood/order is old. This mends it: nix develop .#blood-ci --command blood/bench/package/order.sh PROGRAMS")
E
