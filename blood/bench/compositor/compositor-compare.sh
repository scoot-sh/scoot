#!/usr/bin/env bash
# The Rust compositor against the Blood one: the same windows and actions,
# then every picture pixel by pixel and every answer word by word. The Rust
# one also runs twice, to show what differs between two runs of anything.
#
#   compositor-compare.sh BLOOD_SCOOT RUST_SCOOT BAR DIR
set -u
here=$(cd "$(dirname "$0")" && pwd)
blood=$1 rust=$2 bar=$3 dir=$4
. "$here/../verdict.sh"; there "$blood" "$rust" "$bar"
if [ -z "${ONLY_BLOOD:-}" ]; then
    timeout 120 bash "$here/compositor-run.sh" "$rust" "$dir/rust" "$bar"
    timeout 120 bash "$here/compositor-run.sh" "$rust" "$dir/again" "$bar"
fi
timeout 120 bash "$here/compositor-run.sh" "$blood" "$dir/blood" "$bar"
# Three runs that all failed look alike too.
for run in rust again blood; do
    [ "$(ls "$dir/$run"/*.png 2> /dev/null | wc -l)" = 35 ] && [ "$(cat "$dir/$run/bar.state")" = $'bar lives\ncompositor lives' ] || { echo "$run did not play the 35 steps to the end: see $dir/$run"; exit 1; }
done
paste "$dir/rust/memory" "$dir/blood/memory"; cat "$dir/blood/errors"
# How a terminal words that its compositor is gone is a matter of luck.
CUT='/"pid"/d; s/("version": ")[^"]*/\1/' alike "$dir" 35 '^(memory|errors|.*log|.*\.err)$'
