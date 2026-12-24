# The worlds and commands look-ctl.pl tries: a name, then commands. A command
# with a world of its own is a hash of its environment, its peers and itself.
use strict; use warnings;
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
  for my $e ({ BAR => 'popup' }, { BAR => 'section' }, { BAR => 'never' }, { BAR => 'font' }, { FOOT => 'old' }, { FOOT => 'refuses' }, { FOOT => 'never' }, { BAR => 'popup', FOOT => 'old' }) {
    push @c, ["helpers @{[%$e]}", map { { env => $e, run => $_ } } 'validate chain', 'validate chain --json', 'build chain --out W/out --json', 'build W/home/.local/share/scoot/user-looks/mine --out W/out'] }
  push @c, ['a build over a build', 'build leafy --out W/out', sub { put("$_[0]/out/targets/x/y", 'x') }, 'build flat --out W/out', sub { put("$_[0]/out/mine.txt", 'x') }, 'build flat --out W/out', sub { unlink "$_[0]/out/mine.txt"; symlink 'x', "$_[0]/out/gtk/l" }, 'build flat --out W/out'];
  push @c, ['targets', sub { my $t = "$_[0]/home/.config/scoot/look-targets"; put("$t/kitty/target.toml", "name = \"kitty\"\ntemplate = \"t\"\noutput = \"kitty/look.conf\"\n"); put("$t/kitty/t", "bg {{palette.background}}\n") }, 'validate mine', 'build mine --out W/out',
    sub { put("$_[0]/home/.config/scoot/look-targets/kitty/t", "bg {{palette.none}}\n") }, 'validate mine', 'build mine --out W/out'];
  @c }
1;
