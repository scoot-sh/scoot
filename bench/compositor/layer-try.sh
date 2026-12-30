#!/usr/bin/env bash
# layer-try.sh PROBE DIR: a panel at three scales, pointed at and typed to in
# a session of its own.
. "$(dirname "$0")/../lock-session.sh"
there "$1"; mkdir -p $2; session 800 600 1
$1 > $XDG_RUNTIME_DIR/said 2>&1 & L=$!
sleep .5; shot $2/one.png
m pointer move 700 50 > /dev/null; m pointer click 700 50 left > /dev/null; m pointer scroll 0 1 > /dev/null; m pointer move 100 300 > /dev/null
m output-scale 1 2 > /dev/null; sleep .4; shot $2/two.png
m output-scale 1 1.5 > /dev/null; sleep .4; shot $2/half.png
m key a > /dev/null; m key Escape > /dev/null; ended
sleep .2; shot $2/gone.png; cat $XDG_RUNTIME_DIR/said; grep -i "error\|protocol" $XDG_RUNTIME_DIR/scoot.log; heard=$(wc -l < $XDG_RUNTIME_DIR/said); L=; close
. "$(dirname "$0")/../verdict.sh"; [ "$heard" -gt 0 ] || { echo "it heard nothing"; exit 1; }
seen $2/{one,two,half,gone}.png
