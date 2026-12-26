# The worlds and commands look-ctl.pl tries: a name, then commands. A command
# with a world of its own is a hash of its environment, its peers and itself.
use strict; use warnings; use File::Path qw(make_path); use Time::HiRes qw(sleep);
our $PNG;
my @LOOKS = qw(afterglow linen mine paper flat badpaper nopaper variants fontless lost dim faint old chain broken other lonely loop afterglow-too noown leafy guest nobody dusk);
sub cases {
  my @c = (
    ['list', 'list', 'list --names', 'list --json', 'list --names --json'],
    ['no looks', { env => { HOME => '/none', SCOOT_LOOKS_DIR => '/none' }, run => 'list' }, { env => { HOME => '/none', SCOOT_LOOKS_DIR => '/none' }, run => 'show mine' }],
    ['nothing chosen', 'current', 'current --json', 'wiring', 'wiring --json'],
    ['no home', { env => { HOME => '', XDG_STATE_HOME => '' }, run => 'current' }],
  );
  push @c, ["show $_", "show $_", "show $_ --json"], ["validate $_", "validate $_", "validate $_ --json", "validate $_ --trust"], ["build $_", "build $_ --out W/out", "build $_ --out W/out --json"] for @LOOKS;
  for my $o (qw(shipped declared user installed)) { push @c, ["folder $_ as $o", "validate W/home/.local/share/scoot/user-looks/$_ --origin $o", "build W/home/.local/share/scoot/user-looks/$_ --out W/out --origin $o --trust"] for qw(mine paper dim broken other leafy variants nopaper lonely loop) }
  push @c, ['not a folder', 'validate ./none', 'validate /none/x', 'build ./none --out W/out', 'validate bin/scoot', 'validate mine --origin shipped', 'build mine --out W/out --origin shipped'];
  for my $e ({ BAR => 'popup' }, { NOFONTS => 1 }, { LOSTALL => 1 }, { BAR => 'section' }, { BAR => 'never' }, { BAR => 'font' }, { FOOT => 'old' }, { FOOT => 'refuses' }, { FOOT => 'never' }, { BAR => 'popup', FOOT => 'old' }) {
    push @c, ["helpers @{[%$e]}", map { { env => $e, run => $_ } } 'validate chain', 'validate chain --json', 'build chain --out W/out --json', 'build W/home/.local/share/scoot/user-looks/mine --out W/out'] }
  push @c, ['a build over a build', 'build leafy --out W/out', sub { put("$_[0]/out/targets/x/y", 'x') }, 'build flat --out W/out', sub { put("$_[0]/out/mine.txt", 'x') }, 'build flat --out W/out', sub { unlink "$_[0]/out/mine.txt"; symlink 'x', "$_[0]/out/gtk/l" }, 'build flat --out W/out'];
  push @c, ['targets', sub { my $t = "$_[0]/home/.config/scoot/look-targets"; put("$t/kitty/target.toml", "name = \"kitty\"\ntemplate = \"t\"\noutput = \"kitty/look.conf\"\n"); put("$t/kitty/t", "bg {{palette.background}}\n") }, 'validate mine', 'build mine --out W/out',
    sub { put("$_[0]/home/.config/scoot/look-targets/kitty/t", "bg {{palette.none}}\n") }, 'validate mine', 'build mine --out W/out'];
  push @c, changes(), making(), by_itself();
  @c }

