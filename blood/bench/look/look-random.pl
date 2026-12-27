#!/usr/bin/perl
# Writes COUNT looks made at random: most within what a look may say or at
# its edge, some over. Usage: look-random.pl LOOKS OUT COUNT SEED
use strict; use warnings;
my ($looks, $out, $count, $seed) = @ARGV;
srand($seed);
sub pick { $_[int rand @_] }
sub hex6 { my $s = sprintf('#%02x%02x%02x', map { int rand 256 } 1 .. 3); rand() < .3 ? uc $s : $s }
sub color { rand() < .995 ? '"' . hex6() . '"' : pick('"red"', '"#fff"', '"#12345g"', '12', '"none"', '""') }
sub unit { pick('0.0', '1.0', '0', '1', '0.5', '0.07', '0.333', '0.875', '0.00001', rand() < .9 ? sprintf('%.' . (1 + int rand 4) . 'f', rand) : pick('1.01', '-0.1', 'nan', 'inf', '"x"', '-0.0')) }
sub points { pick(4, 10, 10.5, 11.25, 12, 13, 192, 9.75, rand() < .95 ? 14 : pick(3.9, 193, '"9"')) }
sub whole { my ($l, $h) = @_; rand() < .99 ? $l + int rand($h - $l + 1) : pick($l - 1, $h + 1, '1.5', '"3"') }
sub family { '"' . (rand() < .99 ? pick('Inter', 'DejaVu Sans', 'A+B_c.d-e', 'x') : pick('', ' x', "caf\xc3\xa9", 'a/b', 'x' x 65)) . '"' }
sub one { my @w = @_; rand() < .99 ? '"' . pick(@w) . '"' : pick('"odd"', '3', 'true') }
sub glyph { '"' . (rand() < .97 ? pick("\xef\x80\xa8", 'A', "\xe2\x98\x80\xe2\x98\x81", 'a b') : pick('', '#', 'abcdefghi', "\xe2\x80\x8b")) . '"' }
my %kinds = (
    palette => { map { $_ => \&color } qw(background foreground dim accent urgent surface hover focus border accent-fg selection selection-text match) },
    fonts => { (map { $_ => \&family } qw(ui sans mono display)), (map { $_ => \&points } qw(size popup-size app-size terminal-size)), 'ui-weight' => sub { whole(100, 900) } },
    opacity => { map { $_ => \&unit } qw(bar popups terminal) },
    shape => { (map { $_ => sub { whole(0, 64) } } qw(radius ring-width ring-inactive-width)), map { $_ => \&unit } qw(ring-tint ring-glow ring-chroma ring-edge) },
    effects => { shadow => sub { one(qw(none soft deep glow)) }, fill => sub { one(qw(solid gradient)) }, motion => sub { one(qw(none ease-out spring)) }, 'motion-duration-ms' => sub { whole(0, 1000) },
        'motion-bounce' => \&unit, backdrop => sub { one(qw(none frosted)) }, 'backdrop-tint' => \&unit, 'backdrop-blur' => sub { whole(0, 64) } },
    state => { map { $_ => sub { rand() < .5 ? '{ alpha = ' . unit() . ' }' : '{ role = ' . one(qw(foreground accent white black)) . ', alpha = ' . unit() . ' }' } } qw(hover pressed selected hairline highlight) },
    cursor => { theme => \&family, size => sub { whole(4, 256) }, accent => sub { rand() < .2 ? '"none"' : color() }, body => \&color },
    icons => { theme => \&family },
    night => { temperature => sub { whole(1000, 10000) } },
);
my %apps = (
    scoot => { '"appearance.corner_radius"' => sub { whole(0, 64) }, '"appearance.focus_ring_active_color"' => sub { rand() < .5 ? color() : '"' . hex6() . '80"' }, '"appearance.focus_ring_glow"' => \&unit, '"appearance.cursor_theme"' => \&family,
        '"wallpaper.color"' => \&color, '"wallpaper.output.DP-1.mode"' => sub { one(qw(fill fit tile)) }, '"wallpaper.output.HDMI A.workspace.2.color"' => \&color, '"wallpaper.workspace.web.transition"' => sub { one(qw(fade dusk)) },
        '"wallpaper.duration-ms"' => sub { one(0, 250, 60000, '007', rand() < .9 ? 1 : pick('60001', '-1')) }, '"wallpaper.position"' => sub { one('0.5,0.5', '1,0', '.5,1e-1', rand() < .9 ? '0,0' : pick('2,0', '0.5 ,1', '0,')) }, '"wallpaper.workspace.a.b.mode"' => sub { '"fill"' }, '"appearance.nothing"' => sub { 1 } },
    scootbar => { '"bar.radius"' => sub { whole(0, 40) }, '"bar.opacity"' => \&unit, '"bar.fill"' => sub { one(qw(solid gradient)) }, '"colors.background"' => \&color, '"colors.foreground"' => \&color, '"colors.accent"' => \&color,
        '"workspaces.inactive-color"' => \&color, '"clock.icon"' => \&glyph, '"workspaces.disc"' => sub { pick('true', 'false', rand() < .97 ? 'true' : '1') }, '"bar.font-weight"' => sub { whole(100, 900) }, '"colors.hairline"' => \&color },
    scootnotify => { font => \&family, opacity => \&unit, '"colors.accent"' => \&color, '"card.enter"' => sub { one(qw(slide fade scale drop)) }, '"title.spacing"' => sub { whole(-2, 8) }, '"backdrop-tint"' => \&unit, '"icons.theme"' => \&family, '"colors.hairline"' => \&color },
    scootlaunch => { radius => sub { whole(0, 64) }, '"app-accent"' => sub { pick('true', 'false') }, '"font-weight"' => sub { whole(100, 900) }, shadow => sub { one(qw(none deep)) } },
    scootgreet => { font => \&family, '"font-size"' => sub { whole(1, 256) }, '"colors.match"' => \&color, shadow => sub { '"deep"' } },
    scootlock => { '"text-side"' => sub { one(qw(left right center)) } },
    other => { x => sub { 1 } }, 'Bad' => { x => sub { 1 } },
);
sub paper {
    my %w;
    if (rand() < .3) { $w{color} = color() } else { $w{image} = '"' . pick('w.png', 'in/w.webp', 'a.JPG', rand() < .9 ? 'w.gif' : pick('../w.png', '/w.png', 'w.txt', 'https://example.com/w.png', 'https://localhost/w.png', 'http://e.com/w.png', '')) . '"' }
    $w{sha256} = '"' . pick('a' x 64, 'zz') . '"' if rand() < .02;
    $w{mode} = one(qw(fill fit stretch center tile)) if rand() < .5;
    $w{fill} = color() if rand() < .5;
    if (rand() < .6) {
        $w{transition} = one(rand() < .1 ? 'none' : 'dusk', qw(fade wipe grow bloom curtain dawn dusk));
        $w{'duration-ms'} = whole(0, 60000) if rand() < .5;
        $w{feather} = whole(0, 8192) if rand() < .5;
        $w{position} = one('0.5,0.5', '0,1', rand() < .9 ? '1,1' : '1.5,0') if rand() < .5;
        $w{glow} = color() if rand() < .5;
    }
    $w{aspects} = one('16:9, 21:9', '16:9,4:3,9:16', rand() < .7 ? '1:1,2:1' : pick('0:1,1:1', '', '16:9,x', '1:1', '16:9,32:18', '1:2,3:4,5:6,7:8,9:10,11:12,13:14,15:16,17:18')) if rand() < .25;
    my $text = "\n[wallpaper]\n" . join('', map { "$_ = $w{$_}\n" } sort keys %w);
    if ($w{image} && rand() < .3) {
        for my $n (pick(qw(night day x)), pick('light', 'dusk-2', rand() < .8 ? 'z' : '9a')) {
            $text .= "[wallpaper.variant.$n]\nimage = \"" . pick('n.png', 'm.webp', rand() < .9 ? 'k.jpg' : 'a/b.png') . "\"\n";
            $text .= 'time = ' . one(qw(dawn day dusk night)) . "\n" if rand() < .9;
            $text .= 'scheme = ' . one(qw(dark light)) . "\n" if rand() < .6;
        }
    }
    $text;
}
mkdir $out or die $!;
for my $n (1 .. $count) {
    my $name = "r$n";
    my $text = "schema = " . (rand() < .99 ? 1 : 2) . "\nname = \"$name\"\n";
    my $base = rand() < .4 ? pick(qw(afterglow linen afterglow linen moonrise), rand() < .3 ? 'nowhere' : 'linen') : '';
    $text .= "extends = \"$base\"\n" if $base;
    if (!$base || rand() < .5) { $text .= "title = \"" . pick('T', 'A title', "\xc3\xa9", rand() < .9 ? 'x' : 'a=b') . "\"\ndescription = \"d\"\npolarity = " . one(qw(dark light)) . "\n" }
    $text .= "license = \"MIT\"\n" if rand() < .8;
    $text .= "credits = [\"me\", \"" . (rand() < .9 ? 'you' : 'a[b') . "\"]\n" if rand() < .2;
    my $full = !$base;
    for my $s (qw(palette fonts opacity shape effects state cursor icons night)) {
        next if $s !~ /palette|fonts|shape|cursor/ && rand() < .5;
        next if $base && rand() < .5;
        my %need = map { $_ => 1 } $s eq 'palette' ? qw(background foreground dim accent urgent) : $s eq 'fonts' ? qw(ui sans mono size) : $s eq 'shape' ? 'ring-width' : $s eq 'cursor' || $s eq 'icons' ? 'theme' : $s eq 'night' ? 'temperature' : ();
        $text .= "\n[$s]\n";
        for my $k (sort keys %{ $kinds{$s} }) { $text .= "$k = " . $kinds{$s}{$k}->() . "\n" if ($need{$k} && rand() < .998) || (!$need{$k} && rand() < .4) }
        $text .= "files.ui = \"" . pick('a.ttf', 'a.txt') . "\"\n" if $s eq 'fonts' && rand() < .03;
        $text .= "nix.mono = \"" . (rand() < .8 ? 'pkgs.inter' : '9x') . "\"\n" if $s eq 'fonts' && rand() < .1;
    }
    $text .= "\n[terminal]\ncolors = [" . join(', ', map { color() } 1 .. (rand() < .95 ? 16 : 15)) . "]\n" if rand() < .4;
    $text .= paper() if rand() < .6;
    for my $a (sort keys %apps) {
        next if rand() < ($a =~ /other|Bad/ ? .98 : .6);
        $text .= "\n[apps.$a]\n";
        for my $k (sort keys %{ $apps{$a} }) { next if $k =~ /nothing|hairline|a\.b/ && rand() < .95; next if $k eq 'shadow' && $a eq 'scootgreet' && rand() < .95; $text .= "$k = " . $apps{$a}{$k}->() . "\n" if rand() < .35 }
    }
    if (rand() < .1) { $text .= "\n[targets.mine]\n\"" . pick('palette.accent', 'terminal.color3', 'fonts.size', 'shape.radius', 'terminal.color16') . "\" = " . pick('"#112233"', 12, '"x"') . "\n" }
    if (rand() < .03) { my $at = int rand length $text; substr($text, $at, 1) = pick("\"", "]", "\x00", "\xff", "=", "\n") }
    mkdir "$out/$name"; open my $f, '>', "$out/$name/look.toml" or die $!; binmode $f; print $f $text; close $f;
}
