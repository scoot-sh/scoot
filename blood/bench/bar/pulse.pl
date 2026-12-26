#!/usr/bin/env perl
# A sound server small enough to test a bar against: one sink, one source.
# usage: pulse.pl SOCKET LOG. A line in SOCKET.do ("level N", "mute 0|1") is
# a change by another client. Every change the bar asks for goes to LOG.
use strict; use warnings;
use IO::Socket::UNIX; use IO::Select;
my ($path, $log) = @ARGV;
$SIG{PIPE} = 'IGNORE'; # A bar may go while it is told of a change.
unlink $path;
my $server = IO::Socket::UNIX->new(Local => $path, Listen => 4) or die "listen: $!";
my $select = IO::Select->new($server);
my %in; my %watch;
my ($level, $mute) = (32113, 0);
open(my $out, '>', $log) or die; $out->autoflush(1);
sub frame { my ($to, $cmd, $tag, $body) = @_;
  $body = 'L' . pack('N', $cmd) . 'L' . pack('N', $tag) . $body;
  syswrite $to, pack('N N N N N', length $body, 0xffffffff, 0, 0, 0) . $body; }
sub event { frame($_, 66, 0xffffffff, 'L' . pack('N', 0x10) . 'L' . pack('N', 3)) for values %watch; }
sub answer { my ($to, $cmd, $tag, $body) = @_;
  my $reply = '';
  if ($cmd == 8) { $reply = 'L' . pack('N', 35) }
  elsif ($cmd == 9) { $reply = 'L' . pack('N', 7) }
  elsif ($cmd == 20) { $reply = "tFake\0t1\0tu\0th\0a\5\2" . pack('N', 48000) . "ttest_sink\0ttest_source\0L" . pack('N', 1) . "m\2\1\2" }
  elsif ($cmd == 21 || $cmd == 23) {
    my ($i, $n, $d) = $cmd == 21 ? (3, 'test_sink', 'Test Speakers') : (4, 'test_source', 'Test Mic');
    $reply = 'L' . pack('N', $i) . "t$n\0t$d\0a\5\2" . pack('N', 48000) . "m\2\1\2L" . pack('N', 0xffffffff) . "v\2" . pack('NN', $level, $level) . ($mute ? '1' : '0') }
  elsif ($cmd == 35) { $watch{$to} = $to }
  elsif ($cmd == 36 || $cmd == 38) { $level = unpack('N', substr($body, -4)); print $out "level $level\n" }
  elsif ($cmd == 39 || $cmd == 40) { $mute = substr($body, -1) eq '1' ? 1 : 0; print $out "mute $mute\n" }
  frame($to, 2, $tag, $reply);
  event() if $cmd == 36 || $cmd == 39; }
while (1) {
  if (open(my $do, '<', "$path.do")) { my $line = <$do> // ''; close $do; unlink "$path.do";
    $level = int(($1 * 65536 + 50) / 100) if $line =~ /level (\d+)/; $mute = $1 if $line =~ /mute (\d)/; event(); }
  for my $s ($select->can_read(0.02)) {
    if ($s == $server) { $select->add(scalar $server->accept); next }
    my $n = sysread $s, my $chunk, 65536;
    if (!$n) { $select->remove($s); delete $in{$s}; delete $watch{$s}; close $s; next }
    $in{$s} .= $chunk;
    while (length($in{$s}) >= 20) {
      my $len = unpack 'N', $in{$s}; last if length($in{$s}) < 20 + $len;
      my $body = substr $in{$s}, 20, $len; $in{$s} = substr $in{$s}, 20 + $len;
      answer($s, unpack('xN', $body), unpack('x6N', $body), substr($body, 10)); } } }
