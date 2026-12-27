#!/usr/bin/env bash
# lock-parity.sh RUST BLOOD [SCENE...]: the Rust locker twice and the Blood
# one, each in a session of its own, play the same scenes at the same time.
# The second Rust one says what a difference between two runs is worth.
cd "$(dirname "$0")"
. ../lock-session.sh; there "$1" "$2" "$S"; pretended "$1" "$2"
R=$1; B=$2; shift 2; D=${OUT:-/tmp/blood-ui-parity}; rm -rf $D; mkdir -p $D
for one in rust:$R again:$R blood:$B; do bash ./lock-scenes.sh ${one#*:} $D/${one%%:*} "$@" & W="$W $!"; done; wait $W
! grep -H "NOTHING RUNS" $D/*/*.txt || { echo "a session had ended: proves nothing"; exit 75; }
. ../verdict.sh; alike $D 0 '\.err$'
