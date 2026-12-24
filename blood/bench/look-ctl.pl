#!/usr/bin/env perl
# scoot look, the Rust one and the Blood one, side by side: each gets a world
# of its own that starts the same, the same commands, and the same helpers and
# peers played by this script. What they print, how they exit, what they ask of
# the helpers and peers, and every file they leave must be the same.
#   look-ctl.pl RUST_SCOOT BLOOD_SCOOTCTL LOOKS_DIR [--only TEXT] [--control] [--show]
# --control runs Rust against itself, to show what differs by chance.
use strict; use warnings;
use File::Temp qw(tempdir); use File::Path qw(make_path); use Cwd qw(abs_path);
use IO::Socket::UNIX; use IO::Select; use Time::HiRes qw(time sleep);

my ($rust, $blood, $shipped, @rest) = @ARGV;
my ($only, $control, $show) = ('', 0, 0);
while (@rest) { my $o = shift @rest; if ($o eq '--only') { $only = shift @rest } elsif ($o eq '--control') { $control = 1 } elsif ($o eq '--show') { $show = 1 } }
$rust = abs_path($rust); $blood = abs_path($blood); $shipped = abs_path($shipped);
my $top = tempdir('/tmp/blood-looks-ctl.XXXXXX', CLEANUP => 1);
my $here = $0; $here =~ s{[^/]*$}{};

