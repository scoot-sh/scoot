#!/usr/bin/env perl
# scoot look, the Rust one and the Blood one, side by side: each gets a world
# of its own that starts the same, the same commands, and the same helpers and
# peers played by this script. What they print, how they exit, what they ask of
# the helpers and peers, and every file they leave must be the same.
#   look-ctl.pl RUST_SCOOT BLOOD_SCOOTCTL LOOKS_DIR [--only TEXT] [--part 0/3] [--control] [--show]
# --control runs Rust against itself, to show what differs by chance.
use strict; use warnings;
# In a world of processes of its own: nothing here can signal one of the
# person's programs, and no timer outlives it.
if (!$ENV{LOOK_CTL_ALONE}) { $ENV{LOOK_CTL_ALONE} = 1; exec 'unshare', '-Urpf', '--mount-proc', '--kill-child', $^X, $0, @ARGV; die 'unshare' }
use File::Temp qw(tempdir); use File::Path qw(make_path); use Cwd qw(abs_path);
use IO::Socket::UNIX; use IO::Select; use Time::HiRes qw(time sleep);

my ($rust, $blood, $shipped, @rest) = @ARGV;
my ($only, $control, $show, $part, $parts) = ('', 0, 0, 0, 1); my @names; $| = 1;
while (@rest) { my $o = shift @rest; if ($o eq '--only') { $only = shift @rest } elsif ($o eq '--control') { $control = 1 } elsif ($o eq '--show') { $show = 1 } elsif ($o eq '--part') { ($part, $parts) = split m{/}, shift @rest } }
$rust = abs_path($rust); $blood = abs_path($blood); $shipped = abs_path($shipped);
my $top = tempdir('/tmp/blood-looks-ctl.XXXXXX', CLEANUP => 1);
(my $here = $0) =~ s{[^/]*$}{}; $here = abs_path($here || '.') . '/';

