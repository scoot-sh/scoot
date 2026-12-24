#!/usr/bin/env perl
# Plants the bugs of planted.txt one at a time in a copy of the workspace and
# runs the tests of scoot-ipc and scootctl: each bug must make one fail.
# A line there is a file, the text and what to put in its place, between tabs.
#
# With $PLANTED (another list) and $TESTS (packages) it does so for those.
#
# usage: planted.pl BLOOD_DIR [FIRST [LAST]]  or  planted.pl BLOOD_DIR = 4 12 14
#   (BLOOD_DIR is a copy: it is changed)
use strict;
use warnings;
use FindBin;

my ($blood, $first, $last, @more) = @ARGV;
my @only;
if (($first // '') eq '=') { @only = ($last, @more); undef $first; undef $last }
open(my $f, '<', $ENV{PLANTED} // "$FindBin::Bin/planted.txt") or die $!;
chomp(my @bugs = <$f>);
$first //= 1;
$last = @bugs if !$last || $last > @bugs;

my $packages = $ENV{TESTS} // 'scoot-ipc scootctl scoot-look';

sub slurp { open(my $f, '<:raw', $_[0]) or die "$_[0]: $!"; local $/; return <$f> }
sub spit { open(my $f, '>:raw', $_[0]) or die $!; print $f $_[1]; close $f }
sub plain { my %c = (n => "\n", t => "\t", "\\" => "\\"); return $_[0] =~ s/\\(.)/$c{$1}/gr }

sub tests {
    my $said = `cd $blood && timeout 100 blood test $packages --timeout 10 2>&1`;
    my @failed = $said =~ /^(\S[^\n]*?) \(depth \d+, \w+\) native\n\s+(?:fail|crash|time)/mg;
    return ($?, \@failed, $said);
}

my ($code, $failed, $said) = tests();
die "the tests fail with no bug planted:\n$said" if $code;
my ($caught, @missed) = 0;
for my $n (@only ? @only : $first .. $last) {
    my ($path, $old, $new) = split /\t/, $bugs[$n - 1], -1;
    my $was = slurp("$blood/$path");
    my ($from, $to) = (plain($old), plain($new));
    my $at = index($was, $from);
    if ($at < 0) { print "$n GONE $path: $old\n"; next }
    spit("$blood/$path", substr($was, 0, $at) . $to . substr($was, $at + length $from));
    ($code, $failed, $said) = tests();
    spit("$blood/$path", $was);
    my $how = $said =~ /refused=[1-9]|rejected/ ? 'does not compile' : @$failed ? join('; ', @$failed[0 .. ($#$failed > 1 ? 1 : $#$failed)]) : 'exit ' . ($code >> 8);
    if ($how eq 'does not compile') { print "$n $how: $path: $old -> $new\n"; next }
    if ($code) { $caught++; print "$n caught $path: $old -> $new\n      by $how\n" } else { push @missed, $n; print "$n MISSED $path: $old -> $new\n" }
    $| = 1;
}
print "$caught caught, ", scalar(@missed), " missed (@missed)\n";
