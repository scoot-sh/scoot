#!/usr/bin/env bash
# What five programs cost to build and test, from nothing and after an edit of
# the file that reads their words, for each workspace named, in turns. Wall and
# processor seconds, then the medians. Every round has a HOME of its own.
# usage: shapes-build.sh ROUNDS WORKSPACE...   (copies: a line is added to a file)
# $DO is "build" or "test" for only that; $FILES names some of the five; $RAW a file that keeps what was measured, so that
# a busy machine can be asked for in small pieces.
set -eu
rounds=$1; shift
work=$(mktemp -d)
raw=${RAW:-$work/all}
at=
# Also when it is stopped half-way, the copies stay as they were.
trap '[ -z "$at" ] || cp "$work/kept" "$at"; rm -rf "$work"' EXIT
TIMEFORMAT='%R %U %S'
one() { # LABEL COMMAND...
  local label=$1; shift
  { time timeout 900 "$@" > "$work/log" 2>&1; } 2> "$work/t" || { tail -5 "$work/log"; exit 1; }
  awk -v l="$label" '{ printf "%s %.1f %.1f\n", l, $1, $2 + $3 }' "$work/t" >> "$raw"
}
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
for round in $(seq "$rounds"); do
  for file in ${FILES:-scootbar/module scootctl/look scoot/args scootbg/cli scoot-greet/cli}; do
    for w in "$@"; do
      p=${file%/*} n=$(basename "$(dirname "$w")")/$(basename "$w"); cd "$w/$p"
      rm -rf "$work/home"; mkdir -p "$work/home"
      export HOME=$work/home BLOOD_DB=$work/home/db
      blood pkg fetch > /dev/null 2>&1
      cp "$w/$file.blood" "$work/kept"; at=$w/$file.blood
      if [ "${DO:-build}" = build ]; then
      one "$p build-clean $n" blood build --release -o "$work/out" .
      echo "const TIMED: u64 = $round" >> "$at"
      one "$p build-edit $n" blood build --release -o "$work/out" .
      cp "$work/kept" "$at"; at=
      fi
      [ "${DO:-test}" = test ] || continue
      rm -rf "$work/home/db" "$work/home/.cache/blood/v1/objs"
      one "$p test-clean $n" blood test . --timeout 30
    done
  done
done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
cut -d' ' -f1-3 "$raw" | sort -u | while read -r l; do
  for c in 4 5; do grep "^$l " "$raw" | cut -d' ' -f$c | sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; done | paste -sd' ' | sed "s|^|$l: |"
done
