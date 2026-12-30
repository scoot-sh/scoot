#!/usr/bin/env bash
# walks.sh: every walk that a test does through the states of a model
# (scoot-prove's), once more by verify's own, in a copy. Prints what both found
# for each, and fails if they ever differ: in the states, in the steps between
# them, or in what is wrong and how far away. Run it after a change of
# scoot-prove, of a model, or of Blood. It takes some minutes; with names of tests
# (FILE...) it does those alone.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT
mkdir "$copy/t"
tar -C "$root" --exclude=.blood -cf - src bench workspace.blood package.lock | tar -C "$copy/t" -xf -
cd "$copy/t/src"
sed -i 's/^pub fn walk</priv fn walk_ours</' scoot-prove/prove.blood
cat ../bench/walks.blood >> scoot-prove/prove.blood
if [ $# -gt 0 ]; then printf '%s\n' "$@" > tests; else
    grep -rl 'prove\.walk<' --include='*_tests.blood' scoot* | sort > tests
    echo scoot-prove/prove_tests.blood >> tests
fi
# In one go, so that what is common is built once.
"$root/scripts/blood-fresh" bash -c 'while read -r t; do
    blood test "$t" --timeout 100 --show-output > said 2>&1 || { echo "FAILED"; bad=1; }
    n=$(grep -c "walks: both" said)
    echo "$t: $n walks agree; $(tail -1 said)"
    [ "$n" -gt 0 ] || bad=1
    if grep -E "walks: ours|refused:|rejected" said | head -5 | grep .; then bad=1; fi
    # Those of the random graphs are too many to show.
    [ "$n" -gt 60 ] || grep -o "walks: both.*" said | sed "s/walks: both/   /" | sort | uniq -c
done < tests; exit ${bad:-0}'
