#!/usr/bin/env perl
# Writes what the Rust side answers into test files of the two Blood packages,
# so that their tests need no Rust: scoot-ipc/golden_tests.blood and
# scootctl/golden_tests.blood.
# usage: PROBE_RUST=... golden.pl BLOOD_DIR
use strict;
use warnings;
use FindBin;
use JSON::PP ();
require "$FindBin::Bin/msg_lines.pl";
sub pick { $_[int rand @_] }

my ($root) = @ARGV;
my $probe = $ENV{PROBE_RUST};

sub escaped {
    my $t = shift;
    $t =~ s/([\\"])/\\$1/g;
    $t =~ s/\$/\$\$/g;
    $t =~ s/\n/\\n/g;
    return $t;
}

sub table {
    my ($name, $about, $rows) = @_;
    return "/// $about\nconst $name: [Case; " . @$rows . "] = [\n" . join(",\n", map { '    Case { given: "' . escaped($_->[0]) . '", answer: "' . escaped($_->[1]) . '" }' } @$rows) . "\n]\n";
}

sub messages {
    my $file = '/tmp/blood-ctl/golden.in';
    system("$probe gen 77 60000 > $file") == 0 or die;
    open(my $gen, '-|', "$probe codec < $file") or die;
    open(my $in, '<', $file) or die;
    my @answers = <$gen>;
    my @given = <$in>;
    my (%short, %long, %refused, @arrays);
    for my $i (0 .. $#given) {
        chomp(my $g = $given[$i]);
        chomp(my $a = $answers[$i]);
        # Printable, and no number whose last digit is in question.
        next if "$g$a" =~ /[^ -~]/ || "$g$a" =~ /\d[.\d]{15}/ && "$g$a" =~ /[.e]\d/ || length($g) > 900 || $g =~ /\[\[\[/;
        if ($a =~ /^=(.*)/) {
            my ($kind) = $a =~ /^=\{"type":"(action","action":"\w+|\w+)"/;
            $kind = substr($g, 0, 1) . $kind;
            push @arrays, [$g, $a] if $g =~ /^.\[/ && @arrays < 24;
            next if $g !~ /^.\{"type"/;
            $short{$kind} = [$g, $a] if !$short{$kind} || length $g < length $short{$kind}[0];
            $long{$kind} = [$g, $a] if !$long{$kind} || length $g > length $long{$kind}[0];
        # No JSON is refused by both, in words of their own.
        } elsif (eval { JSON::PP->new->allow_nonref->max_depth(2000)->decode(substr($g, 1)); 1 } && $a !~ /^!(EOF|expected (value|`|ident|some)|trailing|key must|control|invalid (number|escape|unicode|symbol|padding|last)|lone|recursion|number out|unexpected|not UTF)/i) {
            my $tag = $g =~ /"type":\s*"(\w+)"/ ? $1 : '';
            # Of a wrong tag a few will do.
            $tag = '' if $a =~ /at line/;
            my $why = $a;
            $why =~ s/`[^`]*`|"[^"]*"//g if $tag eq '';
            $why =~ s/\d+|one of .*//g;
            my $kind = $tag . $why;
            $refused{$kind} = [$g, $a] if !$refused{$kind} || length $g < length $refused{$kind}[0];
        }
    }
    my @kept = map { $short{$_}[0] eq $long{$_}[0] ? $short{$_} : ($short{$_}, $long{$_}) } sort keys %short;
    my @no = map { $refused{$_} } sort keys %refused;
    my @some = map { $no[$_ * @no / 220] } 0 .. 219;
    open(my $out, '>', "$root/scoot-ipc/golden_tests.blood") or die;
    print $out "/// What the Rust codec makes of messages; written by bench/ctl/golden.pl.\nnamespace ipc\n\nstruct Case { given: str, answer: str }\n\n",
        table('TAKEN', 'Every request, action and reply, bare and full.', \@kept), "\n",
        table('ARRAYS', 'Arrays, which serde takes for objects.', \@arrays), "\n",
        table('REFUSED', 'What is refused, and in which words.', \@some);
    printf "%d taken, %d arrays, %d refused\n", scalar @kept, scalar @arrays, scalar @some;
}

sub ask { open(my $f, '-|', $probe, @_) or die; local $/; my $t = <$f>; $t =~ s/\n$//; return $t }

sub lines {
    srand(5);
    my (%seen, @taken, @refused);
    for my $n (2 .. 6000) {
        my @w = words($n, '/tmp');
        shift @w;
        next if "@w" =~ /[^ -~]/ || (@w && $w[0] =~ /^(-h|--help|help)$/);
        my $a = ask('msg', @w);
        next if $a =~ /\d{16}\./;
        (my $kind = $a) =~ s/\d+/N/g;
        my $list = $a =~ /^=/ ? \@taken : \@refused;
        my $verb = @w ? $w[0] . ($w[0] eq 'action' && @w > 1 ? $w[1] : '') : '';
        next if $seen{$verb . $kind}++ || $a =~ /^=/ && $seen{"=$verb"}++ > 5;
        push @$list, [join('~', @w), $a];
    }
    open(my $out, '>', "$root/scootctl/golden_tests.blood") or die;
    print $out "/// What the Rust parser makes of command lines, the words apart by `~`;\n/// written by bench/ctl/golden.pl.\nnamespace scootctl\n\nstruct Case { given: str, answer: str }\n\n",
        table('LINES', 'What is sent, where a picture goes, and the two flags.', \@taken), "\n",
        table('WRONG_LINES', 'What is refused, and in which words.', [map { $refused[$_ * @refused / 260] } 0 .. 259]);
    printf "%d lines, %d wrong ones of %d\n", scalar @taken, 260, scalar @refused;
}

messages();
lines();
