#!/usr/bin/env bash
# notify-frost-parity.sh RUST BLOOD [SCALE...]: notify-frost.sh for the Rust daemon
# twice and the Blood one, in both looks that scoot has: how many pixels differ.
R=$(realpath "$1") B=$(realpath "$2"); [ -x "$R" ] && [ -x "$B" ] || { echo "not two programs: $1 $2"; exit 2; }
cd "$(dirname "$(realpath "$0")")"; shift 2; D=$(mktemp -d /tmp/blood-notify-frost.XXXX); bad=0
for look in ${LOOK_NAMES:-afterglow linen}; do for sc in ${@:-1}; do
  E=$D/$look-$sc; W=
  for one in rust:$R again:$R blood:$B; do timeout 180 bash ./notify-frost.sh $E/${one%%:*} ${one#*:} $sc $look & W="$W $!"; done; wait $W
  [ -s $E/rust/fanned.png ] && [ -s $E/again/fanned.png ] && [ -s $E/blood/fanned.png ] || { echo "no pictures in $E"; exit 2; }
  for f in $E/rust/*.png; do n=$(basename $f .png); a=$(compare -metric AE $f $E/again/$n.png null: 2>&1 | sed 's/ .*//') b=$(compare -metric AE $f $E/blood/$n.png null: 2>&1 | sed 's/ .*//')
    printf '%-9s %-4s %-16s again %-7s blood %s\n' $look $sc $n $a $b; [ "$b" = 0 ] || bad=$((bad+1)); done
  for n in idle-first cards center idle; do echo "$look $sc PSS $n: rust $(cat $E/rust/$n) blood $(cat $E/blood/$n) kB"; done
  diff $E/rust/log $E/blood/log > /dev/null || diff $E/rust/log $E/blood/log | head
done; done; echo "$bad differ; pictures in $D"; [ $bad = 0 ]
