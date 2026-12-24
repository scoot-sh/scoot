#!/usr/bin/env bash
# custom.sh DIR: both bars with buttons, pushes, commands and bindings: what
# they show, say and run, and which configs they take.
set -u
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
HERE=$(cd $(dirname $0); pwd)
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
RUST=${RUST:-~/bar-rust-target/release/scootbar-thirteen}; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
$S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock W=$XDG_RUNTIME_DIR/work
config() { sed "s|@W|$W|g; s|@LAST|$1|" $HERE/custom.toml > $C; }
for scale in 1 1.5; do $S msg output-scale 1 $scale > /dev/null; sleep .4; for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$bar-$scale; mkdir -p $W; rm -f $W/*; config three
  shot() { sleep .35; $S msg screenshot --no-cursor --out $T-$1.png > /dev/null 2>&1; }
  ask() { echo "- $*" >> $T.said; $B msg "$@" >> $T.said 2>&1; echo $? >> $T.said; }
  $S msg pointer move 640 150 > /dev/null
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .9; shot first; ask query; ask layout
  $B msg subscribe module > $T.events 2>&1 & E=$!; sleep .2
  ask set said '{"text":"hello  there","class":"urgent","tooltip":"why"}'; ask set quiet '"kept off"'; shot pushed; ask query said; ask query quiet
  while IFS= read -r v; do ask set said "$v"; ask query said; done < $HERE/custom-values.txt
  ask set launch '"x"'; ask set clock '"x"'; ask set nope '"x"'; ask set said '{'
  for a in click right-click middle-click scroll-up scroll-down spin; do ask invoke launch $a; done; ask invoke launch scroll-up 3; ask invoke launch scroll-up 0; ask invoke launch scroll-up 33; ask invoke launch click 1; ask invoke bare click; ask invoke window-title middle-click; ask invoke workspaces scroll-down 2
  sleep .3; sort $W/ran > $T.ran1; : > $W/ran
  X=$($B msg layout | tr '{' '\n' | grep '"id":"launch"' | grep -o '"x":[0-9]*' | cut -d: -f2)
  for b in left right middle; do $S msg pointer move $((X+20)) 25 > /dev/null; $S msg pointer click $((X+20)) 25 --button $b > /dev/null 2>&1; sleep .15; done
  $S msg pointer scroll 0 -15 > /dev/null; sleep .1; $S msg pointer scroll 0 -45 > /dev/null; sleep .1; $S msg pointer scroll 0 15 > /dev/null; sleep .1
  $S msg pointer click 1258 25 > /dev/null; sleep .3; sort $W/ran > $T.ran2; shot lit-clock; for id in launch workspaces said bare; do X=$($B msg layout | tr '{' '\n' | grep "\"id\":\"$id\"" | grep -o '"x":[0-9]*' | cut -d: -f2); $S msg pointer move $((X+12)) 25 > /dev/null; shot lit-$id; done; $S msg pointer move 640 150 > /dev/null; shot later
  # A reload keeps an unchanged command running, and starts a changed one.
  ask reload; sleep .3; cp $W/starts $T.starts1; ask query count; config four; ask reload; sleep .8; cp $W/starts $T.starts2; ask query count; shot reloaded
  echo "children $(pgrep -P $BP | wc -l)" >> $T.said
  if [ $scale = 1 ]; then $B msg kill; wait $BP; echo "exit $?" >> $T.said; else K=$(pgrep -P $BP); kill -9 $BP; wait $BP 2> /dev/null; sleep .2; for k in $K; do [ -d /proc/$k ] && echo "left behind" >> $T.said; done; fi
  kill $E 2> /dev/null; sleep .1
done; done
# Which configs each takes, and what it then shows.
i=0; mkdir -p $DIR/takes; while IFS= read -r line; do i=$((i+1)); printf '%b\n' "$line" > $C
  for bar in rust blood again; do B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
    $B daemon --font $FONT > $DIR/takes/$bar-$i.log 2>&1 & BP=$!; sleep .15; if kill -0 $BP 2> /dev/null; then r=$($B msg query 2>&1); $B msg kill > /dev/null 2>&1; echo "$i taken $r" >> $DIR/$bar-takes; else echo "$i refused: $line" >> $DIR/$bar-takes; fi; wait $BP 2> /dev/null; done
done < $HERE/custom-configs.txt
kill $SP
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); d=$(magick $f $o -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'); [ $d = 0 ] || { bad=$((bad+1)); echo "$with: ${f#rust-}: $d pixels differ"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-300 | head -30; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done
echo "configs taken $(grep -c taken rust-takes), refused $(grep -c refused rust-takes)"
