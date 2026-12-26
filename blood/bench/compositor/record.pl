#!/usr/bin/env perl
# `scoot record` of both programs against one headless compositor of our own:
# refusals, a still screen, one that moves, a reader that goes or stalls, an
# output that changes its size and a compositor that dies. Then what each costs,
# and what each costs the compositor.
#
# usage: record.pl [--only checks|cost] [--seconds N] [--whole] RUST BLOOD HOST FOOT
#   With --whole all of the screen changes in every picture, else much of it.
#   RUST and BLOOD are the two recorders, HOST the scoot that is recorded,
#   FOOT a terminal to have something move in. All as absolute paths.
use strict;
use warnings;
use File::Temp qw(tempdir);
use Getopt::Long;
use POSIX ();
use Time::HiRes qw(time sleep);

my ($only, $seconds, $whole) = ('', 5, 0);
GetOptions('only=s' => \$only, 'seconds=f' => \$seconds, 'whole' => \$whole) or die;
my ($rust, $blood, $host, $foot) = @ARGV;
-x $_ or die "cannot run $_\n" for $rust, $blood, $host, $foot;
$SIG{ALRM} = sub { die "it took too long\n" };
alarm 540;
my $dir = tempdir('/tmp/record.XXXXXX', CLEANUP => 1);
my %mine;    # what is ours to end
END { my $was = $?; kill 'KILL', keys %mine if %mine; $? = $was }
my $bad = 0;

sub start {
    my ($out, $err, $env, @words) = @_;
    my $pid = fork // die;
    if (!$pid) {
        %ENV = (PATH => $ENV{PATH}, HOME => "$dir/home", XDG_CONFIG_HOME => "$dir/config", XDG_STATE_HOME => "$dir/state", XDG_RUNTIME_DIR => "$dir/run", %$env);
        open(STDIN, '<', '/dev/null');
        if (ref $out) { open(STDOUT, '>&', $out) } else { open(STDOUT, '>', $out) }
        open(STDERR, '>', $err);
        $SIG{INT} = $SIG{PIPE} = 'DEFAULT';
        exec {$words[0]} @words or POSIX::_exit(127);
    }
    $mine{$pid} = 1;
    return $pid;
}