sub put { my ($path, $text, $mode) = @_; (my $dir = $path) =~ s{/[^/]*$}{}; make_path($dir); open my $f, '>', $path or die "$path: $!"; print $f $text; close $f; chmod $mode, $path if $mode }
sub get { my ($path) = @_; open my $f, '<', $path or return ''; local $/; my $t = <$f>; $t // '' }

# The helpers: each tells what it was asked, and answers as the case wants.
my $say = 'echo "$(basename "$0") $*" >> "$LOG"';
my %helper = (
  'fc-match' => "$say\ncase \"\$*\" in *Gone*|*gone*) printf '/f/other.ttf\\nOther\\n';; *Lost*) exit 1;; *Empty*) printf '\\n\\n';; *) printf '/f/%s.ttf\\n%s\\n' \"\${2// /-}\" \"\$2\";; esac",
  'scootbg' => "$say\ncase \"\$2\" in *bad*) echo 'cannot decode it' >&2; echo more >&2; exit 1;; esac",
  'scootbar' => $say . "\n" . 'case "$BAR" in popup) if grep -q popup-radius "$4"; then echo "scootbar: unknown field `popup-radius` at line 3" >&2; exit 1; fi;; section) if grep -q "^\\[state\\]" "$4"; then echo "scootbar: TOML parse error: unknown field `state`, expected one of" >&2; exit 1; fi;; never) echo "scootbar: colors.accent: no" >&2; exit 1;; font) echo "scootbar: no font: none of the usual font files is usable (install one); tried /a, /b" >&2; exit 1;; esac',
  'foot' => $say . "\n" . 'if [ "$1" = --version ]; then case "$FOOT" in old) echo "foot version: 1.16.2 -pgo";; *) echo "foot version: 1.26.0 +pgo +ime";; esac; exit; fi; case "$FOOT" in refuses) echo "err: $3:1: [colors-dark]: invalid section name: colors-dark" >&2; grep -q colors-dark "$3" && exit 1;; never) echo "err: no" >&2; exit 1;; esac; exit 0',
  'dconf' => $say . "\n" . 'f="$HOME/dconf$(echo "$2" | tr / _)"; case "$1" in read) [ -f "$f" ] && cat "$f";; write) [ "$DCONF" = broken ] && { echo "dconf: no" >&2; exit 1; }; printf "%s\n" "$3" > "$f";; reset) rm -f "$f";; esac; exit 0',
  'makoctl' => $say . "\n" . '[ "$MAKO" = on ] || { echo "no mako" >&2; exit 1; }',
  'systemctl' => $say . "\n" . 'case "$*" in *is-active*) [ "$UNITS" = on ] || { echo inactive; exit 3; }; echo active;; esac',
  'fcitx5-remote' => $say, 'dbus-send' => $say, 'busctl' => $say, 'gdbus' => $say, 'notify-send' => $say, 'pgrep' => "$say\nexit 1", 'pkill' => "$say\nexit 1",
);

my $PLAIN = get("$shipped/afterglow/look.toml");
my $PNG = pack('H*', '89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360f8cf500f00038001805a34a3300000000049454e44ae426082');

# A look over afterglow, with a few lines of its own.
sub look { my ($name, $more, $extends) = @_; "schema = 1\nname = \"$name\"\ntitle = \"The $name\"\nextends = \"" . ($extends // 'afterglow') . "\"\n" . ($more // '') }

sub world {
  my ($dir, $exe) = @_;
  make_path("$dir/$_") for qw(bin home/.config/scoot home/.local/share run state cache);
  link $exe, "$dir/bin/scoot" or symlink($exe, "$dir/bin/scoot");
  put("$dir/bin/$_", "#!/bin/sh\n$helper{$_}\n", 0755) for keys %helper;
  my $u = "$dir/home/.local/share/scoot/user-looks";
  put("$u/mine/look.toml", look('mine'));
  put("$u/paper/look.toml", look('paper', "[wallpaper]\nimage = \"wall.png\"\nmode = \"fill\"\ntransition = \"wipe\"\nduration-ms = 900\n")); put("$u/paper/wall.png", $PNG);
  put("$u/flat/look.toml", look('flat', "[wallpaper]\ncolor = \"#102030\"\n"));
  put("$u/badpaper/look.toml", look('badpaper', "[wallpaper]\nimage = \"bad.png\"\n")); put("$u/badpaper/bad.png", $PNG);
  put("$u/nopaper/look.toml", look('nopaper', "[wallpaper]\nimage = \"none.png\"\n"));
  put("$u/variants/look.toml", look('variants', "[wallpaper]\nimage = \"day.png\"\naspects = \"16x9 9x16\"\n[wallpaper.variant.night]\nimage = \"night.png\"\ntime = \"night\"\n")); put("$u/variants/$_", $PNG) for qw(day.png night.png day-16x9.png day-9x16.png);
  put("$u/fontless/look.toml", look('fontless', "[fonts]\nui = \"Gone Sans\"\nmono = \"Gone Mono\"\n"));
  put("$u/lost/look.toml", look('lost', "[fonts]\nui = \"Lost A\"\nsans = \"Lost A\"\nmono = \"Empty B\"\n"));
  put("$u/dim/look.toml", look('dim', "[palette]\nforeground = \"#303030\"\n"));
  put("$u/faint/look.toml", look('faint', "[palette]\ndim = \"#4a4a4a\"\n"));
  put("$u/old/look.toml", look('old', '', 'dusk')); put("$u/chain/look.toml", look('chain', "[night]\ntemperature = 3500\n[effects]\nshadow = \"soft\"\nmotion = \"spring\"\nmotion-duration-ms = 200\nbackdrop = \"frosted\"\nbackdrop-tint = 0.7\n[state]\nhover = { role = \"accent\", alpha = 0.1 }\n", 'paper'));
  put("$u/broken/look.toml", "schema = \n"); put("$u/other/look.toml", look('another')); put("$u/lonely/look.toml", look('lonely', '', 'nobody')); put("$u/loop/look.toml", look('loop', '', 'loop'));
  put("$u/afterglow-too/look.toml", look('afterglow-too', "[apps.scootbar]\n\"bar.height\" = 40\n[apps.scoot]\n\"wallpaper.image\" = \"own.png\"\n")); put("$u/afterglow-too/own.png", $PNG);
  put("$u/noown/look.toml", look('noown', "[apps.scoot]\n\"wallpaper.image\" = \"own.png\"\n"));
  put("$u/leafy/look.toml", look('leafy')); put("$u/leafy/apps/helix.toml", "\"ui.text\" = \"#ffffff\"\n"); put("$u/leafy/apps/btop.theme", "theme[main_bg]=\"#000000\"\n");
  my $i = "$dir/home/.local/share/scoot/installed-looks";
  put("$i/guest/look.toml", look('guest', "license = \"MIT\"\n")); put("$i/guest/apps/helix.toml", "\"ui.text\" = \"#ffffff\"\n"); put("$i/mine/look.toml", look('mine', "license = \"MIT\"\n"));
}

# What a world holds, by path; what changes with every run is made the same.
sub same { my ($t, $dir) = @_; $t =~ s/\Q$dir\E/W/g; $t =~ s/scoot-look-[a-z]+\.[0-9]+-[0-9]+(-[0-9]+)?/SCRATCH/g; $t =~ s/"id": ?"[0-9a-z]+"/"id":ID/g; $t =~ s/-[0-9a-f]{16}\b/-KEY/g; $t }
sub tree {
  my ($dir) = @_; my %t; my @todo = map { "$dir/$_" } qw(home run state cache out);
  while (@todo) { my $p = shift @todo; my $n = same($p, $dir);
    if (-l $p) { $t{$n} = 'link ' . same(readlink($p), $dir) } elsif (-S $p) { $t{$n} = 'socket' }
    elsif (-d $p) { $t{$n} = 'folder'; opendir my $d, $p; push @todo, map { "$p/$_" } sort grep { !/^\.\.?$/ } readdir $d }
    elsif (-f $p) { my $m = sprintf '%03o', (stat $p)[2] & 0777; my $c = get($p); $t{$n} = "file $m " . same($c, $dir) } }
  \%t }

# The compositor and the bars, as far as a look asks them: one reply for each
# line that comes. SCRIPT is what each says, by its socket's name.
sub play {
  my ($dir, $peers) = @_; my %l;
  for my $name (keys %$peers) { my $path = "$dir/run/$name"; unlink $path; next if $peers->{$name} eq 'stale' && do { IO::Socket::UNIX->new(Local => $path, Listen => 5) and 1 }; $l{$name} = IO::Socket::UNIX->new(Local => $path, Listen => 5) or die "$path: $!" }
  my $pid = fork; return $pid if $pid;
  my $s = IO::Select->new(values %l); my %of = map { $l{$_} => $_ } keys %l; my %from; my %buf;
  while (1) { for my $h ($s->can_read) {
      if (my $n = $of{$h}) { my $c = $h->accept or next; $from{$c} = $n; $buf{$c} = ''; $s->add($c); next }
      my $got = sysread $h, my $b, 65536; if (!$got) { $s->remove($h); close $h; next }
      $buf{$h} .= $b;
      while ($buf{$h} =~ s/^(.*)\n//) { open my $f, '>>', "$dir/log"; print $f "$from{$h} < $1\n"; close $f; my $r = $peers->{$from{$h}}; if ($r eq 'hangup') { $s->remove($h); close $h; last } $r = $1 =~ /"hello"/i ? '' : $r; syswrite $h, "$r\n" if $r ne '' }
  } } }

sub run {
  my ($dir, $env, $peers, @cmd) = @_;
  unlink "$dir/log"; my @pids = $peers ? (play($dir, $peers)) : ();
  my $pid = fork;
  if (!$pid) {
    %ENV = (PATH => "$dir/bin:/run/current-system/sw/bin", HOME => "$dir/home", XDG_RUNTIME_DIR => "$dir/run", XDG_STATE_HOME => "$dir/state", XDG_CACHE_HOME => "$dir/cache", SCOOT_LOOKS_DIR => $shipped, LOG => "$dir/log", TMPDIR => '/tmp', WAYLAND_DISPLAY => 'wayland-9', %$env);
    chdir $dir; open STDIN, '<', '/dev/null'; open STDOUT, '>', "$dir/stdout"; open STDERR, '>', "$dir/stderr"; my @c = map { s/\bW\//$dir\//r } @cmd; exec "$dir/bin/scoot", 'look', @c; exit 127 }
  local $SIG{ALRM} = sub { kill 'KILL', $pid }; alarm 60; waitpid $pid, 0; alarm 0; my $code = $? >> 8 || ($? ? "signal $?" : 0);
  for (@pids) { kill 'TERM', $_; waitpid $_, 0 }
  my $log = join '', sort map { "$_\n" } split /\n/, get("$dir/log");
  { exit => $code, stdout => same(get("$dir/stdout"), $dir), stderr => same(get("$dir/stderr"), $dir), log => same($log, $dir) }
}

my @cases; require "${here}look-ctl-cases.pl"; @cases = cases();
my ($n, $bad, $steps) = (0, 0, 0); my @names = ('rust', $control ? 'rust again' : 'blood');
for my $case (@cases) {
  my ($name, @steps) = @$case; next if $only ne '' && $name !~ /\Q$only\E/; $n++;
  my @d = map { my $d = "$top/$n/" . ('a', 'b')[$_]; world($d, $_ && !$control ? $blood : $rust); $d } 0, 1;
  my $k = 0; my $wrong = 0;
  for my $step (@steps) { $k++; $steps++;
    if (ref $step eq 'CODE') { $step->($_) for @d; next }
    my ($env, $peers, @cmd) = ref $step eq 'HASH' ? ($step->{env} // {}, $step->{peers}, split ' ', $step->{run}) : ({}, undef, split ' ', $step);
    my @r = map { run($_, $env, $peers, @cmd) } @d; my @t = map { tree($_) } @d;
    for my $part (qw(exit stdout stderr log)) { next if $r[0]{$part} eq $r[1]{$part}; $wrong = 1; print "$name, step $k (@cmd): $part differs\n  $names[0]: $r[0]{$part}\n  $names[1]: $r[1]{$part}\n" }
    my %all = (%{$t[0]}, %{$t[1]});
    for my $p (sort keys %all) { my ($x, $y) = map { $_->{$p} // 'nothing' } @t; next if $x eq $y; $wrong = 1; print "$name, step $k (@cmd): $p differs\n  $names[0]: " . substr($x, 0, 600) . "\n  $names[1]: " . substr($y, 0, 600) . "\n" }
    if ($show) { print "-- $name, step $k: @cmd\n$r[0]{stdout}$r[0]{stderr}asked:\n$r[0]{log}(exit $r[0]{exit})\n" }
    last if $wrong }
  $bad += $wrong; }
print "$n cases, $steps steps: " . ($n - $bad) . " the same, $bad not\n"; exit($bad ? 1 : 0);
