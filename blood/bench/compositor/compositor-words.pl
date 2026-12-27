#!/usr/bin/env perl
# The control protocol, compositor against compositor: the same lines go to a
# Rust scoot, a Blood one and a second Rust one, each headless with the same
# config and two windows, and every answer is compared. Where the two Rust
# ones differ (a time, a serial) Blood must agree with one of them. A
# subscriber on each hears the whole of it.
#
#   compositor-words.pl [--only REGEX] [--skip REGEX] RUST BLOOD FOOT [CONFIG]
#
# FLAGS holds more options for all three, such as "--outputs 2", and WORDS
# names other lines than compositor-words.txt; compositor-keys.txt goes with
# compositor-keys.toml.
use strict;
use warnings;
use File::Temp qw(tempdir);
use IO::Socket::UNIX;
use JSON::PP ();
use POSIX ();
use Time::HiRes qw(time sleep);

$SIG{PIPE} = 'IGNORE';
my ($only, $skip) = ('.', '^$');
while (@ARGV && $ARGV[0] =~ /^--(only|skip)$/) { shift @ARGV; if ($1 eq 'only') { $only = shift @ARGV } else { $skip = shift @ARGV } }
my ($rust, $blood, $foot, $config) = @ARGV;
my $top = tempdir('/tmp/blood-session-words.XXXXXX', CLEANUP => 1);
chmod 0700, $top;
my $json = JSON::PP->new->canonical->allow_nonref;
my @flags = split ' ', $ENV{FLAGS} // '';
my @pids;
END { my $was = $?; kill 'KILL', $_ for @pids; waitpid($_, 0) for @pids; $? = $was }

sub start {
    my ($dir, $name, @words) = @_;
    my $pid = fork // die;
    if ($pid) { push @pids, $pid; return $pid }
    open(STDIN, '<', '/dev/null'); open(STDOUT, '>', "$dir/$name.out"); open(STDERR, '>', "$dir/$name.err");
    %ENV = (HOME => $dir, XDG_RUNTIME_DIR => $dir, XDG_CONFIG_HOME => "$dir/config", PATH => '/none', LANG => 'C.UTF-8', TERM => 'xterm', FOOT => $foot);
    chdir $dir;
    exec {$words[0]} @words or POSIX::_exit(127);
}

sub join_socket {
    my $dir = shift;
    for (1 .. 200) {
        my $s = IO::Socket::UNIX->new(Peer => "$dir/ipc.sock");
        return $s if $s;
        sleep 0.05;
    }
    open(my $f, '<', "$dir/scoot.err"); local $/; die "no socket in $dir: " . <$f>;
}

