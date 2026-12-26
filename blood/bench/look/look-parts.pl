#!/usr/bin/env perl
# Asks the Rust scoot-look and the Blood one the same questions about the sun,
# colors, fades, the state folder and the folders of looks.
# Usage: look-parts.pl RUST BLOOD LOOKS WORK_DIR [COUNT] [SEED]
# RUST and BLOOD are builds of look-probe-rust and look-probe.
use strict;
use warnings;
my ($rust, $blood, $looks, $work, $count, $seed) = @ARGV;
$count //= 300;
srand($seed // 1);
system("rm", "-rf", $work); mkdir $work;
sub pick { $_[rand @_] }
sub hex6 { sprintf "%06x", rand 1 << 24 }
sub hex8 { hex6() . pick("ff", "ff", "00", sprintf "%02x", rand 256) }
sub arg { my $s = shift; utf8::encode($s); $s =~ s/([^A-Za-z0-9_.\/:-])/sprintf "%%%02x", ord $1/ge; $s }
sub spit { open my $f, ">", $_[0] or die $_[0]; print $f $_[1]; close $f }
my @ask;
sub ask { push @ask, join " ", map { arg($_) } @_ }

ask("shadow", $_) for qw(none soft deep glow Soft x), "";
ask("app", $_, hex6(), hex6()) for "foot", "org.gnome.Nautilus", "org.gnome.Nautilus.desktop", " ", "", ".desktop", "a.b.", "Thunderbird 128.3", "app.v2.10", "\x{e9}t\x{e9}", "org.x.\x{c9}", "a..b.c", "Element.io";
ask("degrees", $_) for "", "0", "-0", "+1", "51.5", "51,5", "51.5N", "51.5 n", "12.5S", "-12S", "181", "90.0001", "1e1", "nan", "inf", ".5", "5.", " 5 ", "5\x{b0}", "0.33333333333", "00012", "E", "--1", "1.2.3";
for (1 .. $count) {
    my ($lat, $lon) = (rand(200) - 100, rand(400) - 200);
    ($lat, $lon) = (pick(-90, -66.56, 0, 66.56, 69.65, 90), pick(-180, 0, 180)) if rand > .8;
    ask("sun", sprintf("%.*f", int rand 9, $lat), sprintf("%.4f", $lon), int(rand(4e9)) - (rand > .8 ? 2e9 : 0), pick(86400, 172800, 86400 * 200, 0));
    ask("place", pick(sprintf("%.7f", $lat), "x", "91"), sprintf "%.3f", $lon);
    ask("degrees", sprintf pick("%.3f", "%.9f", "%+.2f", "%e", "%.1fW", "%.0f"), $lon);
    ask("app", join(pick(".", ".", " ", "-"), map { pick("org", "Foo", "bar2", "2x", "Spotify", "", "code") } 0 .. rand 4) . pick("", "", ".desktop", " "), hex6(), hex6()) for 1 .. 3;
    ask("turn", hex6(), pick(rand 360, -rand 720, 1e6, "nan", 0), pick(rand, 0, 1, 2, -1, "nan"));
    ask("mute", hex6(), pick(rand, 0, 1, 1.5, -1, "nan"));
    my $n = 1 + int rand 6;
    ask("shift", pick(rand, rand, rand, 0, 1, -1, 2, "nan"), map { hex8() } 1 .. 2 * $n);
    ask("shift", $_ / 10, "1a1b26ff", "c0caf5ff", "7aa2f7ff", hex8(), "fafafaff", "202020ff", "2e59b8ff", hex8()) for 0 .. 10;
    my @d = ("/etc/xdg", "/a", "/a/", "", "/s/look/xdg", "/s/look/xdg/", "/b c", "rel", "//a");
    ask("dirs", pick("/s", "/s", "/s/", "rel", "/x:y"), join(":", map { pick(@d) } 0 .. rand 5), pick(@d));
}

# Records: right ones, ones with a wrong part, and damaged ones.
my $nul = "\\" . "u0000";
my @text = ("abyss", "a-b", "9", "", "Bad Name", "x" x 33, "\x{e9}", "tab\t", "null", "/srv/x/y z", "rel/path", "/a/../b", "/a\0b", "14", "'Adwaita'", "prefer-dark", "'prefer-light'");
sub text { my $s = pick(@text); utf8::encode($s); $s =~ s/(["\\])/\\$1/g; $s =~ s/\t/\\t/g; $s =~ s/\0/$nul/g; "\"$s\"" }
sub settings { "{" . join(",", map { "\"$_\":" . (rand > .1 ? pick("\"'x'\"", "\"14\"", "\"a b\"", text()) : pick("null", 3)) } grep { rand > .5 } qw(color-scheme cursor-size cursor-theme font-name gtk-theme icon-theme), rand > .95 ? "other" : ()) . "}" }
sub record {
    my %r = (name => "\"abyss\"", rendered => "\"/home/u/.cache/scoot/looks/abyss-1\"", generation => pick(1, 7, 0, "18446744073709551615"));
    $r{"chosen-by"} = pick("\"cli\"", "\"scootctl look apply\"", "null", text()) if rand > .5;
    $r{"declared-default"} = pick("\"linen\"", "null", text()) if rand > .6;
    $r{toolkit} = pick("true", "false", "null", 1) if rand > .6;
    $r{wallpaper} = pick("\"linen\"", "null", text()) if rand > .7;
    for my $k (qw(dconf dconf-orig dconf-adopted)) { $r{$k} = settings() if rand > .6 }
    $r{"color-scheme-orig"} = pick("\"'default'\"", "null", text()) if rand > .85;
    $r{pick(sort keys %r)} = pick(text(), "null", -1, 1.5, "[]", "{}", "18446744073709551616") if rand > .8;
    delete $r{pick(sort keys %r)} if rand > .9;
    $r{later} = pick("[1,{}]", 3) if rand > .9;
    my $t = "{" . join(pick(",", " ,\n"), map { "\"$_\":$r{$_}" } sort keys %r) . "}";
    if (rand > .85) { for (0 .. rand 3) { my $at = int rand(1 + length $t); substr($t, $at, int rand 3) = pick("{", "}", ",", "\"", "\\", ":", "\xff", "0", "") } }
    $t;
}
mkdir "$work/out";
for my $i (1 .. $count * 4) { mkdir "$work/r$i"; spit("$work/r$i/look.json", $i == 1 ? "" : $i == 2 ? " " x 70000 : record()); ask("record", "$work/r$i", "$work/out") }
mkdir "$work/none"; ask("record", "$work/none", "$work/out");
mkdir "$work/pipe"; system("mkfifo", "$work/pipe/look.json"); ask("record", "$work/pipe", "$work/out");
mkdir "$work/link"; symlink("$work/r3/look.json", "$work/link/look.json"); ask("record", "$work/link", "$work/out");
mkdir "$work/dir"; mkdir "$work/dir/look.json"; ask("record", "$work/dir", "$work/out");
ask("mend", "$work/$_") for "none", "pipe", "gone";

# Folders of looks: the real ones, copies, broken ones, links.
my @real = grep { -f "$looks/$_/look.toml" } do { opendir my $d, $looks or die $looks; sort readdir $d };
for my $i (1 .. $count / 10) {
    my @where;
    for my $w (qw(user installed declared shipped)) {
        my $d = "$work/looks$i-$w"; push @where, $w, $d; next if rand > .9; mkdir $d;
        for my $l (map { pick(@real) } 1 .. rand 4) {
            next if -l "$d/$l" || -e "$d/$l" || -e "$d/x$l" || -e "$d/.$l";
            my $k = rand;
            if ($k < .3) { symlink("$looks/$l", "$d/$l") }
            elsif ($k < .5) { mkdir "$d/$l"; symlink("$looks/$l/look.toml", "$d/$l/look.toml") }
            elsif ($k < .6) { mkdir "$d/$l" }
            elsif ($k < .7) { symlink("/nowhere", "$d/$l") }
            elsif ($k < .8) { mkdir "$d/x$l"; system("cp", "$looks/$l/look.toml", "$d/x$l/") }
            elsif ($k < .85) { mkdir "$d/.$l"; system("cp", "$looks/$l/look.toml", "$d/.$l/") }
            elsif ($k < .9) { spit("$d/$l", "a file") unless -e "$d/$l" }
            else { mkdir "$d/$l"; system("cp", "$looks/$l/look.toml", "$d/$l/") }
        }
    }
    splice @where, 2, 2, "installed", $where[1] if rand > .8;
    ask("looks", @where);
}

# Looks made from a picture over another look that colors its apps.
my @role = qw(background foreground dim accent urgent surface hover focus border accent-fg selection selection-text match);
my %own = (scootbar => [map({ "colors.$_" } qw(background foreground accent hover dim urgent)), "workspaces.active-color", "workspaces.inactive-color"], scootnotify => [map { "colors.$_" } @role], scootlaunch => [map { "colors.$_" } @role], scootgreet => [map { "colors.$_" } @role], scoot => ["appearance.focus_ring_active_color", "appearance.background_color", "wallpaper.color"]);
for my $i (1 .. $count) {
    my $all = "$work/base$i"; mkdir $all; symlink("$looks/$_", "$all/$_") for @real; mkdir "$all/base";
    my $under = pick("afterglow", "linen");
    open my $f, "<", "$looks/$under/look.toml"; my $text = do { local $/; <$f> }; close $f;
    my @has = $text =~ /^(?:background|foreground|dim|accent|urgent|surface|border|hover|focus|accent-fg)\s*=\s*"(#[0-9A-Fa-f]{6})"/mg;
    my $t = "schema = 1\nname = \"base\"\nextends = \"$under\"\n";
    if (rand > .7) { $t .= "[palette]\n"; for (qw(hover focus selection match)) { $t .= "$_ = \"" . pick(@has) . "\"\n" if rand > .5 } }
    $t .= "[effects]\nshadow = \"soft\"\n" if rand > .5;
    for my $app (keys %own) {
        next if rand > .6; $t .= "[apps.$app]\n";
        for my $k (@{ $own{$app} }) { next if rand > .4; my $g = sprintf "%02x", rand 256; $t .= "\"$k\" = \"" . pick(pick(@has), "#" . hex6(), "#$g$g$g") . "\"\n" }
        if ($app eq "scootbar") { $t .= "\"bar.opacity\" = " . pick("0.2", "0.5", "1.0", "0.95", "0") . "\n" if rand > .5; $t .= "\"bar.radius\" = 9\n" if rand > .5 }
        if ($app =~ /launch|notify/) { $t .= "opacity = " . pick("0.3", "0.8", "1") . "\n" if rand > .6 }
    }
    spit("$all/base/look.toml", $t);
    my ($w, $h, @c) = (1 + int rand 40, 1 + int rand 40, map { join "", map { chr rand 256 } 1 .. 3 } 1 .. 1 + rand 6);
    @c = map { my $g = ord; chr($g) x 3 } @c if rand > .8;
    spit("$work/p$i.ppm", "P6\n$w $h\n255\n" . join "", map { rand > .3 ? $c[$_ * @c / ($w * $h)] : pick(@c) } 0 .. $w * $h - 1);
    ask("over", "$work/p$i.ppm", pick("dark", "light", "-", "-"), pick("base", "base", "base", $under), $all, pick("", "wallpaper.png"));
}

spit("$work/ask", join("\n", @ask) . "\n");
system("$rust < $work/ask > $work/rust") == 0 or die "Rust failed";
system("$blood < $work/ask > $work/blood") == 0 or die "Blood failed";
open my $a, "<", "$work/rust"; open my $b, "<", "$work/blood";
my (%same, %not, %answers);
for my $q (@ask) {
    my ($x, $y) = (scalar <$a>, scalar <$b>); $y //= "";
    my ($kind) = $q =~ /^(\S+)/;
    my @both = ($x, $y); $answers{$x // ""}++;
    for (@both) { s/(invalid JSON).*/$1/; s/ \(os error \d+\)//g; s/(invalid utf-8 sequence|stream did not contain valid UTF-8).*/not text/; s/(invalid look.toml: ).*/$1/ }
    # Of two things wrong with a record, each may name the other one first.
    $both[1] = $both[0] if $both[1] =~ /^broken/ && ($both[0] =~ /^broken.*invalid JSON/ || ($both[0] =~ /^broken [^`]*(`[^`]*`)/ && $both[1] !~ /^broken [^`]*\Q$1/));
    if ($both[0] eq $both[1]) { $same{$kind}++ } else { $not{$kind}++; print "ASK   $q\nRust  $x", "Blood $y" if ($not{$kind} <= ($ENV{SHOW} // 3)) }
}
printf "%-8s %6d same %5d not\n", $_, $same{$_} // 0, $not{$_} // 0 for sort keys %{{ %same, %not }};
if (keys %answers < 10) { print "hardly any answer: proves nothing\n"; exit(%not ? 1 : 75) }
exit(%not ? 1 : 0);
