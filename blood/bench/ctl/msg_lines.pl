# Command lines for `msg`: right ones, and right ones spoiled.
use strict;
use warnings;

my @bind = (
    ['super+q', 'close', 'default', 0, 0], ['super+é', 'focus-column left', 'config', 1, 1], ['super+a', 'focus-window up', 'default', 0, 0],
    ['super+a', 'focus-window down', 'default', 0, 0], ['ctrl+alt+shift+super+XF86AudioRaiseVolume', 'change-vt 3', 'session', 0, 1],
    ['super+m', 'toggle-maximize', 'config (unbinds default: x)', 0, 0], ['b', 'move-column left', 'd', 0, 0], ['c', ' set-floating 1 on', '', 0, 0], ['d', '', '', 0, 0],
);
my $binds = join ',', map { sprintf '{"combo":"%s","action":"%s","source":"%s","repeat":%s,"allow_when_locked":%s}', @$_[0 .. 2], map { $_ ? 'true' : 'false' } @$_[3, 4] } @bind;

sub canned {
    return map { "$_\n" } (
        '{"type":"ok"}', '{"type":"ok","locked":true}', '{"type":"error","message":"no such output"}', '{"type":"error","message":""}',
        '{"type":"warning","message":"typed 3 of 5"}', '{"type":"version","version":"0.9.0","protocol":18}',
        '{"type":"outputs","outputs":[]}', '{"type":"idle","waited_ms":213}',
        '{"type":"screenshot","width":2,"height":1,"png":"iVBORw0KGgoAAAANSUhEUg=="}', '{"type":"screenshot","width":0,"height":0,"png":""}',
        '{"type":"binds","bindings":[],"skipped":[]}',
        qq({"type":"binds","bindings":[$binds],"skipped":[{"bind":"Super+H","value":"close","reason":"z"},{"bind":"A","value":"1","reason":""}]}),
        qq({"type":"binds","bindings":[$binds],"skipped":[]}),
    );
}

my @number = ('0', '1', '7', '18446744073709551615', '18446744073709551616', '4294967295', '4294967296', '2147483647', '2147483648', '-2147483648', '-2147483649', '-1', '+5', '-0', '+', '-', '', ' 1', '1 ', '1_0', '0x10', '1.0', '٣');
my @real = (@number, '1.5', '.5', '5.', '.', '-.5', '1e3', '1E-3', '1e', 'e1', '1e400', '-1e400', '1e-400', 'inf', '-Infinity', 'NaN', '+nan', 'infin', '1.2.3', '0.1', '123456789012345678', '1,5', '1e+2', '--1', '+-1');
my @text = ('foot', 'a b', '', 'é€', '--json', '--help', '-x', "two\nlines", '"q"', '\\', '$HOME', 'org.obs', 'reset', "\x01");
my @combo = ('Return', 'ctrl+shift+t', 'super+', '+', 'hyper+a', 'CTRL + x', 'reset', '', 'a+b', 'meta+é');
my @state = ('on', 'off', 'On', 'yes', '');
my @button = ('left', 'right', 'middle', 'back', 'forward', 'Left', 'lef');
my @event = ('output', 'keyboard', 'workspace', 'lock', 'look', 'global-shortcut', 'global_shortcut', 'columns', 'switcher', 'accessibility', 'toast', 'outptu', 'global-shortcuts', 'zzzzzz', '');

