#!/usr/bin/env perl
# memory-look.pl PID WORD...: how often each word is in the memory of a process,
# as bytes and as the wide characters some keep text in. Needs the right to look.
use strict; use warnings; no warnings 'portable';
my ($pid, @what) = @ARGV; my ($size, %n) = (0); open(my $m, '<', "/proc/$pid/maps") or die "maps: $!"; open(my $d, '<:raw', "/proc/$pid/mem") or die "mem: $!";
while (<$m>) { my ($a, $b, $r, $name) = /^(\w+)-(\w+) (\S+) \S+ \S+ \S+\s*(.*)/; next if $r !~ /^r/ || $name =~ /vvar|vsyscall/; my $len = hex($b) - hex($a); sysseek($d, hex $a, 0) or next; my $x = '';
  while (length $x < $len) { my $g = sysread($d, $x, $len - length $x, length $x); last if !$g } $size += length $x;
  for my $w (@what) { for my $as ($w, join('', map { "$_\0\0\0" } split //, $w)) { my $at = 0; while (($at = index($x, $as, $at)) >= 0) { $n{$w}++; $at++ } } } }
printf "%d kB, %s\n", $size / 1024, join(', ', map { "$_: " . ($n{$_} // 0) } @what);