# One line out, one line back, or what came instead.
sub ask {
    my ($s, $line, $wait) = @_;
    # Rust ends a connection that waited; those get one of their own.
    $s = { io => join_socket($s->{dir}), have => '' } if $line =~ /wait_|look_apply|"subscribe"/;
    print {$s->{io}} "$line\n"; $s->{io}->flush;
    return hear($s, $wait // 10);
}

sub hear {
    my ($s, $wait) = @_;
    my $until = time + $wait;
    my $end;
    while (($end = index $s->{have}, "\n") < 0) {
        my $left = $until - time; return '(nothing)' if $left <= 0;
        my $r = ''; vec($r, fileno($s->{io}), 1) = 1;
        next unless select($r, undef, undef, $left);
        my $n = sysread($s->{io}, $s->{have}, 65536, length $s->{have});
        return defined $n ? '(closed)' : "(closed: $!)" if !$n;
    }
    my $line = substr($s->{have}, 0, $end);
    substr($s->{have}, 0, $end + 1) = '';
    return $line;
}

# What may differ from run to run is taken out.
sub plain {
    my $text = shift;
    my $v = eval { $json->decode($text) } or return $text;
    if (ref $v eq 'HASH') {
        delete $v->{version} if ($v->{type} // '') eq 'version';
        $v->{waited_ms} = 'N' if exists $v->{waited_ms};
        $v->{png} = length($v->{png}) > 100 ? 'PNG' : 'short' if exists $v->{png};
        $_->{pid} = $_->{pid} ? 'PID' : 'none' for @{ $v->{windows} // [] };
        $v->{state_dir} = 'DIR' if exists $v->{state_dir};
    }
    return $json->encode($v);
}

sub log_of { my $all = ''; for my $x ('out', 'err') { open(my $f, '<', "$_[0]{dir}/scoot.$x") or next; local $/; $all .= <$f> // '' } return substr($all, 0, 9000) }

# Where two lists of windows differ.
sub apart {
    my @w = map { (eval { $json->decode($_) } // {})->{windows} // [] } @_;
    return "@{[ scalar @{$w[0]} ]} against @{[ scalar @{$w[1]} ]} windows" if @{$w[0]} != @{$w[1]};
    my @found;
    for my $i (0 .. $#{$w[0]}) { for my $k (sort keys %{$w[0][$i]}) {
        my ($x, $y) = map { $json->encode($_->[$i]{$k}) } @w;
        push @found, "$i.$k $x $y" if $x ne $y;
    } }
    return @found;
}

my @side;
for my $n (0 .. 2) {
    my $program = ($rust, $blood, $rust)[$n];
    my $dir = "$top/" . ('rust', 'blood', 'again')[$n];
    mkdir $dir, 0700; mkdir "$dir/config"; mkdir "$dir/config/$_" for 'scoot', 'foot';
    open(my $f, '>', "$dir/config/foot/foot.ini"); print $f "font=DejaVu Sans Mono:size=11\n"; close $f;
    open($f, '>', "$dir/config/scoot/config.toml");
    if ($config) { open(my $g, '<', $config) or die; print $f $_ while <$g> }
    close $f;
    start($dir, 'scoot', $program, '--headless', '--width', 1280, '--height', 800, '--socket', "$dir/ipc.sock", @flags);
    push @side, { io => join_socket($dir), have => '', dir => $dir };
}
sub all { my $line = shift; return map { ask($_, $line, @_) } @side }

# Two windows, one after the other, so their ids agree.
for my $want (1, 2) {
    for my $s (@side) { ask($s, $json->encode({ type => 'action', action => 'spawn', command => [$foot, '-a', "foot$want", '-T', "w$want"] })) }
    for my $s (@side) {
        for (1 .. 200) {
            my $said = ask($s, '{"type":"windows"}');
            last if @{ (eval { $json->decode($said) } // do { sleep 0.2; my $gone = join ',', map { my $p = $_; (waitpid($p, POSIX::WNOHANG()) > 0 ? "$p ended $?" : "$p up") } @pids; die "$s->{dir} says $said ($gone): " . log_of($s) })->{windows} // [] } == $want;
            sleep 0.05;
        }
    }
    ask($_, '{"type":"wait_idle","quiet_ms":200,"timeout_ms":5000}') for @side;
}
my @ears = map { { io => join_socket($_->{dir}), have => '' } } @side;
my $all = '{"type":"subscribe","events":["output","keyboard","workspace","lock","look","global_shortcut","columns","switcher","accessibility","toast"]}';
print {$_->{io}} "$all\n" for @ears;

my ($lines, $wrong, $moving) = (0, 0, 0);
my (%gap, @ours);
open(my $list, '<', $ENV{WORDS} // $0 =~ s/\.pl$/.txt/r) or die;
while (my $line = <$list>) {
    chomp $line;
    next if $line =~ /^#|^$/ || $line !~ /$only/ || $line =~ /$skip/;
    $lines++;
    my @got = map { plain($_) } all($line);
    ask($_, '{"type":"wait_idle","quiet_ms":30,"timeout_ms":3000}') for @side;
    # The state after it counts too.
    my @after = map { plain($_) } all('{"type":"windows"}');
    $moving++ if $got[0] ne $got[2] || $after[0] ne $after[2];
    next if ($got[1] eq $got[0] || $got[1] eq $got[2]) && ($after[1] eq $after[0] || $after[1] eq $after[2]);
    $wrong++;
    print "WRONG $line\n";
    print "   rust: ", substr($got[0], 0, 500), "\n  blood: ", substr($got[1], 0, 500), "\n" if $got[0] ne $got[1];
    print "  after, rust and blood: ", join('; ', apart(@after[0, 1])), "\n" if $after[0] ne $after[1];
}
sleep 0.3;
my @heard = map { my ($s, @l) = $_; while ((my $l = hear($s, 0.2)) !~ /^\(/) { push @l, plain($l) } \@l } @ears;
my $same = sub { my ($x, $y) = @_; join("\n", @{ $heard[$x] }) eq join("\n", @{ $heard[$y] }) };
print "events: rust ", scalar @{ $heard[0] }, ", blood ", scalar @{ $heard[1] }, ", rust again ", scalar @{ $heard[2] }, ": ", ($same->(0, 1) ? 'the same' : 'DIFFERENT'), $same->(0, 2) ? '' : ' (and Rust differs from itself)', "\n";
if (!$same->(0, 1)) {
    my $i = 0;
    $i++ while $i < @{ $heard[0] } && $i < @{ $heard[1] } && $heard[0][$i] eq $heard[1][$i];
    print "  first difference at $i:\n", map { "    $_->[0]: " . join("\n           ", map { substr($_ // '', 0, 260) } @{ $heard[$_->[1]] }[$i .. $i + 3]) . "\n" } ['rust', 0], ['blood', 1];
}
print "$lines lines: $wrong wrong, $moving where Rust differs from itself\n";
for my $n (0, 1) { my $e = "$side[$n]{dir}/scoot.err"; print $n ? 'blood' : 'rust', " is ", (kill(0, $pids[$n]) ? "up" : "GONE"), "\n" }
if ($ENV{LOGS}) { print "--- ", ('rust', 'blood')[$_], "\n", log_of($side[$_]), "\n" for 0, 1 }
# What the subscribers heard counts too, unless Rust's two heard different things; so does who died.
my $bad = $wrong || (!$same->(0, 1) && $same->(0, 2)) || !kill(0, $pids[1]);
if (!$bad && (!$lines || !grep(/"type"/, @{ $heard[0] }) || !kill(0, $pids[0]))) { print "nothing was asked or heard: proves nothing\n"; exit 75 }
exit($bad ? 1 : 0);
