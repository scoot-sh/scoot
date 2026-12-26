#!/usr/bin/env perl
# Makes looks from random base16 schemes and random pictures with the Rust
# scoot-look and with the Blood one, and compares all they say and write.
# Usage: look-make.pl RUST BLOOD WORK_DIR [COUNT] [SEED]
use strict;
use warnings;
my ($rust, $blood, $work, $count, $seed) = @ARGV;
$count //= 500;
srand($seed // 1);
mkdir $work;
sub pick { $_[rand @_] }
sub hex6 { sprintf pick('%06x', '%06X'), rand 1 << 24 }

my @blank = ("", " ", "\t", "\x{a0}", "  ");
my @word = ("Ocean", "a b", "Kanagawa \x{212a}", "x=y [z]", "\x{130}stanbul", "it's", 'say "hi"', 'back\\slash', "\x{202e}rtl", "n#1", "a #b", "- x", "{", "*", "&a", "!t", "|", ">-", "", "caf\x{e9}", "0", "1e1", "very long " x 9, "---", "-A--B-", "\x{1f600}", "\x{85}pad\x{3000}");
my @number = (4, 10, "10.5", "11", 192, 193, 3.9, "0.5", 0, 1, "1.0", "1e1", "+12", "-1", "nan", "inf", "x", ".5", "5.", "0x10", 24, 48.5, 256, "1_0", "12 ");

sub scheme {
    my %s;
    for (0 .. 15) { $s{sprintf "base%02X", $_} = pick("", "", "", "#") . hex6() }
    if (rand > .5) { my @g = map { sprintf "%02x", $_ * 17 } 0 .. 15; $s{sprintf "base%02X", $_} = $g[$_ < 8 ? $_ * 2 : 11] x 3 for 0 .. 7 }
    $s{sprintf "base%02X", 16 + rand 8} = pick(hex6(), hex6(), "zz") if rand > .8;
    delete $s{sprintf "base%02X", rand 16} if rand > .97;
    $s{sprintf "base%02X", rand 16} = pick("12345", "#1234567", "gggggg", "##12345") if rand > .97;
    my %top;
    for my $k (qw(name scheme slug author title description license)) { $top{$k} = pick(@word) if rand > .5 }
    $top{pick("polarity", "variant")} = pick("dark", "light", "dark", "light", "dim") if rand > .5;
    if (rand > .8) { $top{image} = pick("a.png", "A.JPG", "b/c.png", "x.gif", "y.txt", ".png", "w" x 130 . ".png", " a.webp "); }
    if (exists $top{image} ? rand > .1 : rand > .97) { $top{pick("imageScalingMode", "mode")} = pick("fill", "fit", "stretch", "center", "tile", "zoom") }
    $top{fonts} = { map { $_ => pick(("DejaVu Sans", "Inter", "Fira Code", " Iosevka ") x 4, "", "bad/font", "A" x 65) } grep { rand > .5 } qw(sansSerif sans monospace mono ui) } if rand > .6;
    $top{sizes} = { map { $_ => pick(@number) } grep { rand > .7 } qw(desktop popups applications terminal) } if rand > .6;
    $top{opacity} = { map { $_ => rand > .1 ? pick(0, 0.3, "0.9", 1, "0.95", 0.123456789) : pick(@number) } grep { rand > .5 } qw(popups terminal desktop) } if rand > .6;
    $top{cursor} = { (rand > .3 ? (name => pick("Mocu", "Bibata-Ice", "/x")) : ()), (rand > .3 ? (size => pick(@number)) : ()) } if rand > .6;
    if (rand > .5) { $top{palette} = \%s } else { %top = (%top, %s) }
    return \%top;
}
sub json {
    my $v = shift;
    if (ref $v) { return "{" . join(pick(",", ", ", ",\n "), map { json($_) . pick(":", ": ") . json($v->{$_}) } keys %$v) . "}" }
    return $v if $v =~ /^-?(0|[1-9]\d*)(\.\d+)?$/ && $v !~ /^\d{6}$/ && rand > .3;
    (my $s = $v) =~ s/(["\\])/\\$1/g;
    $s =~ s/\t/\\t/g;
    return "\"$s\"";
}
sub yaml {
    my ($v, $in) = @_;
    my $out = "";
    for my $k (keys %$v) {
        my $x = $v->{$k};
        $out .= pick("", "", "", "# a note\n", "\n", "   \n") if rand > .8;
        my $key = pick($k, $k, $k, "\"$k\"", "'$k'", "$k ");
        if (ref $x) { next unless %$x; $out .= "$in$key:" . pick("", " ", " # below") . pick("\n", "\n", "\r\n") . yaml($x, $in . pick("  ", " ", "    ")); next }
        my $q = $x;
        my $how = rand;
        if ($q =~ /^#/ || $q eq "") { $q = "\"$q\"" } elsif ($how < .3 && $q !~ /'/) { $q = "'$q'" } elsif ($how < .7) { $q =~ s/(["\\])/\\$1/g; $q = "\"$q\"" }
        $out .= "$in$key:" . pick(" ", " ", "  ", "\t") . $q . pick("", "", " ", " # why", "\t# why") . pick("\n", "\n", "\r\n");
    }
    return $out;
}
sub damage {
    my $t = shift;
    for (0 .. rand 3) {
        my $at = int rand 1 + length $t;
        my $how = int rand 4;
        if ($how == 0) { substr($t, $at, 1 + rand 4) = "" if $at < length $t }
        elsif ($how == 1) { substr($t, $at, 0) = pick("\t", ":", "#", "'", '"', "\n", "  ", "- ", "{", "}", "\0", "\\", "\xff", "a: b\n", "\r", "\x{e2}\x{80}\x{a8}") }
        elsif ($how == 2 && $at < length $t) { substr($t, $at, 1) = chr rand 256 }
        else { my @l = split /^/, $t; splice @l, rand @l, 0, $l[rand @l] if @l; $t = join "", @l }
    }
    return $t;
}
sub picture {
    my $edge = sub { my $r = rand; $r < .1 ? 1 + int rand 4 : $r < .2 ? 256 : 1 + int rand 120 };
    my ($w, $h) = ($edge->(), $edge->());
    my @c = map { [map { rand 256 } 1 .. 3] } 1 .. 1 + rand 10;
    my $gray = rand > .8;
    my $dim = rand > .5 ? rand : 1;
    my $kind = int rand 5;
    my $px = "";
    for my $y (0 .. $h - 1) { for my $x (0 .. $w - 1) {
        my @p;
        if ($kind == 0) { @p = map { rand 256 } 1 .. 3 }
        elsif ($kind == 1) { my $t = $x / $w; @p = map { $c[0][$_] * (1 - $t) + $c[-1][$_] * $t } 0 .. 2 }
        elsif ($kind == 2) { @p = @{ $c[($x * 7 / $w + $y * 3 / $h) % @c] } }
        elsif ($kind == 3) { my $t = $y / $h; @p = map { $c[0][$_] * (1 - $t) + $c[-1][$_] * $t + rand(20) - 10 } 0 .. 2 }
        else { @p = @{ $c[rand @c] } }
        @p = ($p[0]) x 3 if $gray;
        $px .= join "", map { my $v = int $_ * $dim; chr($v < 0 ? 0 : $v > 255 ? 255 : $v) } @p;
    } }
    my $head = "P6" . pick("\n", " ") . "$w $h" . pick("\n", " \n", "\t") . "255" . pick("\n", " ");
    if (rand > .9) { $head = pick("P5\n$w $h\n255\n", "P6\n$w $h\n254\n", "P6 $w\n255\n", "P6\n# hi\n$w $h\n255\n", "P6\n1234567 $h 255\n", "P6\n$w $h\n255", "P6\n0 $h\n255\n", "P6\n300 $h\n255\n", "P6\x0b$w $h\n255\n", "") }
    $px = substr $px, 0, rand length $px if rand > .97;
    return $head . $px;
}
sub run {
    my ($prog, $side, @args) = @_;
    my $pid = fork // die;
    if (!$pid) {
        chdir "$work/$side" or die;
        open STDOUT, ">", "$work/$side.out"; open STDERR, ">", "$work/$side.err";
        exec $prog, @args;
        exit 99;
    }
    waitpid $pid, 0;
    my $all = "exit " . ($? >> 8) . "\n";
    for ("$work/$side.out", "$work/$side.err") { open my $f, "<:raw", $_ or die; local $/; $all .= <$f> // "" }
    $all =~ s/bad JSON: .*/bad JSON/s;
    # The last bits of a cube root differ between the two math libraries.
    $all =~ s/(\d+\.\d{10})\d+/$1/g;
    return $all;
}
sub kept { my $s = shift; my $t = ""; for (sort glob "$work/$s/*/*") { open my $f, "<:raw", $_; local $/; $t .= substr($_, length "$work/$s") . "\n" . <$f> } $t }
my (%said, %why, %same, %good, %differ);
for my $n (1 .. $count) {
    system "rm -rf '$work'/a '$work'/b"; mkdir "$work/a"; mkdir "$work/b";
    my ($what, @args, $bytes);
    if ($n % 2) {
        my $s = scheme();
        my $t = rand > .5 ? json($s) : yaml($s, "");
        utf8::encode($t);
        $t = "\xef\xbb\xbf$t" if rand > .97;
        $what = "scheme";
        if (rand > .8) { $t = damage($t); $what = "damaged" }
        $bytes = $t;
        @args = ("import-base16", "$work/" . pick("my scheme.yaml", "x.json", "noend", ".hid"));
        push @args, "--name", pick("mine", "mine", "Bad Name") if rand > .4;
        push @args, "--extends", pick("afterglow", "linen", "a/b") if rand > .7;
        push @args, "--origin", pick(qw(shipped installed user declared)) if rand > .6;
        if (rand > .7) {
            my $out = pick("mine", "other/mine", "mine/", ".");
            # Without a name Blood takes the folder's, as the site has it, and Rust refuses (RUST-BUGS.md, T17).
            push @args, "--name", "mine" if $out ne "." && !grep { $_ eq "--name" } @args;
            push @args, "--out", $out;
        }
    } else {
        $bytes = picture();
        $what = "picture";
        @args = ("from-pixels", "$work/" . pick("wall.ppm", "a [b]=c.ppm"));
        push @args, pick("--dark", "--light") if rand > .6;
        push @args, "--toml" if rand > .5;
        push @args, "--name", pick("mine", "Bad") if rand > .8;
    }
    unlink glob "'$work/*.*'";
    open my $f, ">:raw", $args[1] or die; print $f $bytes; close $f;
    my ($x, $y) = (run($rust, "a", @args), run($blood, "b", @args));
    $said{$x} = 1;
    $x .= kept("a"); $y .= kept("b");
    $good{$what}++ if $x =~ /^exit 0/;
    $why{$1}++ if $ENV{WHY} && $x =~ /^(error: [^:]*: .{0,60})/m;
    if ($x eq $y) { $same{$what}++; next }
    if ($differ{$what}++ < 3) {
        system "cp", $args[1], "$work-$n";
        my @x = split /\n/, $x; my @y = split /\n/, $y;
        my $i = 0; $i++ while $i < @x && $i < @y && $x[$i] eq $y[$i];
        print "DIFFER $what $work-$n: @args\n  < ", $x[$i] // "(end)", "\n  > ", $y[$i] // "(end)", "\n";
    }
}
for (sort keys %{ { %same, %differ } }) { printf "%s: %d the same, %d not (%d accepted by Rust)\n", $_, $same{$_} // 0, $differ{$_} // 0, $good{$_} // 0 }
print "$why{$_} $_\n" for sort { $why{$b} <=> $why{$a} } keys %why;
if (!%differ && keys %said < 2) { print "Rust says one and the same of everything: proves nothing\n"; exit 75 }
if (!%good) { print "Rust accepted none: proves nothing\n"; exit(%differ ? 1 : 75) }
exit(%differ ? 1 : 0);
