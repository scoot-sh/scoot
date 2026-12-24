#!/bin/sh
# Two builds of the Blood probe against each other: on the same random messages,
# whole and spoiled, they must print the same to the byte, refusals included.
# usage: same.sh SEEDS COUNT OLD NEW (needs $PROBE_RUST, which makes the messages)
set -eu
dir=$(mktemp -d /tmp/blood-ctl/same.XXXXXX)
trap 'rm -rf "$dir"' EXIT
seed=1
while [ "$seed" -le "$1" ]; do
  "$PROBE_RUST" gen "$seed" "$2" > "$dir/in"
  timeout 60 "$3" < "$dir/in" > "$dir/old"
  timeout 60 "$4" < "$dir/in" > "$dir/new"
  [ "$(wc -l < "$dir/old")" -ge "$2" ] || { echo "seed $seed: the old probe answered too little"; exit 1; }
  if ! cmp -s "$dir/old" "$dir/new"; then
    diff "$dir/old" "$dir/new" | head -20
    echo "seed $seed: they differ"
    exit 1
  fi
  seed=$((seed + 1))
done
echo "$1 times $2 messages: the same to the byte"