my %action = (
    (map { $_ => [[qw(left right)]] } qw(focus-column move-column consume-or-expel)),
    (map { $_ => [[qw(up down)]] } qw(focus-window move-window focus-workspace move-window-to-workspace)),
    (map { $_ => [\@number] } qw(focus-window-id focus-recent move-window-to-workspace-index focus-output move-window-to-output focus-output-index move-window-to-output-index set-column-width scroll-view-to-column)),
    (map { $_ => [] } qw(focus-output-left focus-output-right move-window-to-output-left move-window-to-output-right cycle-column-width toggle-fullscreen toggle-maximize toggle-floating toggle-floating-focus close show-keymap lock quit)),
    (map { $_ => [\@number, \@state] } qw(set-fullscreen set-maximized set-floating)),
    'switcher' => [[qw(next prev commit commit cancel close)], \@number],
    'focus-workspace-index' => [\@number, ['--output', '--output', '--outptu', 'x'], \@number],
    'move-floating' => [\@number, \@number, \@number],
    'resize-floating' => [\@number, \@number, \@number],
    'spawn' => [\@text, \@text, \@text],
);
my %verb = (
    (map { $_ => [] } qw(version outputs windows keyboard locked switcher)),
    (map { $_ => [['--json', '--json', '--jsn', 'x']] } qw(binds looks shortcuts)),
    'reload' => [['--look', '--wait-wallpaper', '--json', '--wait'], ['--json', '--look', '--wait-wallpaper']],
    'lock' => [['--wait', '--wait', '--wait', '--wiat', '']],
    'output-power' => [[@number, 'all', 'all', 'All'], \@state],
    'output-scale' => [[@number, 'DP-1', 'HDMI-A-1'], [@real, 'reset']],
    'screenshot' => [['--output', '--no-cursor', '--out', '--outpt'], ['0', '1', 'SHOT', 'SHOT', '--no-cursor', '/none/x', ''], ['--out', '--no-cursor'], ['SHOT']],
    'toast' => [['clipboard', 'volume', '--muted', ''], ['--value', '--max', 'words', '--mutd', '--'], \@number, ['--max', 'more', '--muted'], \@number],
    'key' => [\@combo],
    'type' => [\@text, \@text, \@text],
    'wait-idle' => [['--quiet-ms', '--timeout-ms', '--quiet'], \@number, ['--quiet-ms', '--timeout-ms'], \@number],
    'subscribe' => [\@event, \@event, \@event],
    'look-apply' => [['linen', 'afterglow', 'A', 'a/b', '..', '', 'a' x 32, 'a' x 33, 'a-1'], ['--json', '--jso']],
    'shortcut-register' => [\@text, \@text, ['--trigger', '--description', '--json', '--triger'], \@text, ['--description', '--json'], \@text],
    'shortcut-unregister' => [\@text, \@text],
    'shortcut-bind' => [\@text, \@text, \@combo],
);
my @verbs = sort keys %verb;
my @actions = sort keys %action;
my @topics = ('requests', 'actions', 'exit-codes', 'environment', '--json', 'request', 'verison', 'screenshot', 'zzz', '');

sub typo {
    my $w = shift;
    my $at = int rand(length($w) + 1);
    my $how = int rand 4;
    return substr($w, 0, $at) . pick('a' .. 'z', '-') . substr($w, $at) if $how == 0 || length $w < 2;
    $at = int rand length $w;
    return substr($w, 0, $at) . substr($w, $at + 1) if $how == 1;
    return substr($w, 0, $at) . pick('a' .. 'z') . substr($w, $at + 1) if $how == 2;
    return $w . $w;
}

# Rust's own start-up dies of an argument that is not UTF-8 (RUST-BUGS.md).
sub whole { my $w = shift; return utf8::decode(my $copy = $w) ? $w : 'x' }

sub words {
    my ($n, $dir) = @_;
    return ('msg') if $n == 1;
    # Every page and every verb and action by itself, first.
    my @plain = ((map { [$_] } '--help', '-h', 'help', '--version', '', @verbs), (map { ['help', $_] } @topics, @verbs), ['--help', '--json'], ['-h', 'x', 'y'], (map { ['action', $_] } @actions, ''), ['action'], ['pointer']);
    return ('msg', @{$plain[$n - 2]}) if $n - 2 < @plain;
    my @w;
    my $shape;
    my $kind = rand;
    if ($kind < 0.35) {
        my $a = pick(@actions);
        @w = ('action', $a);
        $shape = $action{$a};
    } elsif ($kind < 0.5) {
        my $p = pick(qw(move click button scroll));
        @w = ('pointer', $p);
        $shape = $p eq 'button' ? [\@button, ['press', 'release', 'release', 'up']] : [\@real, \@real, \@button];
    } else {
        my $v = pick(@verbs);
        @w = ($v);
        $shape = $verb{$v};
    }
    for my $s (@$shape) {
        last if rand() < 0.08;
        push @w, pick(@$s);
    }
    push @w, pick(@text, @number) if rand() < 0.05;
    if (rand() < 0.12) { my $i = int rand @w; $w[$i] = typo($w[$i]) }
    if (rand() < 0.03 && @w > 1) { my $i = int rand @w; splice @w, $i, 1 }
    return ('msg', map { $_ eq 'SHOT' ? "$dir/shot" : whole($_) } @w);
}

1;
