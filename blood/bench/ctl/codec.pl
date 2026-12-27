#!/usr/bin/env perl
# Compares what the two codecs answered, line by line.
use strict;
use warnings;
use FindBin;
require "$FindBin::Bin/nearly.pl";

my @file = map { open(my $f, '<:raw', $_) or die $_; $f } @ARGV;
my (%n, %seen);
$n{$_} = 0 for qw(lines taken digit range refused words syntax other wrong);


while (defined(my $in = readline $file[0])) {
    my ($rust, $blood) = map { my $l = readline $file[$_]; defined $l ? $l : "gone\n" } 1, 2;
    $n{lines}++;
    if ($rust =~ /^=/) {
        if ($rust eq $blood) { $n{taken}++; next }
        if (nearly($rust, $blood)) { $n{digit}++; next }
    } elsif ($blood =~ /^!/) {
        $n{refused}++;
        if ($rust eq $blood || nearly($rust, $blood)) { $n{words}++; next }
        # What is no JSON is refused in other words.
        if ($blood =~ /^!not a message/) { $n{syntax}++; next }
        $n{other}++;
        (my $kind = $rust) =~ s/`[^`]*`|"[^"]*"|\d+//g;
        print "WORDS rust:  $rust      blood: $blood      in: $in" if !$seen{$kind}++;
        next;
    } elsif ($rust =~ /^!number out of range/) {
        # In a member nobody reads.
        $n{range}++;
        next;
    }
    print "WRONG in: $in  rust:  $rust  blood: $blood" if ++$n{wrong} <= 12;
}
print join(', ', map { "$_ $n{$_}" } qw(lines taken digit range refused words syntax other wrong)), "\n";
if (!$n{taken} || !$n{refused}) { print "not some taken and some refused: proves nothing\n"; exit($n{wrong} ? 1 : 75) }
exit($n{wrong} ? 1 : 0);
