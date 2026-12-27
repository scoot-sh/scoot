#!/usr/bin/env bash
# The nested run three times: Rust, Rust again as the control, and Blood.
#   nested-compare.sh BLOOD_SCOOT RUST_SCOOT OUT_DIR
set -u
here=$(cd "$(dirname "$0")" && pwd) blood=$1 rust=$2 out=$3
export RUST=$rust
. "$here/../verdict.sh"; there "$blood" "$rust"
for run in "rust $rust" "again $rust" "blood $blood"; do
    set -- $run
    timeout 120 bash "$here/nested-run.sh" "$2" "$out/$1"
    echo "$1: at $(cat "$out/$1/where"), $(cat "$out/$1/end"), $(tr '\n' ' ' < "$out/$1/memory")"
done
cat "$out"/*/errors 2> /dev/null | head -5
# Process ids are of the run.
# A client whose compositor went away says so by what it was just doing: that is chance.
CUT='/"pid"/d; / err: wayland\.c:[0-9]+: failed to (roundtrip Wayland|read events)/d' alike "$out" 5 '^(memory|errors|.*log)$'
