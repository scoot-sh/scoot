#!/bin/sh
# Random messages, whole and spoiled, through both codecs.
# usage: codec.sh SEEDS COUNT (needs $PROBE_RUST and $PROBE_BLOOD, the two probes)
set -eu
dir=$(mktemp -d /tmp/blood-ctl/codec.XXXXXX)
trap 'rm -rf "$dir"' EXIT
seed=1
while [ "$seed" -le "$1" ]; do
  "$PROBE_RUST" gen "$seed" "$2" > "$dir/in"
  timeout 60 "$PROBE_RUST" codec < "$dir/in" > "$dir/rust"
  timeout 60 "$PROBE_BLOOD" < "$dir/in" > "$dir/blood"
  perl "$(dirname "$0")/codec.pl" "$dir/in" "$dir/rust" "$dir/blood"
  seed=$((seed + 1))
done
