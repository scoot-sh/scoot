#!/usr/bin/env bash
# What a bar costs to build and test: from nothing and after an edit of
# scootbar/msg.blood, for each workspace named, in turns. Wall and processor
# seconds, then the medians. Every round has a HOME of its own.
# usage: words-build.sh ROUNDS WORKSPACE...   (copies: a line is added to msg.blood)
set -eu
rounds=$1; shift
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
TIMEFORMAT='%R %U %S'
one() { # LABEL COMMAND...
  local label=$1; shift
  { time timeout 900 "$@" > "$work/log" 2>&1; } 2> "$work/t" || { tail -5 "$work/log"; exit 1; }
  awk -v l="$label" '{ printf "%s %.1f %.1f\n", l, $1, $2 + $3 }' "$work/t" | tee -a "$work/all"
}
edited() { sed -i '/^const TIMED/d' "$1/scootbar/msg.blood"; [ "$2" = 0 ] || echo "const TIMED: u64 = $2" >> "$1/scootbar/msg.blood"; }
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
for round in $(seq "$rounds"); do
  for w in "$@"; do
    n=$(basename "$w"); cd "$w/scootbar"
    for what in release test; do
      case $what in release) run=(blood build --release -o="$work/out" .) ;; test) run=(blood test . --timeout 30) ;; esac
      rm -rf "$work/home"; mkdir -p "$work/home"
      export HOME=$work/home BLOOD_DB=$work/home/db
      blood pkg fetch > /dev/null 2>&1
      one "$n-$what-clean" "${run[@]}"
      edited "$w" "$round"
      one "$n-$what-edit" "${run[@]}"
      edited "$w" 0
    done
  done
done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
for l in $(cut -d' ' -f1 "$work/all" | sort -u); do
  for c in 2 3; do grep "^$l " "$work/all" | cut -d' ' -f$c | sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; done | paste -sd' ' | sed "s/^/median $l wall, cpu: /"
done
