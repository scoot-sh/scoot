#!/usr/bin/env perl
# The config file, compositor against compositor: a Rust scoot and a Blood
# one, both headless, are given the same file and told to reload. Compared
# are whether they take it, which settings they say changed, what they
# refuse, what the program that shows wallpapers was handed (a stand-in that
# writes it down), and then all key bindings and the output.
#
#   compositor-config.pl RUST BLOOD CASES [DAMAGED [SEED]]
#
# CASES holds files, a line of == between them; after a line of "# look:" comes
# the look that is worn. One that begins "# Rust:" says
# what Rust reports wrongly there, and its report is not compared. DAMAGED more are made from
# them by random damage; for those only the answers' kinds, bindings and
# output count, since the two TOML readers word their errors differently.
# RUST given twice is the control.
use strict;
use warnings;
use File::Temp qw(tempdir);
use IO::Socket::UNIX;
use JSON::PP ();
use POSIX ();
use Time::HiRes qw(time sleep);

my ($rust, $blood, $cases, $damaged, $seed) = (@ARGV, 0, 1);
$damaged //= 0; $seed //= 1;
srand $seed;
my $top = tempdir('/tmp/blood-session-config.XXXXXX', CLEANUP => 1);
my $json = JSON::PP->new->canonical->allow_nonref;
my @pids;
END { my $was = $?; kill 'KILL', $_ for @pids; waitpid($_, 0) for @pids; $? = $was }

