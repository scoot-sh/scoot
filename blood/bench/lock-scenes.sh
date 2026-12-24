#!/usr/bin/env bash
# lock-scenes.sh PROGRAM DIR [SCENE...]: plays each scene with one locker and
# writes what was seen: DIR/SCENE.txt and pictures. lock-parity.sh compares.
set -u
cd "$(dirname "$0")"; . ./lock-session.sh
P=$1; D=$2; shift 2; mkdir -p $D
at() { printf '%s %s\n' "$1" "$(locked)"; }
snap() { shot $D/$SCENE-$1.png "${@:2}"; }
say() { m type "$1" > /dev/null; }
key() { m key "$1" > /dev/null; }
try() { say "$1"; key Return; }
begin() { session "${1:-1280}" "${2:-800}" "${3:-1}"; }
start() { lock $P "$@"; until_locked && echo locked || echo "not locked"; sleep .6; }
# Its words, without the program's own name.
words() { sed "s/^[^:]*: //" $XDG_RUNTIME_DIR/lock.log | grep -v "screen reader"; }
finish() { ended; at end; words; close; }

basic() { begin; start; snap rest; say wrong; sleep .4; snap typed; key Return; sleep .8; at wrong; snap failed
  say r; sleep .4; snap again; key BackSpace; sleep .4; snap emptied; key Return; sleep .3; at empty; try right; finish; }
edit() { begin; start; say "ab cd"; key ctrl+a; sleep .4; snap all; say x; sleep .4; snap one; say yz; key Home; sleep .4; snap home
  key Delete; key End; key ctrl+w; sleep .4; snap none; say "0123456789012345678901234567890123456789012345678901234567890"; sleep .4; snap long
  key ctrl+Left; sleep .4; snap longhome; key Escape; sleep .4; snap escape; say rigXht; key Left; key Left; key BackSpace; key Return; finish; }
capslock() { begin; start; key Caps_Lock; sleep .4; snap on; key Caps_Lock; sleep .4; snap off; try right; finish; }
lockout() { begin; start; try a; sleep .5; try b; sleep .5; try c; sleep .6; snap waiting; try right; sleep .2; at early; snap typing; sleep 2; snap over; key Return; finish; }
again() { begin; start; for x in a b c; do try $x; sleep .5; done; sleep 2.2; snap again; say q; sleep .4; snap typed; try x; sleep .5; snap four; sleep 4; try right; finish; }
expired() { begin; start; try expired; sleep .8; snap said; for _ in 1 2 3 4; do try expired; sleep .2; done; at five; try right; finish; }
noted() { begin; start; try noted; sleep .7; at asked; say zz; sleep 1.3; snap after; try right; finish; }
slow() { begin; start; try slowly; sleep .5; at asked; key Return; key Escape; finish; }
idle() { begin; start; say secret; sleep 9; snap before; sleep 1.8; snap after; key Return; sleep .3; at still; try right; finish; }
scale2() { begin 1600 1000; m output-scale 1 2 > /dev/null; start; snap rest; try no; sleep .8; snap failed; m output-scale 1 1 > /dev/null; sleep .8; snap one; m output-scale 1 1.5 > /dev/null; sleep .8; snap half; try right; finish; }
sizes() { for s in "800 600" "480 360" "1920 1080" "300 900" "200 120"; do begin $s; start; snap "${s/ /x}"; try right; finish; done; }
outputs() { begin 1000 700 3; start; for i in 1 2 3; do snap rest$i --output $i; done; m output-power 1 off > /dev/null; sleep .6; for i in 2 3; do snap dark$i --output $i; done
  m output-power 1 on > /dev/null; sleep .6; for i in 1 2 3; do snap lit$i --output $i; done; try right; finish; }
named() { begin 1000 700 2; n=$(m outputs | tr ',' '\n' | grep -o '"name":"[^"]*"' | sed -n 2p | cut -d'"' -f4); start --output "$n"; for i in 1 2; do snap $i --output $i; done; m output-power 2 off > /dev/null; sleep .6; snap away --output 1; try right; finish; }
second() { begin; start; mine && $P --font $FONT > $XDG_RUNTIME_DIR/second.log 2>&1; echo "second exit $?"; sed "s/^[^:]*: //" $XDG_RUNTIME_DIR/second.log | grep -v "screen reader"; at both; try right; finish; }
killed() { begin; start; say half; kill -9 $L; wait $L 2>/dev/null; sleep .3; at dead; try right; sleep .3; at typed; start; snap back; try right; finish; }
ready() { begin; mine; rm -f $XDG_RUNTIME_DIR/r; $P --font $FONT --ready-fd 7 7> $XDG_RUNTIME_DIR/r 2> $XDG_RUNTIME_DIR/lock.log & L=$!; until_locked; sleep .6; od -An -c $XDG_RUNTIME_DIR/r; try right; finish; }
gone() { begin; start; kill $SP; wait $SP 2>/dev/null; ended; words; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME; }
wrongfd() { begin; mine; for a in "--ready-fd 9" "--ready-fd 1" "--output" "--nothing"; do $P $a 9>&- 2> $XDG_RUNTIME_DIR/lock.log; echo "exit $?"; words; done; mine; $P --ready-fd 8 8< /dev/null 2> $XDG_RUNTIME_DIR/lock.log; echo "exit $?"; words; at end; L=; close; }
alone() { begin; W=$WAYLAND_DISPLAY; WAYLAND_DISPLAY=nothing-here $P > /dev/null 2>&1; echo "exit $?"; at end; L=; close; }

ALL="basic edit capslock lockout again expired noted slow idle scale2 sizes outputs named second killed ready gone wrongfd alone"
for SCENE in ${*:-$ALL}; do $SCENE > $D/$SCENE.txt 2> $D/$SCENE.err; done
