#!/usr/bin/env bash
# sound.sh DIR: both bars with volume, microphone and battery against a fake
# sound server: what they show, what a click and a scroll ask for, and what
# they do when the server changes, dies and comes back.
set -u
DIR=$1; mkdir -p $DIR; rm -f $DIR/*
HERE=$(cd $(dirname $0); pwd)
FONT=/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf
RUST=${RUST:-~/bar-rust-target/release/scootbar-eight}; BLOOD=/tmp/scootbar-blood; S=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot $XDG_RUNTIME_DIR/pulse; : > $XDG_CONFIG_HOME/scoot/config.toml
C=$XDG_CONFIG_HOME/scoot/bar.toml; P=$XDG_RUNTIME_DIR/pulse/native
printf 'left = ["volume"]\ncenter = ["microphone"]\nright = ["clock"]\n[clock]\nformat = "x"\n[volume]\nmargin = 4\n[microphone]\nmax-volume = 150\nstep = 10\n' > $C
$S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
for scale in 1 1.5; do $S msg output-scale 1 $scale > /dev/null; sleep .4
for bar in rust blood; do
  B=$([ $bar = rust ] && echo $RUST || echo $BLOOD); T=$DIR/$bar-$scale
  shot() { sleep .3; $S msg screenshot --no-cursor --out $T-$1.png > /dev/null 2>&1; }
  ask() { echo "- $*" >> $T.said; $B msg "$@" >> $T.said 2>&1; echo $? >> $T.said; sleep .15; }
  $S msg pointer move 640 150 > /dev/null 2>&1
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .5
  ask query; shot nothing; ask invoke volume raise
  perl $HERE/pulse.pl $P $T.asked & PP=$!; sleep .6
  ask query; ask layout; shot half
  echo "level 80" > $P.do; sleep .2; shot loud; echo "level 20" > $P.do; sleep .2; shot low
  echo "mute 1" > $P.do; sleep .2; ask query; shot muted; echo "mute 0" > $P.do; sleep .2
  for a in "raise" "lower" "lower" "set 40" "set 400" "raise" "set" "raise 3" "toggle-mute" "toggle-mute" "dance"; do ask invoke volume $a; done
  ask invoke microphone set 140; ask invoke microphone raise; ask invoke microphone raise; ask query microphone
  echo "level 50" > $P.do; sleep .3; echo pointer >> $T.asked
  $S msg pointer move 30 14 > /dev/null 2>&1; sleep .1
  $S msg pointer click 30 14 > $T.pointer 2>&1; sleep .2; $S msg pointer click 30 14 >> $T.pointer 2>&1; sleep .2
  $S msg pointer scroll 0 15 >> $T.pointer 2>&1; sleep .3; $S msg pointer scroll 0 -30 >> $T.pointer 2>&1; sleep .3
  $S msg pointer move 640 150 > /dev/null 2>&1; sleep .1
  kill $PP; rm -f $P; sleep .3; ask query volume; shot gone; ask invoke volume toggle-mute
  cp $T.asked $T.asked1; perl $HERE/pulse.pl $P $T.asked2 & PP=$!; sleep .5; ask query volume; shot back
  $B msg kill; wait $BP; echo "exit $?" >> $T.said; kill $PP; rm -f $P
done; done
kill $SP
cd $DIR; for scale in 1 1.5; do for f in said asked1 log pointer; do diff rust-$scale.$f blood-$scale.$f > d.$scale.$f && echo "same $scale $f" || { echo "DIFFER $scale $f"; head -30 d.$scale.$f; }; done
for s in nothing half loud low muted gone back; do echo "$scale $s: $(magick compare -metric AE rust-$scale-$s.png blood-$scale-$s.png null: 2>&1) pixels differ"; done; done
