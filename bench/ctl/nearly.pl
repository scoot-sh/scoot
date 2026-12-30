# Whether two texts are the same but for the last digits of long numbers:
# serde_json rounds some of more than 15 digits to a neighbour.
use strict;
use warnings;

my $float = qr/-?\d+(?:\.\d+)?(?:e[-+]?\d+)?/;

sub nearly {
    my ($x, $y) = @_;
    my @x = $x =~ /$float/g;
    my @y = $y =~ /$float/g;
    (my $p = $x) =~ s/$float//g;
    (my $q = $y) =~ s/$float//g;
    return 0 if $p ne $q || @x != @y;
    for my $i (0 .. $#x) {
        next if $x[$i] eq $y[$i];
        return 0 if "$x[$i]$y[$i]" !~ /[.e]/ || abs($x[$i] - $y[$i]) > 1e-14 * abs($x[$i]);
    }
    return 1;
}

1;
