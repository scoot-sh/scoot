#!/usr/bin/env bash
# notify-look.sh OUT PROGRAM [SCALE [LOOK [CONFIG]]]: shows scenes of cards by one
# daemon in a headless scoot and keeps a picture of each. LOOK and CONFIG are
# files. Times of day would differ: cards tell their age.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"
OUT=$1 P=$(realpath $2) SC=${3:-1}; mkdir -p $OUT; rm -f $OUT/*.png
W=$(perl -e "print int(1000*$SC)") H=$(perl -e "print int(700*$SC)")
session $W $H 1; ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null; sleep .3
[ -n "${4:-}" ] && cp $4 $XDG_STATE_HOME/scoot/look/notify.toml
[ -n "${5:-}" ] && cp $5 $XDG_CONFIG_HOME/scoot/notify.toml
# An icon theme of our own: a red ring and a blue square.
perl -MCompress::Zlib -MFile::Path=make_path - "$HOME/.local/share/icons" <<'END'
my $root = shift;
sub png { my ($path, $side, $at) = @_;
  my $rows = join '', map { my $y = $_; "\0" . join '', map { pack 'C4', $at->($_, $y, $side) } 0 .. $side - 1 } 0 .. $side - 1;
  my $part = sub { pack('N', length $_[1]) . $_[0] . $_[1] . pack('N', crc32($_[0] . $_[1])) };
  (my $dir = $path) =~ s{/[^/]*$}{}; make_path($dir); open my $f, '>', $path or die; binmode $f;
  print $f "\x89PNG\r\n\x1a\n", $part->('IHDR', pack('NNC5', $side, $side, 8, 6, 0, 0, 0)), $part->('IDAT', compress($rows)), $part->('IEND', '') }
for my $s (32, 48, 128) {
  png("$root/hicolor/${s}x$s/apps/mail-unread.png", $s, sub { my ($x, $y, $n) = @_; my $d = sqrt(($x - $n / 2) ** 2 + ($y - $n / 2) ** 2); (220, 40 + $x, 40 + $y % 200, $d > $n * .3 && $d < $n * .48 ? 255 : 0) });
  png("$root/Adwaita/${s}x$s/apps/org.example.Mail.png", $s, sub { (30, 60, 200, 160) }) }
for (['hicolor', ''], ['Adwaita', "Inherits=hicolor\n"]) { open my $f, '>', "$root/$_->[0]/index.theme" or die;
  print $f "[Icon Theme]\nName=$_->[0]\n$_->[1]Directories=", join(',', map "${_}x$_/apps", 32, 48, 128), "\n", map "\n[${_}x$_/apps]\nSize=$_\nType=Threshold\n", 32, 48, 128 }
END
bus; daemon $P || exit 1
pic() { sleep ${WAIT:-.5}; shot $OUT/$1.png; "$P" msg stack > $OUT/$1.json 2>&1; }
clean() { "$P" msg dismiss --all > /dev/null; sleep .7; }
tell org.example.Mail 0 "" "One <b>&amp;" 'a <b>bold</b> <i>slanted</i> <u>under</u> &lt;x&gt; and a line that is long enough to be broken into several rows of the card, twice or so' '4 default Open del Delete' '2 urgency y 1 desktop-entry s org.example.Mail' 0; pic one
tell chat 0 "" "A second title that is much too long for a single line and has to go on in the next one" "short" '6 default Open a Answer b Mark' '1 urgency y 1' 0; pic two
tell disk 0 "" "Disk is full" "Nothing can be saved" 0 '1 urgency y 2' 0; pic critical
tell more 0 mail-unread "Fourth" "" 0 0 0; tell more 0 "" "Fifth" "body" 0 0 0; pic many
# Over a card, its cross, a button and the pill; what is there now decides where.
at() { "$P" msg stack | jq -r "$1|\"\(.[0]+.[2]/2|floor) \(.[1]+.[3]/2|floor)\""; }
over() { m pointer move $(at "$2") > /dev/null; pic $1; }
over hover-card '.cards[0].global'; over hover-close '.cards[1].close.global'; over hover-pill '.pill.global'; m pointer move 5 690 > /dev/null; pic left; clean
tell org.example.Mail 0 "" "Buttons" 'a <b>bold</b> line' '8 default Open del Delete r Reply m "Mark_as_read"' 0 0
over hover-first '.cards[0].buttons[0].global'; over hover-second '.cards[0].buttons[1].global'; m pointer move 5 690 > /dev/null; clean
tell volume 0 "" "Volume" "" 0 '1 value i 40' 0; pic value; tell job 0 "" "Copying" "3 of 9" '2 stop Stop' '2 value i 33 urgency y 2' 0; pic bar; clean
tell pix 0 "" "With pixels" "and a body" 0 '1 image-data (iiibiiay) 2 2 8 true 8 4 16 255 0 0 255 0 255 0 255 0 0 255 255 255 255 0 128' 0; pic image; clean
cat $XDG_RUNTIME_DIR/notify.log > $OUT/log; leave
