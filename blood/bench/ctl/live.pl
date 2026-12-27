#!/usr/bin/env perl
# Runs every subcommand of both programs against one headless compositor of
# our own, with two windows and two outputs, and compares exit code, stdout,
# stderr and files. Each line runs as RUST, BLOOD, RUST: where the two Rust
# runs differ (a toggle, a time) Blood must agree with one of them. Two
# subscribers, one of each program, hear the whole of it. The locker here never
# locks, so `lock --wait` runs into its ten seconds.
#
# usage: live.pl [--quick] [--at SOCKET] RUST BLOOD FOOT      (FOOT: a terminal to have windows of)
#   SOCKET: that of a compositor that runs elsewhere, for the clients of a Mac. It is one
#   started for this, as below, with one window of FOOT; it is told to quit at the end.
use strict;
use warnings;
use File::Temp qw(tempdir);
use JSON::PP ();
use POSIX ();
use Time::HiRes qw(time sleep);

my $quick = @ARGV && $ARGV[0] eq '--quick' && shift @ARGV;
my $at = @ARGV && $ARGV[0] eq '--at' && shift @ARGV && shift @ARGV;
my ($rust, $blood, $foot) = @ARGV;
my $dir = tempdir('/tmp/blood-ctl-live.XXXXXX', CLEANUP => 1);
chmod 0700, $dir;
my %env = (HOME => $dir, XDG_RUNTIME_DIR => $dir, PATH => '/none', SCOOT_SOCKET => $at || "$dir/s");
open(my $f, '>', "$dir/config.toml") or die;
print $f "[lock]\ncommand = [\"/run/current-system/sw/bin/sleep\", \"12\"]\n";
close $f;

sub start {
    my ($name, @words) = @_;
    my $pid = fork // die;
    return $pid if $pid;
    open(STDIN, '<', '/dev/null');
    open(STDOUT, '>', "$dir/$name.out");
    open(STDERR, '>', "$dir/$name.err");
    %ENV = %env;
    chdir $dir;
    exec {$words[0]} @words or POSIX::_exit(127);
}

