#!/usr/bin/env bash
# notify-rest.sh PROGRAM [TIMES]: whether scootnotify gives back what drawing took
# once its last card has flown into the bell of a bar. Stops with 1 if not. The
# daemon once waited for good on a picture that showed nothing of the card.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"
P=$(realpath $1) BAR=${BAR:-$HOME/bar-rust-target/release/scootbar}; TELL=${TELL:-$HOME/bin22/scootctl} LOOKS=${LOOKS:-$HOME/bar-rust/looks}
for f in $BAR $TELL $LOOKS/afterglow; do [ -e $f ] || { echo "no $f" >&2; exit 2; }; done
heap() { awk '/^[0-9a-f]+-/{n=$6} /^Private_Dirty/{d[n]+=$2} END{print d["[heap]"]+0}' /proc/$D/smaps; }
session 1000 700 1; cp $TELL $XDG_RUNTIME_DIR/tell; env PATH=/nowhere $XDG_RUNTIME_DIR/tell look build $LOOKS/afterglow --out $XDG_RUNTIME_DIR/look > /dev/null 2>&1
cp "$(find $XDG_RUNTIME_DIR/look -name notify.toml | head -1)" $XDG_STATE_HOME/scoot/look/ || { close; exit 2; }
$BAR daemon --font $FONT > /dev/null 2>&1 & sleep 1.5; AP=$(jobs -p | tail -1); bus; daemon $P || exit 1; sleep .5; bad=0
for i in $(seq ${2:-6}); do
  tell a 0 "" One two 0 0 0; sleep .6; "$P" msg dismiss --all > /dev/null; sleep 7; h=$(heap); echo "heap after card $i: $h kB"; [ $h -lt 500 ] || bad=1
done
kill $AP; wait $AP 2> /dev/null; leave; exit $bad
