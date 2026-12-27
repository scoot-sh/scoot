#!/usr/bin/env perl
# Prints random steps for bg-daemon.sh: bg-any.pl [STEPS] [SEED]
use strict; use warnings;
my ($n, $seed) = @ARGV; srand($seed // 1); $n //= 40;
sub one { $_[rand @_] }
sub color { sprintf '#%06x', int rand 1 << 24 }
sub pic { '$PICS/' . one(qw(a.png a8.png d.png alpha.png c.gif b.webp none.png)) }
sub style { (rand() < .5 ? ' --mode ' . one(qw(fill fit center stretch tile)) : '') . (rand() < .3 ? ' --filter ' . one(qw(nearest bilinear catmull-rom lanczos3)) : '') . (rand() < .3 ? ' --fill ' . color() : '') }
sub place { (rand() < .4 ? ' --output ' . one(qw(headless headless-2)) : '') . (rand() < .3 ? ' --workspace ' . one(1 .. 3) : '') }
sub table { rand() < .5 ? '"color":"' . color() . '"' : '"image":"\'' . pic() . '\'","mode":"' . one(qw(fill fit center tile)) . '"' }
for (1 .. $n) {
  my $r = rand;
  if ($r < .3) { print "set '", color(), "'", place(), "\n" }
  elsif ($r < .6) { print 'set ', pic(), style(), place(), "\n" }
  elsif ($r < .7) { print 'clear', place(), "\n" }
  elsif ($r < .82) { print '@action focus-workspace-index ', one(1 .. 3), ' --output ', one(1, 2), "\n" }
  elsif ($r < .87) { print '@scale ', one(1, 2), ' ', one(1, 1.25, 1.5, 2), "\n" }
  elsif ($r < .9) { print "\@restart\n\@sleep .5\n" }
  elsif ($r < .93) { print "\@state\n" }
  else {
    my @t = table();
    push @t, '"output":{"headless-2":{' . table() . '}}' if rand() < .5;
    push @t, '"workspace":{"' . one(1 .. 3) . '":{' . table() . '}}' if rand() < .5;
    print "apply-config '{", join(',', @t), "}'\n\@sleep .5\n";
  }
}
