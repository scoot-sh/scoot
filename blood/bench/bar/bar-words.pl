#!/usr/bin/env perl
# Runs many command lines through two scootbars and compares exit code, stdout,
# stderr and, for `msg`, what is asked of a daemon of our own that takes
# anything. No bar is started: every `daemon` line has --check, and a font, which
# the two look for in different places.
#
# usage: bar-words.pl [--seed N] [--count N] [--font PATH] RUST BLOOD
use strict;
use warnings;
use utf8;
use File::Temp qw(tempdir);
use Getopt::Long;
use IO::Select;
use IO::Socket::UNIX;
use JSON::PP;
use Time::HiRes qw(time);

my ($seed, $count, $font) = (1, 2000, '/run/current-system/sw/share/X11/fonts/DejaVuSans.ttf');
GetOptions('seed=i' => \$seed, 'count=i' => \$count, 'font=s' => \$font) or die;
my @program = @ARGV;
@program == 2 && -x $program[0] && -x $program[1] or die "usage: bar-words.pl [--seed N] [--count N] [--font PATH] RUST BLOOD\n";
-r $font or die "no font at $font: name one with --font\n";
srand($seed);
$SIG{PIPE} = 'IGNORE';
my $dir = tempdir('bar-words.XXXXXX', TMPDIR => 1, CLEANUP => 1);
mkdir "$dir/run";
mkdir "$dir/home";
%ENV = (PATH => $ENV{PATH}, HOME => "$dir/home", XDG_RUNTIME_DIR => "$dir/run", WAYLAND_DISPLAY => 'bar-words', LC_ALL => 'C.UTF-8');
my $server = IO::Socket::UNIX->new(Local => "$dir/run/scootbar-bar-words.sock", Listen => 8) or die "listen: $!";

my %file = (
    plain => "# nothing\n",
    lists => "left = [\"workspaces\", \"|\", \"window-title\"]\nright = [\"clock\"]\n[bar]\nheight = 30\nradius = 10\n",
    outputs => "outputs = [\"DP-1\", \"DP-2\"]\n[output.\"DP-1\"]\nheight = 40\nleft = [\"clock\"]\n",
    bad => "[bar]\nheight = \"x\"\n",
);
for (keys %file) { open(my $f, '>', "$dir/$_.toml") or die; print $f $file{$_}; }

sub pick { $_[int rand @_] }
my @modules = qw(battery clock workspaces window-title minimap volume microphone network brightness media bluetooth tray power);
my @odd = ('', 'x', '-1', '+3', '0', '1', '007', '28', '256', '257', '1024', '1025', '4294967296', '99999999999999999999', "it's", 'a"b', "a\nb", 'é', '--', '|', 'all', 'true', 'none');
my %value = (
    '--outputs' => sub { pick('all', 'DP-1', 'DP-1,DP-2', 'DP-1,DP-1', 'DP-1,', ',', 'DP-3', join(',', map "o$_", 1 .. pick(32, 33)), 'x' x pick(128, 129), 'all,all') },
    '--edge' => sub { pick(qw(top bottom Top left or)) },
    '--layer' => sub { pick(qw(top bottom overlay background), 'top or') },
    '--exclusive' => sub { pick(qw(true false yes True 1)) },
    '--height' => sub { int rand 1100 },
    '--font-size' => sub { int rand 280 },
    '--padding' => sub { int rand 1100 },
    '--spacing' => sub { int rand 1100 },
    '--margin' => sub { join ',', map { pick(0, 3, 8, 1024, 1025, '', 'x', '04') } 1 .. pick(1, 1, 2, 3, 4, 5) },
    '--background' => sub { pick('#1e1e2e', '#ABCDEF', '#12345', '#1234567', 'red', '#12345g', '1e1e2e#', '#12345é') },
    '--clock-format' => sub { join '', map { pick('%H', '%M', '%-I', '%_d', '%0e', '%%', '%T', '%Q', '%-%', '%', '%-', 'x', ' ', 'é', '%é', "\t", chr 127) } 1 .. pick(1, 2, 3, 5) },
    '--left' => sub { join ',', map { pick(@modules, @modules, '|', '|', '', 'foo', "it's") } 1 .. pick(1, 1, 2, 3, 6) },
    '--config' => sub { "$dir/" . pick(sort(keys %file), 'missing') . '.toml' },
);
$value{'--foreground'} = $value{'--background'};
$value{'--center'} = $value{'--right'} = $value{'--left'};
my @flags = sort keys %value;

