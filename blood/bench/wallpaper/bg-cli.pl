#!/usr/bin/env perl
# Gives the Rust scootbg and the Blood one the same command lines, by hand and
# at random, and compares what each prints, its exit status and the request it
# sends to a daemon that is played here. Usage: bg-cli.pl RUST BLOOD [RANDOM] [SEED]
# The wording of a JSON parser's own errors is not compared.
use strict; use warnings;
use IO::Socket::UNIX; use File::Temp 'tempdir';
my ($rust, $blood, $random, $seed) = @ARGV; $random //= 500; srand($seed //= 1);
my $dir = tempdir('/tmp/blood-bg-cli.XXXXXX', CLEANUP => 1);
mkdir "$dir/$_" for qw(run pics pics/sub); chdir "$dir/pics";
open my $f, '>', 'a.png'; close $f;
my $path = "$dir/run/scootbg-wayland-5.sock"; my $log = "$dir/asked";
my $server = IO::Socket::UNIX->new(Local => $path, Listen => 8) or die $!;
my $daemon = fork // die;
if (!$daemon) {
    $SIG{PIPE} = 'IGNORE';
    while (my $c = $server->accept) {
        my $line = <$c>; next unless defined $line;
        open my $o, '>>', $log; print $o $line; close $o;
        print $c $line =~ /"type":"version"/ ? qq({"type":"version","version":"9","protocol":1}\n) : $line =~ /oops/ ? qq({"type":"error","message":"no \\"oops\\""}\n) : qq({"type":"ok"}\n);
        close $c;
    }
    exit;
}
my %env = (PATH => $ENV{PATH}, HOME => "$dir/home", XDG_RUNTIME_DIR => "$dir/run", WAYLAND_DISPLAY => 'wayland-5');
sub run {
    my ($bin, $more, @args) = @_;
    unlink $log;
    pipe my $r, my $w; my $err = "$dir/err";
    my $pid = fork // die;
    if (!$pid) {
        %ENV = (%env, %$more); delete $ENV{$_} for grep { !defined $ENV{$_} } keys %ENV;
        open STDOUT, '>&', $w; open STDERR, '>', $err; exec { $bin } 'scootbg', @args; exit 99;
    }
    # Only what ends is asked here.
    my $late = 0; local $SIG{ALRM} = sub { $late = 1; kill 'KILL', $pid }; alarm 10;
    close $w; local $/; my $out = <$r> // ''; waitpid $pid, 0; my $code = $?; alarm 0;
    if ($late) { print "BAD: $bin does not end when it is asked: @args\n"; kill 'TERM', $daemon; chdir '/'; exit 1 }
    open my $e, '<', $err; my $told = <$e> // ''; my $asked = ''; if (open my $l, '<', $log) { $asked = <$l> // '' } unlink $err;
    $told =~ s/ \(os error \d+\)//g; $told =~ s/(invalid \[wallpaper\] section|apply-config: ).*( \(try)/$1...$2/s;
    if (@args && $args[0] =~ /version|-V/i) { $out =~ s/scootbg \S+/scootbg V/ }
    return ($code, $out, $told, $asked);
}
my ($same, $differ, $good) = (0, 0, 0);
sub compare {
    my ($env, @args) = @_;
    my @a = run($rust, $env, @args); my @b = run($blood, $env, @args);
    $good++ if $a[0] == 0;
    my @names = qw(status stdout stderr request);
    my @bad = grep { $a[$_] ne $b[$_] } 0 .. 3;
    if (!@bad) { $same++; return }
    $differ++;
    if ($differ > 200) { print "200 differ: that is enough\n"; kill 'TERM', $daemon; chdir '/'; exit 1 }
    return if $differ > ($ENV{SHOW} // 12);
    print "DIFFER ", join(' ', map { "'" . s/'/'\\''/gr . "'" } @args), "\n";
    for (@bad) {
        my $i = 0; $i++ while $i < length($a[$_]) && substr($a[$_], $i, 1) eq substr($b[$_], $i, 1); $i = $i > 60 ? $i - 60 : 0;
        print "  $names[$_] from $i\n    a: ", substr($a[$_], $i, 200), "\n    b: ", substr($b[$_], $i, 200), "\n";
    }
}
my @cmds = qw(daemon set clear query version kill apply-config check-image sample-image);
compare({}, @$_) for [], ['--help'], ['-h'], ['help'], ['--version'], ['-V'], ['--help', '--json'], ['--help', 'x'], ['help', '--json'], ['help', '--json', 'x'], ['help', 'help'], ['help', 'nope'], ['help', 'dameon'], ['-V', 'x'], ['-V', '--help'], ['qurey'], ['\xff'], ['help', '\xff'], [''], ['--json'];
for my $c (@cmds) {
    compare({}, @$_) for [$c, '--help'], [$c, '-h'], [$c, 'help'], ['help', $c], [$c, '--help', '--json'], [$c, '--help', 'x'], ['help', $c, 'x'], [$c, '--help', '--json', 'x'], [$c, '--profle=x', 'q'], [$c, '\xff', '-'], [$c, '-\xff'];
}
for my $c (qw(query version kill)) { compare({}, $c); compare({}, $c, 'x'); compare({}, $c, '--output', 'x') }
for my $e ({ XDG_RUNTIME_DIR => undef }, { XDG_RUNTIME_DIR => '' }, { XDG_RUNTIME_DIR => 'rel' }, { XDG_RUNTIME_DIR => '/nope' }, { WAYLAND_DISPLAY => undef }, { WAYLAND_DISPLAY => '/x/' }, { WAYLAND_DISPLAY => '/a/wayland-5' }, { WAYLAND_DISPLAY => 'a b' }, { XDG_RUNTIME_DIR => '/' . 'r' x 120 }) { compare($e, @$_) for ['query'], ['set', '#102030'], ['kill'] }
my @targets = ('#1e1e2e', '#1E1E2E', '#12345', '#zzzzzz', '#', 'a.png', './a.png', '../pics//./a.png', 'sub', 'sub/', '.', '/', '//x/y', '///x', 'gone.jpg', 'http://h/x.png', 'https://h/' . 'y' x 5000, 'http://', '', 'oops', "\xe9.png", 'caf\xc3\xa9.png', 'tab\there', 'x/..', '/dev/null', 'sub/.', 'a.png/', '"q\\');
my %values = (
    '--output' => ['DP-1', '', "a b\"c", 'oops'], '--workspace' => ['1', '', 'x' x 256, 'x' x 257, "w\n"],
    '--mode' => [qw(fill fit stretch center tile Fill), ''], '--fill' => ['#ffffff', 'red', '#12', '#abCDef'],
    '--filter' => [qw(lanczos3 catmull-rom bilinear nearest cubic)], '--sha256' => ['ab' x 32, 'AB' x 32, 'x' x 64, '1'],
    '--every' => ['30m', '1m', '59s', '60s', '90s', '7d', '8d', '168h', '169h', '5', 'm', '1w', '', '0s', '99999999999999999999s', '9999999999999999999d', "3\xc3\xa9"],
    '--transition' => [qw(none fade wipe grow bloom curtain dawn dusk spin)], '--duration-ms' => [qw(0 1 500 60000 60001 -1 1.5 007), '99999999999', '+5'],
    '--easing' => [qw(linear ease-in ease-out ease-in-out smooth bounce)], '--angle' => [qw(0 90 -90 720 45.5 nan inf 1e300 -0 x 359.99999999999999 1e-9 +7 .5 123456.789), ''],
    '--position' => ['0.5,0.5', '0,1', '1,0', '1.1,0', '0.5', '0.5,', 'a,b', '0.1,0.2,0.3', '1e-7,.25', ' 0,0'], '--feather' => [qw(0 40 8192 8193 x)], '--glow' => ['#ff8800', 'x', '#f80'],
);
my @flags = sort keys %values;
for my $t (@targets) { compare({}, 'set', $t); compare({}, 'set', $t, '--every', '30m'); compare({}, 'set', '--shuffle', '--every=1h', $t) }
for my $fl (@flags) { for my $v (@{ $values{$fl} }) {
    for my $t ('#102030', 'a.png', 'http://h/p.png', 'sub') { compare({}, 'set', $t, $fl, $v); compare({}, 'set', $t, '--transition', 'curtain', "$fl=$v") }
    compare({}, 'clear', $fl, $v);
} compare({}, 'set', 'a.png', $fl); compare({}, 'set', $fl); }
my @loose = ('--no-animate', '--shuffle', '--shuffle=1', '--no-animate=1', '--outptu', '--', '-', '-x', 'more', '--help', '--trnsition');
for (1 .. $random) {
    my @a = (rand() < 0.9 ? 'set' : 'clear');
    push @a, $targets[rand @targets] if $a[0] eq 'set' && rand() < 0.95;
    for (1 .. rand 6) {
        my $fl = $flags[rand @flags]; my @v = @{ $values{$fl} }; my $v = rand() < 0.75 ? $v[rand(@v > 2 ? 3 : @v)] : $v[rand @v];
        my @w = rand() < 0.5 ? ($fl, $v) : ("$fl=$v"); @w = $loose[rand @loose] if rand() < 0.08;
        splice @a, 1 + rand(@a), 0, @w;
    }
    compare({}, @a);
}
compare({}, @$_) for ['daemon', '--profile'], ['daemon', '--profile', ''], ['daemon', '--profile', 'a/b'], ['daemon', '--profile', "a'b"], ['daemon', '--profile', 'a"b'], ['daemon', '--profile', '.x'], ['daemon', '--profile', 'a..b'], ['daemon', '--profile', 'x' x 65], ['daemon', '--no-restore', '--no-restore'], ['daemon', '--profile=a', '--profile=b'], ['daemon', '--no-restor'], ['daemon', "--profile=\n"],
    ['apply-config'], ['apply-config', '--profile', 'x'], ['apply-config', '{'], ['apply-config', '{}', '{}'], ['apply-config', '[]'], ['apply-config', '--serve', '--serve', '{}'], ['apply-config', '--profile', '..', '{}'], ['apply-config', '{"color":"red"}'],
    ['check-image'], ['check-image', 'a.png'], ['check-image', 'gone'], ['check-image', 'sub'], ['check-image', '/dev/null'], ['check-image', 'a', 'b'], ['check-image', '--max', '3', 'a'],
    ['sample-image'], ['sample-image', '--max'], ['sample-image', '--max', '0', 'a.png'], ['sample-image', '--max=1025', 'a.png'], ['sample-image', '--max', '+12', 'gone'], ['sample-image', 'gone', '--max', 'x'], ['sample-image', "\xff"];
kill 'TERM', $daemon; waitpid $daemon, 0; chdir '/';
print "$same same, $differ not ($good accepted, seed $seed)\n";
if (!$good || $good == $same) { print "all lines end alike: proves nothing\n"; exit($differ ? 1 : 75) }
exit($differ ? 1 : 0);
