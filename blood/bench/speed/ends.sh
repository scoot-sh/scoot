#!/usr/bin/env bash
# ends.sh RUST_DIR BLOOD_DIR: how every daemon ends on TERM, INT and HUP, on one
# it was started to ignore, and on three in a row: its exit status, the files it
# leaves, the processes it leaves, and whether what it said it did is on disk.
# Each runs in a headless scoot and on a bus of its own.
set -u; . "$(dirname "$(realpath "$0")")/../notify/notify-session.sh"
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there {"$1","$2"}/scoot{bar,bg,notify,launch}
RUST=$(realpath $1) BLOOD=$(realpath $2); OUT=$(mktemp -d /tmp/blood-ends.XXXXXX)
session 640 360 1; bus; D=
magick -size 64x36 xc:red $HOME/red.png; magick -size 64x36 xc:blue $HOME/blue.png
# A shell starts what runs beside it with INT ignored. This starts a program with
# all three as usual, or the one named ignored, and becomes it: X is its own id.
start() { local ig=$1; shift; perl -e '$SIG{$_} = "DEFAULT" for qw(TERM INT HUP); my $i = shift; $SIG{$i} = "IGNORE" if $i ne "-"; exec @ARGV or die' -- $ig "$@" > $OUT/log 2>&1 & X=$!; }
alive() { [ -e /proc/$1 ] && ! grep -q '^State:.Z' /proc/$1/status 2> /dev/null; }
over() { for _ in $(seq 350); do alive $1 || break; sleep .02; done
  if alive $1; then kill -9 $1; wait $1 2> /dev/null; echo "still running"; else wait $1 2> /dev/null; echo "status $?"; fi; }
ready() { for _ in $(seq 250); do "$@" > /dev/null 2>&1 && return; sleep .02; done; echo "it never answered"; }
# Processes of this session that run the program at $1.
mates() { for d in /proc/[0-9]*; do [ "$(readlink $d/exe 2> /dev/null)" = "$1" ] && tr '\0' '\n' < $d/environ 2> /dev/null | grep -qx "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" && echo ${d#/proc/}; done; }
one() {
  local who=$1 sig=$2 ig=$3 p=$4/$1 s f
  [ -x $p ] || { echo "no program"; return; }
  case $who in
    scootbg) rm -rf $XDG_STATE_HOME/scootbg; start $ig $p daemon; ready $p query; $p set $HOME/red.png > /dev/null; $p set $HOME/blue.png ;;
    scootbar | scootnotify) start $ig $p daemon --font $FONT; ready $p msg version ;;
    scootlaunch) start $ig $p --font $FONT; for _ in $(seq 100); do ls $XDG_RUNTIME_DIR/scootlaunch-*.sock > /dev/null 2>&1 && break; sleep .02; done; sleep .3 ;;
  esac
  alive $X || echo "it was not alive:" $(tail -1 $OUT/log)
  ls -d $XDG_RUNTIME_DIR/$who* > /dev/null 2>&1 || echo "it was not alive: it has no socket"
  for s in $sig; do kill -$s $X 2> /dev/null; done
  if [ "$ig" != - ]; then sleep .5; alive $X && echo "lives on" || echo "gone"; kill -TERM $X 2> /dev/null; fi
  over $X
  echo "left: $(ls $XDG_RUNTIME_DIR | grep "^$who" | sed "s/$WAYLAND_DISPLAY/DISPLAY/" | tr '\n' ' ')"
  [ $who = scootbg ] && { grep -ohE 'red.png|blue.png' $XDG_STATE_HOME/scootbg/* | sort -u; ls -A $XDG_STATE_HOME/scootbg | wc -l; }
  sleep .1; for f in $(mates $p); do echo "a process is left"; kill -9 $f; done
  rm -rf $XDG_RUNTIME_DIR/$who*
}
bad=0
for who in ${WHO:-scootbg scootbar scootnotify scootlaunch}; do
  for c in "TERM -" "INT -" "HUP -" "HUP HUP" "INT INT" "TERM+HUP+INT -"; do
    set -- $c; s=$(echo $1 | tr + ' ')
    one $who "$s" $2 $RUST > $OUT/rust 2>&1
    ! grep -qE "it never answered|it was not alive" $OUT/rust || { echo "Rust's $who did not start: proves nothing"; kill $BP; close; exit 75; }
    one $who "$s" $2 $BLOOD > $OUT/blood 2>&1
    if cmp -s $OUT/rust $OUT/blood; then echo "same    $who $c: "$(cat $OUT/rust); else echo "DIFFERS $who $c: Rust: "$(cat $OUT/rust)" | Blood: "$(cat $OUT/blood); bad=$((bad+1)); fi
  done
done
kill $BP; wait $BP 2> /dev/null; close; rm -rf $OUT; echo "$bad differ"; [ $bad = 0 ]