sub misspelt {
    my $w = shift;
    return $w if length $w < 2 || rand > 0.08;
    my $at = int rand length $w;
    my $how = int rand 3;
    substr($w, $at, 1) = '' if $how == 0;
    substr($w, $at, 0) = pick('a' .. 'z') if $how == 1;
    substr($w, $at, 2) = scalar reverse substr($w, $at, 2) if $how == 2;
    $w;
}

sub daemon {
    my @line;
    for (1 .. pick(0, 1, 1, 2, 3, 5)) {
        my $flag = pick(@flags);
        my $v = rand() < 0.1 ? pick(@odd) : $value{$flag}->();
        $flag = misspelt($flag);
        push @line, rand() < 0.4 ? "$flag=$v" : ($flag, $v);
    }
    pop @line if @line && rand() < 0.04;
    splice @line, int rand(@line + 1), 0, pick('--check', '--check', '--check=1', 'help', '--help') if rand() < 0.1;
    # First, so no flag can take it for a value.
    ('daemon', '--check', "--font=$font", @line);
}

sub id { rand() < 0.15 ? pick(@odd, '-a', 'x' x 33, 'x' x 32, 'a_b') : pick(@modules) }
my @msg = (
    sub { ('query', rand() < 0.6 ? id() : ()) },
    sub { pick(qw(layout hide show toggle version kill)) },
    sub { ('invoke', id(), pick(qw(activate next set popup)), rand() < 0.5 ? pick(@odd, '-2147483648', '-2147483649', '2147483647', '2147483648', '-0') : (), rand() < 0.4 ? ('--output', pick('DP-1', 'é', '')) : (), rand() < 0.1 ? ('--output', 'b') : ()) },
    sub { ('toast', id(), pick(@odd, 5, 50, 4294967295), rand() < 0.4 ? ('--max', pick(@odd, 100, 1000, 1001)) : (), rand() < 0.3 ? ('--muted') x pick(1, 1, 2) : (), rand() < 0.1 ? ('--max', 5) : ()) },
    sub { ('subscribe', map { pick('module', 'output', 'module', 'output', pick(@odd)) } 1 .. pick(0, 1, 2, 3)) },
    sub { ('reload', rand() < 0.4 ? pick('--look', '--lok', 'look') : (), rand() < 0.1 ? 'x' : ()) },
    sub { ('set', id(), pick('{"text": "ok"}', '"a"', 'null', "{\"a\":\n1}", '[1, 2.5e3, "é"]')) },
);

sub line {
    my $r = rand;
    return daemon() if $r < 0.55;
    if ($r < 0.92) {
        my @l = map { misspelt($_) } pick(@msg)->();
        pop @l if rand() < 0.08;
        push @l, pick(@odd) if rand() < 0.08;
        return ('msg', @l);
    }
    my @l = map { misspelt($_) } @{ pick(['help'], ['--help'], ['-h'], ['help', 'daemon'], ['help', 'msg'], ['help', '--json'], ['--help', '--json'], ['daemon', 'help'], ['msg', '-h'], ['msg', '--help'], ['-V'], ['--version'], ['daemon', '-h'], []) };
    push @l, pick(@odd) if rand() < 0.15;
    # A misspelt help flag must not start a bar.
    push @l, '--check' if @l && $l[0] eq 'daemon';
    @l;
}

