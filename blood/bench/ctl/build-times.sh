#!/bin/bash
# What the messages cost to build: ctl-probe from nothing and after an edit of
# scoot-ipc, for each workspace named, in turns. Wall and processor seconds.
# usage: build-times.sh ROUNDS WORKSPACE... (copies: a line is added to read.blood)
set -eu
rounds=$1; shift
work=$(mktemp -d /tmp/blood-ctl/times.XXXXXX)
trap 'rm -rf "$work"' EXIT
TIMEFORMAT='%R %U %S'
one() { # LABEL
  { time blood build "$mode" -o "$work/out" > "$work/log" 2>&1; } 2> "$work/t" || { cat "$work/log"; exit 1; }
  awk -v l="$1" '{ printf "%-34s wall %5.1f  cpu %5.1f\n", l, $1, $2 + $3 }' "$work/t"
}
for round in $(seq "$rounds"); do
  for w in "$@"; do
    cd "$w/bench/ctl-probe"
    for mode in --release --dev; do
      export BLOOD_DB=$work/db HOME=$work/home
      rm -rf "$work/db" "$work/home"; mkdir -p "$work/home"
      blood pkg fetch > /dev/null 2>&1
      one "$(basename "$w") $mode clean"
      sed -i '/^const TIMED/d' "$w/scoot-ipc/read.blood"
      echo "const TIMED: u64 = $round$RANDOM" >> "$w/scoot-ipc/read.blood"
      one "$(basename "$w") $mode edit"
      sed -i '/^const TIMED/d' "$w/scoot-ipc/read.blood"
    done
  done
done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