sub slurp { open(my $f, '<:raw', $_[0]) or return ''; local $/; return <$f> // '' }
sub ended { my ($pid) = @_; my $r = waitpid($pid, 0); delete $mine{$pid}; return $? >> 8 | ($? & 127) << 8 }
sub over { my ($pid, $within) = @_; my $until = time + $within; while (time < $until) { if (waitpid($pid, POSIX::WNOHANG()) > 0) { delete $mine{$pid}; return ($? >> 8) . ($? & 127 ? ' by a signal' : '') } sleep 0.005 } kill 'KILL', $pid; ended($pid); return 'late' }
# Seconds on a processor, to the nanosecond; those of threads that ended are lost.
sub ticks { my $all = 0; $all += (split / /, slurp($_))[0] // 0 for glob "/proc/$_[0]/task/*/schedstat"; return $all / 1e9 }
sub proportional { return slurp("/proc/$_[0]/smaps_rollup") =~ /^Pss:\s+(\d+)/m ? $1 : 0 }

mkdir "$dir/$_" for qw(home config state run);
chmod 0700, "$dir/run";
my $n = 0;

# A compositor, and the name clients find it by.
sub compositor {
    my ($wide, $high, $outputs, @command) = @_;
    $n++;
    unlink "$dir/display";
    my $pid = start("$dir/host.out", "$dir/host.err", {}, $host, '--headless', '--width', $wide, '--height', $high, '--outputs', $outputs, '--private-look', '--socket', "$dir/run/s$n", '--', '/bin/sh', '-c', 'echo $WAYLAND_DISPLAY > "$1.new"; mv "$1.new" "$1"; shift; "$@"; sleep 600', 'sh', "$dir/display", @command);
    for (1 .. 1000) { last if -e "$dir/display"; sleep 0.01 }
    my $name = slurp("$dir/display");
    chomp $name;
    $name or die "the compositor did not start: " . slurp("$dir/host.err");
    sleep 1;
    return ($pid, $name, "$dir/run/s$n");
}

sub finish { my ($pid) = @_; kill 'TERM', $pid; over($pid, 5) }

sub check { my ($what, $good, $more) = @_; $bad++ if !$good; printf "%-4s %s%s\n", $good ? 'ok' : 'BAD', $what, $good ? '' : ": $more" }

# Records for a time and stops it: exit code, pictures, errors.
sub record {
    my ($program, $name, $for, @more) = @_;
    my $pid = start("$dir/film", "$dir/err", { WAYLAND_DISPLAY => $name }, $program, 'record', @more);
    sleep $for;
    kill 'INT', $pid;
    my $code = over($pid, 5);
    my $film = slurp("$dir/film");
    my ($head) = $film =~ /^(P6\n\d+ \d+\n255\n)/ or return { code => $code, err => slurp("$dir/err"), pictures => [], rest => length $film };
    my ($w, $h) = $head =~ /(\d+) (\d+)/;
    my $size = length($head) + $w * $h * 3;
    my @pictures = map { substr($film, $_ * $size, $size) } 0 .. int(length($film) / $size) - 1;
    my $heads = grep { substr($_, 0, length $head) ne $head } @pictures;
    return { code => $code, err => slurp("$dir/err"), pictures => \@pictures, rest => length($film) % $size, size => "$w $h", heads => $heads };
}

sub both { my ($what, $f) = @_; my ($r, $b) = map { $f->($_) } $rust, $blood; check($what, $r eq $b, "\n  rust:  $r\n  blood: $b") }

if ($only ne 'cost') {
    for my $case ([], ['--output'], ['--outptu', 'x'], ['x'], ['--output', 'a', 'b'], ['--output=a', '--help=1']) {
        both("refused alike: record @$case", sub { my $code = over(start("$dir/out", "$dir/err", {}, $_[0], 'record', @$case), 5); "$code|" . slurp("$dir/out") . '|' . slurp("$dir/err") });
    }
    both('no compositor there', sub { my $code = over(start("$dir/out", "$dir/err", { WAYLAND_DISPLAY => 'nobody' }, $_[0], 'record'), 5); "$code|" . slurp("$dir/err") });

    my ($pid, $name, $socket) = compositor(640, 400, 2, $foot, '-T', 'still', 'sleep', '600');
    both('no such output', sub { my $code = over(start("$dir/out", "$dir/err", { WAYLAND_DISPLAY => $name }, $_[0], 'record', '--output', 'nope'), 5); "$code|" . slurp("$dir/err") });
    my ($out) = slurp("$dir/err") =~ /outputs: [^,]+, ([^)]+)\)/;
    for my $more ([], ['--output', $out]) {
        my ($r, $again, $b) = map { record($_, $name, 1.5, @$more) } $rust, $rust, $blood;
        my $what = 'a still screen' . (@$more ? ", $out" : '');
        for ([Rust => $r], [Blood => $b]) {
            my ($who, $x) = @$_;
            my $count = @{ $x->{pictures} };
            check("$what: $who writes 60 whole pictures a second ($count)", $x->{code} eq '0' && !$x->{rest} && !$x->{heads} && $count > 60 && $count < 95, "code $x->{code}, $x->{rest} bytes left, $x->{err}");
            my ($said, $size) = $x->{err} =~ /^scoot record: wrote (\d+) frames of (\d+x\d+) at 60 fps: \d+ fresh, \d+ repeated, \d+ hitches\n\z/;
            check("$what: $who says so", ($said // -1) == $count && $size eq '640x400', $x->{err});
        }
        check("$what: Rust twice shows the same", $r->{pictures}[-1] eq $again->{pictures}[-1], '');
        check("$what: the pictures are the same", $r->{pictures}[-1] eq $b->{pictures}[-1] && $r->{size} eq $b->{size}, 'they differ');
        check("$what: there is something to see", $r->{pictures}[-1] =~ /\n255\n(...).*?(?!\1)/s && (@$more || (() = $r->{pictures}[-1] =~ /[^\0]/g) > 1000), 'black');
    }

    for my $program ($rust, $blood) {
        my $who = $program eq $rust ? 'Rust' : 'Blood';
        # A reader that takes a little and goes.
        pipe(my $r, my $w) or die;
        my $p = start($w, "$dir/err", { WAYLAND_DISPLAY => $name }, $program, 'record');
        close $w;
        read($r, my $some, 1_000_000);
        close $r;
        my $code = over($p, 5);
        check("a reader that goes ends it well: $who", $code eq '0' && slurp("$dir/err") =~ /^scoot record: wrote 1 frames/, "$code " . slurp("$dir/err"));
        # One that stalls, and a stop.
        pipe($r, $w) or die;
        $p = start($w, "$dir/err", { WAYLAND_DISPLAY => $name }, $program, 'record');
        close $w;
        read($r, $some, 10_000);
        sleep 0.7;
        my $from = time;
        kill 'TERM', $p;
        $code = over($p, 5);
        my $took = time - $from;
        check(sprintf('a reader that stalls holds a stop up for a second (%.2f): %s', $took, $who), $code eq '0' && $took > 0.9 && $took < 1.4 && slurp("$dir/err") =~ /^scoot record: wrote 0 frames/, "$code " . slurp("$dir/err"));
        close $r;
        # One that stalls, a stop, and then reads on.
        pipe($r, $w) or die;
        $p = start($w, "$dir/err", { WAYLAND_DISPLAY => $name }, $program, 'record');
        close $w;
        read($r, $some, 10_000);
        sleep 0.5;
        kill 'INT', $p;
        my $all = $some;
        while (read($r, $some, 65536)) { $all .= $some }
        close $r;
        $code = over($p, 5);
        check("a reader that catches up gets whole pictures: $who", $code eq '0' && length($all) > 0 && length($all) % (15 + 640 * 400 * 3) == 0, "$code " . length($all) . ' ' . slurp("$dir/err"));
    }
    # Rust says nothing of a full disk, and ends well.
    {
        my $code = over(start('/dev/full', "$dir/err", { WAYLAND_DISPLAY => $name }, $blood, 'record'), 5);
        check('a full disk is said', $code eq '1' && slurp("$dir/err") =~ /could not write the recording: No space left/, "$code " . slurp("$dir/err"));
    }
    both('no standard output at all', sub {
        my $p = start("$dir/out", "$dir/err", { WAYLAND_DISPLAY => $name }, '/bin/sh', '-c', 'exec "$0" record >&- <&-', $_[0]);
        sleep 1;
        my $where = join ' ', map { readlink("/proc/$p/fd/$_") // 'closed' } 0, 1;
        kill 'INT', $p;
        over($p, 5) . " $where";
    });
    # Each picture of a screen that changes is the one after the last, not one
    # that a buffer still held.
    for my $program ($rust, $blood) {
        my $p = start("$dir/film", "$dir/err", { WAYLAND_DISPLAY => $name }, $program, 'record');
        sleep 0.5;
        for (1 .. 3) { over(start("$dir/out", "$dir/e2", { SCOOT_SOCKET => $socket }, $host, 'msg', 'action', 'toggle-fullscreen'), 5); sleep 0.4 }
        kill 'INT', $p;
        over($p, 5);
        my $size = 15 + 640 * 400 * 3;
        my $film = slurp("$dir/film");
        my $black = grep { substr($film, $_ * $size + 15, $size - 15) !~ /[^\0]/ } 0 .. length($film) / $size - 1;
        my ($fresh) = slurp("$dir/err") =~ /(\d+) fresh/;
        my $now = record($rust, $name, 0.3)->{pictures}[-1];
        check('a screen that changes: ' . ($program eq $rust ? 'Rust' : 'Blood'), $fresh > 3 && !$black && substr($film, -$size) eq $now, "$fresh fresh, $black black, the last is " . (substr($film, -$size) eq $now ? 'right' : 'an old one'));
    }
    # A picture put together from many small changes, against one made at once.
    {
        open(my $f, '>', "$dir/spots.pl") or die;
        print $f 'use Time::HiRes qw(sleep); $| = 1; for my $i (1 .. 150) { printf "\e[%d;%dH%s", 1 + $i * 7 % 20, 1 + $i * 13 % 50, chr(97 + $i % 26) x (1 + $i % 5); sleep 1 / 60 } sleep 600';
        close $f;
        my ($h, $at) = compositor(640, 400, 1, $foot, '-T', 'spots', 'sh', '-c', 'sleep 2; exec "$0" "$1"', $^X, "$dir/spots.pl");
        my @film = map { my $p = start("$dir/film$_->[0]", "$dir/err$_->[0]", { WAYLAND_DISPLAY => $at }, $_->[1], 'record'); [$p, $_->[0]] } [0, $rust], [1, $blood];
        sleep 5;
        kill 'INT', map { $_->[0] } @film;
        over($_->[0], 5) for @film;
        my $size = 15 + 640 * 400 * 3;
        my $now = record($rust, $at, 0.3)->{pictures}[-1];
        my ($r, $b) = map { substr(slurp("$dir/film$_"), -$size) } 0, 1;
        my ($fresh) = slurp("$dir/err1") =~ /(\d+) fresh/;
        check('many small changes: the last picture is right', $r eq $now && $b eq $now && $fresh > 60, "$fresh fresh, Rust " . ($r eq $now ? 'right' : 'wrong') . ', Blood ' . ($b eq $now ? 'right' : 'wrong'));
        finish($h);
    }
    # An output that gets another size, and a compositor that dies.
    for my $end (qw(size death)) {
        both("the end by $end", sub {
            # For another size, a scoot in a window of another, which fills the screen.
            unlink "$dir/inner";
            my @inner = $end eq 'size' ? ($host, '--nested', '--private-look', '--socket', "$dir/run/inner", '--', '/bin/sh', '-c', 'echo $WAYLAND_DISPLAY > "$0.new"; mv "$0.new" "$0"; sleep 600', "$dir/inner") : ();
            my ($h, $at, $socket) = compositor(640, 400, 1, @inner);
            if (@inner) { for (1 .. 500) { last if -e "$dir/inner"; sleep 0.01 } chomp($at = slurp("$dir/inner")); sleep 0.5 }
            my $p = start("$dir/film", "$dir/err", { WAYLAND_DISPLAY => $at }, $_[0], 'record');
            sleep 0.7;
            if (@inner) { over(start("$dir/out", "$dir/e2", { SCOOT_SOCKET => $socket }, $host, 'msg', 'action', 'toggle-fullscreen'), 5) } else { kill 'KILL', $h; ended($h) }
            my $code = over($p, 5);
            finish($h) if @inner;
            my $err = slurp("$dir/err") =~ s/wrote \d+ frames/wrote N frames/r =~ s/\d+ fresh, \d+ repeated, \d+ hitches/N/r;
            check("... and says why", $err =~ ($end eq 'size' ? qr/the output changed size/ : qr/the compositor went away/), $err);
            return "$code|$err";
        });
    }
    finish($pid);
}

if ($only ne 'checks') {
    printf "load %s", slurp('/proc/loadavg');
    # Something that moves about sixty times a second over much of the screen.
    open(my $f, '>', "$dir/move.pl") or die;
    print $f 'use Time::HiRes qw(sleep time); $| = 1; my $i = 0; while (1) { $i++; print "\e[H", join("\r\n", map { chr(97 + ($i + $_) % 26) x '.($whole ? 400 : 150).' } 1 .. '.($whole ? 150 : 45).'); sleep 1 / 60 }';
    close $f;
    my ($pid, $name) = compositor(1920, 1080, 1, $foot, ($whole ? '--fullscreen' : ()), '-T', 'moving', $^X, "$dir/move.pl");
    my %seen;
    for my $round (1 .. 5) {
        for my $program ('', $rust, $blood) {
            my $p = $program && start('/dev/null', "$dir/err", { WAYLAND_DISPLAY => $name }, '/bin/sh', '-c', '"$0" record | cat > /dev/null', $program);
            sleep 1;
            my ($recorder) = $program ? grep { slurp("/proc/$_/stat") =~ /^\d+ \(.*?\) \S+ $p / && readlink("/proc/$_/exe") eq $program } map { m{/(\d+)$} ? $1 : () } glob('/proc/[0-9]*') : ();
            die "no recorder: " . slurp("$dir/err") if $program && !$recorder;
            my ($a, $h, $t) = ($recorder ? ticks($recorder) : 0, ticks($pid), time);
            sleep $seconds;
            my $for = time - $t;
            push @{ $seen{$program}{own} }, $recorder ? (ticks($recorder) - $a) / $for * 100 : 0;
            push @{ $seen{$program}{host} }, (ticks($pid) - $h) / $for * 100;
            next if !$program;
            push @{ $seen{$program}{memory} }, proportional($recorder);
            kill 'INT', $recorder;
            over($p, 5);
            my ($all, $fresh, $hitches) = slurp("$dir/err") =~ /wrote (\d+) .*: (\d+) fresh, \d+ repeated, (\d+) hitches/ or die slurp("$dir/err");
            push @{ $seen{$program}{fresh} }, $fresh / $all * 60;
            push @{ $seen{$program}{hitches} }, $hitches;
        }
    }
    my $mid = sub { my @s = sort { $a <=> $b } @{ $_[0] // [0] }; $s[$#s / 2] };
    for (['nobody records', ''], [Rust => $rust], [Blood => $blood]) {
        my ($who, $program) = @$_;
        my $s = $seen{$program};
        printf "%-15s compositor %5.1f%% of a processor", $who, $mid->($s->{host});
        printf ", recorder %5.1f%%, %d kB, %.1f new pictures a second, %d hitches", $mid->($s->{own}), $mid->($s->{memory}), $mid->($s->{fresh}), $mid->($s->{hitches}) if $program;
        print "\n";
    }
    printf "load %s", slurp('/proc/loadavg');
    finish($pid);
}
print $bad ? "$bad BAD\n" : "all well\n";
exit($bad ? 1 : 0);
