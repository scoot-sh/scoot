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
# The folders of this run get one name, and the faults of a look one order.
words() { sed "s/^[^:]*: //; s/$WAYLAND_DISPLAY/DISPLAY/g; s/blood-ui-\(run\|cfg\)\.[A-Za-z0-9]*/\1/g" $XDG_RUNTIME_DIR/lock.log | grep -v "screen reader" | sort; }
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
slow() { begin; start; try slowly; sleep .5; at asked; snap asked; key Return; key Escape; finish; }
idle() { begin; start; say secret; sleep 9; snap before; sleep 1.8; snap after; key Return; sleep .3; at still; try right; finish; }
scale2() { begin 1600 1000; m output-scale 1 2 > /dev/null; start; snap rest; try no; sleep .8; snap failed; m output-scale 1 1 > /dev/null; sleep .8; snap one; m output-scale 1 1.5 > /dev/null; sleep .8; snap half; try right; finish; }
sizes() { for s in "800 600" "480 360" "1920 1080" "300 900" "200 120"; do begin $s; start; snap "${s/ /x}"; try right; finish; done; }
outputs() { begin 1000 700 3; start; for i in 1 2 3; do snap rest$i --output $i; done; m output-power 1 off > /dev/null; sleep .6; for i in 2 3; do snap dark$i --output $i; done
  m output-power 1 on > /dev/null; sleep .6; for i in 1 2 3; do snap lit$i --output $i; done; try right; finish; }
named() { begin 1000 700 2; start --output headless-2; for i in 1 2; do snap $i --output $i; done; m output-power 2 off > /dev/null; sleep .6; snap away --output 1; try right; finish; }
second() { begin; start; mine && $P --font $FONT > $XDG_RUNTIME_DIR/second.log 2>&1; echo "second exit $?"; sed "s/^[^:]*: //" $XDG_RUNTIME_DIR/second.log | grep -v "screen reader"; at both; try right; finish; }
killed() { begin; start; say half; kill -9 $L; wait $L 2>/dev/null; sleep .3; at dead; try right; sleep .3; at typed; start; snap back; try right; finish; }
ready() { begin; mine; rm -f $XDG_RUNTIME_DIR/r; $P --font $FONT --ready-fd 7 7> $XDG_RUNTIME_DIR/r 2> $XDG_RUNTIME_DIR/lock.log & L=$!; until_locked; sleep .6; od -An -c $XDG_RUNTIME_DIR/r; try right; finish; }
gone() { begin; start; kill $SP; wait $SP 2>/dev/null; ended; words; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME; }
wrongfd() { begin; mine; for a in "--ready-fd 9" "--ready-fd 1" "--output" "--nothing"; do $P $a 9>&- 2> $XDG_RUNTIME_DIR/lock.log; echo "exit $?"; words; done; mine; $P --ready-fd 8 8< /dev/null 2> $XDG_RUNTIME_DIR/lock.log; echo "exit $?"; words; at end; L=; close; }
alone() { begin; W=$WAYLAND_DISPLAY; WAYLAND_DISPLAY=nothing-here $P > /dev/null 2>&1; echo "exit $?"; at end; L=; close; }