sub slurp { open(my $f, '<:raw', $_[0]) or return '(none)'; local $/; return <$f> // '' }

# Ends by itself within the time, or is killed and said to be late.
sub finish {
    my ($pid, $seconds) = @_;
    my $until = time + $seconds;
    while (time < $until) { return ($? >> 8) . ($? & 127 ? '+signal' : '') if waitpid($pid, POSIX::WNOHANG()) > 0; sleep 0.002 }
    kill 'KILL', $pid;
    waitpid($pid, 0);
    return 'late';
}

sub run {
    my ($program, @words) = @_;
    unlink "$dir/shot";
    my $from = time;
    my $code = finish(start('run', $program, 'msg', @words), 20);
    # How long it waited is no part of the answer.
    my $out = slurp("$dir/run.out") =~ s/"waited_ms": \K\d+/N/r;
    return { code => $code, out => $out, err => slurp("$dir/run.err"), shot => slurp("$dir/shot"), took => time - $from };
}

my $scoot = !$at && start('scoot', $rust, '--headless', '--outputs', 2, '--private-look', '--config', "$dir/config.toml", '--socket', "$dir/s", '--', $foot);
END { if ($scoot) { my $was = $?; kill 'KILL', $scoot; waitpid($scoot, 0); $? = $was } }
for (1 .. 200) { last if -S $env{SCOOT_SOCKET}; sleep 0.05 }
run($rust, 'action', 'spawn', $foot);
my @windows;
for (1 .. 100) { @windows = @{ (eval { JSON::PP::decode_json(run($rust, 'windows')->{out}) } // {})->{windows} // [] }; last if @windows == 2; sleep 0.1 }
die 'no two windows: ' . slurp("$dir/scoot.err") if @windows != 2;
sleep 1;
my ($a, $b) = map { $_->{id} } @windows;
my $outputs = JSON::PP::decode_json(run($rust, 'outputs')->{out})->{outputs};
my ($o, $name) = ($outputs->[0]{id}, $outputs->[0]{name});

my @all = qw(output keyboard workspace lock look global-shortcut columns switcher accessibility toast);
my @ears = map { start("ear$_", ($rust, $blood)[$_], 'msg', 'subscribe', @all) } 0, 1;
for (1 .. 100) { last if -s "$dir/ear0.out" && -s "$dir/ear1.out"; sleep 0.05 }

# The compositor tells everyone where things stand each time someone
# subscribes, so who came first hears it twice: compared from here on.
run($rust, 'toast', 'marker', 'begin');

my @lines = map { s/A1/$a/r =~ s/B1/$b/r =~ s/O1/$o/r =~ s/NAME/$name/r } grep { length && !/^#/ } map { s/^\s+//r } split /\n/, <<'LINES';
    version
    outputs
    windows
    keyboard
    locked
    switcher
    binds
    binds --json
    looks
    looks --json
    look-apply linen
    look-apply afterglow --json
    look-apply no-such-look
    look-apply Not-A-Name
    reload
    reload --look
    reload --wait-wallpaper
    reload --look --json
    screenshot
    screenshot --output O1
    screenshot --output 99
    screenshot --out shot
    screenshot --no-cursor --out shot
    screenshot --out /none/shot
    screenshot --out .
    wait-idle
    wait-idle 50
    wait-idle 50 200
    wait-idle --quiet-ms 50 --timeout-ms 200
    pointer move 10 20
    pointer click 30 40
    pointer click 30 40 right
    pointer button left press
    pointer button left release
    pointer scroll 0 3
    pointer move 1e999 0
    pointer move nan 0
    key a
    key ctrl+shift+t
    key no-such-key
    type hello  two   words
    output-scale O1 1.5
    output-scale NAME 9
    output-scale NAME reset
    output-scale nowhere 1
    output-power O1 off
    output-power O1 on
    output-power 99 on
    output-power all on
    toast volume 30% --value 30
    toast volume --muted --value 0.5 --max 1 quiet
    shortcut-register org.x one --description d --trigger ctrl+shift+F9
    shortcut-register org.x two --json
    shortcut-bind org.x one ctrl+shift+F10
    shortcut-bind org.x none ctrl+a
    shortcuts
    shortcuts --json
    shortcut-unregister org.x one
    shortcut-unregister org.x
    shortcut-unregister org.x nothing
    action focus-column left
    action focus-column right
    action scroll-view-to-column 0
    action focus-window up
    action focus-window down
    action focus-window-id A1
    action focus-window-id 99999
    action focus-recent B1
    action focus-recent
    action switcher next
    switcher
    action switcher prev
    action switcher cancel
    action switcher commit
    action move-column left
    action move-column right
    action move-window up
    action move-window down
    action consume-or-expel left
    action consume-or-expel right
    action cycle-column-width
    action set-column-width 0.5
    action set-column-width 7
    action toggle-maximize
    action set-maximized A1 on
    action set-maximized A1 off
    action toggle-fullscreen
    action set-fullscreen A1 on
    action set-fullscreen A1 off
    action toggle-floating
    action toggle-floating-focus
    action set-floating A1 on
    action move-floating A1 5 -6
    action resize-floating A1 300 200
    action set-floating A1 off
    action set-floating 99999 on
    action focus-workspace down
    action focus-workspace up
    action focus-workspace-index 1
    action focus-workspace-index 0 --output O1
    action move-window-to-workspace down
    action move-window-to-workspace up
    action move-window-to-workspace-index 0
    action focus-output-left
    action focus-output-right
    action focus-output O1
    action focus-output 99
    action focus-output-index 0
    action move-window-to-output-left
    action move-window-to-output-right
    action move-window-to-output O1
    action move-window-to-output-index 0
    action show-keymap
    action show-keymap
    action spawn /none/program with words
    action spawn
    action no-such-action
    lock
    action lock
    locked
    lock --wait
    help
    help --json
    --help
    help requests
    no-such-request
LINES

# Where two streams of lines part.
sub first_difference {
    my @x = map { [split /\n/] } @_;
    my $i = 0;
    $i++ while $i < @{$x[0]} && $i < @{$x[1]} && $x[0][$i] eq $x[1][$i];
    print "  line $i, after\n    ", join("\n    ", map { substr($_, 0, 150) } @{$x[0]}[0 .. $i - 1]), "\n" if $i < 12;
    print "  line $i\n    rust:  ", join("\n           ", grep { defined } @{$x[0]}[$i .. $i + 2]), "\n    blood: ", join("\n           ", grep { defined } @{$x[1]}[$i .. $i + 2]), "\n";
}

my ($wrong, $moving, $slowest) = (0, 0, 0);
@lines = grep { !/^lock --wait/ } @lines if $quick;
for my $line (@lines) {
    my @words = split / /, $line, -1;
    my ($r, $n, $again) = map { run($_, @words) } $rust, $blood, $rust;
    $slowest = $n->{took} if $n->{took} > $slowest;
    my $differs = sub { my ($x, $y) = @_; grep { $x->{$_} ne $y->{$_} } qw(code out err shot) };
    $moving++ if $differs->($r, $again);
    my @off = $differs->($r, $n) or next;
    next if !$differs->($again, $n);
    $wrong++;
    print "WRONG $line\n", map { "  $_\n    rust:  " . substr($r->{$_}, 0, 400) . "\n    blood: " . substr($n->{$_}, 0, 400) . "\n    rust:  " . substr($again->{$_}, 0, 400) . "\n" } @off;
}

# What listening costs, once it has heard all that.
sub cost {
    my $status = slurp("/proc/$_[0]/status");
    my ($most) = $status =~ /VmHWM:\s+(\d+)/;
    my ($own) = $status =~ /RssAnon:\s+(\d+)/;
    return 'not known here' if !$own;
    return "$own kB of its own, $most kB at most with its files";
}
sleep 0.3;
my @cost = map { cost($_) } @ears;

# Each closes one of the two windows.
my ($rusts, $bloods) = map { my $r = run($_, 'action', 'close'); "$r->{code} $r->{out}$r->{err}" } $rust, $blood;
$wrong++, print "WRONG action close\n  $rusts\n  $bloods\n" if $rusts ne $bloods;

# The end of the compositor, as asked by Blood; both listeners hear it.
my $quit = run($blood, 'action', 'quit');
my $ended = $scoot ? finish($scoot, 10) : 'elsewhere';
$scoot = 0;
my @codes = map { finish($_, 5) } @ears;
my @heard = map { slurp("$dir/ear$_.out") } 0, 1;
my @before = map { my %seen; s/^(.*"source":"marker"[^\n]*\n)//ms ? join("\n", grep { !$seen{$_}++ } split /\n/, $1) : 'no marker' } @heard;
$wrong++, print "WRONG before the marker\n" if $before[0] ne $before[1];
my @said = map { slurp("$dir/ear$_.err") } 0, 1;
my $events = () = $heard[0] =~ /\n/g;
if ($codes[0] ne $codes[1] || $heard[0] ne $heard[1] || $said[0] ne $said[1]) { $wrong++; print "WRONG subscribe: exit @codes, ", length($heard[0]), ' and ', length($heard[1]), " bytes\n  @said\n"; first_difference(@heard) }
my %kinds;
$kinds{$1}++ while $heard[0] =~ /^\{"type":"(\w+)"/mg;
print scalar(@lines), " lines against a live compositor: $wrong wrong ($moving where Rust differs from itself); slowest Blood run ", sprintf('%.1f', $slowest), " s\n";
print "memory of a subscriber: rust $cost[0]; blood $cost[1]\n";
print "quit: exit $quit->{code}, compositor $ended; subscribers exit @codes after $events lines: ", join(', ', map { "$kinds{$_} $_" } sort keys %kinds), "\n";
# Without a compositor both say the same.
$env{SCOOT_SOCKET} = "$dir/none" if $at;
for my $line ('version', 'subscribe lock', 'lock --wait') {
    my ($r, $n) = map { run($_, split / /, $line) } $rust, $blood;
    $wrong++, print "WRONG with no compositor: $line\n  $r->{code} $r->{err}  $n->{code} $n->{err}" if "$r->{code}$r->{out}$r->{err}" ne "$n->{code}$n->{out}$n->{err}";
}
if (!$wrong && !$events) { print "nobody heard anything: proves nothing\n"; exit 75 }
exit($wrong ? 1 : 0);
