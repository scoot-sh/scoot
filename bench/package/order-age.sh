#!/usr/bin/env bash
# order-age.sh PROGRAMS [NAME...]: are the lists in src/order as good as new ones? Traces this code
# anew, builds it with the lists that are there and with the new ones, and has both play in turns.
# Bad when a program at rest holds more with the old list by more than BOUND percent and ROOM KB.
# Changes nothing in src/order; with KEEP=DIR what it built and traced stays there, the new lists
# in DIR/lists. It also says each function that ran here and is in no list, as "also PROGRAM BEHIND
# FUNCTION": those lines, from the log of any machine, are what order_list.py --also puts in. Of a
# program that is bad, and of each that is named, it tells window by window what it has in memory at rest
# and what ran there (order_rest.py), also into DIR/rest.txt. PROGRAMS has the desktop to play them on:
# scoot, scootbar and the others, of a package in Blood. ROUNDS, and what order.sh needs. The login screen is not among them: lock/greet-cost.sh.
set -euo pipefail
[ $# -gt 0 ] || { sed -n '2,12s/^# //p' "$0"; exit 2; }
on=$(realpath "$1"); shift; cd "$(dirname "$0")/../.."; names=("$@"); every=(scoot scootbar scootbg scootlaunch scootlock scootnotify scoot-globalshortcuts-portal)
for n in "${names[@]}"; do [[ " ${every[*]} " = *" $n "* ]] || { echo "order-age.sh: no list of $n, only of: ${every[*]}" >&2; exit 2; }; done
[ $# -gt 0 ] || names=("${every[@]}")
D=${KEEP:-$(mktemp -d)}; [ -n "${KEEP:-}" ] || trap 'rm -rf "$D"' EXIT; mkdir -p "$D/lists"
export -n KEEP # The scenes would put their pictures there.
at=$PWD/bench/package
TO=$D/lists BUILT=$D/plain "$at/order.sh" "$on" "${names[@]}"
python3 -B - "$at" "$PWD/src/order" "$D/lists" "${names[@]}" <<'E'
import sys
sys.path.insert(0, sys.argv[1])
from order_list import lacks, listed
for name in sys.argv[4:]:
    for before, n in lacks(*(listed("%s/%s.txt" % (d, name)) for d in sys.argv[2:4])): print("also", name, before, n)
E
LISTS=$PWD/src/order BUILT=$D/old "$at/order.sh" "$on" "${names[@]}"
LISTS=$D/lists BUILT=$D/new "$at/order.sh" "$on" "${names[@]}"
scenes=(); for n in "${names[@]}"; do scenes+=("${n/scoot-globalshortcuts-portal/portal}"); done
SAVE=$D/rounds.json unshare -rm "$(command -v python3)" "$at/order-cost.py" "$on" "$D/old" "$D/new" "${ROUNDS:-5}" "${scenes[@]}"
code=0; python3 - "$D/rounds.json" "${BOUND:-10}" "${ROOM:-128}" "${#scenes[@]}" "$D/bad" <<'E' || code=$?
# The lowest of the rounds: GitHub's machines give scoot 1.5 MB more at some starts, whatever the list.
import json, sys
bound, room, want = map(int, sys.argv[2:5]); bad = []; seen = 0
for (scene, what), v in json.load(open(sys.argv[1])):
    if what != "memory, KB": continue
    seen += 1; old, new = min(v["old"]), min(v["new"]); more = old - new
    late = more > room and more * 100 > bound * new; bad += [scene.replace("portal", "scoot-globalshortcuts-portal")] * late
    print("%s %s at rest: %d KB with its list, %d with a new one; each round: %s and %s" % ("FAILED" if late else "ok    ", scene, old, new, *(" ".join("%d" % n for n in v[k]) for k in ("old", "new"))))
open(sys.argv[5], "w").write(" ".join(bad))
if seen != want: sys.exit("FAILED: %d of %d programs were measured" % (seen, want))
if bad: sys.exit("src/order is old, or this machine runs what it does not list. Few lines \"also\" above: put them in with order_list.py --also. Many: nix develop .#blood-ci --command bench/package/order.sh PROGRAMS")
E
read -ra tell <<<"$(cat "$D/bad" 2>/dev/null)" || true; [ $# = 0 ] || tell=("$@")
[ ${#tell[@]} = 0 ] || unshare -rm "$(command -v python3)" -B "$at/order_rest.py" "$on" "$D/old" "$D/new" "$PWD/src/order" "$D/lists" "${tell[@]}" | tee "$D/rest.txt"
exit $code
