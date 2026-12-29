#!/usr/bin/env bash
# by-night.sh TIMES SEED [PACKAGE...]: the tests as they are too slow to be by day. By day a
# test draws a few hundred cases, always the same, and walks through a world just large
# enough for every bug of planted/ that it is there for. Here, in a copy, each
# "trials: N" is TIMES as many, "seed: N" is another one, and a line below
# "// night: TEXT" is TEXT. All packages if none is named. What it finds is fixed, and
# gets a test of its own that is quick. The failing one is played again by the same
# TIMES and SEED, with its package.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,9s/^# //p' "$0" >&2; exit 2; }
times=$1 seed=$2; shift 2
cd "$(dirname "$0")/.."
# GitHub's runner leaves files open in what it starts, which the tests that count a
# program's files would find; scripts/blood-test closes them by day.
for fd in /dev/fd/*; do
    fd=${fd##*/}
    case $fd in 0 | 1 | 2 | 255) ;; *[!0-9]*) ;; *) eval "exec $fd>&-" ;; esac
done
room=$(mktemp -d "${TMPDIR:-/tmp}/nXXX")
trap 'rm -rf "$room"' EXIT
mkdir "$room/blood"
# Not the store of who works here.
tar cf - --exclude=.blood . | tar xf - -C "$room/blood"
# Tests read what stands beside blood/ too: the looks, the lab's cases, the site's keys. None
# of it begins with a dot, as this script's own files do, the store above all.
for beside in "$PWD"/../*; do [ "${beside##*/}" = blood ] || ln -s "$beside" "$room/"; done
export BLOOD_DB=$room/.store BLOOD_TEST_TIMEOUT_MS=${BLOOD_TEST_TIMEOUT_MS:-1800000}
cd "$room/blood"
# scoot-prove's own tests are about how many there are.
find . -name '*_tests.blood' ! -path './scoot-prove/*' -print0 | TIMES=$times SEED=$seed xargs -0 perl -0pi -e '
    s/^( *)\/\/ night: (.*)\n.*\n/$1$2\n/mg;
    s/\bverify\.check\(seed: ([\d_]+), trials: ([\d_]+)\)/my ($s, $n) = ($1, $2); $s =~ tr,_,,d; $n =~ tr,_,,d; "verify.check(seed: " . ($s + 1000 * $ENV{SEED}) . ", trials: " . $n * $ENV{TIMES} . ")"/ge;'
if grep -rn '// night:' --include='*_tests.blood' .; then echo "by-night.sh: these were not taken" >&2; exit 1; fi
if [ $# -eq 0 ]; then
    mapfile -t all < <(grep -rlE '^(@.* )?test "' --include='*.blood' . | sed 's,^\./,,; s,/[^/]*$,,' | while read -r d; do while [ ! -f "$d/package.blood" ]; do d=$(dirname "$d"); done; echo "$d"; done | sort -u)
    set -- "${all[@]}"
fi
bad=0
# One after the other: more than one at a time takes no less, and one that fails is easier to see.
for package; do
    blood test "$package" --timeout 1800 2>&1 | tee "$room/.said" && grep -q 'passed=[1-9]' "$room/.said" && continue
    bad=1
    # Said again at the end, where it is looked for: which failed, and why any was refused.
    { echo "$package did not pass. Again: blood/bench/by-night.sh $times $seed $package"
      grep -E -B1 -A4 '^ *(fail|refused) ' "$room/.said" || tail -n 5 "$room/.said"; } >> "$room/.bad"
done
[ $bad = 0 ] || { echo; cat "$room/.bad"; } >&2
exit $bad
