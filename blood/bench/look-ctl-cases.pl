# The worlds and commands look-ctl.pl tries: a name, then commands. A command
# with a world of its own is a hash of its environment, its peers and itself.
use strict; use warnings; use File::Path qw(make_path); use Time::HiRes qw(sleep);
my @LOOKS = qw(afterglow linen mine paper flat badpaper nopaper variants fontless lost dim faint old chain broken other lonely loop afterglow-too noown leafy guest nobody dusk);
sub cases {
  my @c = (
    ['list', 'list', 'list --names', 'list --json', 'list --names --json'],
    ['no looks', { env => { HOME => '/none', SCOOT_LOOKS_DIR => '/none' }, run => 'list' }, { env => { HOME => '/none', SCOOT_LOOKS_DIR => '/none' }, run => 'show mine' }],
    ['nothing chosen', 'current', 'current --json', 'wiring', 'wiring --json'],
    ['no home', { env => { HOME => '', XDG_STATE_HOME => '' }, run => 'current' }],
  );
  push @c, ["show $_", "show $_", "show $_ --json"], ["validate $_", "validate $_", "validate $_ --json", "validate $_ --trust"], ["build $_", "build $_ --out W/out", "build $_ --out W/out --json"] for @LOOKS;
  for my $o (qw(shipped declared user installed)) { push @c, ["folder $_ as $o", "validate W/home/.local/share/scoot/user-looks/$_ --origin $o", "build W/home/.local/share/scoot/user-looks/$_ --out W/out --origin $o --trust"] for qw(mine paper dim broken other leafy variants nopaper) }
  push @c, ['not a folder', 'validate ./none', 'validate /none/x', 'build ./none --out W/out', 'validate bin/scoot', 'validate mine --origin shipped', 'build mine --out W/out --origin shipped'];
  for my $e ({ BAR => 'popup' }, { NOFONTS => 1 }, { LOSTALL => 1 }, { BAR => 'section' }, { BAR => 'never' }, { BAR => 'font' }, { FOOT => 'old' }, { FOOT => 'refuses' }, { FOOT => 'never' }, { BAR => 'popup', FOOT => 'old' }) {
    push @c, ["helpers @{[%$e]}", map { { env => $e, run => $_ } } 'validate chain', 'validate chain --json', 'build chain --out W/out --json', 'build W/home/.local/share/scoot/user-looks/mine --out W/out'] }
  push @c, ['a build over a build', 'build leafy --out W/out', sub { put("$_[0]/out/targets/x/y", 'x') }, 'build flat --out W/out', sub { put("$_[0]/out/mine.txt", 'x') }, 'build flat --out W/out', sub { unlink "$_[0]/out/mine.txt"; symlink 'x', "$_[0]/out/gtk/l" }, 'build flat --out W/out'];
  push @c, ['targets', sub { my $t = "$_[0]/home/.config/scoot/look-targets"; put("$t/kitty/target.toml", "name = \"kitty\"\ntemplate = \"t\"\noutput = \"kitty/look.conf\"\n"); put("$t/kitty/t", "bg {{palette.background}}\n") }, 'validate mine', 'build mine --out W/out',
    sub { put("$_[0]/home/.config/scoot/look-targets/kitty/t", "bg {{palette.none}}\n") }, 'validate mine', 'build mine --out W/out'];
  push @c, changes();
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
  push @c, ['someone else sets a key', 'apply mine', sub { my $k = "$_[0]/home/dconf_org_gnome_desktop_interface_"; put("${k}font-name", "'Mine 12'\n"); put("${k}color-scheme", "'prefer-light'\n"); unlink "${k}gtk-theme" }, 'apply linen', 'apply mine', 'apply linen', 'toolkit off'];
  push @c, ['keys from before', sub { my $k = "$_[0]/home/dconf_org_gnome_desktop_interface_"; put("${k}font-name", "'Mine 12'\n"); put("${k}color-scheme", "'default'\n") }, 'apply mine', 'apply linen', 'toolkit off'];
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