# A light look at large, a picture behind it, and two keyboard layouts.
look() { begin; printf '%s\n' "$1" > $XDG_STATE_HOME/scoot/look/greet.toml; start; snap rest; say wro; sleep .4; snap typed; say ng; key Return; sleep .8; snap failed; try right; finish; }
light() { look 'font-size = 18
radius = 4
text-side = "right"
[colors]
background = "#f4efe6"
foreground = "#2b2a27"
dim = "#77736a"
accent = "#3a6ea5"
urgent = "#b3261e"
surface = "#ffffff"
border = "#c9c2b4"
accent-fg = "#ffffff"'; }
still() { look 'motion = "none"
radius = 0'; }
badlook() { look 'font-size = 900
radius = "round"
motion = 3
nonsense = 1
[colors]
accent = "#zzz"'; }
# The look's own font and the clock's, in folders with names of our own.
lettered() { local name=$1; shift; begin ${SIZE:-1280 800}; [ -z "${SCALE:-}" ] || m output-scale 1 $SCALE > /dev/null; local F=$XDG_CONFIG_HOME/data/fonts; mkdir -p $F/a $F/b
  cp $FONT $F/a/Words.ttf; cp $JET/JetBrainsMono-Regular.ttf $F/b/Big-Regular.ttf; cp $JET/JetBrainsMono-Light.ttf $F/b/Big-Light.ttf; cp "$JET/JetBrainsMono[wght].ttf" "$F/b/Vary[wght].ttf"; cp $JET/JetBrainsMono-Regular.ttf $F/a/Part-Regular.ttf; cp $JET/JetBrainsMono-Bold.ttf $F/b/Part-Bold.ttf; echo no > $F/a/Broken.ttf
  for l in "$@"; do printf '%s\n' "${l//@/$F}"; done > $XDG_STATE_HOME/scoot/look/greet.toml
  export FONTCONFIG_FILE=$F/none XDG_DATA_HOME=$F/none XDG_DATA_DIRS=$XDG_CONFIG_HOME/data BARE=1; start; unset FONTCONFIG_FILE XDG_DATA_HOME XDG_DATA_DIRS BARE; snap $name; try right; finish; }
letters() { lettered plain 'font = "Words"'; lettered static 'font = "Words"' 'display-font = "Big"'; lettered vary 'font = "Words"' 'display-font = "Vary"'; lettered part 'font = "Part"' 'display-font = "Words"'
  lettered nowhere 'font = "Words"' 'display-font = "Nowhere"'; lettered broken 'font = "Words"' 'display-font = "Broken"'; lettered lost 'font = "Lost"' 'display-font = "Big"'
  lettered badfile 'font-file = "@/a/Broken.ttf"' 'font = "Words"' 'display-font = "Big"'; lettered both 'font-file = "@/b/Big-Regular.ttf"' 'font = "Words"' 'display-font = "Vary"'
  lettered day 'font = "Words"' 'display-font = "Vary"' '[colors]' 'background = "#f4efe6"' 'foreground = "#2b2a27"'
  SIZE="1500 900" SCALE=1.5 lettered half 'font = "Words"' 'display-font = "Vary"'; SIZE="1600 1000" SCALE=2 lettered double 'font = "Words"' 'display-font = "Big"'; }
tornlook() { look 'font-size = = 3'; }
picture() { begin 1280 800 2; F=$XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.lockscreen; mkdir -p $F; magick -size 640x400 gradient:'#d08040'-'#203060' PNG24:$F/a.png; head -c 900 $F/a.png > $F/b.png
  printf 'headless\t%s\nheadless-2\t%s\n' $F/a.png $F/b.png > $F/index
  start; for i in 1 2; do snap $i --output $i; done; try no; sleep .8; snap failed --output 1; try right; finish; }
layouts() { export XKB_DEFAULT_LAYOUT=us,de XKB_DEFAULT_OPTIONS=grp:win_space_toggle; begin; unset XKB_DEFAULT_LAYOUT XKB_DEFAULT_OPTIONS; start; snap us; key super+space; sleep .4; snap de; say z; key BackSpace; try right; finish; }

# Passwords with signs that take a dead key: how many signs came is in the picture,
# and which ones only the checker of bench/lock-probe knows: it opens for these.
dead_on() { export XKB_DEFAULT_LAYOUT=$1 XKB_DEFAULT_VARIANT=$2; begin; unset XKB_DEFAULT_LAYOUT XKB_DEFAULT_VARIANT; start; for K in "${@:3}"; do key $K; done; sleep .4; snap $1; [ -z "${OPENS:-}" ] || key Return; finish; }
dead() { dead_on us intl dead_acute e a dead_acute dead_acute shift+6 e; dead_on fr '' a dead_circumflex e shift+dead_circumflex i; dead_on cz '' shift+dead_acute n b dead_acute o; }
opens() { OPENS=1; dead; OPENS=; }

# A bus of its own with a reader that listens, and the keys that start one.
# The one who listens, built when it is missing, one at a time: lock-parity.sh
# plays three of these at once.
probe() { mkdir -p ../.blood; [ -x ../.blood/a11y-probe ] || (flock 9; [ -x ../.blood/a11y-probe ] || { (cd a11y-probe && blood build --release -o ../../.blood/a11y-probe.$$) > /dev/null && mv ../.blood/a11y-probe.$$ ../.blood/a11y-probe; }) 9> ../.blood/helpers.lock; realpath ../.blood/a11y-probe; }
ears() { EARS=${EARS:-$(probe)}; [ -x "$EARS" ] || { echo "no one to listen: not going on" >&2; exit 9; }; export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/ears; dbus-daemon --session --nofork --address=$DBUS_SESSION_BUS_ADDRESS 2> /dev/null & EP=$!; until [ -S $XDG_RUNTIME_DIR/ears ]; do sleep .02; done; $EARS listen > $XDG_RUNTIME_DIR/heard & HP=$!; for _ in $(seq 250); do grep -qs ready $XDG_RUNTIME_DIR/heard && return; sleep .02; done; echo "the listener does not start: not going on" >&2; exit 9; }
walk() { $EARS walk "$(sed -n "s/^app //p" $XDG_RUNTIME_DIR/heard)" 8 | sort -k2,2n -s; }
heard() { export XKB_DEFAULT_LAYOUT=us,de XKB_DEFAULT_OPTIONS=grp:win_space_toggle; begin; unset XKB_DEFAULT_LAYOUT XKB_DEFAULT_OPTIONS; ears; start; walk
  for step in "say wro" BackSpace Home ctrl+a "say no" Return "wait" Caps_Lock Caps_Lock super+space super+space super+alt+s "say noted" Return "wait" "wait" "say a" Return "wait" "say b" Return "wait"; do echo "-- $step" >> $XDG_RUNTIME_DIR/heard; case $step in say*) say "${step#say }";; wait) sleep 1;; *) key $step;; esac; sleep .4; done; walk; sleep 4; try right; ended; sed "s/^/heard: /" $XDG_RUNTIME_DIR/heard; kill $EP; wait $EP $HP 2> /dev/null; words; kill $SP; wait $SP 2> /dev/null; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME; }
chord() { key super+alt+s; sleep ${1:-.4}; }
faults() { sed "s/^[^:]*: //" $XDG_RUNTIME_DIR/lock.log | grep "screen reader\|lock.toml" | grep -v "no session bus\|not moved into" | sed "s/blood-ui-\(run\|cfg\)\.[A-Za-z0-9]*/\1/g"; }
reader() { for how in '' 'command = ["/bin/sh", "-c", "echo here in $PWD $0 $1 >&2; exec sleep 50.%s", "one", "two words"]' 'command = ["/bin/sh", "-c", "trap : TERM; while :; do sleep .1; done", "deaf%s"]' 'command = ["no-such-reader"]' 'command = ["no-such-reader"]\nkey = true' 'key = false' 'key = 3' 'command = []' 'nonsense = 1' '= ='; do
    begin; [ -z "$how" ] || printf "[screen-reader]\n$(echo "$how" | sed "s/%s/$$/")\n" > $XDG_CONFIG_HOME/scoot/lock.toml; start; chord .6; snap said$((N=${N:-0}+1)); echo "running $(pgrep -c -f "^sleep 50.$$|deaf$$")"; chord .5; chord .1; chord .1; chord 2.6; echo "running $(pgrep -c -f "^sleep 50.$$|deaf$$")"; try right; ended; echo "outlives $(pgrep -c -f "^sleep 50.$$|deaf$$")"; pkill -9 -f "^sleep 50.$$|deaf$$"; faults; L=; close; done; }

ALL="basic dead edit capslock lockout again expired noted slow idle scale2 sizes outputs named second killed ready gone wrongfd alone light still badlook tornlook letters picture layouts heard reader"
for SCENE in ${*:-$ALL}; do $SCENE > $D/$SCENE.txt 2> $D/$SCENE.err; done
