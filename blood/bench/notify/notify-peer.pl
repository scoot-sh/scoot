#!/usr/bin/env perl
# notify-peer.pl SOCKET LOG KIND: stands in for the bar or the compositor. Writes
# down each line it is sent, and answers as that program would.
use strict; use warnings; use IO::Socket::UNIX; use IO::Select; use Socket;
$SIG{PIPE} = 'IGNORE';
my ($path, $log, $kind) = @ARGV; unlink $path;
my $door = IO::Socket::UNIX->new(Type => SOCK_STREAM, Local => $path, Listen => 16) or die "$path: $!";
open my $out, '>>', $log or die; $out->autoflush(1);
my $all = IO::Select->new($door); my %have;
my %said = (
  windows => '{"type":"windows","windows":[{"id":4,"app_id":"org.example.Mail","focused":false,"output":1,"workspace":1,"floating":false,"rect":{"x":900,"y":0,"width":400,"height":300}},{"id":5,"app_id":"chat","focused":true,"output":1,"workspace":1,"floating":false,"rect":{"x":0,"y":0,"width":400,"height":300}},{"id":6,"app_id":"chat","focused":false,"output":1,"workspace":1,"floating":true,"rect":{"x":0,"y":0,"width":40,"height":30}}]}',
  outputs => '{"type":"outputs","outputs":[]}', layout => '{"type":"layout","outputs":[]}');
while (1) { for my $c ($all->can_read) {
  if ($c == $door) { my $n = $door->accept or next; $all->add($n); $have{$n} = ''; next }
  my $got = sysread $c, my $d, 65536;
  if (!$got) { $all->remove($c); delete $have{$c}; close $c; next }
  $have{$c} .= $d;
  while ($have{$c} =~ s/^([^\n]*)\n//) { my $l = $1; print $out "$l\n"; my ($t) = $l =~ /"type":"([^"]*)"/;
    my $a = $said{$t // ''} // '{"type":"ok"}';
    $a = '{"type":"error","message":"module notifications is not placed"}' if $kind eq 'bare' && $t eq 'set';
    $a = '{"type":"layout","outputs":[{"output":"headless","origin":{"x":0,"y":0},"size":{"width":1000,"height":700},"bar":{"x":0,"y":0,"width":1000,"height":30},"modules":[{"id":"clock","x":10,"y":4,"width":60,"height":22},{"id":"notifications","x":600,"y":4,"width":26,"height":22}]}]}' if $kind eq 'bells' && ($t // '') eq 'layout';
    syswrite $c, "$a\n" }
} }
