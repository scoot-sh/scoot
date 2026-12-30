#!/usr/bin/env bash
# order-storms.sh FIRST COUNT [FILE...]: many more of the storms that
# `blood-test` plays a few of. Each does what a user, an app or a compositor may
# do, in an order drawn from its number, and compares every pixel at rest with a
# fresh program's. Without files it takes all that are named *storm_tests.blood, and
# *walk_tests.blood: those draw what is fed in and compare with a plain model.
# Those that once found something come first: the ones in the test, and those
# that a bug of planted/ of the same package names ("@storm NUMBER").
# Last comes a tenth as many whose compositor never gives a buffer back (scootui's
# HOARDER): there only what the app takes is watched, and that it lives.
# Prints the number of the first that fails in each: STORM=NUMBER with
# `blood test FILE` plays that one again, STORM_PICTURES=DIR keeps what it showed
# and what it should have shown. PART=K/N: every Nth file from the Kth on, for machines
# that share the work.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,14s/^# //p' "$0" >&2; exit 2; }
first=$1 count=$2; shift 2
cd "$(dirname "$0")/../src"
[ $# -gt 0 ] || { mapfile -t all < <(find . -name '*storm_tests.blood' -o -name '*walk_tests.blood' | sed 's,^\./,,' | sort); set -- "${all[@]}"; }
[ -z "${PART:-}" ] || { all=(); for ((i = ${PART%/*}; i <= $#; i += ${PART#*/})); do all+=("${!i}"); done; set -- ${all[@]+"${all[@]}"}; }
[ $# -gt 0 ] || { echo "no storms" >&2; exit 1; }
bad=0
# known FILE: the numbers of those that once found something.
known() {
    { grep -o "plays(\[[^]]*\]" "$1" | tr -d _ | grep -oE "[0-9]+(u64)?" | sed "s/u64//"
      cat ../bench/planted/*.txt | sed -nE "s,^<<<< ${1%%/*}/.* @storm ([0-9]+)$,\1,p"; } | sort -nu
}
for file; do
    old=$(known "$file")
    [ -n "$old" ] || [[ $file == *walk_tests.blood ]] || { echo "$file names no storms of its own" >&2; exit 1; }
    pieces=()
    for n in $old; do pieces+=("$n-$n"); done
    # In pieces: a program that hangs is named by the last number it said.
    for ((from = first; from < first + count; from += 200)); do
        pieces+=("$from-$((from + 199 < first + count - 1 ? from + 199 : first + count - 1))")
    done
    pieces+=("$((1000000000 + first))-$((1000000000 + first + count / 10))")
    for piece in "${pieces[@]}"; do
        if said=$(STORM=$piece blood test "$file" --release --timeout 600 2>&1) && grep -q "passed=[1-9]" <<<"$said"; then
            echo "$file $piece ok"
        else
            grep -v "^query-v2" <<<"$said" | grep -v " STORM=[0-9]*$" | tail -90
            echo "$file BAD: STORM=$(grep -o "STORM=[0-9]*" <<<"$said" | tail -1 | cut -d= -f2)"
            bad=1
            break
        fi
    done
done
exit $bad