# The units that change the look by themselves, the picker and the preview.
sub by_itself {
  my @c; my $U = 'home/.config/systemd/user'; my $two = '--light linen --dark afterglow';
  my %on = (hours => "$two --schedule 07:00/19:30", night => "$two --schedule 19:30/07:00", sun => "$two --sun --latitude 51.5074 --longitude -0.1278", pole => "$two --sun --latitude 89 --longitude 0", desktop => "$two --follow-portal");
  for my $n (sort keys %on) {
    push @c, ["auto $n", 'auto', 'auto --json', "auto $on{$n}", 'auto', { env => { NEXT => 'Fri 2026', ENABLED => 'enabled' }, run => 'auto --json' }, "auto $on{$n}", 'current', { env => { CLOCK => '23:10' }, run => "_auto-fire $on{$n}" }, 'current', { env => { ACTIVE => 'failed' }, run => 'auto' }, 'auto --off --json', 'auto --off', 'auto'];
    push @c, ["auto $n in JSON", "auto $on{$n} --json", 'auto --json', { env => { REFUSES => 'restart' }, run => "auto $on{$n} --json" }, { env => { REFUSES => 'stop' }, run => 'auto --off' }, { env => { REFUSES => 'disable' }, run => 'auto --off' }, { env => { MANAGER => 'no' }, run => 'auto --off' }];
    push @c, ["auto $n after $_", "auto $on{$_}", "auto $on{$n}", 'auto'] for grep { $_ ne $n } sort keys %on;
    push @c, ["auto $n without a manager", { env => { MANAGER => 'no' }, run => "auto $on{$n}" }, 'auto', { env => { XDG_RUNTIME_DIR => '' }, run => "auto $on{$n}" }, { env => { REFUSES => 'enable' }, run => "auto $on{$n}" }, 'auto', sub { unlink "$_[0]/bin/systemctl" }, "auto $on{$n}", 'auto'];
    push @c, ["auto $n over one's own", sub { put("$_[0]/$U/scoot-look-auto.$_", "[Unit]\n") for qw(service timer path) }, "auto $on{$n}", 'auto', 'auto --off', sub { unlink "$_[0]/$U/scoot-look-auto.$_" for qw(service timer) }, "auto $on{$n}", 'auto'];
    push @c, ["auto $n damaged", "auto $on{$n}", sub { put("$_[0]/$U/scoot-look-auto.service", get("$_[0]/$U/scoot-look-auto.service") =~ s/--dark/--darker/r) }, 'auto', 'auto --json', sub { unlink "$_[0]/$U/scoot-look-auto.service" }, 'auto', "auto $on{$n}", sub { unlink "$_[0]/$U/scoot-look-auto.timer", "$_[0]/$U/scoot-look-auto.path" }, 'auto', 'auto --off'];
    push @c, ["auto $n in odd places", "--state W/st%a\\te auto $on{$n}", 'auto', "--state W/st%a\\te _auto-fire $on{$n}", "--state W/x auto --json", { env => { XDG_CONFIG_HOME => 'W/o%d' }, run => "auto $on{$n}" }, { env => { HOME => '', XDG_CONFIG_HOME => 'x' }, run => 'auto' }];
  }
  push @c, ['auto with other looks', 'auto --light nobody --dark linen --schedule 07:00/19:00', 'auto --light dusk --dark mine --schedule 07:00/19:00', 'auto', 'auto --light afterglow --dark linen --follow-portal', 'auto --light linen --dark lonely --follow-portal', 'auto --light broken --dark mine --schedule 07:00/19:00', 'auto --light nopaper --dark mine --schedule 07:00/19:00', 'auto --light nopaper --dark mine --schedule 07:00/19:00 --json', 'auto --light nopaper --dark badpaper --sun --latitude 1 --longitude 1'];
  push @c, ['auto declared', sub { put("$_[0]/home/.config/scoot/look-default", "linen\n") }, "auto $on{hours}", { env => { CLOCK => 'late' }, run => "_auto-fire $on{hours}" }, { env => { CLOCK => 'late' }, run => 'auto' }, 'apply mine --for 100', { env => { CLOCK => '20:00' }, run => "_auto-fire $on{hours}" }];
  for my $v ("'prefer-dark'", "'prefer-light'", "'default'", "'odd'") { my $k = 'home/dconf_org_gnome_desktop_interface_color-scheme'; push @c, ["the desktop says $v", sub { put("$_[0]/$k", "$v\n") }, "_auto-fire $on{desktop}", 'current', "_auto-fire $on{desktop}", 'apply linen', sub { put("$_[0]/$k", "$v\n") }, "_auto-fire $on{desktop}", 'auto --light afterglow --dark linen --follow-portal', '_auto-fire --light afterglow --dark linen --follow-portal', '_auto-fire --light nobody --dark broken --follow-portal', sub { unlink "$_[0]/bin/dconf" }, "_auto-fire $on{desktop}"] }
  my $live = sub { my ($run, %env) = @_; { peers => { 'wayland-9' => 'x' }, env => \%env, run => $run } };
  push @c, ['pick from a menu', 'pick', $live->('pick'), 'current', $live->('pick --json', MENU => 'mine'), $live->('pick', MENU => 'none'), $live->('pick --json', MENU => 'none'), $live->('pick', MENU => 'broken'), $live->('pick', MENU => 'no'), $live->('pick', MENU => 'nobody'), $live->('pick', HOME => '/none', SCOOT_LOOKS_DIR => '/none'), $live->('pick', WAYLAND_DISPLAY => 'W/run/wayland-9'), sub { unlink "$_[0]/bin/fuzzel" }, $live->('pick')];
  my @said = (['{"kept":{"look":"linen","wallpaper":"mine"}}', 0], ['{"kept":{"look":"linen","wallpaper":null}}', 0], ['{"kept":{"look":"linen"}}', 0], ['{"cancelled":true}', 1], ['{"cancelled":true}', 0], ['{"toggled":true}', 0], ['{"toggled":true}', 1], ['{"kept":{"look":"../x"}}', 0], ['{"kept":{"look":"linen","wallpaper":3}}', 0], ['nonsense', 0], ['', 3], ['{"kept":{"look":"linen"}}', 2]);
  for my $s (@said) { my ($t, $code) = @$s; push @c, ["the picker says $t, $code", sub { put("$_[0]/bin/scootlaunch", '#!/bin/sh' . "\n" . 'echo "scootlaunch $* $SCOOT_LOOK_STATE $SCOOT_SOCKET" >> "$LOG"' . "\necho\necho '$t'\nexit $code\n", 0755) }, 'pick', 'pick --json', '--state W/st --socket W/so pick'] }
  push @c, ['the picker is killed', sub { put("$_[0]/bin/scootlaunch", "#!/bin/sh\nkill -9 \$\$\n", 0755) }, 'pick', sub { put("$_[0]/bin/scootlaunch", "#!/none\n", 0755) }, 'pick'];
  push @c, ['preview', 'preview', 'preview mine', 'preview mine --json', sub { put("$_[0]/home/.local/share/scoot/user-looks/mine/preview.png", 'x') }, 'preview mine', 'apply mine', 'preview', 'preview --json', 'preview dusk', 'preview nobody', 'preview W/home/.local/share/scoot/user-looks/other', 'preview ./none', 'preview /none/x', 'preview bin/scoot', 'preview ./home', 'preview W/home/.local/share/scoot/user-looks/broken', sub { my $s = "$_[0]/state/scoot/look.json"; put($s, 'x') }, 'preview'];
  @c }

