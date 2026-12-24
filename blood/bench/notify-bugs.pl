#!/usr/bin/env perl
# notify-bugs.pl BLOOD_DIR SCRATCH [N...]: plants each bug of notify-bugs.txt in a
# copy of the package and says whether its tests notice. Needs blood on PATH.
use strict; use warnings; use File::Basename;
my ($dir, $scratch, @only) = @ARGV; my $here = dirname($0);
open my $f, '<', "$here/notify-bugs.txt" or die; local $/; my @bugs = split /^====\n/m, <$f>; my ($caught, $n) = (0, 0);
system("rm -rf $scratch; cp -r $dir $scratch") == 0 or die;
for my $i (0..$#bugs) { next if @only && !grep { $_ == $i + 1 } @only;
  my ($name, $old, $new) = $bugs[$i] =~ /^(\S+)\n<<<\n(.*?)\n>>>\n(.*)\n\z/s or die "bug $i";
  my $path = "$scratch/scootnotify/$name"; open my $r, '<', $path or die $path; my $was = <$r>; close $r;
  my $at = index $was, $old; die "bug $i: not found: $old" if $at < 0; my $now = $was; substr($now, $at, length $old) = $new;
  open my $w, '>', $path; print $w $now; close $w;
  my $said = `cd $scratch/scootnotify && blood test . --timeout 120 2>&1`; my $ok = $? == 0;
  my ($first) = $said =~ /^scootnotify\.(.*?) \(depth.*\n\s+fail/m; $first //= $said =~ /refused/ ? 'DOES NOT COMPILE: ' . ($said =~ /(refused .*)/)[0] : '';
  $n++; $caught++ unless $ok; print $i + 1, " $name: ", $ok ? "MISSED: $old => $new" : "caught by: $first", "\n"; $| = 1;
  open $w, '>', $path; print $w $was; close $w }
print "$caught of $n caught\n"; system("rm -rf $scratch");