sub put { my ($path, $text, $mode) = @_; (my $dir = $path) =~ s{/[^/]*$}{}; make_path($dir); open my $f, '>', $path or die "$path: $!"; print $f $text; close $f; chmod $mode, $path if $mode }
sub get { my ($path) = @_; open my $f, '<', $path or return ''; local $/; my $t = <$f>; $t // '' }

our $PNG = pack('H*', '89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360f8cf500f00038001805a34a3300000000049454e44ae426082');
my $at = length($PNG) + 1;
# The helpers: each tells what it was asked, and answers as the case wants.
my $say = 'echo "$(basename "$0") $*" >> "$LOG"';
my %helper = (
  'fc-match' => 'fam="$2"; f="/f/$(echo "$2" | tr " " -).ttf"; case "$2" in *Gone*) f=/f/other.ttf; fam=Other;; Lost*|Empty*) [ "$LOSTALL" = 1 ] || { f=/f/other.ttf; fam=Other; };; esac; [ "$NOFONTS" = 1 ] && { case "$2" in Empty*) exit 0;; *) exit 1;; esac; }; case "$1" in *file*) echo "$f";; esac; case "$1" in *family*) echo "$fam";; esac',
  'scootbg' => "$say\n[ \"\$1\" = sample-image ] && { [ \"\$SAMPLE\" = no ] && { echo 'scootbg: cannot decode it' >&2; exit 1; }; [ \"\$SAMPLE\" = odd ] && { echo P5; exit; }; tail -c +$at \"\$2\"; exit; }\ncase \"\$2\" in *bad*) echo 'cannot decode it' >&2; echo more >&2; exit 1;; esac",
  'scootbar' => $say . "\n" . 'case "$BAR" in popup) if grep -q popup-radius "$4"; then echo "scootbar: unknown field `popup-radius` at line 3" >&2; exit 1; fi;; section) if grep -q "^\\[state\\]" "$4"; then echo "scootbar: TOML parse error: unknown field `state`, expected one of" >&2; exit 1; fi;; never) echo "scootbar: colors.accent: no" >&2; exit 1;; font) echo "scootbar: no font: none of the usual font files is usable (install one); tried /a, /b" >&2; exit 1;; esac',
  'foot' => $say . "\n" . 'if [ "$1" = --version ]; then case "$FOOT" in old) echo "foot version: 1.16.2 -pgo";; *) echo "foot version: 1.26.0 +pgo +ime";; esac; exit; fi; case "$FOOT" in refuses) echo "err: $3:1: [colors-dark]: invalid section name: colors-dark" >&2; grep -q colors-dark "$3" && exit 1;; never) echo "err: no" >&2; exit 1;; esac; exit 0',
  'dconf' => 'f="$HOME/dconf$(echo "$2" | tr / _)"; [ "$1 $3" = "write $(cat "$f" 2>/dev/null)" ] || ' . $say . "\n" . 'case "$1" in read) [ -f "$f" ] && cat "$f";; write) [ "$DCONF" = broken ] && { echo "dconf: no" >&2; exit 1; }; printf "%s\n" "$3" > "$f";; reset) rm -f "$f";; esac; exit 0',
  'makoctl' => $say . "\n" . '[ "$MAKO" = on ] || { echo "no mako" >&2; exit 1; }',
  'date' => 'echo "${CLOCK:-12:00}"',
  'fuzzel' => $say . "\n" . 'cat >> "$LOG"; case "$MENU" in no) exit 2;; none) exit 0;; broken) echo linen; exit 1;; *) echo "${MENU:-linen}"; echo more;; esac',
  'systemctl' => $say . "\n" . 'case "$2" in show-environment) [ "$MANAGER" = no ] || exit 0; echo "Failed to connect to bus: No medium found" >&2; exit 1;; show) echo "ActiveState=${ACTIVE:-active}"; echo "UnitFileState=$ENABLED"; echo "NextElapseUSecRealtime=$NEXT"; exit 0;; daemon-reload|enable|disable|restart|stop) [ "$2" = "$REFUSES" ] || exit 0; echo "Failed to $2 unit" >&2; exit 1;; esac; case "$UNITS" in on) ;; broken) echo "Job for it failed" >&2; exit 1;; *) echo "Failed to try-restart: Unit scoot-osd.service not found." >&2; exit 5;; esac',
  'fcitx5-remote' => $say, 'dbus-send' => $say, 'busctl' => $say . "\n" . '[ "$BUS" = on ] || { echo "Call failed: nobody has that name" >&2; exit 1; }', 'gdbus' => $say, 'notify-send' => $say, 'pgrep' => "$say\nexit 1", 'pkill' => "$say\nexit 1",
);

my $PLAIN = get("$shipped/afterglow/look.toml");

# A picture whose pixels stand behind it, as the scootbg played here finds them.
sub picture { my ($w, $h, $dot) = @_; my $t = "$PNG" . "P6\n$w $h\n255\n"; for my $y (0 .. $h - 1) { $t .= pack 'C3', $dot->($_ / $w, $y / $h) for 0 .. $w - 1 } $t }
# A look over afterglow, with a few lines of its own.
sub look { my ($name, $more, $extends) = @_; "schema = 1\nname = \"$name\"\ntitle = \"The $name\"\nextends = \"" . ($extends // 'afterglow') . "\"\n" . ($more // '') }

sub world {
  my ($dir, $exe) = @_;
  make_path("$dir/$_") for qw(bin tmp home/.config/scoot home/.local/share run state cache);
  link $exe, "$dir/bin/scoot" or symlink($exe, "$dir/bin/scoot");
  put("$dir/bin/$_", "#!/bin/sh\n$helper{$_}\n", 0755) for keys %helper;
  my $u = "$dir/home/.local/share/scoot/user-looks";
  put("$u/mine/look.toml", look('mine'));
  put("$u/paper/look.toml", look('paper', "[wallpaper]\nimage = \"wall.png\"\nmode = \"fill\"\ntransition = \"wipe\"\nduration-ms = 900\n")); put("$u/paper/wall.png", $PNG);
  put("$u/flat/look.toml", look('flat', "[wallpaper]\ncolor = \"#102030\"\n"));
  put("$u/badpaper/look.toml", look('badpaper', "[wallpaper]\nimage = \"bad.png\"\n")); put("$u/badpaper/bad.png", $PNG);
  put("$u/nopaper/look.toml", look('nopaper', "[wallpaper]\nimage = \"none.png\"\n"));
  put("$u/variants/look.toml", look('variants', "[wallpaper]\nimage = \"day.png\"\naspects = \"16:9, 9:16\"\n[wallpaper.variant.night]\nimage = \"night.png\"\ntime = \"night\"\n")); put("$u/variants/$_", $PNG) for qw(day.png night.png day-16x9.png day-9x16.png);
  put("$u/fontless/look.toml", look('fontless', "[fonts]\nui = \"Gone Sans\"\nmono = \"Gone Mono\"\n"));
  put("$u/lost/look.toml", look('lost', "[fonts]\nui = \"Lost A\"\nsans = \"Lost A\"\nmono = \"Empty B\"\n"));
  put("$u/dim/look.toml", look('dim', "[palette]\nforeground = \"#303030\"\n"));
  put("$u/faint/look.toml", look('faint', "[palette]\ndim = \"#4a4a4a\"\n"));
  put("$u/old/look.toml", look('old', '', 'dusk')); put("$u/chain/look.toml", look('chain', "[night]\ntemperature = 3500\n[effects]\nshadow = \"soft\"\nmotion = \"spring\"\nmotion-duration-ms = 200\nbackdrop = \"frosted\"\nbackdrop-tint = 0.7\n[state]\nhover = { role = \"accent\", alpha = 0.1 }\n", 'paper'));
  put("$u/broken/look.toml", "schema = \n"); put("$u/other/look.toml", look('another')); put("$u/lonely/look.toml", look('lonely', '', 'nobody')); put("$u/loop/look.toml", look('loop', '', 'loop'));
  put("$u/afterglow-too/look.toml", look('afterglow-too', "[apps.scootbar]\n\"bar.fill\" = \"gradient\"\n[apps.scoot]\n\"wallpaper.image\" = \"own.png\"\n")); put("$u/afterglow-too/own.png", $PNG);
  put("$u/noown/look.toml", look('noown', "[apps.scoot]\n\"wallpaper.image\" = \"own.png\"\n"));
  put("$u/leafy/look.toml", look('leafy')); put("$u/leafy/apps/helix.toml", "\"ui.text\" = \"#ffffff\"\n"); put("$u/leafy/apps/btop.theme", "theme[main_bg]=\"#000000\"\n");
  put("$dir/one/afterglow/look.toml", $PLAIN);
  my $i = "$dir/home/.local/share/scoot/installed-looks";
  put("$i/guest/look.toml", look('guest', "license = \"MIT\"\n")); put("$i/guest/apps/helix.toml", "\"ui.text\" = \"#ffffff\"\n"); put("$i/mine/look.toml", look('mine', "license = \"MIT\"\n"));
}

# A program with a theme, as far as a look can tell: it says when it is asked
# to read that again. The kernel must know it by its name, so it is a copy.
sub themed { my ($dir, $name, $signal) = @_; my $pid = fork; if (!$pid) { open STDIN, '<', '/dev/null'; open STDOUT, '>', '/dev/null'; $0 = $name; open my $c, '>', '/proc/self/comm'; print $c $name; close $c; $SIG{$signal} = sub { open my $f, '>>', "$dir/log"; print $f "$name read its theme\n"; close $f }; sleep 1 while 1 } sleep 0.05; $pid }

sub packed { my ($p) = @_; `tar -tvf '$p' 2>&1; tar -xOf '$p' 2>&1 | md5sum` }
# What a world holds, by path; what changes with every run is made the same.
sub same { my ($t, $dir) = @_; $t =~ s/\Q$dir\E/W/g; $t =~ s/scoot-look-[a-z]+\.[0-9]+-[0-9]+(-[0-9]+)?/SCRATCH/g; $t =~ s/"((?:preview-)?id)": ?"[0-9a-z]+"/"$1":ID/g; $t =~ s/-[0-9a-f]{16}\b/-KEY/g; $t =~ s/ \(os error \d+\)//g; $t =~ s/(cannot parse \S+: ).*?(: shadowed keys unchecked)/$1BAD TOML$2/gs; $t =~ s/(?:not a message: )?(?:expected (?:ident|value|[a-zA-Z ]+)|EOF while parsing an? [a-z]+) at (?:line \d+ column \d+|byte \d+)/BAD JSON/g; $t =~ s/\.user-looks-staging\/\d+-\d+|user-looks\/\.staging-\d+-(?:\d+|KEY)/STAGED/g; $t =~ s/\.part-\d+-\d+/.tar/g; $t =~ s/look\.toml: `[a-z.]+` takes one of [^"\n]*/look.toml: BAD TOML/g; $t =~ s/(cannot parse \S+: ).*/$1BAD TOML/gs if $t !~ /BAD TOML/; $t =~ s/^(notify-send .{250}).*/$1/gm; $t =~ s/look\.toml: TOML parse error.*?\n\n/look.toml: BAD TOML\n/gs; $t =~ s/look\.toml: TOML parse error[^"]*"/look.toml: BAD TOML"/g; $t =~ s/look\.toml: line \d+: [^"\n]*/look.toml: BAD TOML/g; $t }
# What the helpers were asked: Rust shows the bar and foot the files it keeps,
# Blood shows them a draft; and Rust forgets to ask foot's version in one case.
sub asked { my ($t) = @_; $t =~ s/W\/cache\/scoot\/rendered\/[a-z0-9-]+-KEY\/(xdg\/foot\/)?foot\.ini$/SHOWN\/@{[$1 ? 'foot-default' : 'foot']}.ini/gm; $t =~ s/W\/cache\/scoot\/rendered\/[a-z0-9-]+-KEY\/bar\.toml$/SHOWN\/bar.toml/gm; $t =~ s/W\/tmp\/SCRATCH\//SHOWN\//g; $t =~ s/^foot --version\n//gm; $t }
# The lines only one of two texts has.
sub apart { my ($x, $y) = @_; my (%x, %y); $x{$_}++ for split /\n/, $x; $y{$_}++ for split /\n/, $y; my $o = ''; $o .= "  $names[0]: $_\n" for grep { !$y{$_} } split /\n/, $x; $o .= "  $names[1]: $_\n" for grep { !$x{$_} } split /\n/, $y; my @l = split /\n/, $o; $o = join("\n", @l[0 .. 5]) . "\n  ...\n" if @l > 7; $o || "  the same lines in another order\n$x\n--\n$y\n" }
sub tree {
  my ($dir) = @_; my (%t, %more); my @todo = map { "$dir/$_" } qw(home run state cache out);
  while (@todo) { my $p = shift @todo; my $n = same($p, $dir);
    if (-l $p) { $t{$n} = 'link ' . same(readlink($p), $dir) } elsif (-S $p) { $t{$n} = 'socket' }
    elsif (-d $p) { $t{$n} = 'folder'; opendir(my $d, $p); push @todo, map { "$p/$_" } sort grep { !/^\.\.?$/ } readdir $d }
    elsif (-f $p) { my $m = sprintf '%03o', (stat $p)[2] & 0777; my $c = get($p); my $new = "file $m " . ($p =~ /\.tar$/ ? packed($p) : same($c, $dir)); push @{$more{$n}}, $new } }
  # Two renders of one look differ only in the mark their names end in.
  $t{$_} = join "\n", sort @{$more{$_}} for keys %more;
  delete $t{'W/home/.local/share/scoot/.user-looks-staging'}; \%t }

# The compositor and the bars, as far as a look asks them: one reply for each
# line that comes. SCRIPT is what each says, by its socket's name.
sub play {
  my ($dir, $peers) = @_; my %l;
  for my $name (keys %$peers) { my $path = "$dir/run/$name"; unlink $path; next if !ref $peers->{$name} && $peers->{$name} eq 'stale' && do { IO::Socket::UNIX->new(Local => $path, Listen => 5) and 1 }; $l{$name} = IO::Socket::UNIX->new(Local => $path, Listen => 5) or die "$path: $!" }
  my $pid = fork; return $pid if $pid;
  my $s = IO::Select->new(values %l); my %of = map { $l{$_} => $_ } keys %l; my %from; my %buf;
  while (1) { for my $h ($s->can_read) {
      if (my $n = $of{$h}) { my $c = $h->accept or next; $from{$c} = $n; $buf{$c} = ''; $s->add($c); next }
      my $b; my $got = sysread $h, $b, 65536; if (!$got) { $s->remove($h); close $h; next }
      $buf{$h} .= $b;
      while ($buf{$h} =~ s/^(.*)\n//) { open my $f, '>>', "$dir/log"; print $f "$from{$h} < $1\n"; close $f; my $r = $peers->{$from{$h}}; $r = @$r > 1 ? shift @$r : $r->[0] if ref $r; if ($r eq 'hangup') { $s->remove($h); close $h; last } $r = $1 =~ /"hello"/i ? '' : $r; syswrite $h, "$r\n" if $r ne '' }
  } } }

sub run {
  my ($dir, $env, $peers, @cmd) = @_;
  unlink "$dir/log"; my @pids = $peers ? (play($dir, $peers)) : (); push @pids, themed($dir, 'hx', 'USR1'), themed($dir, '.btop-wrapped', 'USR2') if delete $env->{THEMED};
  my $pid = fork;
  if (!$pid) {
    %ENV = (PATH => "$dir/bin:/run/current-system/sw/bin", HOME => "$dir/home", XDG_RUNTIME_DIR => "$dir/run", XDG_STATE_HOME => "$dir/state", XDG_CACHE_HOME => "$dir/cache", SCOOT_LOOKS_DIR => $shipped, LOG => "$dir/log", TMPDIR => "$dir/tmp", WAYLAND_DISPLAY => 'wayland-9', %$env);
    s/^W\//$dir\// for values %ENV; chdir $dir; open STDIN, '<', '/dev/null'; open STDOUT, '>', "$dir/stdout"; open STDERR, '>', "$dir/stderr"; my @c = map { s/\bW\//$dir\//r } @cmd; exec "$dir/bin/scoot", 'look', @c; exit 127 }
  local $SIG{ALRM} = sub { kill 'KILL', $pid }; alarm 60; waitpid $pid, 0; alarm 0; my $code = $? >> 8 || ($? ? "signal $?" : 0);
  for (@pids) { kill 'TERM', $_; waitpid $_, 0 }
  my $log = join '', sort map { "$_\n" } split /\n/, asked(same(get("$dir/log"), $dir));
  my $variants = ($env->{FOOT} // '') =~ /refuses|never/ || $env->{BAR};
  { variants => $variants, exit => $code, stdout => same(get("$dir/stdout"), $dir), stderr => same(get("$dir/stderr"), $dir), log => $log }
}

my @cases; require "${here}look-ctl-cases.pl"; @cases = cases();
my ($n, $bad, $steps, $k0, %ends) = (0, 0, 0, 0);
@names = ('rust', $control ? 'rust again' : 'blood');
for my $case (@cases) {
  my ($name, @steps) = @$case; next if $only ne '' && $name !~ /\Q$only\E/; next if $k0++ % $parts != $part; $n++;
  my @d = map { my $d = "$top/$n/" . ('a', 'b')[$_]; world($d, $_ && !$control ? $blood : $rust); $d } 0, 1;
  my ($k, $wrong, $odd) = (0, 0, 0);
  for my $step (@steps) { $k++; $steps++;
    if (ref $step eq 'CODE') { $step->($_) for @d; next }
    my ($env, $peers, @cmd) = ref $step eq 'HASH' ? ($step->{env} // {}, $step->{peers}, split ' ', $step->{run}) : ({}, undef, split ' ', $step);
    my @r = map { run($_, { %$env }, $peers, @cmd) } @d; my @t = map { tree($_) } @d;
    # Rust also keeps what the bar and foot refused, so it has more to clear away.
    if ($r[0]{variants}) { $odd = 1 } if ($odd) { for my $r (@r) { $r->{$_} =~ s/^.*(?:pruned|reusing) cached render.*\n//gm for qw(stdout stderr log) } for my $t (@t) { delete $t->{$_} for grep { m{^W/cache/scoot} } keys %$t } }
    $ends{$r[0]{exit}} = 1;
    for my $part (qw(exit stdout stderr log)) { next if $r[0]{$part} eq $r[1]{$part}; $wrong = 1; print "$name, step $k (@cmd): $part differs\n" . apart($r[0]{$part}, $r[1]{$part}) }
    my %all = (%{$t[0]}, %{$t[1]});
    for my $p (sort keys %all) { my ($x, $y) = map { $_->{$p} // 'nothing' } @t; next if $x eq $y; $wrong = 1; print "$name, step $k (@cmd): $p differs\n" . apart($x, $y) }
    if ($show) { print "-- $name, step $k: @cmd\n$r[0]{stdout}$r[0]{stderr}asked:\n$r[0]{log}(exit $r[0]{exit})\n" }
    last if $wrong }
  $bad += $wrong; }
print "$n cases, $steps steps: " . ($n - $bad) . " the same, $bad not\n"; if (!$bad && $steps > 20 && keys %ends < 2) { print "all of them end alike: proves nothing\n"; exit 75 }
exit($bad ? 1 : 0);
