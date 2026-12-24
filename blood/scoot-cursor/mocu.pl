#!/usr/bin/env perl
# Mocu's SVG files as one line for each thing that is drawn: ./mocu.pl > art.blood
use strict; use warnings; use FindBin;
my @names = qw(default context-menu help pointer progress wait cell crosshair text vertical-text alias copy no-drop
    not-allowed grab grabbing e-resize n-resize ne-resize nw-resize s-resize se-resize sw-resize w-resize ew-resize
    ns-resize nesw-resize nwse-resize col-resize row-resize all-scroll zoom-in zoom-out dnd-ask);
print <<'END';
/// Written by mocu.pl from mocu/*.svg: Mocu by Severin Meyer, CC0 1.0.
///
/// `hot X Y`, then what is painted, back to front: `path WIDTH D` and
/// `ring WIDTH X Y R` are stroked and filled. `disk X Y R` is the busy sign,
/// seen through `wedge GREY DEGREES X Y D` and `spot GREY X Y R`.
namespace scootcursor

struct Drawing { name: str, art: str }

END
print "const DRAWINGS: [Drawing; " . @names . "] = [\n";
for my $name (@names) {
    open my $f, '<', "$FindBin::Bin/mocu/$name.svg" or die "$name: $!";
    local $/; my $svg = <$f>;
    my (%defs, @out, $hot, $defs, $mask, $shadow);
    while ($svg =~ m{<(/?)([a-z]+)([^>]*?)(/?)>}g) {
        my ($closing, $tag, $rest, $empty) = ($1, $2, $3, $4);
        my $open = !$closing && !$empty;
        my %a; $a{$1} = $2 while $rest =~ /([\w:]+)="([^"]*)"/g;
        my %s = map { split /:/, $_, 2 } split /;/, $a{style} // '';
        if ($tag eq 'defs') { $defs = $open; next }
        if ($tag eq 'mask') { $mask = $open; next }
        if ($tag eq 'g') { $shadow = $open && exists $s{opacity}; next }
        next if $closing;
        if ($mask) {
            my $fill = $a{fill} // $s{fill} // '#000';
            my $grey = $fill =~ /^#(..)..../ ? hex $1 : $fill =~ /^#(.)../ ? 17 * hex $1 : die;
            if ($tag eq 'circle') { push @out, "spot $grey $a{cx} $a{cy} $a{r}" }
            else { $a{transform} =~ /^rotate\((.*),(.*),(.*)\)$/ or die; push @out, "wedge $grey $1 $2 $3 $a{d}" }
        } elsif ($defs) { $defs{$a{id}} = $tag eq 'path' ? "path W $a{d}" : "ring W $a{cx} $a{cy} $a{r}" }
        elsif ($tag eq 'use') {
            next if $shadow || exists $s{opacity} || !exists $s{'stroke-width'};
            my ($line) = $defs{substr $a{'xlink:href'}, 1}; $line =~ s/W/$s{'stroke-width'}/; push @out, $line;
        } elsif (($a{id} // '') eq 'hot') { $hot = "hot $a{cx} $a{cy}" }
        elsif ($a{mask}) { push @out, "disk $a{cx} $a{cy} $a{r}" }
    }
    die $name unless $hot && @out;
    printf "    Drawing { name: \"%s\", art: \"%s\" },\n", $name, join '\n', $hot, @out;
}
print "]\n";