my @side;
for my $n (0, 1) {
    my $dir = "$top/$n";
    mkdir $dir, 0700; mkdir "$dir/$_" for qw(config config/scoot bin looks);
    for my $name (qw(scootbg other)) {
        open(my $f, '>', "$dir/bin/$name") or die;
        print $f "#!/bin/sh\nprintf '%s\\n' $name \"\$@\" >> $dir/handed\ncase \"\$*\" in *fail*) exit 1;; esac\n"; close $f; chmod 0755, "$dir/bin/$name";
    }
    my $pid = fork // die;
    if (!$pid) {
        open(STDIN, '<', '/dev/null'); open(STDOUT, '>', "$dir/out"); open(STDERR, '>', "$dir/err");
        %ENV = (HOME => $dir, XDG_RUNTIME_DIR => $dir, XDG_CONFIG_HOME => "$dir/config", PATH => "$dir/bin", LANG => 'C.UTF-8');
        exec { ($rust, $blood)[$n] } 'scoot', '--headless', '--width', 640, '--height', 480, '--socket', "$dir/ipc.sock" or POSIX::_exit(127);
    }
    push @pids, $pid;
    my $s;
    for (1 .. 200) { $s = IO::Socket::UNIX->new(Peer => "$dir/ipc.sock") and last; sleep 0.05 }
    push @side, { io => $s // die("no socket"), dir => $dir, pid => $pid };
}

sub ask {
    my ($s, $line) = @_;
    print {$s->{io}} "$line\n"; $s->{io}->flush;
    local $SIG{ALRM} = sub { die "no answer to $line\n" };
    alarm 20;
    my $r = readline($s->{io});
    alarm 0;
    return $r // die "$s->{dir} hung up on $line\n";
}

# What Blood cannot do yet it refuses by name; Rust applies it, or wants a
# restart for it. Both count as having seen the setting.
sub seen {
    my $v = shift;
    my (@did, @not);
    @did = @{ $v->{applied} // [] };
    for my $r (@{ $v->{refused} // [] }) {
        if ($r =~ /^(\S+) \(this scoot cannot/) { push @did, $1 }
        elsif ($r =~ /^((?:xwayland|virtual_input)\.(?:enabled|binds)|gestures\.client_gestures) \(takes effect on restart/) { push @did, $1 }
        elsif ($r =~ /^autostart\.commands \(.*(is not a spawn entry|failed to start)/) { push @not, "autostart $1" }
        else { push @not, $r }
    }
    my %did = map { $_ => 1 } @did;
    push @not, "shadowed @{ $v->{shadowed} // [] }", "invalid @{ $v->{invalid} // [] }";
    return (\%did, join(' | ', @not));
}

my ($n, $wrong, $taken, $shown) = (0, 0, 0, 0);
sub try_one {
    my ($text, $exact) = @_;
    $n++;
    my (@kind, @what, @state);
    ($text, my $look) = split /^# look:\n/m, $text;
    $text //= '';
    for my $s (@side) {
        open(my $f, '>:raw', "$s->{dir}/config/scoot/config.toml") or die; print $f $text; close $f;
        my ($state) = glob "$s->{dir}/scoot-look-*";
        $state // die "$s->{dir} has no state of its own";
        unlink "$state/look";
        next if !defined $look;
        my $worn = "$s->{dir}/looks/$n"; mkdir $worn;
        for (['scoot.toml', $look], ['render.json', qq({"name":"l$n","source_hash":"$n"})]) { open(my $f, '>:raw', "$worn/$_->[0]") or die; print $f $_->[1]; close $f }
        symlink $worn, "$state/look" or die;
    }
    for my $s (@side) {
        # Rust hangs up once it has answered this.
        my $once = { dir => $s->{dir}, io => IO::Socket::UNIX->new(Peer => "$s->{dir}/ipc.sock") // die("no socket") };
        my $v = $json->decode(ask($once, '{"type":"reload_wait_wallpaper"}'));
        push @kind, $v->{type};
        push @what, [seen($v)];
        push @state, join('', map { ask($s, $_) } '{"type":"binds"}', '{"type":"outputs"}');
        my $handed = '';
        if (open(my $f, '<:raw', "$s->{dir}/handed")) { local $/; $handed = <$f> // ''; close $f; unlink "$s->{dir}/handed" }
        s/\Q$s->{dir}\E/DIR/g for $handed, $what[-1][1];
        push @{ $what[-1] }, $handed;
        $s->{said} = $v->{message} // '';
    }
    $taken++ if $kind[0] eq 'reloaded';
    $shown++ if $what[0][2] ne '';
    my @bad;
    push @bad, "$kind[0] against $kind[1]: $side[0]{said} / $side[1]{said}" if $kind[0] ne $kind[1];
    # A setting that takes a restart was never taken by Rust, so it has nothing
    # to say when the file no longer has it.
    for (keys %{ $what[1][0] }) { delete $what[1][0]{$_} if /^(xwayland\.enabled|virtual_input|gestures\.client)/ && !$what[0][0]{$_} }
    $_->[0] = join(' ', sort keys %{ $_->[0] }) for @what;
    if ($exact && $text !~ /^# Rust:/) { for my $i (0, 1) { push @bad, "  $what[0][$i]\n  $what[1][$i]" if $what[0][$i] ne $what[1][$i] } }
    push @bad, "  handed over\n$what[0][2]  against\n$what[1][2]" if $what[0][2] ne $what[1][2];
    if ($json->encode([map { $json->decode($_) } split /\n/, $state[0]]) ne $json->encode([map { $json->decode($_) } split /\n/, $state[1]])) {
        my @l = map { [map { $json->encode($_) } map { my $v = $json->decode($_); (@{ $v->{bindings} // [] }, @{ $v->{skipped} // [] }, @{ $v->{outputs} // [] }) } split /\n/, $_] } @state;
        my $k = 0; $k++ while $k < @{$l[0]} && $k < @{$l[1]} && $l[0][$k] eq $l[1][$k];
        push @bad, "  " . ($l[0][$k] // 'nothing') . "\n  " . ($l[1][$k] // 'nothing');
    }
    return if !@bad;
    $wrong++;
    print "WRONG\n", (map { "    $_\n" } split /\n/, $text), map { "$_\n" } @bad if $wrong <= 25;
}

open(my $f, '<:raw', $cases) or die; local $/; my @cases = split /^==\n/m, <$f>; $/ = "\n";
try_one($_, 1) for @cases;
print "$n files: $taken taken, $shown handed over, $wrong wrong\n";
if ($damaged) {
    ($n, $wrong, $taken) = (0, 0, 0);
    my @lines = map { split /^/m } @cases;
    for (1 .. $damaged) {
        my $text = $cases[rand @cases];
        for (0 .. int rand 3) {
            my $at = int rand(1 + length $text);
            my $how = int rand 6;
            if ($how == 0) { substr($text, $at, 1 + int rand 4) = '' if $at < length $text }
            elsif ($how == 1) { substr($text, $at, 0) = substr("[]{}=\",.#\n '0-_xe\\", int rand 18, 1) }
            elsif ($how == 2) { $text .= $lines[rand @lines] }
            elsif ($how == 3) { my @l = split /^/m, $text; if (@l) { splice @l, int(rand @l), 1; $text = join '', @l } }
            elsif ($how == 4) { my @l = split /^/m, $text; if (@l) { splice @l, int(rand @l), 0, $lines[rand @lines]; $text = join '', @l } }
            else { substr($text, $at, 1) = chr(32 + int rand 95) if $at < length $text }
        }
        # Nobody's commands are run here.
        next if $text =~ /spawn/ && $text =~ /autostart/;
        try_one($text, 0);
    }
    print "$n damaged files (seed $seed): $taken taken, $wrong wrong\n";
}
for my $i (0, 1) { print +('first', 'second')[$i], kill(0, $side[$i]{pid}) ? " is up\n" : " is DEAD\n" }
exit($wrong > 0);
