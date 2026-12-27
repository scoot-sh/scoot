#!/usr/bin/env perl
# greet-storm.pl SEED DIR: a machine where everything the login screen reads may
# be broken: people, limits, sessions, the last choice, settings, the look,
# pictures, and what greetd says. DIR is what `begin` of greet-scenes.sh made.
use strict; use warnings; my ($seed, $t) = @ARGV; srand($seed);
sub put { my ($p, $d) = @_; $p = "$t/$p"; (my $f = $p) =~ s,/[^/]*$,,; system('mkdir', '-p', $f); unlink $p; my $k = int rand 60;
  if ($k == 0) { mkdir $p } elsif ($k == 1) { system('mkfifo', $p) } elsif ($k == 2) { symlink('nowhere', $p) } elsif ($k == 3) { symlink('/dev/zero', $p) } elsif ($k == 4) { return }
  else { open(my $o, '>', $p) or return; print $o $d; close $o; chmod 0, $p if $k == 5 } }
my @odd = ("\0", "\xff", "\xc3", "\n", "\r", "\t", " ", ":", ",", '"', "'", "\\", "[", "]", "{", "}", "=", "#", "-", "9" x 25, "x" x 5000, "\xe2\x80\xae", "\x1b[2J", "%", "nan", "-1", "1e999");
sub harm { my $d = shift; return $d if rand() < .35; return '' if rand() < .05; for (0 .. rand 4) { my $at = int rand(1 + length $d); substr($d, $at, int rand 9) = rand() < .5 ? $odd[rand @odd] : '' } $d = substr($d, 0, rand length $d) if rand() < .1; $d }
put('root/etc/passwd', harm(join '', "root:x:0:0::/root:/bin/sh\n", map { "u$_:x:" . (1000 + $_) . ":1:" . ("User $_", "", "\xc3\x89t\xc3\xa9 $_", "N" x 300)[rand 4] . ",,:/home/u$_:/bin/sh\n" } 1 .. (0, 1, 3, 40, 400)[rand 5]));
put('root/etc/login.defs', harm("UID_MIN 1000\nUID_MAX 60000\n")) if rand() < .5;
put('root/var/lib/scootgreet/state', harm("last-user u1\nlast-session scoot\nsession u1 scoot\n")) if rand() < .7;
sub picture { my $f = "$t/seed.$_[0]"; system('magick', '-size', '40x30', 'gradient:#40d080-#602030', ($_[0] eq 'png' ? 'PNG24:' : '') . $f); local $/; open(my $i, '<:raw', $f) or die; <$i> }
my ($png, $jpg) = (picture('png'), picture('jpg'));
put("root/var/lib/AccountsService/icons/u$_", harm(rand() < .5 ? $png : $jpg)) for 1 .. 3;
put("data/wayland-sessions/s$_.desktop", harm("[Desktop Entry]\nName=Session $_\nExec=start-$_\nDesktopNames=S$_;\n")) for 1 .. (0, 1, 5, 60)[rand 4];
put('wall.img', harm(rand() < .5 ? $png : $jpg));
my $font = `grep font-file $t/etc/greet.toml`;
my @set = ('text-scale = 1.5', 'text-scale = nan', 'high-contrast = true', 'user-list = false', 'output = "headless-2"', 'session = "s1"', 'fallback-session = "x"', 'accent = "#ff0000"', 'accent = 7', 'radius = 1e9', 'startup-timeout = 3', 'clock-format = "%Q%"');
my $toml = join("\n", (rand() < .8 ? $font : 'font-file = "/dev/null"'), (grep { rand() < .2 } @set), "[wallpaper]", "image = \"$t/wall.img\"", '[power]', 'suspend-command = ["/bin/none"]', '[screen-reader]', 'command = ["/bin/none"]', '');
put('etc/greet.toml', harm($toml)); put('etc/look/greet.toml', harm("accent = \"#00ff00\"\n")) if rand() < .5;
# What PAM and greetd say. An escape of JSON begins with $u.
my $u = chr(92) . 'u'; my $type = 'auth_message';
my @say = ("secret\tPassword:\thush-1", "visible\tCode @{[$u]}202e@{[$u]}0007:\t1", "info\t" . "long words " x 90, "error\tno\\nno", "deny", "break\todd", "hang", "raw\tlong", "raw\tnull", "raw\t{\"type\":\"success\"}", "raw\t{\"type\":\"$type\",\"auth_message_type\":\"secret\"}", "raw\t" . "[" x 900, "pause\t300", "hold");
open(my $o, '>', "$t/pam"); print $o "$say[rand() < .5 ? 0 : rand @say]\n" for 0 .. rand 4; print $o "try\n$say[rand @say]\n" for 0 .. rand 3; print $o "on\tstart\t" . ('hang', 'long', '{}')[rand 3] . "\n" if rand() < .3; print $o "on\tcancel\t" . ('hang', 'long', 'null')[rand 3] . "\n" if rand() < .2; close $o;
# What a person does.
open($o, '>', "$t/deeds"); for (1 .. 45) { my $r = rand;
  print $o $r < .3 ? 'key ' . (qw(Return Tab shift+Tab Escape Down Up End Home Left Right BackSpace Delete ctrl+a ctrl+u space Page_Down super+alt+s Caps_Lock))[rand 18]
    : $r < .5 ? 'type ' . ('hush-1', 'u1', 'x' x 200, 'abc')[rand 4] : $r < .75 ? 'pointer click ' . int(rand 1280) . ' ' . int(rand 800) : $r < .8 ? 'pointer scroll 0 ' . (int(rand 90) - 45)
    : $r < .9 ? 'output-power ' . (1, 2, 'all')[rand 3] . ' ' . (qw(on off))[rand 2] : $r < .95 ? 'output-scale ' . (1, 2)[rand 2] . ' ' . (1, 1.25, 1.5, 2, 3)[rand 5] : "restart", "\n" } close $o;
