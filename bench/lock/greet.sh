#!/usr/bin/env bash
# The greeter of Blood against Rust's: what it reads out of files, and whole
# logins with a pretended greetd (greetd.pl). Never near a real one.
# usage: greet.sh BLOOD BLOOD_PROBE RUST [LOGINS]
# RUST has greet-probe-rust/probe.rs in it.
set -euo pipefail
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$1" "$2" "$3"; bad=0
blood=$(realpath "$1") probe=$(realpath "$2") rust=$(realpath "$3") logins=${4:-120}
here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d /tmp/blood-small-greet-XXXXXX)
end() { for p in $(jobs -rp); do kill "$p" 2>/dev/null || true; done; wait 2>/dev/null || true; [ -n "${KEEP:-}" ] || rm -rf "$dir"; }
trap end EXIT
cd "$dir"
unset GREETD_SOCK

# Files, spoiled in all ways.
perl - "$here/../../src/scoot-greet/lockout_words.blood" <<'END'
srand(11); my $u = "\\" . "u"; my %seed = (
  frame => ['{"type":"success"}', '{"type":"error","error_type":"auth_error","description":"pam"}', "{\"type\":\"error\",\"error_type\":\"error\",\"description\":\"a@{[$u]}00e9@{[$u]}d83d@{[$u]}de00\\n\"}",
    map({ "{\"type\":\"auth_message\",\"auth_message_type\":\"$_\",\"auth_message\":\"Pass \\\"x\\\"\"}" } qw(visible secret info error other)), '{"a":[1,-2.5e3,{"b":null}],"type":"success","n":true}'],
  passwd => ["root:x:0:0:root:/root:/bin/bash\nann:x:1000:100:Ann Lee,Room 4,,:/srv/ann:/bin/bash\nbob:x:1001:100::/srv/bob:\n+nis:x:1004:1::/:\n", "eve:x:70000:1:\xc3\x89ve:/:/usr/sbin/nologin\ncyd:x:6:1:C:/:/bin/zsh\r\n#x\ndup:x:9:1:a:/:/bin/sh\ndup:x:9:1:b:/:/bin/sh"],
  defs => ["UID_MIN 1000\nUID_MAX 60000\n", "#UID_MIN 4\nUID_MIN\t0x7f\n  UID_MAX 0777 y\n", "UID_MAX 4294967295\nUID_MIN 0"],
  state => ["# x\nlast-user ann\nlast-session sway\nsession ann a\nsession bob b.c\n", join('', map { "session user$_ s$_\n" } 1 .. 40), "last-user bob\nsession ann gone\nsession ann x"],
  text => ["Password: ", "The account is locked due to 3 failed logins.", "(10 minutes left to unlock)", "\xe2\x80\xaeabc\xe2\x80\x8b", "a\x1b[31m b\xc3\xa9", "x" x 510, "Place your finger"]);
open(my $w, $ARGV[0]); while (<$w>) { chomp; next if !/%|\xc3|\xe/ || length > 300; my $t = $_; $t =~ s/%[a-z]/7/g; push @{$seed{text}}, $t, uc $t }
my @odd = ("\0", "\xff", "\xc3", "\xa9", "\n", "\r", "\t", " ", ":", ",", "\"", "\\", $u . "0000", $u . "d800", "{", "}", "[", "]", "-", "+", ".", "0", "9" x 12, "0x", "#", "x" x 300, "last-user ", "session ", "UID_MIN ", "\xe2\x80\x8b", "\xc2\xa0", "\xc2\x85", "\x0b", "\x0c", ":::::", "null", "1e999");
for my $k (sort keys %seed) { open(my $o, '>', "files.$k"); my @s = @{$seed{$k}};
  for my $i (0 .. 19999) { my $d = $s[$i % @s]; if ($i >= @s) { for (0 .. rand 4) { my $at = int rand(1 + length $d); substr($d, $at, int rand 4) = $odd[rand @odd] } $d = substr($d, 0, rand length $d) if $i % 13 == 0 }
    print $o pack('V', length $d), $d } }
