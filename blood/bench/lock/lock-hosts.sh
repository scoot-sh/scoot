#!/usr/bin/env bash
# lock-hosts.sh LOCKER RUST_SCOOT BLOOD_SCOOT [SCENE...]: one locker plays the
# scenes of lock-scenes.sh in both compositors, and twice in Rust's. What it
# says and every picture must be the same.
cd "$(dirname "$0")"
. ../lock-session.sh; there "$1" "$2" "$3"; pretended "$1"
P=$1; R=$2; B=$3; shift 3; D=${OUT:-/tmp/blood-session-hosts}; rm -rf $D; mkdir -p $D
for one in rust:$R again:$R blood:$B; do SCOOT=${one#*:} bash ./lock-scenes.sh $P $D/${one%%:*} "$@" & W="$W $!"; done; wait $W
bad=0
for f in $D/rust/*.txt; do n=$(basename $f)
  for o in again blood; do diff -q $f $D/$o/$n > /dev/null && continue; [ $o = blood ] && bad=1; echo "DIFFERENT $n $o"; diff $f $D/$o/$n | sed 's/^/    /'; done; done
for f in $D/rust/*.png; do n=$(basename $f)
  a=$(compare -metric AE $f $D/again/$n null: 2>&1 | sed 's/ .*//'); b=$(compare -metric AE $f $D/blood/$n null: 2>&1 | sed 's/ .*//')
  [ "$a $b" = "0 0" ] || echo "$n: Rust again $a, Blood $b"; [ "$b" = 0 ] || [ "$a" != 0 ] || bad=1; done
[ "$(ls $D/rust/*.png 2> /dev/null | wc -l)" -gt 0 ] || { echo "no pictures in Rust's: proves nothing"; exit 75; }
echo "$(ls $D/rust/*.txt | wc -l) scenes, $(ls $D/rust/*.png | wc -l) pictures"
exit $bad
