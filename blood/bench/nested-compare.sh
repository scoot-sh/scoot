#!/usr/bin/env bash
# The nested run three times: Rust, Rust again as the control, and Blood.
#   nested-compare.sh BLOOD_SCOOT RUST_SCOOT OUT_DIR
set -u
here=$(cd "$(dirname "$0")" && pwd) blood=$1 rust=$2 out=$3
export RUST=$rust
for run in "rust $rust" "again $rust" "blood $blood"; do
    set -- $run
    timeout 120 bash "$here/nested-run.sh" "$2" "$out/$1"
    echo "$1: at $(cat "$out/$1/where"), $(cat "$out/$1/end"), $(tr '\n' ' ' < "$out/$1/memory")"
done
cat "$out"/*/errors 2> /dev/null | head -5
cd "$out" || exit 1
printf '%-22s %12s %12s\n' step rust/rust rust/blood
for f in rust/*.png; do
    n=$(basename "$f")
    printf '%-22s %12s %12s\n' "${n%.png}" "$(compare -metric AE "rust/$n" "again/$n" null: 2>&1 | cut -d' ' -f1)" "$(compare -metric AE "rust/$n" "blood/$n" null: 2>&1 | cut -d' ' -f1)"
done
same=0 other=0
for f in rust/*.windows rust/*.outputs rust/*.said; do
    n=$(basename "$f")
    # Process ids are of the run.
    if diff -q <(sed '/"pid"/d' "rust/$n") <(sed '/"pid"/d' "blood/$n") > /dev/null; then same=$((same + 1)); else other=$((other + 1)); echo "differs: $n"; fi
done
echo "answers: $same the same, $other different"
