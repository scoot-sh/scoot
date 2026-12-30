# Command lines for `look`: words from its grammar, in likely and unlikely
# places.
use strict;
use warnings;

sub canned { return qq({"type":"ok"}\n) }

my @name = ('linen', 'afterglow', 'my-look', 'Linen', '', 'a' x 33, '..', '.', './linen', 'a/b', '-x', '--help', 'own', 'a b');
my @count = ('1', '20', '0', '-1', '+3', '', 'x', '65535', '65536', '18446744073709551616');
my @origin = ('shipped', 'declared', 'user', 'installed', 'mine', '');
my @time = ('07:00/19:00', '7:00/19:00', '07:00', '07:00/07:00', '24:00/07:00', '07:60/08:00', '07:00/19:00/1', '/', '', '0é:00/19:00');
my @degrees = ('51.5074', '-0.1278', '90', '90.0001', '-180', '181', '1.', '.5', '+1', '--1', '', '1e1', '1' x 21, '1.2.3', 'nan');
my %flag = (
    (map { $_ => 0 } qw(--names --trust --no-toolkit --no-helix --no-btop --no-leaves --from-compositor --keep --no-base --capture --sun --follow-portal --off --json)),
    (map { $_ => \@name } qw(--light --dark --out --wallpaper --from --from-image --base --state --socket)),
    (map { $_ => \@count } qw(--for --only-if-generation --width --height --timeout --after)),
    (map { $_ => \@degrees } qw(--latitude --longitude)),
    '--origin' => \@origin, '--schedule' => \@time,
);
my %own = (
    list => ['--names'], current => [], show => [], validate => ['--origin', '--trust'], build => ['--out', '--out', '--origin', '--trust'],
    apply => ['--wallpaper', '--for', '--keep', '--no-toolkit', '--trust', '--no-helix', '--no-btop', '--no-leaves', '--from-compositor', '--only-if-generation'],
    next => [], prev => [], random => [], pick => [], sync => ['--no-toolkit'], toolkit => [],
    new => ['--from', '--from-image', '--from-image', '--dark', '--light', '--base', '--no-base'], watch => ['--no-toolkit', '--origin'],
    preview => ['--capture', '--out', '--width', '--height', '--timeout', '--origin'], install => ['--trust'], target => ['--trust'],
    export => ['--out'], save => [], wiring => [],
    auto => ['--light', '--dark', '--schedule', '--sun', '--latitude', '--longitude', '--follow-portal', '--off'],
    '_auto-fire' => ['--light', '--dark', '--schedule', '--sun', '--latitude', '--longitude', '--follow-portal', '--off'],
    '_preview-revert' => ['--from', '--after'],
);
my @commands = sort keys %own;

sub flag {
    my ($f, $values) = @_;
    return ($f) if !$values;
    my $v = rand() < 0.6 ? $values->[int rand 3] : pick(@$values);
    return rand() < 0.03 ? ($f) : rand() < 0.3 ? ("$f=$v") : ($f, $v);
}

sub words {
    my ($n, $dir) = @_;
    return ($commands[$n - 1]) if $n - 1 < @commands;
    my $c = pick(@commands);
    my @w;
    push @w, 'add' if $c eq 'target' && rand() < 0.9;
    push @w, pick(@name[0 .. 2]) if $c !~ /auto|revert/ && rand() < 0.75;
    push @w, pick('on', 'off', 'maybe') if $c eq 'toolkit';
    if ($c =~ /auto/ && rand() < 0.7) {
        push @w, '--light', pick('linen', 'linen', 'afterglow'), '--dark', 'afterglow';
        push @w, rand() < 0.5 ? ('--schedule', pick(@time)) : ('--sun', '--latitude', pick(@degrees), '--longitude', pick(@degrees));
    }
    for (1 .. rand 4) {
        my $own = $own{$c};
        my $f = @$own && rand() < 0.85 ? pick(@$own) : pick(sort keys %flag);
        push @w, flag($f, $c eq 'new' && $f =~ /dark|light/ ? 0 : $c =~ /revert/ ? \@count : $flag{$f});
    }
    push @w, pick(@name) if rand() < 0.1;
    if (rand() < 0.1 && @w) { my $i = int rand @w; $w[$i] =~ s/[ -~]$// }
    $c =~ s/.$/pick('x', '')/e if rand() < 0.05;
    # A help page, not a command.
    $c = 'x' if $c eq '';
    unshift @w, $c;
    unshift @w, flag('--state', \@name) if rand() < 0.05;
    return @w;
}

1;
