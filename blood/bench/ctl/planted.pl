#!/usr/bin/env perl
# Plants the bugs of planted.txt one at a time in a copy of the workspace and
# runs the tests of the packages below: each bug must make one fail.
# A line there is a file, the text and what to put in its place, between tabs.
#
# With $PLANTED (another list) and $TESTS (packages) it does so for those.
#
# Blood keeps machine code for every workspace of a user in ~/.cache/blood, and
# 0.0.22 takes the code of g(A, B) for that of g(B, A) when A and B are
# constants. So a bug could go unseen, or stay in the cache for the real
# sources. Each bug gets a HOME of its own, a copy of one that knows only the
# sources without bugs; one that is missed is tried again with an empty one.
#
# usage: planted.pl BLOOD_DIR [FIRST [LAST]]  or  planted.pl BLOOD_DIR = 4 12 14
#   (BLOOD_DIR is a copy: it is changed)
use strict;
use warnings;
use FindBin;
use File::Temp;

my ($blood, $first, $last, @more) = @ARGV;
my @only;
if (($first // '') eq '=') { @only = ($last, @more); undef $first; undef $last }
open(my $f, '<', $ENV{PLANTED} // "$FindBin::Bin/planted.txt") or die $!;
chomp(my @bugs = <$f>);
$first //= 1;
$last = @bugs if !$last || $last > @bugs;

# A busy machine makes a slow test fail, which is no catch: give it longer.
my $seconds = $ENV{TEST_SECONDS} // 10;
my $packages = $ENV{TESTS} // 'scoot-common scoot-ipc scootctl scoot-look';

sub slurp { open(my $f, '<:raw', $_[0]) or die "$_[0]: $!"; local $/; return <$f> }
sub spit { open(my $f, '>:raw', $_[0]) or die $!; print $f $_[1]; close $f }
sub plain { my %c = (n => "\n", t => "\t", "\\" => "\\"); return $_[0] =~ s/\\(.)/$c{$1}/gr }

my $homes = File::Temp->newdir('planted.XXXXXX', TMPDIR => 1);

sub home {
    my ($name) = @_;
    mkdir "$homes/$name" or die $!;
    for my $p (split ' ', $packages) {
        system("cd $blood/$p && HOME=$homes/$name BLOOD_DB=$homes/$name/db blood pkg fetch > /dev/null 2>&1") == 0 or die "$p: cannot fetch its packages\n";
    }
}

sub tests {
    my ($name) = @_;
    my $said = `cd $blood && HOME=$homes/$name BLOOD_DB=$homes/$name/db timeout 300 blood test $packages --timeout $seconds 2>&1`;
    my @failed = $said =~ /^(\S[^\n]*?) \(depth \d+, \w+\) native\n\s+(?:fail|crash|time)/mg;
    return ($?, \@failed, $said);
}

home('clean');
my ($code, $failed, $said) = tests('clean');
die "the tests fail with no bug planted:\n$said" if $code;
my ($caught, @missed) = 0;
for my $n (@only ? @only : $first .. $last) {
    my ($path, $old, $new) = split /\t/, $bugs[$n - 1], -1;
    my $was = slurp("$blood/$path");
    my ($from, $to) = (plain($old), plain($new));
    my $at = index($was, $from);
    if ($at < 0) { print "$n GONE $path: $old\n"; next }
    spit("$blood/$path", substr($was, 0, $at) . $to . substr($was, $at + length $from));
    system("cp -a $homes/clean $homes/bug") == 0 or die "cannot copy the clean HOME\n";
    ($code, $failed, $said) = tests('bug');
    system("rm -rf $homes/bug");
    if (!$code) {
        home('empty');
        ($code, $failed, $said) = tests('empty');
        system("rm -rf $homes/empty");
        print "$n was hidden by the cache\n" if $code;
    }
    spit("$blood/$path", $was);
    my $how = $said =~ /refused=[1-9]|rejected/ ? 'does not compile' : @$failed ? join('; ', @$failed[0 .. ($#$failed > 1 ? 1 : $#$failed)]) : 'exit ' . ($code >> 8);
    if ($how eq 'does not compile') { print "$n $how: $path: $old -> $new\n"; next }
    if ($code) { $caught++; print "$n caught $path: $old -> $new\n      by $how\n" } else { push @missed, $n; print "$n MISSED $path: $old -> $new\n" }
    $| = 1;
}
print "$caught caught, ", scalar(@missed), " missed (@missed)\n";