END
for k in frame passwd defs state text; do
    "$probe" $k files.$k >$k.blood; "$rust" probe $k files.$k >$k.rust
    same "20000 of $k ($(sort -u $k.rust | wc -l) answers)" $k.blood $k.rust
done

# The rest takes longer, and is for one that reads files as it must.
[ $bad = 0 ] || exit 1

# Whole machines: people, sessions, memory and settings.
perl - <<'END'
srand(12); sub put { my ($p, $t) = @_; (my $d = $p) =~ s,/[^/]*$,,; system("mkdir", "-p", $d); open(my $f, '>', $p); print $f $t }
my @ids = qw(scoot sway gnome a.b x_1); my @exec = ("sway", "sway --unsupported", "a \"b c\"", "x %f", "100%%", "", "a\\\\\\\\b", "a\\nb", "y" x 1021);
for my $m (1 .. 150) { my $r = "machine$m";
  put("$r/etc/passwd", join('', map { rand() < .6 ? "$_:x:" . (990 + int rand 40) . ":1:$_ Name,x:/:" . ("/bin/sh", "", "/sbin/nologin")[rand 3] . "\n" : '' } qw(ann bob eve cyd)));
  put("$r/etc/login.defs", "UID_MIN " . (995 + int rand 9) . "\n") if rand() < .5;
  for my $d (qw(a b)) { for my $id (@ids) { next if rand() < ($m % 9 ? .7 : 1);
    put("$r/$d/wayland-sessions/$id.desktop", "[Desktop Entry]\n" . (rand() < .8 ? "Name=$id of $d\n" : '') . (rand() < .3 ? "Name[de]=Das $id\n" : '') . (rand() < .1 ? "Hidden=true\n" : '') . (rand() < .1 ? "NoDisplay=true\n" : '')
      . (rand() < .2 ? "TryExec=" . ("bash", "/nowhere/x", "nope")[rand 3] . "\n" : '') . (rand() < .4 ? "DesktopNames=" . ("X;Y;", "a:b", "", "Z")[rand 4] . "\n" : '') . (rand() < .95 ? "Exec=" . $exec[rand() < .6 ? rand 3 : rand @exec] . "\n" : '')) } }
  put("$r/state", (rand() < .6 ? "last-user " . (qw(ann bob gone))[rand 3] . "\n" : '') . (rand() < .5 ? "last-session " . $ids[rand 5] . "\n" : '') . join('', map { rand() < .5 ? "session $_ $ids[rand 5]\n" : '' } qw(ann bob eve)) . (rand() < .1 ? "junk\n" : '')) if rand() < .8;
  my @set = ('output = "DP-1"', 'output = 3', 'session = "sway"', 'session = "../x"', 'session = "nope"', 'fallback-session = " run me "', 'fallback-session = ""', 'text-scale = 1.5', 'text-scale = 9', 'user-list = false', 'user-list = "no"', 'startup-timeout = 30');
  my @tab = ("[wallpaper]\nimage = \"/a/b\"", "[wallpaper]\nimage = \"x\"", "[screen-reader]\nstart = true\ncommand = [\"espeak\", \"-x\"]", "[screen-reader]\nstart = 1", "[power]\nreboot-command = []");
  my %k; put("$r/greet.toml", join('', map { my ($k) = /^(\S+)/; rand() < .25 && !$k{$k}++ ? "$_\n" : '' } @set) . join('', map { my ($k) = /^(\S+)/; rand() < .3 && !$k{$k}++ ? "$_\n" : '' } @tab) . ($m % 40 ? '' : "a = \n")) if rand() < .9 }
END
for m in machine*; do for l in C de_DE.UTF-8; do echo "$m $l"; LANG=$l "$probe" lists "$dir/$m"; done; done >lists.blood
for m in machine*; do for l in C de_DE.UTF-8; do echo "$m $l"; LANG=$l "$rust" probe lists "$dir/$m"; done; done >lists.rust
same "150 machines, in two languages" lists.blood lists.rust

