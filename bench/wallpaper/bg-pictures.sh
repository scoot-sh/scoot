#!/usr/bin/env bash
# Makes picture files of every kind scootbg reads, whole and damaged, and
# compares what the Rust scootbg and the Blood one see in them: check-image's
# words and sample-image's pixels, which are the decoder's own up to 1024 a side.
# Usage: bg-pictures.sh RUST BLOOD [DAMAGED_PER_FILE] [MORE_FILES...]
set -u
rust=$1 blood=$2 damaged=${3:-6}; shift 3
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$rust" "$blood"
work=$(mktemp -d /tmp/blood-bg-pics.XXXXXX); trap 'rm -rf "$work"' EXIT
p=$work/p; mkdir "$p"; cd "$p" || exit 1
m() { magick "$@" || echo "magick failed: $*"; }
m -seed 7 -size 301x203 plasma:tomato-steelblue -attenuate 0.4 +noise Gaussian -strip rgb.png
m rgb.png -colorspace Gray gray.png
m rgb.png -depth 16 deep.png
m rgb.png \( -size 301x203 gradient:black-white \) -alpha off -compose CopyOpacity -composite rgba.png
m rgba.png -colorspace Gray graya.png
m rgba.png -depth 16 deepa.png
m rgb.png -colors 200 PNG8:pal.png
m rgb.png -colors 11 PNG8:pal4.png
m rgb.png -colors 2 PNG8:pal1.png
m rgba.png -colors 60 PNG8:pala.png
m rgb.png -monochrome bit.png
m rgb.png -interlace PNG laced.png
m rgba.png -interlace PNG lacea.png
m rgb.png -define png:tRNS=yes -transparent-color white trns.png 2>/dev/null
m -seed 20 -size 1x1 xc:red one.png; m -size 1x700 gradient:red-blue thin.png; m -seed 9 -size 1023x3 plasma:red-blue wide.png
for s in 4:4:4 4:2:2 4:2:0 4:4:0 4:1:1; do for q in 40 92; do
    m rgb.png -sampling-factor $s -quality $q jpg-${s//:/}-$q.jpg
    m rgb.png -sampling-factor $s -quality $q -interlace JPEG prog-${s//:/}-$q.jpg
done; done
m gray.png gray.jpg; m rgb.png -colorspace CMYK cmyk.jpg; m rgb.png -define jpeg:restart-interval=4 restart.jpg
for i in 1 2 3 4 5 6 7 8; do
    # A block that says how the picture lies, put behind the first mark.
    perl -e 'my ($i, $in, $out) = @ARGV; open F, "<", $in; binmode F; local $/; my $d = <F>;
        my $t = $i % 2 ? "II*\0" . pack("V v v v V v v V", 8, 1, 0x112, 3, 1, $i, 0, 0) : "MM\0*" . pack("N n n n N n n N", 8, 1, 0x112, 3, 1, $i, 0, 0);
        my $e = "Exif\0\0" . $t; open O, ">", $out; binmode O; print O substr($d, 0, 2), "\xff\xe1", pack("n", 2 + length $e), $e, substr($d, 2);' $i jpg-420-92.jpg lie$i.jpg
done
m rgb.png -quality 80 lossy.webp; m rgb.png -quality 20 low.webp; m rgb.png -define webp:lossless=true whole.webp
m rgba.png -quality 80 lossya.webp; m rgba.png -define webp:lossless=true wholea.webp; m pal4.png -define webp:lossless=true palette.webp
m rgb.png still.gif; m rgba.png seethrough.gif; m rgb.png -interlace GIF laced.gif
m -seed 21 -delay 10 -size 90x70 xc:red \( -size 30x20 xc:blue -repage 90x70+40+30 \) xc:none \( -size 90x70 plasma: \) moving.gif
m -size 90x70 canvas:none \( -size 30x20 xc:blue -repage 90x70+40+30 \) -delete 0 offset.gif
m -seed 22 -delay 10 -size 90x70 plasma:red-blue plasma:green-yellow moving.webp
i=0; for f in "$@"; do i=$((i + 1)); cp "$f" "more$i-$(basename "$f")"; done
whole=$(ls)
if [ "$damaged" -gt 0 ]; then for f in $whole; do
    perl -e 'my ($f, $n) = @ARGV; srand(length $f); open F, "<", $f; binmode F; local $/; my $d = <F>;
        for my $i (1 .. $n) { my $e = $d; if ($i % 3 == 0) { $e = substr($e, 0, int rand length $e) } else { substr($e, int(rand() ** 2 * length $e), 1) = chr int rand 256 for 1 .. $i }
            my ($a, $b) = $f =~ /^(.*)\.(\w+)$/; open O, ">", "$a-bad$i.$b"; binmode O; print O $e }' "$f" "$damaged"
done; fi
[ "$("$rust" sample-image --max 1024 rgb.png | wc -c)" -gt 100000 ] || { echo "Rust's shows no pixels of a whole picture: proves nothing"; exit 75; }
same=0 words=0 pixels=0 lenient=0 wrong=0
# The standard leaves a decoder of JPEG some room in rounding, and none of the others.
ROOM=5
# near A B ROOM: says how two pictures differ; fails if it is by more than ROOM, or in size.
near() {
    perl -e 'local $/; my $room = pop @ARGV; my @d = map { open my $f, "<", $_; binmode $f; <$f> } @ARGV; my ($n, $m, $s) = (0, 0, 0);
        for my $i (0 .. length($d[0]) - 1) { my $x = abs(ord(substr $d[0], $i, 1) - ord(substr $d[1], $i, 1)); next unless $x; $n++; $s += $x; $m = $x if $x > $m }
        printf "%.2f%% of bytes, by %d at most, %.3f on average", 100 * $n / (length($d[0]) || 1), $m, $n ? $s / $n : 0; exit($m > $room || !length $d[0] || length $d[0] != length $d[1])' "$@"
}
# A damaged JPEG holds numbers that no encoder writes, and there Rust's decoder is not the measure: it
# was up to 255 off where Blood's had each byte of libjpeg's. So one of the two has to be near.
damaged_near() { near "$work/a" "$work/b" $((2 * ROOM)) > /dev/null || { magick "$1" -auto-orient -colorspace sRGB -depth 8 ppm:- > "$work/c" 2> /dev/null; near "$work/c" "$work/b" $ROOM > /dev/null; }; }
for f in *; do
    timeout 20 "$rust" check-image "$f" >"$work/a" 2>"$work/ae"; ac=$?; timeout 20 "$blood" check-image "$f" >"$work/b" 2>"$work/be"; bc=$?
    if [ $bc -gt 1 ]; then wrong=$((wrong + 1)); echo "CRASH $f: status $bc $(head -c 300 "$work/be")"; fi
    if [ $ac != $bc ]; then lenient=$((lenient + 1)); case $f in *-bad?.jpg | *-bad?.webp) ;; *) wrong=$((wrong + 1)) ;; esac; [ $lenient -le "${SHOW:-12}" ] && echo "VERDICT $f: $ac $(head -c 150 "$work/ae") / $bc $(head -c 150 "$work/be")"; continue; fi
    # A decoder's own reason, after the last colon, may be worded its own way.
    if ! cmp -s "$work/a" "$work/b" || [ "$(sed 's/corrupt?): .*//' "$work/ae")" != "$(sed 's/corrupt?): .*//' "$work/be")" ]; then words=$((words + 1)); echo "WORDS $f: $(cat "$work/a" "$work/ae") / $(cat "$work/b" "$work/be")"; continue; fi
    if [ $ac != 0 ]; then same=$((same + 1)); continue; fi
    bad=0
    for max in 1024 256 37; do
        "$rust" sample-image --max $max "$f" >"$work/a"; "$blood" sample-image --max $max "$f" >"$work/b"
        cmp -s "$work/a" "$work/b" && continue
        [ $bad = 2 ] || bad=1
        off=$(near "$work/a" "$work/b" $ROOM); far=$?
        [ $max = 1024 ] && echo "PIXELS $f: $off"
        # The smaller ones are made of these same pixels.
        case $far:$f in 0:*) ;; *-bad?.jpg) if [ $max = 1024 ] && damaged_near "$f"; then break; else bad=2; fi ;; *) bad=2 ;; esac
        case $f in *.jpg) ;; *) bad=2 ;; esac
    done
    [ $bad != 2 ] || { wrong=$((wrong + 1)); echo "WRONG $f"; }
    if [ $bad = 0 ]; then same=$((same + 1)); else pixels=$((pixels + 1)); fi
done
echo "$same same, $pixels with other pixels, $lenient judged otherwise, $words worded otherwise"
# Which words each finds for a file that is no picture is its own, and what of a damaged JPEG or WebP it still shows.
[ "$same" -gt 0 ] || { echo "none was read the same: proves nothing"; exit 75; }
echo "$wrong wrong"; [ "$wrong" = 0 ]
