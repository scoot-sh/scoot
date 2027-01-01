#!/usr/bin/env bash
# good-programs.sh OUT [NAME...]: builds every program of Blood as it is shipped, scootctl and the
# probes here into OUT, for red-test.sh; rust-now.sh makes Rust's. Not scootlock-check: beside it
# scootlock would ask this machine's PAM. TURN: a command that waits for a place on a busy machine.
# What Blood keeps goes when it ends.
set -uo pipefail
[ $# -gt 0 ] || { sed -n '2,5s/^# \{0,1\}//p' "$0" >&2; exit 2; }
mkdir -p "$1"; out=$(realpath "$1"); shift; cd "$(dirname "$0")" || exit 2
top=$(git rev-parse --show-toplevel 2> /dev/null || realpath ..); probes=$([ -d probes ] && echo probes || echo .)
shipped="scoot scootbar scootbg scootlaunch scootnotify scootlock scootgreet scoot-look scoot-globalshortcuts-portal"
[ $# -gt 0 ] || set -- $shipped scootctl notify-shapes hostile-probe $(cd $probes && for p in {*-probe,lock-check,lock-pixels}/package.blood; do dirname "$p"; done)
BLOOD_DB=$(mktemp -d "${WORK:-${TMPDIR:-/tmp}}/blood-good.XXXXXX"); export BLOOD_DB BLOOD_PROGRAMS=$out; trap 'rm -rf "$BLOOD_DB"' EXIT
bad=0
for name; do
  case " $shipped " in *" $name "*) how=("$top/scripts/blood-build" "$name") at=. ;; *)
    how=(blood build --release -o "$out/$name") at=$probes/$name; [ "$name" != hostile-probe ] || at=hostile/probe
    [ -d "$at" ] || at=$top/src/$name; [ ! -d "$at-main" ] || at=$at-main ;;
  esac
  if said=$(cd "$at" && ${TURN:-} "${how[@]}" 2>&1) && [ -x "$out/$name" ]; then echo "$name built"; else echo "FAILED $name"; tail -20 <<< "$said"; bad=1; fi
done
exit $bad