sub run {
    my ($program, @line) = @_;
    pipe(my $out, my $out_w);
    pipe(my $err, my $err_w);
    my $pid = fork // die;
    if (!$pid) {
        open(STDOUT, '>&', $out_w);
        open(STDERR, '>&', $err_w);
        open(STDIN, '<', '/dev/null');
        utf8::encode($_) for @line;
        exec { $program } $program, @line or die;
    }
    close $_ for $out_w, $err_w;
    my %said = (out => '', err => '', asked => '');
    my $wait = IO::Select->new($server, $out, $err);
    my ($client, $open, $end) = (undef, 2, time + 10);
    while ($open) {
        my @ready = $wait->can_read($end - time > 0 ? $end - time : 0);
        if (!@ready) { kill 9, $pid; $said{late} = 1; last }
        for my $h (@ready) {
            if ($h == $server) {
                $client = $server->accept;
                $wait->add($client);
                next;
            }
            my $n = sysread($h, my $piece, 65536);
            if ($client && $h == $client) {
                if (!$n) { $wait->remove($h); next }
                $said{asked} .= $piece;
                # One answer, and then the daemon is gone.
                if ($said{asked} =~ /\n/) {
                    syswrite($client, "{\"protocol\":1,\"type\":\"ok\"}\n");
                    $wait->remove($client);
                    $client->close;
                    undef $client;
                }
                next;
            }
            if (!$n) { $wait->remove($h); $open--; next }
            $said{$h == $out ? 'out' : 'err'} .= $piece;
        }
    }
    waitpid $pid, 0;
    $said{status} = $?;
    \%said;
}

my $json = JSON::PP->new->canonical->allow_nonref;
# The order of a request's members says nothing.
sub same_asked {
    my @a = map { $_ eq '' ? '' : $json->encode($json->decode($_)) } @_;
    $a[0] eq $a[1];
}

my ($wrong, %kinds) = (0);
binmode(STDOUT, ':utf8');
for my $n (1 .. $count) {
    my @line = line();
    my ($a, $b) = map { run($_, @line) } @program;
    $kinds{ ($line[0] // '(none)') . ' ' . ($a->{status} >> 8) }++ if !@line || $line[0] =~ /^(daemon|msg|help|--help|-h)$/;
    # Each has its own version, and its own words for bad JSON.
    for ($a, $b) {
        $_->{out} =~ s/^scootbar \S+$/scootbar VERSION/;
        $_->{err} =~ s/(the value is not JSON: ).*/$1.../;
        # So have their config files, and what modules say of this machine.
        $_->{err} =~ s/^(scootbar: \S+bad\.toml: ).*/$1.../s;
        $_->{err} =~ s/ \(os error \d+\)//;
        $_->{err} = '' if $_->{status} == 0;
    }
    next if !$a->{late} && !$b->{late} && $a->{status} == $b->{status} && $a->{out} eq $b->{out} && $a->{err} eq $b->{err} && same_asked($a->{asked}, $b->{asked});
    next if ++$wrong > 12;
    print join(' ', map { "[$_]" } @line), "\n";
    for ([rust => $a], [blood => $b]) {
        my ($who, $s) = @$_;
        my @said = map { my $t = $_; utf8::decode($t); $t =~ s/\n/\\n/g; $t } @$s{qw(out err asked)};
        printf "  %s: %d%s out=%.90s err=%.300s asked=%s\n", $who, $s->{status} >> 8, $s->{late} ? ' late' : '', @said;
    }
}
print "seed $seed: $count lines, $wrong wrong; ", join(', ', map { "$_: $kinds{$_}" } sort keys %kinds), "\n";
# A program that takes everything, or refuses it, was asked nothing.
if (!grep(/ 0$/, keys %kinds) || !grep(/ [1-9]\d*$/, keys %kinds)) { print "all lines end alike: proves nothing\n"; exit($wrong ? 1 : 75) }
exit($wrong ? 1 : 0);
