#!/usr/bin/env bash
# The global shortcuts portal of Blood against Rust's: the same apps call each,
# on a bus and with a scoot of its own.
# usage: portal.sh BLOOD RUST PROBE SCOOT [STORIES]
set -euo pipefail
blood=$(realpath "$1") rust=$(realpath "$2") probe=$(realpath "$3") scoot=$(realpath "$4") stories=${5:-6}
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$blood" "$rust" "$probe" "$scoot"; bad=0
dir=$(mktemp -d /tmp/blood-small-portal-XXXXXX)
end() { for p in $(jobs -rp); do kill "$p" 2>/dev/null || true; done; wait 2>/dev/null || true; rm -rf "$dir"; }
trap end EXIT
cd "$dir"

# What every call answers, a scoot that dies and comes back, and random days.
cat >fixed <<'END'
open	A
open	B
get	A	org.freedesktop.impl.portal.GlobalShortcuts	version
get	A	org.freedesktop.impl.portal.GlobalShortcuts	nothing
call	A	/org/freedesktop/portal/desktop	org.freedesktop.DBus.Peer	Ping
call	A	/org/freedesktop/portal/desktop	org.freedesktop.DBus.Peer	GetMachineId
call	A	/org/freedesktop/portal/desktop	org.freedesktop.DBus.Introspectable	Introspect
call	A	/org/freedesktop/portal/desktop	org.freedesktop.impl.portal.GlobalShortcuts	Nothing
call	A	/org/freedesktop/portal/desktop	org.freedesktop.impl.portal.GlobalShortcuts	CreateSession
call	A	/elsewhere	org.freedesktop.impl.portal.GlobalShortcuts	CreateSession
call	A	/s/1	org.freedesktop.impl.portal.Session	Close
wrong	A	x
list	A	/r/1	/s/1
create	A	/r/1	/s/1	org.a
create	A	/r/1	/s/1	org.a
create	A	/r/1	/s/1	org.other
create	A	/r/2	/s/bad!	org.a
create	A	/r/2	/s/2	bad app
create	A	/r/2	/s/2	
list	A	/r/1	/s/1
list	B	/r/1	/s/1
configure	A	/s/1
configure	B	/s/1
bind	A	/r/3	/s/1	talk	Push to talk	super+ctrl+t	mute	-	-
bind	B	/r/3	/s/1	talk	Push to talk	super+ctrl+t
bind	A	/r/3	/s/1	bad	-	not a key at all
bind	A	/r/3	/s/1	-	-	-	quo"te\	new é 	-
bind	A	/r/3	/s/1		x	-
list	A	/r/1	/s/1
create	B	/r/4	/s/b	org.b
bind	B	/r/4	/s/b	go	Go	-
scoot	{"type":"shortcut_bind","app_id":"org.a","shortcut_id":"talk","combo":"super+ctrl+t"}
list	A	/r/1	/s/1
scoot	{"type":"key","keys":"super+ctrl+t"}
scoot	{"type":"shortcut_bind","app_id":"org.a","shortcut_id":"talk","combo":null}
call	A	/r/3	org.freedesktop.impl.portal.Request	Close
call	A	/r/3	org.freedesktop.impl.portal.Request	Close
call	A	/s/1	org.freedesktop.impl.portal.Session	Close
list	A	/r/1	/s/1
create	A	/r/1	/s/3	org.a
list	A	/r/1	/s/3
quit	B
create	A	/r/1	/s/4	org.b
list	A	/r/1	/s/4
END
perl -e 'srand(5); for my $s (1 .. $ARGV[0]) { open(F, ">", "day$s"); my @on = ("A" .. "C"); print F "open\t$_\n" for @on;
  my @ids = ("x", "y", "z" x 120, "A-1.b", "_"); my @app = ("org.a", "org.b"); my %app; my %bound; my $last = 'x';
  for (1 .. 60) { my $w = $on[rand 3]; my $n = int rand 3; my $p = "/s/$w$n"; my $r = rand 10;
    if ($r < 3) { $app{$p} //= $app[rand 2]; print F "create\t$w\t/r/1\t$p\t$app{$p}\n" }
    # Rust forgets what a session bound before, and leaves behind what a bind
    # that fails had done; so each binds once, names of its own.
    elsif ($r < 6) { next if $bound{$p} || !$app{$p}; $bound{$p} = 1; $last = "$_$n${w}x"; print F "bind\t$w\t/r/1\t$p"; for my $i (0 .. $#ids) { print F "\t$_$n$w$ids[$i]\t", (rand 2 < 1 ? "-" : "about $i " . ("\xc3\xa9" x rand 700)), "\t", (rand 2 < 1 ? "-" : "super+ctrl+" . ("a" .. "z")[rand 26]) if rand 2 < 1 } print F "\n" }
    elsif ($r < 8) { print F "list\t$w\t/r/1\t$p\n" }
    elsif ($r < 9) { delete $app{$p}; delete $bound{$p}; print F "call\t$w\t$p\torg.freedesktop.impl.portal.Session\tClose\n" }
    else { my $a = $app[rand 2]; print F "scoot\t{\"type\":\"shortcut_bind\",\"app_id\":\"$a\",\"shortcut_id\":\"$last\",\"combo\":", (rand 2 < 1 ? "null" : "\"super+ctrl+k\""), "}\n" } } close F }' "$stories"

# News of a list is told once, and only when it is news: Rust says it again
# and again, and what it was in between, but not that it is empty.
news() { perl -ne 'if (/^>/) { flush(); print; next }
  if (/^signal \S+ ShortcutsChanged \S+ (\S+)/) { my $d = pack("H*", $1); my $n = unpack("V", $d); my $s = substr($d, 4, $n); $now{$s} = [$_, unpack("V", substr($d, ($n + 8) & ~3, 4))]; next }
  s/[0-9a-f]{32}$// if /ctivated osta/; # when it was pressed
  push @l, $_;
  sub flush { print sort @l; @l = (); for (sort keys %now) { my ($r, $size) = @{$now{$_}}; next if !$size; print $r if ($told{$_} // "") ne $r; $told{$_} = $r } %now = () }
  END { flush() }' "$1"; }

run() { # NAME BINARY STORY
    mkdir -p run-$1 && chmod 700 run-$1
    export XDG_RUNTIME_DIR=$dir/run-$1 XDG_CONFIG_HOME=$dir/run-$1 SCOOT_SOCKET=$dir/run-$1/scoot.sock DBUS_SESSION_BUS_ADDRESS=unix:path=$dir/run-$1/bus
    cat >run-$1/bus.conf <<CONF
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$dir/run-$1/bus</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
CONF
    dbus-daemon --nofork --config-file run-$1/bus.conf 2>>daemon.log & local bus=$!
    "$scoot" --headless --socket "$SCOOT_SOCKET" >>scoot.log 2>&1 & local comp=$!
    soon test -S run-$1/bus; soon test -S "$SCOOT_SOCKET"
    "$2" & local portal=$!
    sleep 0.4
    "$probe" $3 ${QUIET:-60} >$1.$3
    if [ $3 = fixed ]; then
        local ticks0=$(awk '{ print $14 + $15 }' /proc/$portal/stat)
        printf 'open\tA\ncreate\tA\t/r/1\t/s/1\torg.a\nbind\tA\t/r/1\t/s/1\tx\t-\t-\ntime\tA\t/s/1\nsleep\t300\n' >timing
        echo "$1: $("$probe" timing 2>&1 >/dev/null), $(($(awk '{ print $14 + $15 }' /proc/$portal/stat) - ticks0)) ticks for 2000; $(awk '/^Pss:|^Private_Dirty:/ { printf "%s %s kB ", $1, $2 }' /proc/$portal/smaps_rollup) $(ls /proc/$portal/task | wc -l) threads"
        # A second one, then a scoot that goes and comes back, then no bus.
        timeout 10 "$2" || echo "$1, with the name taken: exit $?"
        ( printf 'open\tA\ncreate\tA\t/r/1\t/s/1\torg.a\nbind\tA\t/r/1\t/s/1\tx\tAn x\t-\n'; printf 'sleep\t2500\nlist\tA\t/r/1\t/s/1\nsleep\t6000\nlist\tA\t/r/1\t/s/1\nscoot\t{"type":"shortcut_bind","app_id":"org.a","shortcut_id":"x","combo":"super+ctrl+t"}\nscoot\t{"type":"key","keys":"super+ctrl+t"}\n' ) >restart
        "$probe" restart 60 >$1.restart & local story=$!
        sleep 1.2; kill $comp; wait $comp 2>/dev/null || true
        sleep 4; "$scoot" --headless --socket "$SCOOT_SOCKET" >>scoot.log 2>&1 & comp=$!
        wait $story
        kill $bus; local code=0; gone $portal || code=$?
        echo "$1, with the bus gone: exit $code"
    fi
    kill $portal $comp $bus 2>/dev/null || true
    wait $portal $comp $bus 2>/dev/null || true
    rm -rf run-$1
}
held() { news $2 >a; news $3 >b; same "$1" a b; }
for s in fixed $(seq -f day%g 1 "$stories"); do
    run blood "$blood" $s; run rust "$rust" $s
    [ $s = fixed ] && { run again "$rust" $s >/dev/null; held "Rust and Rust, $s" again.$s rust.$s; }
    held "Blood and Rust, $s" blood.$s rust.$s
    [ $s = fixed ] && held "Blood and Rust, scoot started anew" blood.restart rust.restart
    [ $bad = 0 ] || exit 1
    [ $s != fixed ] || grep -q ^signal rust.fixed || { echo "Rust's never sent a signal: proves nothing"; exit 75; }
done
for w in blood rust; do DBUS_SESSION_BUS_ADDRESS=unix:path=/nowhere "${!w}" || echo "$w, no bus: exit $?"; DBUS_SESSION_BUS_ADDRESS=tcp:host=x "${!w}" || echo "$w, no Unix bus: exit $?"; done
echo "signals said: blood $(cat blood.* | grep -c ^signal), rust $(cat rust.* | grep -c ^signal)"
[ -n "${KEEP:-}" ] && cp blood.* rust.* "$KEEP"
exit $bad
