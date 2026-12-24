#!/usr/bin/env bash
# icons.sh DIR: every kind of icon in both bars: paths with and without a
# viewbox, arcs, pictures of many sizes and depths, at two scales; and what
# each says of settings it refuses.
set -u
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
FONT=${FONT:-/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf}
RUST=${RUST:-~/bar-rust-target/release/scootbar}; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml; P=$XDG_RUNTIME_DIR
magick -size 64x64 radial-gradient:red-blue $P/round.png
magick -size 200x90 gradient:'#00ff0080-#ffff00ff' $P/wide.png
magick -size 9x31 gradient:tomato-steelblue $P/tall.png
magick -size 300x300 radial-gradient:pink-navy -colors 12 PNG8:$P/palette.png
magick -size 40x40 gradient: -depth 16 $P/gray16.png
magick -size 48x48 xc:none -fill '#ff8800a0' -draw 'circle 24,24 24,3' $P/clear.png
printf 'not a picture' > $P/text.png; : > $P/empty.png; head -c 300 $P/round.png > $P/cut.png; magick -size 1025x2 xc:red $P/big.png
$S --headless --width 700 --height 160 --socket $P/ipc.sock > $P/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $P | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$P/ipc.sock
HEART='M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z'
GEAR='M12 1a11 11 0 1 0 0 22 11 11 0 0 0 0-22zm0 5a6 6 0 1 1 0 12A6 6 0 0 1 12 6z'
PILL='M 5,0 h 30 a 5,5 45 0 1 5 5 v 10 a 5 5 0 0 1 -5 5 h -30 a 9 3 20 1 1 0 -20 z'
case_of() { case $1 in
  paths) printf 'left = ["a", "b", "c"]\nright = ["d", "clock"]\n[button.a]\nicon-path = "%s"\ntext = "a"\n[button.b]\nicon-path = "%s"\n[button.c]\nicon-path = "%s"\nicon-viewbox = "-1 -1 42 22"\n[button.d]\nicon-path = "%s"\nicon-viewbox = "6,6,12,30"\ntext = "d"\n[clock]\nformat = "x9"\nicon-path = "%s"\n' "$HEART" "$GEAR" "$PILL" "$HEART" "$GEAR" ;;
  pictures) printf 'left = ["a", "b", "c"]\nright = ["d", "e", "clock"]\n[bar]\nopacity = 0.7\nheight = 40\nfont-size = 22\n[button.a]\nicon-image = "%s/round.png"\ntext = "a"\n[button.b]\nicon-image = "%s/wide.png"\n[button.c]\nicon-image = "%s/tall.png"\n[button.d]\nicon-image = "%s/palette.png"\n[button.e]\nicon-image = "%s/clear.png"\n[clock]\nformat = "y"\nicon-image = "%s/gray16.png"\n' $P $P $P $P $P $P ;;
  glyph) printf 'center = ["clock"]\n[clock]\nformat = "z %%%%"\nicon = "☺"\n' ;;
  esac; }
for scale in 1 1.5; do $S msg output-scale 1 $scale > /dev/null; sleep .4; for case in paths pictures glyph; do for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); case_of $case > $C
  $B daemon --font $FONT > $DIR/$bar-$case-$scale.log 2>&1 & BP=$!; sleep .8
  $S msg screenshot --no-cursor --out $DIR/$bar-$case-$scale.png > /dev/null 2>&1; $B msg layout > $DIR/$bar-$case-$scale.said; $B msg kill > /dev/null; wait $BP
done; done; done
kill $SP
for bar in rust blood again; do B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); while IFS= read -r line; do
  printf '%b\n' "$line" > $C; echo "- $line" >> $DIR/$bar-refused.said; $B daemon --check >> $DIR/$bar-refused.said 2>&1 < /dev/null; echo $? >> $DIR/$bar-refused.said; done <<EOF
[clock]\nicon = "x"\nicon-path = "M0 0H4V4z"
[clock]\nicon-path = "M0 0H4V4z"\nicon-image = "/a.png"
[volume]\nicon-viewbox = "0 0 4 4"
[volume]\nicon-viewbox = "0 0 4 4"\nicon = "x"
[battery]\nicon-viewbox = "0 0 4 4"\nicon-image = "$P/round.png"
[network]\nicon-viewbox = "0 0 4"\nicon-path = "M0 0H4V4z"
[media]\nicon-viewbox = "0 0 0 4"\nicon-path = "M0 0H4V4z"
[bluetooth]\nicon-path = "M0 0H4V4zX"
[window-title]\nicon-path = "M0 0A1 1 0 2 1 4 4"
[brightness]\nicon = "x"\nicon-image = "$P/round.png"
[power]\nicon-image = "round.png"
[button.a]\nicon-image = "$P/none.png"
[push.a]\nicon-image = "$P/empty.png"
[exec.a]\ncommand = ["x"]\nicon-image = "$P"
[button.a]\nicon-image = "$P/big.png"
[button.a]\nicon-image = "$P/text.png"
[button.a]\nicon-image = "$P/cut.png"
[network]\nicon-vpn = "x"\nicon-vpn-path = "M0 0H4V4z"
[bell.a]\nicon-path = "M0 0H4V4z"
EOF
done
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); r=$(magick $f $o -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'); [ "$r" = 0 ] || { bad=$((bad+1)); m=$(magick $f $o -compose difference -composite -format '%[fx:maxima*255]' info:); echo "$with: ${f#rust-}: $r pixels differ, by up to $m"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-300 | head -60; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done
rm -rf $P $XDG_CONFIG_HOME
