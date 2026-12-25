#!/usr/bin/env bash
# greet-parity.sh RUST BLOOD [SCENE...]: the Rust login screen twice and the Blood
# one, each in a session of its own, play the same scenes at the same time. The
# second Rust one says what a difference between two runs is worth.
# See greet-scenes.sh: the bus of the machine is hidden from all of it.
[ "$(id -u)" = 0 ] || exec unshare -rm bash "$0" "$@"
cd "$(dirname "$0")"
R=$1; B=$2; shift 2; D=${OUT:-/tmp/blood-greetui-parity}; rm -rf $D; mkdir -p $D; W=
for one in rust:$R again:$R blood:$B; do bash ./greet-scenes.sh ${one#*:} $D/${one%%:*} "$@" & W="$W $!"; done; wait $W
for one in rust again blood; do ls $D/$one/*.txt > /dev/null 2>&1 || { echo "$one: nothing was played" >&2; exit 9; }; done
for f in $D/rust/*.txt $D/rust/*.walk; do [ -e $f ] || continue; n=$(basename $f)
  for o in again blood; do diff -q $f $D/$o/$n > /dev/null && r=same || r=DIFFERENT; printf '%-14s %-6s %s\n' "$n" $o $r; [ $r = same ] || diff $f $D/$o/$n | grep '^[<>]' | cut -c1-300 | sed 's/^/    /'; done; done
grep -H "NOTHING RUNS" $D/*/*.txt
for f in $D/rust/*.png; do n=$(basename $f); line=""
  for o in again blood; do line="$line $o $(compare -metric AE $f $D/$o/$n ${MASK:-} null: 2>&1 | sed 's/ .*//')"; done; printf '%-24s%s\n' "$n" "$line"; done
