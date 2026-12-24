#!/usr/bin/env bash
# bell.sh DIR: both bars with bells: what they show, say, and run for a click.
# A stand-in scootnotify on the PATH writes down how it was called.
set -u
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
RUST=~/bar-rust-target/release/scootbar-twelve; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot $XDG_RUNTIME_DIR/bin; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
export RAN=$XDG_RUNTIME_DIR/ran
printf '#!/bin/sh\necho "$* | $SCOOTNOTIFY_BELL" >> $RAN\n' > $XDG_RUNTIME_DIR/bin/scootnotify; chmod +x $XDG_RUNTIME_DIR/bin/scootnotify; export PATH=$XDG_RUNTIME_DIR/bin:$PATH
$S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock > /dev/null 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
config() { case $1 in
  plain) printf 'left = ["bell"]\nright = ["other", "workspaces"]\n[bell.bell]\n[bell.other]\nmargin = 5\non-click = { exec = ["scootnotify", "mine"] }\non-middle-click = { exec = ["scootnotify", "middle"] }\n' ;;
  round) printf 'left = ["bell"]\ncenter = ["other"]\n[bar]\nmargin = 8\nradius = 20\nheight = 40\nopacity = 0.6\npadding = 4\nfont-size = 22\n[bell.bell]\n[bell.other]\n' ;;
  small) printf 'right = ["bell", "other"]\n[bar]\nedge = "bottom"\nheight = 12\npadding = 0\nfont-size = 9\n[colors]\nbackground = "#faf0e6"\nforeground = "#202020"\naccent = "#ffee00"\n[bell.bell]\n[bell.other]\non-right-click = { exec = ["scootnotify", "mine"] }\n' ;;
  esac > $C; }
tint() { if grep -q '^.colors' $C; then sed -i 's/#ffee00/#00ff00/' $C; else printf '\n[colors]\naccent = "#00ff00"\n' >> $C; fi; }
VALUES='{"text":"3","count":3}|{"text":"DND","count":0,"dnd":true}|{"text":"DND 12","count":12,"dnd":true}|{"text":"4","class":"urgent"}|{"text":"150"}|"99"|"DND 7"|{"text":"7","count":"x","dnd":3}|{"count":2.0}|{"count":-4,"text":"6"}|{"count":18446744073709551615}|"18446744073709551616"|"+5"|"nonsense"|{"text":"1","tooltip":"other","icon":"x"}|[1]|{"class":"loud"}|{"count":5,"latest-hue":-3}|null'
for scale in 1 1.5; do $S msg output-scale 1 $scale > /dev/null; sleep .4; for case in plain round small; do for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$bar-$case-$scale; config $case; : > $RAN
  shot() { sleep .35; $S msg screenshot --no-cursor --out $T-$1.png > /dev/null 2>&1; }
  ask() { echo "- $*" >> $T.said; $B msg "$@" >> $T.said 2>&1; echo $? >> $T.said; }
  $S msg pointer move 640 100 > /dev/null
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .7; shot first; ask query bell
  $B msg subscribe module > $T.events 2>&1 & E=$!; sleep .2
  i=0; IFS='|' read -ra all <<< "$VALUES"; for v in "${all[@]}"; do i=$((i+1)); ask set bell "$v"; ask query bell; shot said$i; done
  # A flash, its end, one that is only a replacement, and one put out early.
  ask set other '{"count":1,"latest-hue":200,"received":1,"received-hue":200}'; shot flash; sleep 2; shot after
  ask set other '{"count":1,"received":2,"received-hue":20}'; shot replaced; ask set other '{"count":0}'; shot read
  ask set other '{"count":12,"latest-hue":300}'; ask set other '{"count":11}'; shot fewer; ask layout
  for id in bell other; do
    X=$($B msg layout | tr '{' '\n' | grep "\"id\":\"$id\"" | grep -o '"x":[0-9]*' | cut -d: -f2); Y=$($B msg layout | tr '{' '\n' | grep "\"id\":\"$id\"" | grep -o '"y":[0-9]*' | cut -d: -f2)
    $S msg pointer move $((X+6)) $((Y+5)) > /dev/null; shot on-$id
    for b in left right middle; do $S msg pointer click $((X+6)) $((Y+5)) --button $b > /dev/null 2>&1; sleep .15; done; $S msg pointer scroll 0 15 > /dev/null; sleep .1
    ask invoke $id click; ask invoke $id dance; sleep .1
  done
  cp $RAN $T.ran; ask reload; sleep .3; ask query other; shot reloaded; tint; ask reload; sleep .3; ask query other; shot tinted; printf '\n[clock]\nformat = "x"\n' >> $C; ask reload; sleep .3; ask query other; shot fresh
  $B msg kill; wait $BP; kill $E 2> /dev/null
done; done; done
kill $SP
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); d=$(magick $f $o -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'); [ $d = 0 ] || { bad=$((bad+1)); echo "$with: ${f#rust-}: $d pixels differ"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-300 | head -14; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done
