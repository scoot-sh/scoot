#!/usr/bin/env bash
# pretended-test.sh [LOCKER...]: no script here sends a password to a locker, or starts a
# login screen, that could reach the real PAM. Lockers of our own making note how they are
# started: a refused one may be asked, and nothing else. LOCKER: must be refused as well. ASK: another pretended.sh.
set -u
cd "$(dirname "$0")" || exit 9
. ./fonts.sh
type -P python3 perl >/dev/null || { echo "needs python3 and perl: not run" >&2; exit 9; }
ask=${ASK:-./pretended.sh}; T=$(mktemp -d) || exit 9; TRUE=$(type -P true); trap 'rm -rf "$T"' EXIT; bad=0
ok() { if [ "$1" = "$2" ]; then echo "ok   $3"; else echo "BAD  $3: $1, not $2"; bad=1; fi; }
made() { printf '#!/bin/sh\necho "$*" >> %s\n%s\n' "$T/$1.asked" "$2" >"$T/$1"; chmod +x "$T/$1"; }
made real 'echo "scootlock: unexpected argument" >&2; exit 2'
made fails 'echo "pretended checker"; exit 1'
made more 'echo "no pretended checker"'
made silent 'exit 0'
made hangs 'exec sleep 30'
made good 'echo "pretended checker"'
for p in real fails more silent hangs none; do "$ask" "$T/$p" 2>/dev/null; ok $? 9 "refused: $p"; done
"$ask" "$T/good"; ok $? 0 "taken: good"
"$ask" "$T/good" "$T/real" 2>/dev/null; ok $? 9 "refused: one of two"
for p in "$@"; do "$ask" "$p" 2>/dev/null; ok $? 9 "refused: $p"; done

# Each script, with the one that is refused in every place where a locker goes.
export SCOOT="$TRUE" OUT=$T/out; R=$T/real G=$T/good
refuses() { : >"$T/real.asked"; timeout 60 "$@" >"$T/said" 2>&1; local code=$?; ok "$((code != 0)) $(grep -c 'could ask the real PAM' "$T/said")" "1 1" "$1 $2 stops"; ok "$(sort -u "$T/real.asked")" --pretended "and only asked it"; }
refuses bash lock/lock-scenes.sh "$R" "$T/d" basic
refuses bash lock/lock-parity.sh "$R" "$G" basic
refuses bash lock/lock-parity.sh "$G" "$R" basic
refuses bash lock/lock-hosts.sh "$R" "$TRUE" "$TRUE" basic
refuses bash lock/lock-auto.sh "$R" "$TRUE" "$TRUE"
refuses bash lock/lock-faults.sh "$R" "$TRUE"
refuses bash lock/lock-cost.sh "$R" 1
refuses bash lock/lock-try.sh "$R" "$T/d"
refuses bash lock/lock-nested.sh "$R" "$TRUE" "$TRUE"
refuses env LOCKER="$R" python3 lock/lock-in.py "$TRUE"
refuses python3 lock/font-bombs.py "$TRUE" "$R" "$TRUE"
# Whoever starts one of these scripts in a real session, or a new script, comes by `lock`.
refuses bash -c '. ./lock-session.sh; mine() { :; }; XDG_RUNTIME_DIR=$(dirname "$1"); lock "$1"' x "$R"

# A login screen asks whoever listens on GREETD_SOCK: only a greetd.pl in the folder of the session.
greets() { (. ./lock-session.sh; XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-ui-run.XXXX); WAYLAND_DISPLAY=wayland-1 SP=$$ GREETD_SOCK=$1; GREETD_SOCK=${GREETD_SOCK/RUN/$XDG_RUNTIME_DIR}
  perl -MIO::Socket::UNIX -e 'IO::Socket::UNIX->new(Local => $ARGV[0], Listen => 1) or die' "$XDG_RUNTIME_DIR/wayland-1"; : >"$XDG_RUNTIME_DIR/pam"
  local g=; case $2 in
    ours) perl lock/greetd.pl "$XDG_RUNTIME_DIR/g" "$XDG_RUNTIME_DIR/pam" "$XDG_RUNTIME_DIR/log" & g=$! ;;
    other) perl -MIO::Socket::UNIX -e 'my $l = IO::Socket::UNIX->new(Local => $ARGV[0], Listen => 1) or die; while (my $c = $l->accept) { sysread($c, my $x, 99); print $c "yes" }' "$XDG_RUNTIME_DIR/g" & g=$! ;;
  esac
  [ "$2" = none ] || until [ -S "$XDG_RUNTIME_DIR/g" ]; do sleep .02; done
  mine 2>/dev/null; echo "$? $(cat "$XDG_RUNTIME_DIR/log" 2>/dev/null)"; [ -z "$g" ] || kill "$g"; rm -rf "$XDG_RUNTIME_DIR"); }
ok "$(greets RUN/g ours)" "0 " "a login screen may ask a greetd.pl, whose notes stay empty"
ok "$(greets RUN/g none)" "0 " "or nobody yet"
ok "$(greets RUN/g other)" "1 " "not another one in the same place"
ok "$(greets /run/greetd.sock none)" "1 " "nor the machine's"
ok "$(greets RUN/../../run/greetd.sock none)" "1 " "by any way there"
exit $bad
