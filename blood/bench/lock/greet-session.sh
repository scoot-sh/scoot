#!/usr/bin/env bash
# greet-session.sh BLOOD RUST: `scootgreet session` of both, side by side, with a
# cage, a greetd and a journald that are made up. No screen is needed. Why a file is
# no TOML each says in the words of its own reader: that is not compared.
set -u; . "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$1" "$2"
blood=$(realpath $1); rust=$(realpath $2); here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d); cd $dir; trap 'rm -rf $dir' EXIT; failed=0
unset JOURNAL_STREAM WAYLAND_DISPLAY; export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$dir/no DBUS_SESSION_BUS_ADDRESS=unix:path=$dir/no
# A journald: each stream becomes one block of the file.
cat > journald.pl <<'END'
use IO::Socket::UNIX; use IO::Select; my $l = IO::Socket::UNIX->new(Local => $ARGV[0], Listen => 9); my $s = IO::Select->new($l); my (%d, %n); my $k = 0;
while (my @r = $s->can_read) { for my $c (@r) { if ($c == $l) { my $n = $l->accept; $s->add($n); $n{$n} = $k++; $d{$n} = ''; next }
  if (!sysread($c, my $x, 65536)) { open(my $o, '>', "$ARGV[1].$n{$c}"); print $o "-- stream\n$d{$c}"; close $o; $s->remove($c); close $c } else { $d{$c} .= $x } } }
