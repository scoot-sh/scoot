#!/usr/bin/env bash
# windows.sh DIR: both bars with the minimap, the window title and the
# brightness, over real windows: one, several with a stack, a crowd, none.
# Run it as `unshare -rm`: it puts a made-up backlight over /sys/class.
set -u
DIR=$1; mkdir -p $DIR; rm -f $DIR/*
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
RUST=${RUST:-~/bar-rust-target/release/scootbar-eight}; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot
SYS=$(mktemp -d /tmp/ab-sys.XXXX); mkdir -p $SYS/backlight/panel $SYS/power_supply; L=$SYS/backlight/panel
echo 509 > $L/max_brightness; mount --bind $SYS /sys/class || exit 1
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
$S --headless --width 1280 --height 400 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
FEET=; open() { foot -a "$1" -T "$2" -o tweak.render-timer=none sleep 1000 > /dev/null 2>&1 & FEET="$FEET $!"; sleep .5; }
act() { $S msg action "$@" > /dev/null 2>&1; sleep .25; }
config() { case $1 in
  plain) printf 'left = ["workspaces", "minimap", "window-title"]\nright = ["brightness", "clock"]\n[clock]\nformat = "x"\n' ;;
  other) printf 'left = ["window-title"]\ncenter = ["minimap"]\nright = ["brightness"]\n[bar]\nheight = 44\nfont-size = 17\nopacity = 0.6\nradius = 22\nmargin = 5\n[window-title]\nshow-app-id = true\nicon = "w"\nmax-width = 150\nplaceholder = "no window"\nallow-close = true\n[minimap]\nmax-width = 130\napp-colors = false\nstack = false\npill-inset = 2\n[brightness]\nicon = ["a", "b", "c", "d"]\n' ;;
  third) printf 'center = ["minimap", "window-title"]\nright = ["brightness"]\n[colors]\nbackground = "#f4f0e8"\nforeground = "#202020"\ndim = "#888888"\n[window-title]\nicon-path = "M4 4H20V20H4z"\nshow-text = false\n[minimap]\nshow-empty = false\nactive-color = "#ff0044"\n[brightness]\nshow-text = false\nicon-path = "M4 4H20V20H4z"\n' ;;
  fourth) printf 'left = ["minimap", "window-title"]\nright = ["clock"]\n[clock]\nformat = "x"\n[window-title]\nmax-width = 90\nplaceholder = "-"\n' ;;
esac > $C; }
scene() { for scale in 1 1.5; do $S msg output-scale 1 $scale > /dev/null; sleep .4; for case in plain other third fourth; do for bar in rust blood again; do
  config $case; B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$bar-$1-$case-$scale; echo 251 > $L/brightness
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .7
  $S msg screenshot --no-cursor --out $T.png > /dev/null 2>&1; $B msg query > $T.query 2>&1; $B msg layout > $T.layout 2>&1
  $B msg kill; wait $BP
done; done; done; $S msg output-scale 1 1 > /dev/null; sleep .3; }
scene empty
open firefox "Mozilla Firefox: a page with a long title, longer than the bar lets it be, and longer still, on and on past any width"; scene one
open org.gnome.Nautilus "Files é ü"; open foot "x"; open Slack "general"; act consume-or-expel left; act focus-column left; scene stack
# One daemon each through what the windows and the user do.
for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$bar-live; echo 251 > $L/brightness
  sed -i 's/^max-width = 150/max-width = 300/' $C; config other
  shot() { sleep .35; $S msg screenshot --no-cursor --out $T-$1.png > /dev/null 2>&1; }
  ask() { echo "- $*" >> $T.said; $B msg "$@" >> $T.said 2>&1; echo $? >> $T.said; sleep .15; }
  focused() { $S msg windows | perl -MJSON::PP -0ne 'for (@{decode_json($_)->{windows}}) { print "on $_->{title}\n" if $_->{focused} }' >> $T.said; cat $L/brightness >> $T.said; }
  $S msg pointer move 640 300 > /dev/null; act focus-column left; act focus-column left; act focus-column left; act focus-column right; $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .6
  $B msg subscribe > $T.events 2>&1 & E=$!; sleep .2
  for a in "minimap next" "minimap previous" "minimap previous" "minimap focus 3" "minimap focus 9" "minimap focus" "minimap next 2" "minimap spin" "window-title activate" "window-title activate 1" "window-title spin" "brightness raise" "brightness lower" "brightness set 0" "brightness set 250" "brightness raise" "brightness set" "brightness lower 2" "brightness glow"; do ask invoke $a; sleep .15; focused; done
  shot actions; act focus-column left; act focus-column left; shot moved
  X=$($B msg layout | tr '{' '\n' | grep '"id":"minimap"' | grep -o '"x":[0-9]*' | cut -d: -f2)
  for dx in 18 60 125 142; do $S msg pointer click $((X+dx)) 25 > /dev/null; sleep .3; echo "click $dx" >> $T.said; focused; done; shot clicked
  $S msg pointer scroll 0 -15 > /dev/null; sleep .3; focused; $S msg pointer scroll 0 30 > /dev/null; sleep .3; focused
  $S msg pointer move 1240 25 > /dev/null; sleep .1; $S msg pointer scroll 0 15 > /dev/null; sleep .3; focused; $S msg pointer scroll 0 -30 > /dev/null; sleep .3; focused
  $S msg pointer move 640 300 > /dev/null
  ID=$($S msg windows | perl -MJSON::PP -0ne 'for (@{decode_json($_)->{windows}}) { print $_->{id} if $_->{title} =~ /^Files/ }')
  for r in "{\"protocol\":1,\"type\":\"highlight-window\",\"window\":$ID,\"hue\":280}" '{"protocol":1,"type":"highlight-window","window":-3}' '{"protocol":1,"type":"highlight-window","window":3,"hue":"a"}'; do
    echo "- $r" >> $T.said; echo "$r" | perl -MIO::Socket::UNIX -e '$s=IO::Socket::UNIX->new(Peer=>$ARGV[0]) or die; print $s <STDIN>; $s->shutdown(1); print <$s>' $(ls $XDG_RUNTIME_DIR/scootbar-*.sock) >> $T.said 2>&1; done; shot marked
  act toggle-fullscreen; ask query window-title; act toggle-fullscreen
  act focus-workspace down; shot away; ask invoke minimap next; ask invoke window-title activate; act focus-workspace up; act focus-column left; act focus-column left; act focus-column left
  sleep .3; $B msg kill; wait $BP; echo "exit $?" >> $T.said; kill $E 2> /dev/null
done
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16; do open app$i "window $i"; done; act focus-column left; act focus-column left; act focus-column left; act focus-column left; act focus-column left; scene crowd
kill $FEET $SP
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); d=$(magick $f $o -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'); [ $d = 0 ] || { bad=$((bad+1)); echo "$with: ${f#rust-}: $d pixels differ"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-400 | head -12; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done
