#!/usr/bin/env bash
# parity.sh: runs both bars through the same configs and requests.
# Compares what they show, tell and leave; Rust against itself is the control.
set -u
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../fonts.sh"
DIR=$1; mkdir -p $DIR; rm -f $DIR/*
RUST=${RUST:?a scootbar}; BLOOD=${BLOOD:?the other scootbar}; S=${SCOOT:?scoot}
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$RUST" "$BLOOD" "$S"
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml
C=$XDG_CONFIG_HOME/scoot/bar.toml
$S --headless --width 1280 --height 300 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
foot > /dev/null 2>&1 & F1=$!; sleep .7
$S msg action focus-workspace down > /dev/null; foot > /dev/null 2>&1 & F2=$!; sleep .7
bin() { if [ $1 = blood ]; then echo $BLOOD; else echo $RUST; fi; }
shot() { sleep .4; $S msg screenshot --no-cursor --out $DIR/$1.png > /dev/null 2>&1; }
config() { case $1 in
  none) rm -f $C ;;
  empty) : > $C ;;
  full) cat > $C <<E
left = ["workspaces"]
center = ["clock"]
[bar]
height = 40
margin = "5,20,7,30"
radius = 20
opacity = 0.5
font-size = 18
padding = 14
spacing = 6
[colors]
background = "#203040"
foreground = "#ffeedd"
accent = "#44cc88"
[clock]
format = "fixed é %Y"
[workspaces]
pill-shape = "circle"
pill-inset = 4
item-gap = 2
E
  ;;
  bottom) printf 'right = ["clock", "workspaces"]\n[bar]\nedge = "bottom"\nmargin = "gap"\n[clock]\nformat = "%%A %%e %%B %%Y %%z"\n' > $C ;;
  square) printf 'left = ["workspaces", "clock"]\n[clock]\nformat = "x"\n[bar]\npadding = 3\n' > $C ;;
  nodisc) printf 'left = ["workspaces", "clock"]\n[clock]\nformat = "x"\n[bar]\npadding = 3\nheight = 60\n[workspaces]\ndisc = false\npill-shape = "circle"\nitem-gap = 1\n' > $C ;;
  rect) printf 'left = ["workspaces"]\n[bar]\nexclusive = false\nlayer = "overlay"\n[workspaces]\npill-shape = "rect"\npill-radius = 5\npill-inset = 0\n' > $C ;;
  nothing) printf 'left = []\n' > $C ;;
esac; }
for scale in 1 1.5; do $S msg output-scale 1 $scale > /dev/null; sleep .4
for case in none empty full bottom square nodisc rect nothing; do for bar in rust blood again; do
  config $case; B=$(bin $bar); T=$DIR/$bar-$case-$scale
  $B daemon --font $FONT > $T.log 2>&1 & P=$!; sleep .6
  shot $bar-$case-$scale; $B msg query > $T.query 2>&1; $B msg layout > $T.layout 2>&1
  grep -q '"modules"' $T.layout || { echo "BAD: $bar shows nothing"; kill $P $F1 $F2 $SP; exit 1; }
  $B msg kill; gone $P; echo "exit $? sockets $(ls $XDG_RUNTIME_DIR | grep -c scootbar.*sock)" > $T.exit
done; done; done
$S msg output-scale 1 1 > /dev/null; sleep .4
# One daemon through reloads, refusals and requests; the client is the other bar's.
for bar in rust blood again; do
  B=$(bin $bar); O=$(bin $([ $bar = rust ] && echo blood || echo rust)); T=$DIR/$bar-live
  config none; $B daemon --font $FONT > $T.log 2>&1 & P=$!; sleep .6
  for case in full bottom rect square none; do config $case; $O msg reload > $T-$case.reload 2>&1; shot $bar-live-$case; done
  echo '[bar]' > $C; echo 'height = "x"' >> $C; $O msg reload > $T.refused 2>&1; echo "status $?" >> $T.refused; shot $bar-live-refused; config none
  timeout 10 $B daemon --font $FONT > $T.second 2>&1; echo "status $?" >> $T.second
  $O msg subscribe > $T.events 2>&1 & E=$!; sleep .3
  $O msg invoke workspaces previous >> $T.invoke 2>&1; echo $? >> $T.invoke; sleep .3; $O msg query workspaces >> $T.invoke
  $O msg invoke workspaces activate 2 >> $T.invoke 2>&1; echo $? >> $T.invoke; sleep .3; $O msg query workspaces >> $T.invoke
  for a in "workspaces activate 77" "workspaces activate" "workspaces next 3" "workspaces activate-position 1" "workspaces dance" "clock click" "tray open"; do echo "- $a" >> $T.invoke; $O msg invoke $a >> $T.invoke 2>&1; echo $? >> $T.invoke; sleep .1; done
  $O msg invoke workspaces activate 2 --output nope >> $T.invoke 2>&1; $O msg invoke workspaces activate 2; sleep .3
  $O msg query nope > $T.nope 2>&1
  $O msg hide > $T.hide; shot $bar-live-hidden; $O msg layout >> $T.hide; $O msg toggle >> $T.hide; shot $bar-live-shown; $O msg hide >> $T.hide; $O msg show >> $T.hide; $O msg show >> $T.hide; shot $bar-live-shown2
  $O msg version > $T.version; $O msg kill; echo "kill $?" >> $T.version; gone $P; sleep .1; kill $E 2>/dev/null
  $O msg query > $T.gone 2>&1; echo $? >> $T.gone
done
kill $F1 $F2 $SP
CUT='/no sound server at/d; s/ for wayland-1 / /; s/ \(os error 2\)$//; s/("version":)"[^"]*"/\1/' alike $DIR 25 '^live\.(refused|second)$'
