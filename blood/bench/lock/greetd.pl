#!/usr/bin/env perl
# A pretended greetd, by greetd 0.10.3's source: it plays PAM from a script and
# writes down what it is asked. Its secrets are made up.
# usage: greetd.pl SOCKET SCRIPT LOG
# script: lines of WORD<tab>TEXT<tab>ANSWER; "try" begins the next attempt's PAM
use strict; use warnings;
use IO::Socket::UNIX; use IO::Select; use JSON::PP; use Time::HiRes qw(sleep);
# greetd.pl ask SOCKET: ends with 0 if one of these listens there.
if (@ARGV == 2 && $ARGV[0] eq 'ask') { $SIG{ALRM} = sub { exit 1 }; alarm 3; my $c = IO::Socket::UNIX->new(Peer => $ARGV[1]) or exit 1; my $q = '{"type":"pretended"}'; syswrite($c, pack('L', length $q) . $q);
  my $got = ''; while (length $got < 13) { sysread($c, $got, 64, length $got) or exit 1 } exit($got eq pack('L', 9) . 'greetd.pl' ? 0 : 1) }
my ($path, $script, $log) = @ARGV;
my @tries = ([]); my %on;
open(my $s, '<', $script) or die; while (<$s>) { chomp; my @w = split /\t/, $_, -1;
  if ($w[0] eq 'try') { push @tries, [] } elsif ($w[0] eq 'on') { $on{$w[1]} = $w[2] } else { push @{$tries[-1]}, [@w] } }
my $try = 0; my ($set, $due) = (undef, 0);
open(my $l, '>', $log) or die; $l->autoflush(1);
my $json = JSON::PP->new->canonical->utf8;
# Its name appears once it listens.
my $listen = IO::Socket::UNIX->new(Local => "$path.new", Listen => 8) or die "listen: $!"; rename("$path.new", $path) or die;
my $all = IO::Select->new($listen);
sub error { return { type => 'error', error_type => $_[0], description => $_[1] } }
sub said { my $a = shift; $set->{last} = $a; $a }
sub text { JSON::PP->new->utf8->allow_nonref->decode("\"$_[0]\"") }
# PAM goes on until it needs an answer.
sub goes { while (1) { my $x = shift @{$set->{steps}}; if (!$x) { $set->{done} = 1; return said({ type => 'success' }) }
  my ($w, $t) = @$x;
  if ($w eq 'pause') { sleep($t / 1000); next }
  if ($w eq 'hold') { print $l "hold\n"; return 'hold' }
  if ($w eq 'hang') { return 'hang' }
  if ($w eq 'deny') { $set->{dead} = 1; return said(error('auth_error', 'pam_authenticate: AUTH_ERR')) }
  if ($w eq 'break') { $set->{dead} = 1; return said(error('error', text($t))) }
  $set->{asked} = $x;
  if ($w eq 'raw') { return $t }
  return said({ type => 'auth_message', auth_message_type => $w, auth_message => text($t) }) } }
sub answer { my $q = shift; my $w = $q->{type} // '';
  if ($w eq 'create_session') { return error('error', 'a session is already being configured') if $set;
    my $steps = $tries[$try < @tries ? $try : $#tries]; $try++; $set = { user => $q->{username}, steps => [map { [@$_] } @$steps] }; return goes() }
  if ($w eq 'post_auth_message_response') { return error('error', 'no session under configuration') if !$set; return $set->{last} if $set->{dead} || !$set->{asked};
    my $x = delete $set->{asked};
    if ($x->[0] eq 'secret' || $x->[0] eq 'visible') {
      if (($q->{response} // '') ne text($x->[2])) { $set->{dead} = 1; return said(error('auth_error', 'pam_authenticate: AUTH_ERR')) } }
    return goes() }
  if ($w eq 'start_session') { my $was = $set; $set = undef; return error('error', 'no session under configuration') if !$was;
    return error('error', 'session is not ready') if !$was->{done}; my $o = $on{start}; return $o if defined $o && $o ne 'hang'; $due++; return $o // { type => 'success' } }
  if ($w eq 'cancel_session') { my $was = $set; $set = undef; return $on{cancel} if $on{cancel};
    return error('error', 'unable to send message: Connection refused (os error 111)') if $was && $was->{dead}; return { type => 'success' } }
  undef }
my %in;
while (my @ready = $all->can_read) { for my $c (@ready) {
  if ($c == $listen) { my $n = $listen->accept or next; $all->add($n); $in{$n} = ''; next }
  my $got = sysread($c, $in{$c}, 65536, length $in{$c});
  if (!$got) { $all->remove($c); delete $in{$c}; close $c; next }
  while (length($in{$c} // '') >= 4) { my $n = unpack('L', $in{$c}); last if length($in{$c}) < 4 + $n;
    my $body = substr($in{$c}, 4, $n); substr($in{$c}, 0, 4 + $n) = '';
    if ($body eq '{"type":"pretended"}') { syswrite($c, pack('L', 9) . 'greetd.pl'); next }
    my $q = eval { $json->decode($body) }; my $a = $q ? answer($q) : undef;
    print $l "asked ", ($q ? $json->encode($q) : "garbage"), "\n";
    print $l "now ", ($set ? "setting up $set->{user}" : "idle"), ", $due due\n";
    if (defined $a && $a eq 'hold') { next }
    if (!defined $a || $a eq 'hang') { $all->remove($c); delete $in{$c}; close $c }
    elsif ($a eq 'long') { syswrite($c, pack('L', 1 << 30)) }
    else { my $b = ref $a ? $json->encode($a) : $a; syswrite($c, pack('L', length $b) . $b) } } } }
