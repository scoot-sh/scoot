#!/usr/bin/env perl
# What a look costs with the Rust scoot and with the Blood scootctl: time from
# start to end, processor time and most memory, the median of many runs taken
# in turns. The helpers (fonts, bar, foot, dconf) are stand-ins that do nothing,
# so that their own time does not hide the difference.
#   look-cost.pl RUST_SCOOT BLOOD_SCOOTCTL LOOKS_DIR [RUNS]
use strict; use warnings; use File::Temp 'tempdir'; use File::Path 'make_path'; use Time::HiRes 'time';
if (!$ENV{LOOK_COST_ALONE}) { $ENV{LOOK_COST_ALONE} = 1; exec 'unshare', '-Urpf', '--mount-proc', '--kill-child', $^X, $0, @ARGV; die 'unshare' }
my ($rust, $blood, $looks, $runs) = @ARGV; $runs //= 41;
my $top = tempdir('/tmp/blood-looks-cost.XXXXXX', CLEANUP => 1);
make_path("$top/bin");
my %said = ('fc-match' => 'case "$1" in *file*) echo /f/a.ttf;; esac; case "$1" in *family*) echo "$2";; esac', foot => '[ "$1" = --version ] && echo "foot version: 1.26.0"; exit 0');
for my $n (qw(fc-match foot scootbar scootbg dconf notify-send busctl systemctl pgrep pkill makoctl)) { open my $f, '>', "$top/bin/$n"; print $f "#!/bin/sh\n" . ($said{$n} // 'exit 0') . "\n"; close $f; chmod 0755, "$top/bin/$n" }
# Each alone in a folder: a helper beside it would be taken for the real one.
sub alone { my ($who, $exe) = @_; make_path("$top/$who-bin"); system 'cp', $exe, "$top/$who-bin/scoot"; "$top/$who-bin/scoot" }
($rust, $blood) = (alone('rust', $rust), alone('blood', $blood));
sub median { my @s = sort { $a <=> $b } @_; $s[@s / 2] }
sub run { my ($exe, $home, @w) = @_; my $t = time; my $pid = fork;
  if (!$pid) { %ENV = (PATH => "$top/bin:/run/current-system/sw/bin", HOME => $home, XDG_RUNTIME_DIR => "$home/run", XDG_STATE_HOME => "$home/state", XDG_CACHE_HOME => "$home/cache", SCOOT_LOOKS_DIR => $looks, WAYLAND_DISPLAY => 'wayland-9'); open STDIN, '<', '/dev/null'; open STDOUT, '>', '/dev/null'; open STDERR, '>', "$home/err"; exec $exe, @w; exit 127 }
  my @c = times; waitpid $pid, 0; my $ok = $? == 0; my @d = times; ((time - $t) * 1000, ($d[2] + $d[3] - $c[2] - $c[3]) * 1000, $ok) }
my %what = ('list' => ['look', 'list'], 'current' => ['look', 'current'], 'show' => ['look', 'show', 'linen'], 'validate' => ['look', 'validate', 'linen'], 'apply, seen before' => ['A'], 'apply, fresh' => ['F'], 'wiring' => ['look', 'wiring']);
for my $what ('list', 'current', 'show', 'validate', 'wiring', 'apply, seen before', 'apply, fresh') {
  my (%t, %c); my $n = 0; my $bad = 0;
  for my $p ([rust => $rust], [blood => $blood]) { my $h = "$top/$p->[0]"; make_path("$h/$_") for qw(run state cache); run($p->[1], $h, qw(look apply linen)); run($p->[1], $h, qw(look apply afterglow)) }
  for (1 .. $runs) { $n++; for my $p ([rust => $rust], [blood => $blood]) { my $h = "$top/$p->[0]"; my @w = @{$what{$what}};
      if ($w[0] eq 'A' || $w[0] eq 'F') { system 'rm', '-rf', "$h/cache/scoot/rendered" if $w[0] eq 'F'; @w = ('look', 'apply', $n % 2 ? 'linen' : 'afterglow') }
      my ($ms, $cpu, $ok) = run($p->[1], $h, @w); $bad++ if !$ok; print STDERR "$p->[0]: @w: " . `head -2 $h/err` if !$ok && $bad == 1; push @{$t{$p->[0]}}, $ms; push @{$c{$p->[0]}}, $cpu } }
  my $mean = sub { my $s = 0; $s += $_ for @_; $s / @_ };
  printf "%-20s Rust %6.1f ms, %5.1f of processor; Blood %6.1f ms, %5.1f%s\n", $what, median(@{$t{rust}}), $mean->(@{$c{rust}}), median(@{$t{blood}}), $mean->(@{$c{blood}}), $bad ? "; $bad FAILED" : '' }
