#!/usr/bin/env bash
# greet-parity.sh RUST BLOOD [SCENE...]: the Rust login screen twice and the Blood
# one, each in a session of its own, play the same scenes at the same time. The
# second Rust one says what a difference between two runs is worth.
# It ends with 1 when the Blood one says something else, with 9 when a scene did not
# run, and with 75 when Rust's two never agreed in three tries, so that it tells nothing;
# pictures are for you to judge. See greet-scenes.sh: the bus of the machine is hidden from all of it.
[ "$(id -u)" = 0 ] || exec unshare -rm bash "$0" "$@"
cd "$(dirname "$0")"
. ../verdict.sh; there "$1" "$2"; R=$1; B=$2; shift 2; D=${OUT:-/tmp/blood-greetui-parity}; rm -rf $D; mkdir -p $D; W=
for one in rust:$R again:$R blood:$B; do bash ./greet-scenes.sh ${one#*:} $D/${one%%:*} "$@" & W="$W $!"; done; wait $W; end=0; torn=
for f in $D/rust/*.txt $D/rust/*.walk; do [ -e $f ] || continue; n=$(basename $f)
  for o in again blood; do r=DIFFERENT; ! cmp -s <(sort $f) <(sort $D/$o/$n) || r="same, in another order"; ! cmp -s $f $D/$o/$n || r=same; printf '%-14s %-6s %s\n' "$n" $o "$r"; case "$o $r" in "blood DIFFERENT") end=1 ;; "again DIFFERENT") torn=1 ;; esac; [ "$r" != DIFFERENT ] || diff $f $D/$o/$n | grep '^[<>]' | cut -c1-300 | sed 's/^/    /'; done; done
! grep -H "NOTHING RUNS" $D/*/*.txt || [ $end = 1 ] || end=75
for f in $D/rust/*.png; do n=$(basename $f); line=""
  for o in again blood; do line="$line $o $(compare -metric AE $f $D/$o/$n ${MASK:-} null: 2>&1 | sed 's/ .*//')"; done; printf '%-24s%s\n' "$n" "$line"; done
for s in ${*:-plain}; do for one in rust again blood; do [ -s $D/$one/$s.txt ] || { echo "$s did not run with $one"; end=9; }; done; done
[ "$end$torn" != 11 ] || { [ ${TRY:-1} = 3 ] && end=75 || TRY=$((${TRY:-1} + 1)) exec bash ./greet-parity.sh "$R" "$B" "$@"; }
exit $end