# The command line, and what is no login at all.
mkdir -p data/wayland-sessions
printf '[Desktop Entry]\nName=Scoot\nExec=scoot --session "a b"\nDesktopNames=scoot;wlroots;\n' >data/wayland-sessions/scoot.desktop
printf '[Desktop Entry]\nName=Bad\nExec=x %%U\n' >data/wayland-sessions/bad.desktop
export XDG_DATA_DIRS=$dir/data
cat >lines <<'END'
--help
-h
-V
--version

bogus
login
login --help
login --user
login --user=
login --user ann --user bob
login --user ann --max-attempts 0
login --user ann --max-attempts 101
login --user ann --max-attempts x
login --user ann --answers-fd 1
login --user ann --answers-fd 99
login --user ann --answers-fd x
login --user ann --password=hush
login --user ann --pin 1234
login --user ann --what
login --user ann hush
login --user ann --session ../x
login --user ann --session nope
login --user ann --session bad
login --user ann --answers-fd 7
login --user ann --answers-fd 8
login --user ann --answers-fd 9
login --user ann
END
for w in blood rust; do while read -r line; do echo "> $line"; "${!w}" $line </dev/null 7</ 8>/dev/null 9</dev/null 2>&1 && echo "exit 0" || echo "exit $?"
    done <lines >cli.$w; "${!w}" login --user $'an\xff' >>cli.$w 2>&1 || echo "exit $?" >>cli.$w; GREETD_SOCK=$dir/nowhere "${!w}" login --user ann </dev/null >>cli.$w 2>&1 || echo "exit $?" >>cli.$w; done
# A build says its own version (label.sh).
sed -i "s/^scootgreet [0-9].*/scootgreet VERSION/" cli.blood cli.rust
same "$(wc -l <lines) command lines" cli.blood cli.rust

# Logins. A story is PAM's script, what is on stdin, and how it is called.
perl - "$logins" <<'END'
srand(13); my $u = "\\" . "u"; my $p = "secret\tPassword:\thush-1\n"; my @fixed = (
  [$p, "hush-1\n"], ["", ""], [$p, "hush-1"], [$p, "no\nhush-1\n"], [$p, "no\nno\nno\nhush-1\n"], [$p, ""], ["deny\n", "x\n"],
  ["info\tSwipe@{[$u]}202e\nvisible\tCode\t@{[$u]}00e9\\\"\\\\\nerror\tHm\nsecret\tP\t\n", "\xc3\xa9\"\\\n\n"], ["info\tx\n" x 101, ""],
  ["break\tno\\nway\n", ""], ["hang\n", ""], [$p . "hang\n", "hush-1\n"], ["error\tThe account is locked due to 3 failed logins.\nsecret\tP\tx\n", "x\n"], ["on\tstart\thang\n", ""], ["on\tstart\tlong\n", ""],
  ["on\tstart\t{\"type\":\"error\",\"error_type\":\"error\",\"description\":\"no\"}\n", ""], ["on\tcancel\thang\n", ""], ["on\tcancel\t{\"type\":\"auth_message\",\"auth_message_type\":\"secret\",\"auth_message\":\"?\"}\n", ""],
  ["raw\t{\"type\":\"auth_message\",\"auth_message_type\":\"dance\",\"auth_message\":\"?\"}\n", ""], ["raw\tlong\n", ""], ["raw\t{\"type\":\"other\"}\n", ""], [$p, "a\0b\nhush-1\n"], [$p, "\xff\nhush-1\n"],
  [$p, "x" x 1025 . "\nhush-1\n"], ["secret\tP\t" . "x" x 1024 . "\n", "x" x 1024 . "\r\n"], ["secret\tP\t" . "@{[$u]}0001" x 1024 . "\n", "\1" x 1024 . "\n"], ["raw\tnot json\n", ""]);
