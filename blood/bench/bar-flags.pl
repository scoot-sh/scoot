#!/usr/bin/env perl
# Runs two bars with the same flags, over the same config files, in a headless
# compositor of our own, and compares what they look like, where they say
# everything is, and what they say to a reload. The first bar also runs against
# itself.
#
# usage: bar-flags.pl [--font PATH] HOST RUST BLOOD
#   HOST is the compositor to show them in.
use strict;
use warnings;
use Cwd qw(abs_path);
use File::Temp qw(tempdir);
use Getopt::Long;
use Time::HiRes qw(sleep time);

my $font = '/run/current-system/sw/share/X11/fonts/DejaVuSans.ttf';
GetOptions('font=s' => \$font) or die;
@ARGV == 3 && 3 == grep { -x } @ARGV or die "usage: bar-flags.pl [--font PATH] HOST RUST BLOOD\n";
-r $font or die "no font at $font: name one with --font\n";
my ($host, $rust, $blood) = map { abs_path($_) } @ARGV;
my $dir = tempdir('bar-flags.XXXXXX', TMPDIR => 1, CLEANUP => 1);
mkdir "$dir/$_" for qw(run cfg cfg/scoot home);
%ENV = (PATH => $ENV{PATH}, HOME => "$dir/home", XDG_RUNTIME_DIR => "$dir/run", XDG_CONFIG_HOME => "$dir/cfg", SCOOT_SOCKET => "$dir/run/ipc.sock", LC_ALL => 'C.UTF-8', TZ => 'UTC');
my $toml = "$dir/cfg/scoot/bar.toml";
my %mine;

sub start {
    my ($log, @command) = @_;
    my $pid = fork // die;
    if (!$pid) {
        open(STDOUT, '>', $log);
        open(STDERR, '>&', \*STDOUT);
        open(STDIN, '<', '/dev/null');
        exec @command or exit 127;
    }
    $mine{$pid} = 1;
    $pid;
}
sub stop { my $pid = shift; kill 'TERM', $pid; waitpid $pid, 0; delete $mine{$pid}; }
END { my $code = $?; kill 'KILL', $_ for keys %mine; $? = $code }
$SIG{$_} = sub { exit 1 } for qw(INT TERM ALRM);
alarm 900;

sub slurp { open(my $f, '<:raw', shift) or return ''; local $/; <$f> // '' }
sub spit { open(my $f, '>', $toml) or die; print $f shift }
sub until_true { my $end = time + shift; my $test = shift; while (time < $end) { return 1 if $test->(); sleep 0.03 } 0 }

start("$dir/host.log", $host, '--headless', '--width', 900, '--height', 160, '--socket', $ENV{SCOOT_SOCKET});
until_true(10, sub { -S $ENV{SCOOT_SOCKET} && glob("$dir/run/wayland-*") }) or die "the compositor did not start: " . slurp("$dir/host.log");
($ENV{WAYLAND_DISPLAY}) = map { m{([^/]+)$} } grep { !/lock$/ } glob("$dir/run/wayland-*");
my ($name) = `$host msg outputs` =~ /"name"\s*:\s*"([^"]+)"/ or die "no output";

my $fixed = '--clock-format=12:34';
my $lists = "left = [\"workspaces\", \"|\", \"window-title\"]\nright = [\"clock\"]\n[bar]\nheight = 30\nradius = 10\nmargin = \"gap\"\n";
my $own = "center = [\"clock\"]\n[bar]\nheight = 30\n[output.\"$name\"]\nedge = \"bottom\"\nleft = [\"power\"]\n";
my @case = (
    # The file (none at all if undefined), then the flags.
    [undef, $fixed, '--left', 'workspaces', '--right', 'clock,power'],
    [undef, $fixed, '--center=power,clock', '--edge', 'bottom', '--height', '40'],
    [undef, $fixed, '--left=clock', '--height=12', '--font-size=9'],
    [undef, $fixed, '--left=clock', '--margin', '10,20,0,40', '--background', '#305070', '--foreground', '#ffe0a0'],
    [undef, $fixed, '--left=clock,workspaces', '--padding=30', '--spacing=12', '--layer', 'overlay', '--exclusive', 'false'],
    [undef, $fixed, '--left='],
    [undef, $fixed, "--outputs=$name", '--right=clock'],
    ['', $fixed],
    ['', $fixed, '--left', 'workspaces,|,power', '--spacing', '20'],
    [$lists, $fixed],
    [$lists, $fixed, '--left', 'power'],
    [$lists, $fixed, '--center', 'power', '--margin', '4', '--font-size', '20'],
    [$lists, $fixed, '--height', '16'],
    [$own, $fixed],
    [$own, $fixed, '--height', '50', '--edge', 'top', '--margin=6', '--left=clock', '--center=workspaces'],
    [$own, $fixed, '--outputs', "$name,other", '--background=#000000'],
);

