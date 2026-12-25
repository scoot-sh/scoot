#!/usr/bin/env bash
# order-storms.sh FIRST COUNT [FILE...]: many more of the storms that
# `blood-test` plays a few of. Each does what a user, an app or a compositor may
# do, in an order drawn from its number, and compares every pixel at rest with a
# fresh program's. Without files it takes all that are named *storm_tests.blood.
# Prints the number of the first that fails in each: STORM=NUMBER with
# `blood test FILE` plays that one again, STORM_PICTURES=DIR keeps what it showed
# and what it should have shown.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,9s/^# //p' "$0" >&2; exit 2; }
first=$1 count=$2; shift 2
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || set -- $(find . -name '*storm_tests.blood' | sed 's,^\./,,' | sort)
[ $# -gt 0 ] || { echo "no storms" >&2; exit 1; }
bad=0
for file; do
    # In pieces: a program that hangs is named by the last number it said.
    for ((from = first; from < first + count; from += 200)); do
        to=$((from + 199 < first + count - 1 ? from + 199 : first + count - 1))
        if said=$(STORM=$from-$to blood test "$file" --release --timeout 600 2>&1) && grep -q "passed=[1-9]" <<<"$said"; then
            echo "$file $from-$to ok"
        else
            grep -v "^query-v2" <<<"$said" | grep -v " STORM=[0-9]*$" | tail -90
            echo "$file BAD: STORM=$(grep -o "STORM=[0-9]*" <<<"$said" | tail -1 | cut -d= -f2)"
            bad=1
            break
        fi
    done
done
exit $bad
