#!/usr/bin/env bash
# lock-try.sh PROGRAM DIR: locks a private session, types, unlocks, and
# leaves the pictures in DIR.
set -u
. "$(dirname "$0")/../lock-session.sh"
P=$1; D=$2; there "$P"; pretended "$P"; mkdir -p $D; said=()
how() { said+=("$(locked)"); echo "${said[-1]}"; }
session 1280 800 1
lock $P; until_locked || echo "never locked"
sleep .5; how; shot $D/idle.png
m type wrong > /dev/null; sleep .3; shot $D/typed.png
m key Return > /dev/null; sleep .5; how; shot $D/failed.png
m type right > /dev/null; m key Return > /dev/null
ended; how
cat $XDG_RUNTIME_DIR/lock.log
close
[[ "${said[*]}" == *true*true*false* ]] || { echo "not locked, locked, open: ${said[*]}"; exit 1; }
. "$(dirname "$0")/../verdict.sh"; seen $D/{idle,typed,failed}.png
