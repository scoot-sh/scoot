#!/usr/bin/env bash
# lock-faults.sh LOCKER BARE: what must hold when the password checker misbehaves,
# and what may never be seen of a password. For the Blood locker with either
# pretended checker (bench/probes/lock-probe, bench/probes/lock-check).
set -u
cd "$(dirname "$0")"; . ../lock-session.sh
there "$1" "${2:?the shipped locker, alone in a folder}"
P=$1; bad=0; pretended $P
ok() { if [ "$1" = "$2" ]; then echo "ok   $3"; else echo "BAD  $3: $1, not $2"; bad=1; fi; }
is() { locked | grep -o 'true\|false'; }
helper() { ps -o pid= --ppid $L | tr -d ' '; }
try() { m type "$1" > /dev/null; m key Return > /dev/null; }

session 1000 700 1; lock $P; until_locked; sleep .5
H=$(helper); ok "$(echo $H | wc -w)" 1 "one checker runs"
kill -9 $H; sleep .3; ok "$(is)" true "locked after the checker was killed"
kill -0 $L && ok "$(is)" true "the locker lives on"
try wrong; sleep .6; ok "$(is)" true "locked after a wrong password"
[ "$(helper)" != "$H" ] && [ -n "$(helper)" ]; ok $? 0 "a new checker runs"
# Asked, and killed before it can answer.
try slowly; sleep .3; kill -9 $(helper); sleep .3; ok "$(is)" true "locked when the checker dies with a yes on its way"
sleep 1.2; ok "$(is)" true "still locked after the time of that yes"
try dies; sleep .5; ok "$(is)" true "locked when the checker ends itself"
sleep 2.5; try right; ended > $XDG_RUNTIME_DIR/end; ok "$(cat $XDG_RUNTIME_DIR/end)" "exit 0" "the right password opens"; ok "$(is)" false "open"
close

session 1000 700 1; lock $P; until_locked; sleep .4
m type secretword > /dev/null; sleep .2
for p in $L $(helper); do
  cat /proc/$p/mem > /dev/null 2>&1; [ $? != 0 ]; ok $? 0 "no one of this user reads the memory of $(cat /proc/$p/comm)"
  ls /proc/$p/fd > /dev/null 2>&1; [ $? != 0 ]; ok $? 0 "nor its files"
done
m key Return > /dev/null; sleep .3
grep -c secretword $XDG_RUNTIME_DIR/lock.log $XDG_RUNTIME_DIR/scoot.log | grep -v ':0$'; ok $? 1 "no password in a log"
tr '\0' ' ' < /proc/$L/cmdline | grep -c secretword; ok $? 1 "nor on a command line"
# The locker is killed: the session stays shut, and its checker goes too.
H=$(helper); kill -9 $L; wait $L 2>/dev/null; sleep .4; ok "$(is)" true "locked after the locker was killed"
kill -0 $H 2>/dev/null; ok $? 1 "its checker is gone"
L=; close

# The shipped locker, without its checker beside it: never a lock that nothing
# could open.
B=${2:?the shipped locker, alone in a folder}; [ ! -e "$(dirname "$B")/scootlock-check" ] || { echo "its checker is there: not run"; exit 1; }
session 1000 700 1; mine || exit 9; $B --font $FONT > $XDG_RUNTIME_DIR/lock.log 2>&1 & L=$!; ended; ok "$(is)" false "without a checker nothing is locked"; cat $XDG_RUNTIME_DIR/lock.log; L=; close
exit $bad
