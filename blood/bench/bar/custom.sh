#!/usr/bin/env bash
# custom.sh DIR: both bars with buttons, pushes, commands and bindings: what
# they show, say and run, and which configs they take.
set -u
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../fonts.sh"
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
HERE=$(cd $(dirname $0); pwd)
RUST=${RUST:?a scootbar}; BLOOD=${BLOOD:?the other scootbar}; S=${SCOOT:?scoot}
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../verdict.sh"; there "$RUST" "$BLOOD" "$S"
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
$S --headless --width 1280 --height 200 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock W=$XDG_RUNTIME_DIR/work
bars
config() { sed "s|@W|$W|g; s|@LAST|$1|" $HERE/custom.toml > $C; }
for scale in ${SCALES:-1 1.5}; do $S msg output-scale 1 $scale > /dev/null; sleep .4; for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$bar-$scale; mkdir -p $W; rm -f $W/*; config three
  shot() { sleep .35; $S msg screenshot --no-cursor --out $T-$1.png > /dev/null 2>&1; }
  ask() { echo "- $*" >> $T.said; $B msg "$@" >> $T.said 2>&1; echo $? >> $T.said; }
  hand 640 150 > /dev/null
  $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .9; shot first; ask query; ask layout
  $B msg subscribe module > $T.events 2>&1 & E=$!; sleep .2
  ask set said '{"text":"hello  there","class":"urgent","tooltip":"why"}'; ask set quiet '"kept off"'; shot pushed; ask query said; ask query quiet
  # Rust tells of what it draws: of two values in one frame, only the last.
  while IFS= read -r v; do ask set said "$v"; ask query said; sleep .15; done < $HERE/custom-values.txt
  ask set launch '"x"'; ask set clock '"x"'; ask set nope '"x"'; ask set said '{'
  for a in click right-click middle-click scroll-up scroll-down spin; do ask invoke launch $a; done; ask invoke launch scroll-up 3; ask invoke launch scroll-up 0; ask invoke launch scroll-up 33; ask invoke launch click 1; ask invoke bare click; ask invoke window-title middle-click; ask invoke workspaces scroll-down 2
  sleep .3; sort $W/ran > $T.ran1; : > $W/ran
  X=$($B msg layout | tr '{' '\n' | grep '"id":"launch"' | grep -o '"x":[0-9]*' | cut -d: -f2)
  for b in left right middle; do hand $((X+20)) 25 > /dev/null; $S msg pointer click $((X+20)) 25 --button $b > /dev/null 2>&1; sleep .15; done
  $S msg pointer scroll 0 -15 > /dev/null; sleep .1; $S msg pointer scroll 0 -45 > /dev/null; sleep .1; $S msg pointer scroll 0 15 > /dev/null; sleep .1
  hand 1258 25 > /dev/null; $S msg pointer click 1258 25 > /dev/null; sleep .3; sort $W/ran > $T.ran2; shot lit-clock; for id in launch workspaces said bare; do X=$($B msg layout | tr '{' '\n' | grep "\"id\":\"$id\"" | grep -o '"x":[0-9]*' | cut -d: -f2); hand $((X+12)) 25 > /dev/null; shot lit-$id; done; hand 640 150 > /dev/null; shot later
  # A reload keeps an unchanged command running, and starts a changed one.
  ask reload; sleep .3; cp $W/starts $T.starts1; ask query count; config four; ask reload; sleep .8; cp $W/starts $T.starts2; ask query count; ask query said; ask query quiet
  # Rust forgot what was pushed (RUST-BUGS.md, B19), as wanted.txt has it. Told anew, both show the same.
  ask set said '"-"'; ask set quiet '{"text":""}'; ask query said; ask query quiet; shot reloaded
  echo "children $(pgrep -P $BP | wc -l)" >> $T.said
  if [ $scale = 1 ]; then $B msg kill; gone $BP; echo "exit $?" >> $T.said; else K=$(pgrep -P $BP); kill -9 $BP; wait $BP 2> /dev/null; sleep .2; for k in $K; do [ -d /proc/$k ] && echo "left behind" >> $T.said; done; fi
  kill $E 2> /dev/null; sleep .1
done; done
# Which configs each takes, and what it then shows. With a wrong line Rust ends, and Blood starts with
# the built-in settings and says so (RUST-BUGS.md, B20): only that counts as refused.
i=0; mkdir -p $DIR/takes; while IFS= read -r line; do i=$((i+1)); printf '%b\n' "$line" > $C
  for bar in rust blood again; do B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
    $B daemon --font $FONT > $DIR/takes/$bar-$i.log 2>&1 & BP=$!; sleep .15; if kill -0 $BP 2> /dev/null; then r="taken $($B msg query 2>&1)"; $B msg kill > /dev/null 2>&1
    [ $bar != blood ] || ! head -1 $DIR/takes/$bar-$i.log | grep -qE "^scootbar: $C: line [0-9]+: .+; running on the built-in settings$" || r="refused: $line"; echo "$i $r" >> $DIR/$bar-takes
    elif [ $bar = blood ]; then echo "$i ended: $line" >> $DIR/$bar-takes; else echo "$i refused: $line" >> $DIR/$bar-takes; fi; wait $BP 2> /dev/null; done
done < $HERE/custom-configs.txt
kill $SP
# The command says "two" and its last word in one breath: whether the first is told too is chance, in both.
sed -i '/"id":"count".*"text":"two"/d' $DIR/*.events
# What a reader of JSON says of a mistake is its own.
CUT='s/(not (valid )?JSON): .*/\1/; s/ \(os error [0-9]+\)$//' DIFF=30 alike $DIR 8; said=$?
echo "configs taken $(grep -c taken $DIR/rust-takes), refused $(grep -c refused $DIR/rust-takes)"
exit $said
