#!/usr/bin/env bash
# lock-parity.sh RUST BLOOD [SCENE...]: the Rust locker twice and the Blood
# one, each in a session of its own, play the same scenes at the same time.
# The second Rust one says what a difference between two runs is worth.
cd "$(dirname "$0")"
. ./lock-session.sh; there "$1" "$2" "$S"; pretended "$1" "$2"
R=$1; B=$2; shift 2; D=${OUT:-/tmp/blood-ui-parity}; rm -rf $D; mkdir -p $D
for one in rust:$R again:$R blood:$B; do bash ./lock-scenes.sh ${one#*:} $D/${one%%:*} "$@" & W="$W $!"; done; wait $W
for f in $D/rust/*.txt; do n=$(basename $f)
  for o in again blood; do diff -q $f $D/$o/$n > /dev/null && r=same || r=DIFFERENT; printf '%-14s %-6s %s\n' "$n" $o $r; [ $r = same ] || diff $f $D/$o/$n | sed 's/^/    /'; done; done
grep -H "NOTHING RUNS" $D/*/*.txt
for f in $D/rust/*.png; do n=$(basename $f); line=""
  for o in again blood; do line="$line $o $(compare -metric AE $f $D/$o/$n null: 2>&1 | sed 's/ .*//')"; done; printf '%-24s%s\n' "$n" "$line"; done
