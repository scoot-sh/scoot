#!/usr/bin/env perl
# Runs many command lines through two programs against a small socket of our
# own, and compares exit code, stdout, stderr, the bytes sent and the file
# written.
#
# usage: cli.pl [--seed N] [--count N] [--look] RUST BLOOD
#   RUST and BLOOD are commands, split at spaces; the words follow them.
#   $CTL_REPLIES names a file of messages (ctl-probe gen) to answer with.
use strict;
use warnings;
use Fcntl;
use FindBin;
use File::Temp qw(tempdir);
use Getopt::Long;
use IO::Select;
use IO::Socket::UNIX;
use POSIX ();
use Time::HiRes qw(time);
require "$FindBin::Bin/nearly.pl";

my ($seed, $count, $look) = (1, 2000, 0);
GetOptions('seed=i' => \$seed, 'count=i' => \$count, 'look' => \$look) or die;
my @program = map { [split / /] } @ARGV;
srand($seed);
$SIG{PIPE} = 'IGNORE';
my $dir = tempdir('/tmp/blood-ctl-cli.XXXXXX', CLEANUP => 1);
my $path = "$dir/s";
my $server = IO::Socket::UNIX->new(Local => $path, Listen => 8) or die "listen: $!";

my @replies;
if ($ENV{CTL_REPLIES}) {
    open(my $f, '<:raw', $ENV{CTL_REPLIES}) or die $!;
    while (<$f>) { push @replies, $_ if s/^R// }
}

sub pick { $_[int rand @_] }

require "$FindBin::Bin/" . ($look ? 'look_lines.pl' : 'msg_lines.pl');

# What the socket answers: steps [line, connection, bytes, close], each taken
# once that many lines have come.
sub script {
    my @w = @_;
    my $any = sub { @replies && rand() < 0.4 ? pick(@replies) : pick(canned()) };
    my $broken = sub { pick("", '{"type":"ok"', "nonsense\n", "\n", "\xff\xfe\n", '{"type":"locked","locked":true}', qq({"type":"windows"}\n), qq({"type":"no"}\n)) };
    if (grep { $_ eq '--wait' } @w) {
        my $s = rand() < 0.8 ? qq({"type":"subscribed","events":["lock"]}\n) : $any->();
        my $a = rand() < 0.8 ? qq({"type":"ok"}\n) : $any->();
        my $p = rand() < 0.8 ? '{"type":"locked","locked":' . pick('true', 'false') . "}\n" : $any->();
        my $e = '{"type":"lock_changed","locked":' . pick('true', 'true', 'false') . "}\n";
        return [1, 0, $s, rand() < 0.05], [2, 1, $a, rand() < 0.05], [3, 1, $p, 0], [3, 0, $e, 1];
    }
    if (@w && $w[0] eq 'subscribe') {
        my $first = rand() < 0.8 ? qq({"type":"subscribed","events":["output"]}\n) : $any->();
        my $rest = join '', map { rand() < 0.95 ? $any->() : $broken->() } 1 .. rand 6;
        return [1, 0, $first . $rest, 1];
    }
    return [1, 0, rand() < 0.9 ? $any->() : $broken->(), 1];
}

sub run {
    my ($program, $words, $script) = @_;
    unlink "$dir/shot", "$dir/out", "$dir/err";
    # The child holds one end until it ends.
    pipe(my $life, my $held) or die;
    my $pid = fork // die;
    if (!$pid) {
        close $life;
        fcntl($held, F_SETFD, 0);
        open(STDIN, '<', '/dev/null');
        open(STDOUT, '>', "$dir/out");
        open(STDERR, '>', "$dir/err");
        %ENV = (SCOOT_SOCKET => $path, HOME => $dir, PATH => '/none', XDG_RUNTIME_DIR => $dir);
        chdir $dir;
        exec {$program->[0]} @$program, @$words or POSIX::_exit(127);
    }
    close $held;
    my $select = IO::Select->new($server, $life);
    my (@conn, @sent, %open);
    my @left = @$script;
    my $total = 0;
    my $until = time + 15;
    my $late = 0;
    RUN: while (1) {
        my @ready = $select->can_read($until - time);
        if (!@ready) { kill 'KILL', $pid; $late = 1; last }
        for my $f (@ready) {
            if ($f == $life) { last RUN if !sysread($f, my $x, 1) }
            elsif ($f == $server) {
                my $c = $server->accept or next;
                push @conn, $c;
                push @sent, '';
                $open{$c} = $#conn;
                $select->add($c);
            } else {
                my $i = $open{$f};
                my $n = sysread($f, my $x, 65536);
                if (!$n) { $select->remove($f); next }
                $sent[$i] .= $x;
                $total += ($x =~ tr/\n//);
                while (@left && $left[0][0] <= $total) {
                    my (undef, $to, $bytes, $close) = @{shift @left};
                    next if !$conn[$to];
                    # In two pieces, for a reader that takes one read for a line.
                    my $cut = int(length($bytes) / 2);
                    syswrite($conn[$to], $_) for grep { length } substr($bytes, 0, $cut), substr($bytes, $cut);
                    if ($close) { $select->remove($conn[$to]); $conn[$to]->shutdown(1) }
                }
            }
        }
    }
    waitpid($pid, 0);
    my $code = $late ? 'late' : ($? >> 8) . ($? & 127 ? '+signal ' . ($? & 127) : '');
    # What was on its way when it ended.
    while (IO::Select->new($server)->can_read(0)) { my $c = $server->accept or last; push @conn, $c; push @sent, '' }
    for my $i (0 .. $#conn) {
        while (IO::Select->new($conn[$i])->can_read(0)) { sysread($conn[$i], my $x, 65536) or last; $sent[$i] .= $x }
        close $conn[$i];
    }
    return { code => $code, sent => join('|', @sent), map { $_ => slurp("$dir/$_") } qw(out err shot) };
}

sub slurp { open(my $f, '<:raw', $_[0]) or return '(none)'; local $/; my $t = <$f>; return $t // '' }

# Differences with a known cause, by name; none for a real one.
sub why {
    my ($rust, $blood) = @_;
    return if $rust->{code} ne $blood->{code} || $rust->{shot} ne $blood->{shot};
    my $same = $rust->{out} eq $blood->{out} && $rust->{sent} eq $blood->{sent};
    return 'what is no JSON is refused in other words' if $same && $rust->{code} eq '1' && ($blood->{err} =~ /^scoot: not a message/ || $rust->{err} =~ /^scoot: number out of range/);
    return 'a reply that does not fit is shown as JSON, not as Rust prints a value' if $same && $blood->{err} =~ /^(scoot: expected a .*?, got )/ && index($rust->{err}, $1) == 0;
    return 'what is no base64 is refused in other words' if $same && $blood->{err} =~ /image is not base64/ && $rust->{err} =~ /^scoot: Invalid/;
    return 'a long number, in the last digit' if nearly("$rust->{out}$rust->{sent}$rust->{err}", "$blood->{out}$blood->{sent}$blood->{err}");
    return;
}

my (%known, %codes);
my $wrong = 0;
for my $n (1 .. $count) {
    my @words = words($n, $dir);
    my @script = script(@words[1 .. $#words]);
    my $rust = run($program[0], \@words, \@script);
    my $blood = run($program[1], \@words, \@script);
    $codes{$rust->{code}}++;
    my @off = grep { $rust->{$_} ne $blood->{$_} } qw(code out err sent shot);
    next if !@off;
    my $cause = why($rust, $blood);
    if ($cause) { $known{$cause}++; next }
    $wrong++; last if $wrong == 20;
    next if $wrong > 15;
    print 'WRONG ', join(' ', map { "<$_>" } @words), "\n";
    print "  $_\n    rust:  ", substr($rust->{$_}, 0, 500), "\n    blood: ", substr($blood->{$_}, 0, 500), "\n" for @off;
    print '  answered: ', substr(join(' ', map { $_->[2] } @script), 0, 400), "\n";
}
print "$count command lines (exit ", join(', ', map { "$_: $codes{$_}" } sort keys %codes), "): $wrong wrong\n";
print "  $known{$_}: $_\n" for sort keys %known;
if (keys %codes < 2) { print "all lines end alike: proves nothing\n"; exit($wrong ? 1 : 75) }
exit($wrong ? 1 : 0);