# New looks, saved ones, and ones packed to give away.
sub making {
  my @c; my $u = 'home/.local/share/scoot/user-looks'; my $conf = sub { my ($scoot, $bar) = @_; sub { put("$_[0]/home/.config/scoot/config.toml", $scoot) if defined $scoot; put("$_[0]/home/.config/scoot/bar.toml", $bar) if defined $bar } };
  push @c, ["new over $_", "new fresh --from $_", "new fresh --from $_ --json", "new fresh2 --from=$_ --json", 'validate fresh', 'apply fresh'] for qw(afterglow linen mine paper chain dusk guest nobody broken lost loop lonely badpaper);
  push @c, ['new where something is', 'new mine --from linen', sub { put("$_[0]/$u/taken/x", 'x'); symlink '/none', "$_[0]/$u/link" }, 'new taken --from linen', 'new link --from linen', 'new guest --from linen'];
  push @c, ['new without a home', { env => { HOME => '', XDG_DATA_HOME => '' }, run => 'new fresh --from linen' }, { env => { XDG_DATA_HOME => '/proc/none' }, run => 'new fresh --from linen' }, { env => { HOME => '/none', SCOOT_LOOKS_DIR => '/none' }, run => 'new fresh --from linen' }];
  my %dots = (dusk => sub { my ($x, $y) = @_; (30 + 60 * $y, 20 + 30 * $x, 60 + 40 * $y) }, day => sub { my ($x, $y) = @_; (200 + 40 * $x, 220, 250 - 60 * $y) }, vivid => sub { my ($x, $y) = @_; $x < 0.5 ? (220, 60, 30) : (20, 60, 200) }, gray => sub { my $v = 255 * $_[0]; ($v, $v, $v) },
    busy => sub { my ($x, $y) = @_; (int($x * 32) + int($y * 32)) % 2 ? (250, 240, 220) : (10, 20, 40) }, black => sub { (0, 0, 0) }, white => sub { (255, 255, 255) });
  for my $n (sort keys %dots) {
    my $have = sub { put("$_[0]/$n.x", picture(32, 32, $dots{$n})) };
    push @c, ["drawn from $n", $have, "new fresh --from-image $n.x", "new fresh2 --from-image W/$n.x --json", "new l --from-image $n.x --light", "new d --from-image=$n.x --dark --json", "new n --from-image $n.x --no-base", "new b --from-image $n.x --base mine --json", "new c --from-image $n.x --base chain", "new o --from-image $n.x --base dusk", 'apply fresh', 'validate b'];
  }
  my $day = sub { put("$_[0]/p.x", picture(8, 8, $dots{day})); put("$_[0]/t.x", 'text'); put("$_[0]/s.x", 'GIF89a'); put("$_[0]/j.x", pack('H*', 'ffd8ff') . 'x' x 200); put("$_[0]/w.x", 'RIFFxxxxWEBP'); put("$_[0]/e.x", ''); make_path("$_[0]/dir.x"); system 'mkfifo', "$_[0]/pipe.x" };
  push @c, ['pictures that are none', $day, map({ "new fresh --from-image $_.x" } qw(t s j w e dir none pipe)), 'new mine --from-image p.x', 'new fresh --from-image p.x --base guest', 'new fresh --from-image p.x --base nobody', 'new fresh --from-image p.x --base loop', { env => { SAMPLE => 'no' }, run => 'new fresh --from-image p.x' }, { env => { SAMPLE => 'odd' }, run => 'new fresh --from-image p.x --json' }];
  push @c, ['a picture and no looks', $day, { env => { SCOOT_LOOKS_DIR => 'W/one' }, run => 'new day --from-image p.x --json' }, { env => { SCOOT_LOOKS_DIR => 'W/one' }, run => 'new night --from-image p.x --dark' }, { env => { NOFONTS => 1 }, run => 'new fresh --from-image p.x --no-base' }, sub { unlink "$_[0]/bin/scootbg" }, 'new fresh2 --from-image p.x'];
  my $S = "[appearance]\nfocus_ring_active_color = \"#ff0000\"\nfocus_ring_inactive_color = \"#303030\"\nbackground_color = \"#101010\"\ncorner_radius = 7\nfocus_ring_width = 3\nfocus_ring_inactive_width = 1\ncursor_theme = \"Mocu\"\ncursor_size = 32\ncursor_color = \"none\"\n";
  my $B = "[colors]\nbackground = \"#101010\"\nforeground = \"#f0f0f0\"\nfocus = \"#00ff00\"\naccent = \"#ffaa00\"\nmatch = \"red\"\nnone = 1\n";
  push @c, ['save both', $conf->($S, $B), 'save kept', 'apply linen', 'save kept', 'save kept', 'save kept2 --json', 'validate kept', 'apply kept'];
  push @c, ['save one', 'apply mine', $conf->($S, undef), 'save a', sub { unlink "$_[0]/home/.config/scoot/config.toml" }, 'save none', $conf->(undef, $B), 'save b --json', $conf->('', ''), 'save c'];
  push @c, ["save paper $_->[0]", 'apply mine', sub { put("$_[0]/home/.config/scoot/wall.png", $PNG); put("$_[0]/home/.config/scoot/no.png", 'x'); put("$_[0]/home/.config/scoot/wall.txt", $PNG) }, $conf->("$S\n[wallpaper]\n$_->[1]\n", undef), 'save kept', 'save kept2 --json', 'validate kept'] for
    ['near', 'image = "wall.png"' . "\nmode = \"fit\"\nfill = \"#000000\"\ntransition = \"fade\"\ncommand = [\"x\"]"], ['far', 'image = "/none/wall.png"'], ['none', 'image = "no.png"'], ['named wrong', 'image = "wall.txt"'], ['a folder', 'image = "/"'], ['color', 'color = "#112233"'], ['no color', 'color = "blue"'], ['odd mode', 'color = "#112233"' . "\nmode = \"none\""],
    ['web', 'image = "https://example.com/a.png"'], ['web pinned', 'image = "https://example.com/a.png"' . "\nsha256 = \"" . 'ab' x 32 . '"'];
  push @c, ['save with bad words', 'apply mine', $conf->("[appearance]\nfocus_ring_active_color = \"red\"\ncursor_color = \"blue\"\ncursor_theme = \"a\\\"b\"\n", undef), 'save kept', $conf->("x = ", undef), 'save kept2', sub { my $p = "$_[0]/home/.config/scoot/config.toml"; unlink $p; make_path($p) }, 'save kept3', 'save mine', 'save guest'];
  push @c, ["export $_", sub { make_path("$_[0]/out") }, "export $_", "export $_ --json", "export $_ --out W/out/x.tar", "export $_ --out=W/none/x.tar"] for qw(mine paper variants leafy guest afterglow nobody dusk);
  push @c, ['export odd files', sub { my $d = "$_[0]/$u/mine"; put("$d/$_", 'x') for qw(LICENSE LICENSE-MIT COPYING.txt README.md notes.txt a.PNG fonts/a.ttf fonts/b.txt fonts/c.png apps/foot.ini apps/other sub/x x.ttf b.webp preview.png .hidden); put("$d/README.md", 'x' x 70000); symlink 'a.PNG', "$d/l.png"; symlink 'fonts', "$d/more"; make_path("$d/fonts/deep", "$d/apps.d"); system 'mkfifo', "$d/p.gif"; make_path("$_[0]/out") }, 'export mine --out W/out/x.tar', 'export mine --json --out W/out/y.tar'];
  push @c, ['export too many', sub { put("$_[0]/$u/mine/p$_.png", 'x') for 10 .. 80; make_path("$_[0]/out") }, 'export mine --out W/out/x.tar'];
  @c }