END
# A cage: notes what it got, and does what the case says.
cat > cage <<'END'
#!/usr/bin/env bash
{ printf '%s|' "$@"; echo; echo "alive on $SCOOTGREET_ALIVE_FD is $(readlink /proc/$$/fd/$SCOOTGREET_ALIVE_FD | sed 's/[0-9]*//g')"; echo "stdin $(readlink /proc/$$/fd/0)"; held=(/proc/$$/fd/*); echo ${#held[@]}
  read -r a b c d e f < /proc/$$/stat; [ $a = $e ] && echo leads; [ "${JOURNAL_STREAM:-none}" = "$(stat -Lc %d:%i /proc/$$/fd/2)" ] && echo journal || echo "stream ${JOURNAL_STREAM:-none}"
  grep -h 'core file' /proc/$$/limits; pwd; } >> $CASE/cage.said
echo "cage is here" >&2; echo "<6>a line of news" >&2
sign() { printf "$1" >&$SCOOTGREET_ALIVE_FD; }
sleep 300 & echo $! > $CASE/left; echo $$ > $CASE/cage.pid
. $CASE/do
END
chmod +x cage; ln -s $(type -P true) true; ln -s nowhere dangling; mkdir folder; : > plain; echo '#!/no/such/shell' > nonsense; chmod +x nonsense
printf 'startup-timeout = 1\n' > one.toml; printf 'startup-timeout = 0\n' > zero.toml; printf 'a = \n' > bad.toml; head -c 70000 /dev/zero | tr '\0' '#' > big.toml; printf '\377' > odd.toml; mkfifo pipe.toml
gone() { for _ in $(seq 100); do kill -0 $1 2>/dev/null || return 0; grep -q ') Z' /proc/$1/stat 2>/dev/null && return 0; sleep .02; done; return 1; }
# one NAME DO ARGS...: plays the case with $bin; HOW changes the world around it.
one() {
  export CASE=$dir/$who/$1; mkdir -p $CASE; echo "$2" > $CASE/do; local name=$1; shift 2
  local env=(GREETD_SOCK=$CASE/greetd) J= G=
  [ "${HOW:-}" = nogreetd ] || { printf "${PAM:-}" > $CASE/pam; perl $here/greetd.pl $CASE/greetd $CASE/pam $CASE/asked & G=$!; until [ -S $CASE/greetd ]; do sleep .01; done; }
  [ "${HOW:-}" = nosock ] && env=(-u GREETD_SOCK)
  [ "${HOW:-}" = nojournal ] || { perl journald.pl $CASE/journal $CASE/journal.got & J=$!; until [ -S $CASE/journal ]; do sleep .01; done; }
  [ -z "${LOGGED:-}" ] || cp $LOGGED $CASE/log
  local me=$BASHPID; local t0=$(date +%s%N) c0=$(awk '{ print $16 + $17 }' /proc/$me/stat)
  timeout 40 env "${env[@]}" $bin session --cage ${CAGE:-$dir/cage} --greeter ${GREETER:-$dir/true} --config ${CONFIG:-$dir/no.toml} --log ${LOG:-$CASE/log} --journal $CASE/journal "$@" 2> $CASE/console; local code=$? c1=$(awk '{ print $16 + $17 }' /proc/$me/stat)
  { echo "== $name: $code after $(( ($(date +%s%N) - t0 + 400000000) / 1000000000 )) s"
    # A pipe that is closed is ready for ever: nobody may wait on it in a circle.
    [ $name != deaf ] || [ $((c1 - c0)) -lt 40 ] || echo "BUSY"
    if [ -f $CASE/left ]; then gone $(cat $CASE/left) && echo "nothing left" || { echo "LEFT BEHIND"; kill -9 $(cat $CASE/left); }; fi
    sleep .1; [ -z "$J" ] || { kill $J; wait $J 2>/dev/null; }; [ -z "$G" ] || { kill $G; wait $G 2>/dev/null; }
    for f in console asked cage.said log journal.got.0 journal.got.1 journal.got.2; do [ -f $CASE/$f ] && sed "s/^/$f: /" $CASE/$f; done; } 2>&1 | sed "s,$CASE,CASE,g; s,$dir,DIR,g; s/^log: 20[0-9T:-]*Z/log: DATE/; s/\(odd\|bad\)\.toml: .*; using/\1.toml: WHY; using/" > $CASE/all
}
all() {
  one accepted 'sign +; sign S; exit 0'
  one accepted-crash 'sign +S; kill -SEGV $$'
  one accepted-stays 'sign +; sign S; sleep 60'
  one closed 'sign +; exit 0'; one failed 'exit 3'; one crashed 'exit 134'; one killed 'kill -KILL $$'
  CONFIG=$dir/one.toml one dark 'sleep 60'
  CONFIG=$dir/one.toml one deaf 'kill $(cat $CASE/left); eval "exec $SCOOTGREET_ALIVE_FD>&-"; sleep 60'
  CONFIG=$dir/one.toml one flood 'while :; do printf "%04096d" 0; done >&$SCOOTGREET_ALIVE_FD & sleep 2; exit 7'
  CONFIG=$dir/one.toml one alone 'trap "" TERM HUP INT; sign +; sleep 2; exit 5'
  for c in zero bad big odd pipe; do CONFIG=$dir/$c.toml one config-$c 'exit 3'; done; CONFIG=$dir/folder one config-folder 'exit 3'
  CAGE=$dir/nothing one cage-none ''; CAGE=$dir/folder one cage-folder ''; CAGE=$dir/plain one cage-plain ''; CAGE=$dir/dangling one cage-link ''; GREETER=$dir/plain one greeter-plain ''; CAGE=$dir/nonsense one cage-nonsense ''
  HOW=nosock one no-socket ''; HOW=nogreetd one no-greetd 'sign S'; HOW=nojournal one no-journal 'exit 3'
  PAM='on\tcancel\thang\n' one greetd-silent 'sign S'; PAM='on\tcancel\tlong\n' one greetd-odd 'sign S'
  PAM='on\tcancel\t{"type":"error","error_type":"error","description":"no"}\n' one greetd-refuses 'sign S'
  one stranger '' --parent 1; one child 'exit 3' --parent 999999
  # A line has its level when stderr is the journal's stream, and only then.
  for s in journal other; do export CASE=$dir/$who/greet-$s; mkdir -p $CASE; : > $CASE/err; local id=$(stat -c %d:%i $CASE/err); [ $s = journal ] || id=1:1
    { JOURNAL_STREAM=$id WAYLAND_DISPLAY=$CASE/none timeout 9 $bin greet --config $dir/no.toml 2> $CASE/err; echo "exit $?"; cat $CASE/err; } | sed "s,$CASE,CASE,g; s,$dir,DIR,g" > $CASE/all; done
  seq 200 | sed 's/^/old line /' > $who.log; LOGGED=$dir/$who.log one log-long 'exit 3'
  { head -c 80000 /dev/zero | tr '\0' x; echo; seq 3; } > $who.log; LOGGED=$dir/$who.log one log-wide 'exit 3'
  ln -s $who.nowhere $who.link; LOG=$dir/$who.link one log-link 'exit 3'; [ ! -e $who.nowhere ] || echo "written through a link" >> $who/log-link/all; LOG=$dir/folder one log-folder 'exit 3'; LOG=$dir/pipe.toml one log-pipe 'exit 3'; LOG=$dir/none/x one log-nowhere 'exit 3'
}
for who in rust again blood; do bin=$rust; [ $who = blood ] && bin=$blood; ( all ) & done; wait
for who in rust again blood; do cat $(ls -d $who/*/all | sort) > $who.all; done
same() { if cmp -s $2 $3; then echo "same: $1"; else echo "DIFFERENT: $1"; diff $2 $3 | cut -c1-200 | head -${LINES_SHOWN:-40}; failed=1; fi; }
same "$(ls rust | wc -l) nights ($(wc -l < rust.all) lines), Rust and Rust" rust.all again.all
same "$(ls rust | wc -l) nights, Blood and Rust" rust.all blood.all
# What greetd does to a login screen it is done with: it ends the script it knows.
for who in rust blood; do bin=${!who}; for sig in TERM KILL; do export CASE=$dir/$who/end-$sig; mkdir -p $CASE; echo 'sign +; sleep 60' > $CASE/do
  bash -c 'GREETD_SOCK=$CASE/no '$bin' session --cage '$dir'/cage --greeter '$dir'/true --log $CASE/log --journal $CASE/no --config $CASE/no --parent $$ 2> $CASE/console; :' & S=$!
  for _ in $(seq 500); do [ -s $CASE/cage.pid ] && break; sleep .02; done; [ -s $CASE/cage.pid ] || { echo "$who: no cage"; cut -c1-300 $CASE/console; failed=1; continue; }; V=$(ps -o ppid= -p $(cat $CASE/cage.pid) | tr -d ' ')
  if [ $sig = TERM ]; then kill -TERM $S; else kill -KILL $V; fi
  gone $V && echo -n "$who: supervisor gone, " || { echo "$who: SUPERVISOR STAYS"; failed=1; }; gone $(cat $CASE/cage.pid) && echo "cage gone (by $sig)" || { echo "CAGE STAYS"; failed=1; kill -9 $(cat $CASE/cage.pid); }
  kill -9 $(cat $CASE/left) 2>/dev/null; wait $S 2>/dev/null; done; done
[ -z "${KEEP:-}" ] || cp *.all $KEEP
exit $failed