sub pixels { my $file = shift; my $ppm = `magick $file ppm:-`; $ppm }

sub bar {
    my ($who, $program, $n) = @_;
    my ($file, @flags) = @{ $case[$n] };
    unlink $toml;
    spit($file) if defined $file;
    my $log = "$dir/$who-$n.log";
    my $pid = start($log, $program, 'daemon', "--font=$font", @flags);
    my %seen;
    until_true(5, sub { ($seen{layout} = `$program msg layout 2>&1`) =~ /"modules"/ }) or $seen{layout} = 'no answer: ' . slurp($log);
    sleep 0.35;
    my $shot = sub { system("$host msg screenshot --no-cursor --out $dir/shot.png >/dev/null") == 0 or die 'no screenshot'; pixels("$dir/shot.png") };
    $seen{layout} = `$program msg layout 2>&1`;
    $seen{picture} = $shot->();
    $seen{windows} = `$host msg outputs`;
    # The flags hold over whatever the file says next.
    spit("right = [\"workspaces\"]\n[bar]\nheight = 26\nradius = 3\n[colors]\nbackground = \"#204020\"\n[clock]\nformat = \"x\"\n");
    $seen{reload} = `$program msg reload 2>&1` . $?;
    sleep 0.35;
    $seen{'picture after a reload'} = $shot->();
    $seen{'layout after a reload'} = `$program msg layout 2>&1`;
    # A picture of a bar that died is no picture.
    $seen{alive} = waitpid($pid, 1) == 0 && kill(0, $pid) ? 'yes' : 'no';
    system("$program msg kill >/dev/null 2>&1");
    until_true(3, sub { waitpid($pid, 1) != 0 }) ? delete $mine{$pid} : stop($pid);
    \%seen;
}

my %bad = (again => 0, blood => 0);
my ($pictures, %distinct) = (0);
for my $n (0 .. $#case) {
    my $a = bar('rust', $rust, $n);
    die "case $n: the first bar is not alive: " . slurp("$dir/rust-$n.log") if $a->{alive} ne 'yes';
    die "case $n: the first bar shows nothing: $a->{layout}\n" if $a->{layout} !~ /"modules"/;
    $distinct{$a->{picture}} = 1;
    for (['again', $rust], ['blood', $blood]) {
        my ($who, $program) = @$_;
        my $b = bar($who, $program, $n);
        die "BAD: $who shows nothing in case $n: $b->{layout}\n" if $b->{layout} !~ /"modules"/;
        for my $what (sort keys %$a) {
            next if $a->{$what} eq $b->{$what};
            $bad{$who}++;
            my ($x, $y) = map { my $t = $_; $what =~ /picture/ ? length($t) . ' bytes' : substr($t, 0, 700) } $a->{$what}, $b->{$what};
            if ($what =~ /picture/) { my $d = $a->{$what} ^ $b->{$what}; my $k = () = $d =~ /[^\0]/g; $y .= ", $k differ" }
            print "case $n (@{$case[$n]}[1 .. $#{$case[$n]}]), $who: $what differs\n  $x\n  $y\n", $b->{alive} eq 'yes' ? '' : slurp("$dir/$who-$n.log");
        }
    }
    $pictures += 2;
}
printf "%d cases, %d pictures each (%d unlike the others): %d differences to itself, %d to the second bar\n", scalar @case, $pictures, scalar keys %distinct, @bad{qw(again blood)};
if (!$bad{blood} && @case > 1 && keys %distinct < 2) { print "all pictures are one and the same: proves nothing\n"; exit 75 }
exit($bad{blood} ? 1 : 0);