# What the compositor and the bar say.
sub took { my ($more) = @_; '{"type":"reloaded","applied":["layout.gap","ring"],"refused":[],"shadowed":["layout.gap"],"invalid":["x"],"scope":"look"' . ($more // '') . '}' }
my $FADE = ',"fade":{"duration_ms":300,"easing":"linear"}';
my %COMP = (took => took(), fades => took($FADE), refuses => '{"type":"error","message":"no, thanks"}', partly => '{"type":"reloaded","applied":[],"refused":["ring: bad"],"scope":"look"}',
  plain => '{"type":"reloaded","applied":[],"refused":[]}', old => '{"type":"error","message":"unknown variant `reload_look`"}', nonsense => 'nonsense', gone => 'hangup', stale => 'stale');
my %BAR = (took => '{"type":"ok","scope":"look"}', plain => '{"type":"ok"}', refuses => '{"type":"error","message":"no font"}', old => '{"type":"error","message":"unknown request `reload-look`"}', nonsense => 'nonsense', odd => '{"type":"status"}', gone => 'hangup', stale => 'stale');
sub on { my ($c, $b, $run, %env) = @_; my %p; $p{'scoot.sock'} = $c if $c; $p{'scootbar-wayland-9.sock'} = $b if $b; { peers => \%p, env => \%env, run => "--socket W/run/scoot.sock $run" } }

sub changes {
  my @c;
  for my $l (qw(afterglow linen mine paper flat badpaper nopaper variants fontless lost dim faint old chain broken lonely loop afterglow-too noown leafy guest nobody dusk)) { push @c, ["apply $l", "apply $l", 'current --json', "apply $l --json", 'wiring', "apply mine"] }
  push @c, ['apply over apply', map({ ("apply $_", 'current') } qw(mine paper linen afterglow flat leafy variants mine chain)), 'toolkit', 'toolkit off', 'apply linen', 'toolkit --json', 'toolkit on', 'apply linen --json', 'toolkit off --json'];
  push @c, ['toolkit without a look', 'toolkit', 'toolkit --json'];
  push @c, ['someone else sets a key', 'apply mine', sub { my $k = "$_[0]/home" . "/dconf_org_gnome_desktop_interface_"; put("${k}font-name", "'Mine 12'\n"); put("${k}color-scheme", "'prefer-light'\n"); unlink "${k}gtk-theme" }, 'apply linen', 'apply mine', 'apply linen', 'toolkit off'];
  push @c, ['keys from before', sub { my $k = "$_[0]/home" . "/dconf_org_gnome_desktop_interface_"; put("${k}font-name", "'Mine 12'\n"); put("${k}color-scheme", "'default'\n") }, 'apply mine', 'apply linen', 'toolkit off'];
  push @c, ['a broken dconf', { env => { DCONF => 'broken' }, run => 'apply mine' }, 'apply mine'];
  push @c, ['files of the person', sub { put("$_[0]/home/.config/gtk-3.0/gtk.css", "mine\n"); put("$_[0]/home/.config/qt6ct/qt6ct.conf", "mine\n"); put("$_[0]/home/.config/scoot/look-stylix-targets", "qt\n"); put("$_[0]/home/.config/gtk-4.0/settings.ini", "# Managed by scoot look\nold\n"); make_path("$_[0]/home/.config/fontconfig/conf.d/10-scoot-look.conf") }, 'apply mine', 'apply mine'];
  push @c, ['owned by nix', sub { put("$_[0]/home/.config/scoot/look-default", "linen\n"); put("$_[0]/home/.config/scoot/look-nix-claims", "/org/gnome/desktop/interface/font-name\n\n") }, 'apply mine', 'toolkit off'];
  push @c, ['options', 'apply mine --no-toolkit', 'apply leafy --trust --no-helix --no-btop', 'apply leafy --trust --no-leaves', 'apply leafy --from-compositor', 'apply leafy --json --no-toolkit --no-leaves'];
  push @c, ['themed programs', { env => { THEMED => 1 }, run => 'apply leafy --trust' }, { env => { THEMED => 1 }, run => 'apply leafy --trust --no-btop' }];
  push @c, ['daemons', { env => { BUS => 'on', UNITS => 'on' }, run => 'apply mine' }, { env => { BUS => 'on', UNITS => 'on' }, run => 'apply chain' }, { env => { UNITS => 'broken' }, run => 'apply chain' }, 'apply chain'];
  push @c, ['no daemons to ask', sub { unlink "$_[0]/bin/$_" for qw(busctl systemctl dconf) }, 'apply chain', { env => { MAKO => 'on' }, run => 'apply chain' }];
  for my $n (['took', '{"type":"ok","scope":"look"}'], ['plain', '{"type":"ok"}'], ['refuses', '{"type":"error","message":"busy"}'], ['odd', '{"type":"x"}'], ['gone', 'hangup'], ['stale', 'stale']) { push @c, ["notifications $n->[0]", { peers => { 'scootnotify-wayland-9.sock' => $n->[1] }, run => 'apply mine' }] }
  push @c, ['a display with a path', { env => { WAYLAND_DISPLAY => '/x/way:land' }, peers => { 'scootbar-way_land.sock' => $BAR{took}, 'scootnotify-way_land.sock' => $BAR{took} }, run => 'apply mine' }, { env => { WAYLAND_DISPLAY => '/x/' }, run => 'apply mine' }, { env => { XDG_RUNTIME_DIR => '' }, run => 'apply linen' }];
  push @c, ['bars without a display', { env => { WAYLAND_DISPLAY => '' }, peers => { 'scootbar-b.sock' => $BAR{took}, 'scootbar-a.sock' => $BAR{took}, 'scootbar-c.sock' => 'stale' }, run => 'apply mine' }, { env => { WAYLAND_DISPLAY => '', XDG_RUNTIME_DIR => '/none' }, run => 'apply linen' }];
  for my $p (sort keys %COMP) { for my $b (sort keys %BAR) { next if $p ne 'took' && $p ne 'fades' && $b ne 'took' && $b ne 'refuses';
    push @c, ["compositor $p, bar $b", on($COMP{$p}, $BAR{$b}, 'apply mine'), 'current', on($COMP{took}, $BAR{took}, 'apply linen'), on($COMP{$p}, $BAR{$b}, 'apply mine --json'), 'current --json', 'apply paper'] } }
  push @c, ["no way back $_->[0]", on($COMP{fades}, $BAR{took}, 'apply linen'), on($_->[1], $_->[2], 'apply mine'), 'current --json'] for
    ['compositor', [$COMP{took}, $COMP{refuses}], $BAR{refuses}], ['compositor in part', [$COMP{took}, $COMP{partly}], $BAR{refuses}], ['bar', [$COMP{took}, $COMP{fades}], [$BAR{gone}]], ['both', [$COMP{gone}, $COMP{gone}], $BAR{took}];
  push @c, ['wallpapers', 'apply mine --wallpaper paper', 'current', 'apply mine --json', 'apply mine --wallpaper mine', 'apply mine --wallpaper=flat --json', 'apply linen', 'apply mine', 'apply mine --wallpaper own', 'apply mine --wallpaper nobody', 'apply mine --wallpaper NO', 'apply afterglow-too --wallpaper paper', 'apply noown --wallpaper variants', 'apply mine --wallpaper badpaper', 'apply mine --wallpaper dusk'];
  push @c, ['only then', 'apply mine --only-if-generation 1', 'apply mine', 'apply linen --only-if-generation 1', 'apply paper --only-if-generation 1', 'apply paper --only-if-generation 7 --json', 'current'];
  push @c, ['a trial kept', 'apply linen', 'apply mine --for 100', 'current --json', 'apply --keep', 'apply --keep', 'apply mine --for 100 --json', 'apply --keep --json', 'apply paper --for 100', 'apply flat --keep', 'apply --keep'];
  push @c, ['a trial ended', 'apply linen --wallpaper paper', 'apply mine --for 100', '_preview-revert --from 1 --after 0', '_preview-revert --from 2 --after 0', 'current --json', '_preview-revert --from 2 --after 0 --json', 'apply mine --for 100', '_preview-revert --from 4 --after 0 --json'];
  push @c, ['a trial from nothing', 'apply mine --for 100', '_preview-revert --from 1 --after 0', 'current', 'apply mine --for 100', on($COMP{refuses}, $BAR{gone}, '_preview-revert --from 1 --after 0'), 'current --json'];
  push @c, ['a trial by the clock', 'apply linen', 'apply mine --for 1', sub { sleep 3 }, 'current --json'];
  push @c, ['a trial that cannot end', 'apply mine', 'apply linen --for 100', sub { unlink "$_[0]/home/.local/share/scoot/user-looks/mine/look.toml", "$_[0]/home/.local/share/scoot/installed-looks/mine/look.toml" }, '_preview-revert --from 2 --after 0', 'current --json', 'apply --keep', 'current'];
  push @c, ['a trial moved past', 'apply mine', 'apply linen --for 100', 'apply paper', '_preview-revert --from 2 --after 0', 'current', sub { put("$_[0]/state/scoot/look-preview.json", '{"revert-to":"mine","from-generation":3,"id":"a"}') }, 'apply --keep', sub { put("$_[0]/state/scoot/look-preview.json", 'x') }, '_preview-revert --from 3 --after 0', '_preview-revert --from 3 --after 0'];
  push @c, ['in turn', 'next', 'next', 'prev', 'prev --json', 'apply badpaper', 'apply mine', 'next', 'next', 'next', 'next', 'prev', 'prev'];
  push @c, ['in turn past broken ones', 'apply afterglow-too', 'next', 'apply dim', 'apply fontless', 'next', 'apply leafy', 'next --json', 'prev'];
  push @c, ['one look', map { { env => { HOME => '/none', SCOOT_LOOKS_DIR => 'W/one' }, run => $_ } } 'next', 'random', 'prev'];
  push @c, ['a broken record', 'apply mine', sub { put("$_[0]/state/scoot/look.json", "{") }, 'apply linen', 'next', 'current', 'toolkit', 'sync'];
  push @c, ['a wrong link', 'apply mine', sub { unlink "$_[0]/state/scoot/look"; symlink '/x', "$_[0]/state/scoot/look" }, 'current --json', 'apply linen'];
  push @c, ['a link alone', sub { make_path("$_[0]/state/scoot"); symlink '/x', "$_[0]/state/scoot/look" }, 'current', 'apply linen'];
  push @c, ['own config', sub { put("$_[0]/home/.config/scoot/config.toml", "[layout]\ngap = 4\n[wallpaper]\ncolor = \"#101010\"\n"); put("$_[0]/home/.config/scoot/bar.toml", "x = \n"); put("$_[0]/home/.config/foot/foot.ini", "[main]\n") }, 'apply mine', on($COMP{took}, $BAR{took}, 'apply mine'), 'apply leafy --trust', sub { put("$_[0]/home/.config/foot/foot.ini", "include=~/x/look/foot.ini\n") }, 'apply leafy --trust'];
  push @c, ['a session of its own', '--state W/run/scoot-look-x apply leafy --trust', '--state W/run/scoot-look-x toolkit off', 'apply mine', '--state W/run/scoot-look-x apply chain', { env => { SCOOT_LOOK_STATE => 'W/run/other' }, run => 'apply mine' }];
  my $t = sub { my ($d, $reload) = @_; my $t = "$d/home/.config/scoot/look-targets"; put("$t/kitty/target.toml", "name = \"kitty\"\ntemplate = \"t\"\noutput = \"kitty/look.conf\"\nreload = { argv = $reload, timeout_secs = 1 }\n"); put("$t/kitty/t", "bg {{palette.background}}\n") };
  push @c, ['own targets', map({ my $r = $_; (sub { $t->($_[0], $r) }, 'apply mine') } '["true"]', '["sh", "-c", "echo hey >&2"]', '["sh", "-c", "echo hey >&2; exit 3"]', '["none-such"]', '["sleep", "9"]'), 'apply mine --no-leaves', sub { put("$_[0]/home/.config/scoot/look-targets/kitty/t", "{{no.such}}") }, 'apply linen', 'sync'];
  for my $e ({ BAR => 'popup' }, { NOFONTS => 1 }, { LOSTALL => 1 }, { BAR => 'section' }, { BAR => 'never' }, { BAR => 'font' }, { FOOT => 'old' }, { FOOT => 'refuses' }, { FOOT => 'never' }) { push @c, ["apply with @{[%$e]}", map { { env => $e, run => $_ } } 'apply chain', 'current --json', 'apply mine --json', 'apply fontless', 'next', 'sync'] }
  push @c, ['many looks', map { "apply $_" } qw(mine linen paper flat chain afterglow variants leafy mine)];
  my $d = sub { my ($name) = @_; sub { put("$_[0]/home/.config/scoot/look-default", "$name\n") } };
  push @c, ['sync', 'sync', 'sync --json', $d->('linen'), 'sync', 'sync', 'current --json', 'apply mine', 'sync', 'sync --json', $d->('paper'), 'sync --no-toolkit', $d->(''), 'sync', 'sync', 'current', $d->('nobody'), 'sync', $d->('NO'), 'sync', $d->('dusk'), 'sync', $d->('dim'), 'sync --json'];
  push @c, ['sync to none, no toolkit', $d->('linen'), 'sync', $d->(''), 'sync --no-toolkit --json'];
  push @c, ['sync without a declaration', 'apply mine', 'sync', 'sync --json', sub { my $f = "$_[0]/state/scoot/look.json"; my $x = get($f); $x =~ s/"name":"mine"/"name":"dusk"/; put($f, $x) }, 'sync', 'current'];
  push @c, ['sync when the look is gone', $d->('linen'), 'apply paper', 'sync', sub { unlink "$_[0]/home/.local/share/scoot/user-looks/paper/look.toml" }, 'sync', 'current --json'];
  push @c, ['sync when a look changed', $d->('mine'), 'sync', sub { put("$_[0]/home/.local/share/scoot/user-looks/mine/look.toml", get("$_[0]/home/.local/share/scoot/user-looks/mine/look.toml") . "[shape]\nradius = 3\n") }, 'sync', 'sync'];
  push @c, ['sync with targets off', $d->('mine'), sub { put("$_[0]/home/.config/scoot/look-nix-targets", " cursor \nfonts\n") }, 'sync', 'sync', 'toolkit'];
  push @c, ['sync with a borrowed wallpaper', 'apply mine --wallpaper paper', $d->('mine'), 'sync', 'sync', sub { unlink "$_[0]/home/.local/share/scoot/user-looks/paper/wall.png" }, 'sync', 'current'];
  push @c, ["sync, compositor $_->[0], bar $_->[1]", $d->('linen'), 'sync', $d->('mine'), on($COMP{$_->[0]}, $BAR{$_->[1]}, 'sync'), 'current --json', $d->(''), on($COMP{$_->[0]}, $BAR{$_->[1]}, 'sync --json'), 'current --json'] for ['took', 'took'], ['refuses', 'took'], ['fades', 'refuses'], ['gone', 'took'], ['took', 'gone'];
  my $ready = sub { my ($hash) = @_; sub { my $f = "$_[0]/home/.local/share/scoot/rendered/flat"; my $r = (glob "$_[0]/cache/scoot/rendered/flat-*")[0]; make_path("$_[0]/home/.local/share/scoot/rendered"); system 'cp', '-r', $r, $f if $r && !-d $f; if ($hash) { my $x = get("$f/render.json"); $x =~ s/"source_hash": ?"[0-9a-f]+"/"source_hash":"$hash"/; put("$f/render.json", $x) } } };
  push @c, ['a render that came with the setup', 'apply flat', $ready->(), 'apply mine', $d->('flat'), 'sync', 'sync', 'apply mine', $ready->('0123'), $d->('linen'), 'sync', $d->('flat'), 'sync'];
  push @c, ['a render without a file', 'apply flat', $ready->(), 'apply mine', sub { unlink "$_[0]/home/.local/share/scoot/rendered/flat/greet.toml" }, $d->('flat'), 'sync'];
  @c }
1;
