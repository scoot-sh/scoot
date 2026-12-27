#!/usr/bin/env perl
# Gives two scootgreets the same command lines, by hand and at random, and
# compares exit status, stdout and stderr. Nothing is logged in and no screen
# starts: there is no greetd and no compositor in the environment, and every
# `session` line ends in `--parent 1`, which a program started by this one
# answers by doing nothing.
#   greet-cli.pl [--seed N] [--count N] RUST BLOOD
use strict;
use warnings;
use File::Temp qw(tempdir);
use Getopt::Long;

my ($seed, $count) = (1, 2000);
GetOptions('seed=i' => \$seed, 'count=i' => \$count) or die;
@ARGV == 2 && -x $ARGV[0] && -x $ARGV[1] or die "usage: greet-cli.pl [--seed N] [--count N] RUST BLOOD\n";
srand($seed);
my $dir = tempdir('/tmp/blood-greet-cli.XXXXXX', CLEANUP => 1);
%ENV = (PATH => $ENV{PATH}, HOME => $dir, XDG_RUNTIME_DIR => $dir, XDG_DATA_DIRS => $dir);

sub run {
    my ($program, @words) = @_;
    my $pid = fork // die "fork: $!";
    if (!$pid) {
        open STDIN, '<', '/dev/null'; open STDOUT, '>', "$dir/out"; open STDERR, '>', "$dir/err";
        exec 'timeout', '10', $program, @words;
        exit 99;
    }
    waitpid $pid, 0;
    my $status = $? >> 8;
    print("a program hung or did not start (@words): not run\n"), exit 1 if $status == 124 || $status == 99 || $status == 127;
    my @said = map { open my $f, '<', "$dir/$_" or die; local $/; my $t = <$f> // ''; $t =~ s/\Q$program\E/PROGRAM/g; $t } qw(out err);
    $said[0] =~ s/^scootgreet \d\S*/scootgreet VERSION/;
    return ($status, @said);
}

my ($wrong, %status) = (0);
# EVERY=N tries each Nth of the pairs only.
my ($turn, $every) = (0, $ENV{EVERY} // 1);
sub same {
    my @words = @_;
    push @words, '--parent', '1' if @words && $words[0] eq 'session';
    my @a = run($ARGV[0], @words);
    my @b = run($ARGV[1], @words);
    $status{$a[0]}++;
    return if join("\0", @a) eq join("\0", @b);
    $wrong++;
    print "WRONG @{[map { qq(<$_>) } @words]}\n  rust:  @a\n  blood: @b\n" if $wrong <= 8;
    die "20 are wrong: that is enough\n" if $wrong == 20;
}

my @flags = qw(--user --session --answers-fd --max-attempts --cage --greeter --config --log --journal --parent --help -h --password --pin --otpx --usr --logs -x -- --);
my @values = ('', 'ann', '/x', '/no/such.toml', 'rel', '0', '1', '7', '100', '101', '2147483647', '2147483648', '4294967296', '99999999999999999999', '+5', '-1', "\xff", 'a=b', '--user');
# Not `run-cage`, `write-log` or `run-screen-reader`: those act.
my @commands = qw(login login login session session session greet greet);
same(@$_) for [], ['--help'], ['-h'], ['-V'], ['--version'], ['--help', 'x'], ['logn'], ['--user=x'], ['--password=x'], [''], ["\xff"];
for my $c (qw(login session greet)) {
    same($c);
    for my $f (@flags) { same($c, $f); for my $v (@values) { next if $turn++ % $every; same($c, "$f=$v"); same($c, $f, $v); same($c, '--user', 'a', $f, $v, "$f=$v") } }
}
for (1 .. $count) {
    my @words = $commands[rand @commands];
    for (1 .. 1 + int rand 4) {
        my ($f, $v) = ($flags[rand @flags], $values[rand @values]);
        my $how = rand;
        push @words, $how < .45 ? "$f=$v" : $how < .9 ? ($f, $v) : $how < .95 ? $f : $v;
    }
    same(@words);
}
my $all = 0; $all += $_ for values %status;
print "$all command lines (exit ", join(', ', map { "$_: $status{$_}" } sort keys %status), "): $wrong wrong\n";
if (keys %status < 2) { print "all lines end alike: proves nothing\n"; exit($wrong ? 1 : 75) }
exit($wrong ? 1 : 0);