mkdir "story"; for my $i (0 .. $ARGV[0] - 1) { my ($pam, $in) = @{$fixed[$i] // ['', '']}; my $args = '';
  if (!$fixed[$i]) { my @say; for my $t (0 .. rand 3) { $pam .= "try\n" if $t; for (0 .. rand 3) { my $r = rand 12;
        if ($r < 5) { my $a = "hush-" . int rand 1000; $pam .= (rand() < .7 ? "secret" : "visible") . "\tAsk $_:\t$a\n"; push @say, rand() < .75 ? $a : rand() < .5 ? "wrong-$a" : ("a\0", "\xfe", "x" x 1030, "")[rand 4] }
        elsif ($r < 7) { $pam .= "info\tDo $_\n" } elsif ($r < 8) { $pam .= "error\tBad $_\n" } elsif ($r < 9.5) { $pam .= "deny\n" } elsif ($r < 10) { $pam .= "break\todd\n" } elsif ($r < 10.4) { $pam .= "hang\n" } elsif ($r < 11.5) { $pam .= "pause\t120\n" } else { $pam .= "raw\t{}\n" } } }
    pop @say if rand() < .2; $in = join('', map { "$_\n" } @say); $args = " --max-attempts " . (1 + int rand 3) if rand() < .5; $pam .= "on\tcancel\thang\n" if rand() < .04; $pam .= "on\tstart\thang\n" if rand() < .06 }
  my $n = sprintf "story/%04d", $i; mkdir $n; for (["pam", $pam], ["in", $in], ["args", "login --user u$i$args"]) { open(my $f, '>', "$n/$_->[0]"); print $f $_->[1] } }
END
one() { # STORY NAME BINARY
    cd "$dir/$1"
    perl "$here/greetd.pl" "$PWD/$2.sock" pam $2.asked & local greetd=$! code=0
    until [ -S $2.sock ]; do sleep 0.02; done
    # Every third gets its answers late, through a pipe; and not when a wait is over.
    if [ $((10#${1##*/} % 3)) = 2 ]; then (sleep 0.6; cat in) | GREETD_SOCK=$PWD/$2.sock timeout 60 "$3" $(cat args) 2>$2.said || code=$?
    else GREETD_SOCK=$PWD/$2.sock timeout 60 "$3" $(cat args) <in 2>$2.said || code=$?; fi
    sleep 0.05
    kill $greetd; wait $greetd 2>/dev/null || true
    { echo "== $1"; cat $2.asked; sed "s,$2\.sock,sock,g" $2.said; echo "exit $code"; } >$2.all
}
export dir here; export -f one
for w in blood rust again; do b=$rust; [ $w = blood ] && b=$blood; ls -d story/* | xargs -P ${AT_ONCE:-6} -I{} bash -c 'one "$@"' _ {} $w "$b"; cat story/*/$w.all >logins.$w; done
same "$logins logins, Rust and Rust" logins.again logins.rust
# Rust says where in a frame it lost its way.
sed -i "s/\(sent a malformed frame\):.*/\1/" logins.rust
same "$logins logins, Blood and Rust" logins.blood logins.rust
# What follows waits for logins that go well.
[ $bad = 0 ] || exit 1
for w in blood rust; do
    echo "$w: $(grep ^exit logins.$w | sort | uniq -c | awk '{ printf "%s exits of %s, ", $1, $3 }')$(tail -qn1 story/*/$w.asked | grep -c ' 1 due' || true) sessions, $(tail -qn1 story/*/$w.asked | grep -cE '[2-9] due' || true) twice, $(tail -qn1 story/*/$w.asked | grep -c 'setting up' || true) left half made, $(cat story/*/$w.said | grep -c hush- || true) answers in its log"
done

# What is left in memory, as root of a namespace of our own would see it: once
# greetd has the answer and thinks, and while the greeter waits after a refusal.
cat >look.pl <<'END'
my ($pid, @what) = @ARGV; my ($n, $size) = (0, 0); my %in; open(my $m, '<', "/proc/$pid/maps") or die "maps: $!"; open(my $d, '<:raw', "/proc/$pid/mem") or die "mem: $!";
while (<$m>) { my ($a, $b, $r, $name) = /^(\w+)-(\w+) (\S+) \S+ \S+ \S+\s*(.*)/; next if $r !~ /^r/ || $name =~ /vvar|vsyscall/; my $len = hex($b) - hex($a); sysseek($d, hex $a, 0) or next; my $x = ''; while (length $x < $len) { my $g = sysread($d, $x, $len - length $x, length $x); last if !$g } $size += length $x;
  for my $w (@what) { my $at = 0; while (($at = index($x, $w, $at)) >= 0) { $n++; $in{$name || 'unnamed'}++; $at++ } } }
printf "%d copies in %d kB%s\n", $n, $size / 1024, join('', map { " $_" } sort keys %in);
END
cat >inside.sh <<'END'
. "$here/../verdict.sh"; cancelled() { [ "$(grep -c cancel "$1")" = 2 ]; }
cd "$dir"; mkdir -p mem; printf 'secret\tP\tmy-hush-4711\nhold\n' >mem/hold; printf 'secret\tP\tmy-hush-4712\n' >mem/wrong; printf 'my-hush-4711\n' >mem/hold.in; printf 'my-hush-4711\nx\n' >mem/wrong.in
for w in blood rust; do b=$rust; [ $w = blood ] && b=$blood
  for s in hold wrong; do
    perl "$here/greetd.pl" $dir/mem/$w.$s.sock mem/$s mem/$w.$s.log & g=$!; until [ -S mem/$w.$s.sock ]; do sleep 0.02; done
    GREETD_SOCK=$dir/mem/$w.$s.sock $b login --user ann <mem/$s.in 2>/dev/null & p=$!
    if [ $s = hold ]; then soon grep -qs hold mem/$w.$s.log; else soon cancelled mem/$w.$s.log; fi
    sleep 0.2
    echo "$w, $s: $(perl look.pl $p my-hush- hush-47); greetd's own: $(perl look.pl $g my-hush-)"
    [ $s = hold ] && echo "$w: $(awk '/^Pss:|^Private_Dirty:/ { printf "%s %s kB ", $1, $2 }' /proc/$p/smaps_rollup)$(ls /proc/$p/task | wc -l) threads, locked $(awk '/^VmLck/ { print $2 }' /proc/$p/status) kB"
    kill $p $g; wait $p $g 2>/dev/null
  done
done
exit 0
END
export blood rust; unshare -Ur bash inside.sh || bad=1
# The same without being root: nobody may look.
printf 'secret\tP\tx\nhold\n' >hold; printf 'x\n' >hold.in
for w in blood rust; do perl "$here/greetd.pl" $dir/$w.sock hold $w.log & g=$!; until [ -S $w.sock ]; do sleep 0.02; done
    GREETD_SOCK=$dir/$w.sock "${!w}" login --user ann <hold.in 2>/dev/null & p=$!; sleep 0.5
    echo "$w, looked into by its own user: $(cat /proc/$p/maps 2>&1 >/dev/null | sed 's/.*: //')"; kill $p $g; wait $p $g 2>/dev/null || true; done

# What a login costs.
printf 'secret\tP\thush\n' >quick; printf 'hush\n' >quick.in
perl "$here/greetd.pl" $dir/quick.sock quick quick.log & until [ -S quick.sock ]; do sleep 0.02; done
export GREETD_SOCK=$dir/quick.sock
for w in blood rust blood rust; do b=${!w}; TIMEFORMAT="$w: 200 logins in %R s, %U s user, %S s system"; time for i in $(seq 200); do "$b" login --user ann <quick.in 2>/dev/null; done; done
exit $bad
