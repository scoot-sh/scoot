#!/usr/bin/env bash
# lock-auto.sh LOCKER RUST_SCOOT BLOOD_SCOOT: what the compositor itself does
# about locking: after idle time, before the last light goes out, by key, and
# again over a locker that died; which bindings work behind the lock. The two
# must say the same.
cd "$(dirname "$0")"
. ../lock-session.sh; there "$1" "$2" "$3"; pretended "$1"
P=$1; W=$(mktemp -d /tmp/blood-session-auto.XXXX)
play() {
  . ../lock-session.sh
  # session() empties the config: this one is put there and reloaded.
  session 800 600 1
  T=$XDG_RUNTIME_DIR
  cat > $XDG_CONFIG_HOME/scoot/config.toml <<EOF
[lock]
command = ["$P", "--font", "$FONT"]
idle_timeout = 2
[binds]
"super+l" = "lock"
"super+a" = { action = "spawn touch $T/always", allow_when_locked = true }
"super+b" = "spawn touch $T/open"
EOF
  mark() { printf '%s: %s' "$1" "$(locked)"; ls $T | grep -E '^(always|open)$' | tr '\n' ' '; rm -f $T/always $T/open; m outputs | tr -d ' \n' | grep -o '"powered":[a-z]*'; }
  open() { sleep .7; m key Escape > /dev/null; m type right > /dev/null; m key Return > /dev/null; for _ in $(seq 100); do locked | grep -q false && break; sleep .02; done; mark open; }
  both() { m key super+a > /dev/null; m key super+b > /dev/null; sleep .3; mark "$1"; }
  a=$(date +%s%N); m reload | tr -d ' \n'; echo; until_locked; b=$(date +%s%N); echo "idle after $(((b - a + 250000000) / 500000000)) half seconds"
  both locked; open; both unlocked
  m output-power 1 off | tr -d ' \n'
  # It is dark only when it is locked: so the dark first, then the lock.
  for _ in $(seq 100); do m outputs | tr -d ' \n' | grep -q '"powered":false' && break; sleep .02; done; mark "off at once"; until_locked; sleep .3; mark dark; m output-power 1 on > /dev/null; mark light; open
  m key super+l > /dev/null; until_locked; mark key
  pkill -9 -P $SP; sleep .3; mark dead; both "nobody there"; m action focus-column left 2>&1; m key super+l > /dev/null; sleep 1; mark again; open
  m action lock > /dev/null; until_locked; mark asked; open
  kill $SP; wait $SP 2>/dev/null; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME
}
for one in rust:$2 again:$2 blood:$3; do (SCOOT=${one#*:} play > $W/${one%%:*} 2>&1) & done; wait
cat $W/rust; bad=0
grep -q '"locked":true' $W/rust || { echo "nothing was ever locked: proves nothing"; bad=1; }
for o in again blood; do diff $W/rust $W/$o > $W/d && echo "$o: same" || { echo "$o: DIFFERENT"; cat $W/d; bad=1; }; done
rm -rf $W; exit $bad
