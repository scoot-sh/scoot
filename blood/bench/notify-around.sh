#!/usr/bin/env bash
# notify-around.sh OUT PROGRAM [SCALE [LOOK [CONFIG]]]: what reaches beyond the
# cards: toasts, the bar's bell, and the mark on the window that a notification
# came from. A stand-in for the bar writes down what it is told; foot is the
# window. Pictures, and what the bar heard.
set -u; HERE=$(dirname "$(realpath "$0")"); . $HERE/notify-session.sh
OUT=$1 P=$(realpath $2) SC=${3:-1}; mkdir -p $OUT; rm -f $OUT/*
W=$(perl -e "print int(1000*$SC)") H=$(perl -e "print int(700*$SC)")
session $W $H 1; ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null; sleep .3
[ -n "${4:-}" ] && cp $4 $XDG_STATE_HOME/scoot/look/notify.toml
[ -n "${5:-}" ] && cp $5 $XDG_CONFIG_HOME/scoot/notify.toml
perl $HERE/notify-peer.pl $XDG_RUNTIME_DIR/scootbar-$WAYLAND_DISPLAY.sock $OUT/bar.raw bells & BAR=$!
bus; daemon $P || exit 1
pic() { sleep ${WAIT:-.5}; shot $OUT/$1.png; }
toast() { m toast "$@" > /dev/null; }
toast volume "Volume" --value 40 --max 100; pic toast-volume
toast volume "Volume" --value 70 --max 100 --muted; pic toast-muted
toast screenshot "Copied a picture of the screen to the clipboard, and this line is far too long for a toast"; pic toast-long
sleep 2.6; pic toast-gone
toast clipboard; pic toast-derived; sleep 2.6
for i in 1 2 3; do foot --app-id=win$i sleep 60 > /dev/null 2>&1 & F[i]=$!; sleep .5; done
tell win2 0 "" "From a window" "body" 0 0 0; tell other 0 "" "From nowhere" "body" 0 0 0; sleep .5
at() { "$P" msg stack | jq -r "$1|\"\(.[0]+(.[2]/2|floor)) \(.[1]+(.[3]/2|floor))\""; }
echo "== hover" >> $OUT/bar.raw; m pointer move $(at '.cards[1].global') > /dev/null; pic hover-source
echo "== other" >> $OUT/bar.raw; m pointer move $(at '.cards[0].global') > /dev/null; pic hover-none
echo "== away" >> $OUT/bar.raw; m pointer move 5 690 > /dev/null; pic away
echo "== short" >> $OUT/bar.raw; tell brief 0 "" "Short" "" 0 0 700; sleep 2; pic put-away
echo "== center" >> $OUT/bar.raw; "$P" msg dismiss --all > /dev/null; "$P" msg center open > /dev/null; pic center
"$P" msg center status --json > $OUT/center.json
echo "== down" >> $OUT/bar.raw; for i in 1 2 3 4 5 6 7 8; do m key Down > /dev/null; sleep .15; done; pic focused
echo "== closed" >> $OUT/bar.raw; m key Escape > /dev/null; pic closed
kill ${F[@]}; kill $BAR; wait $BAR 2> /dev/null
# Only what is new to the bar, and no number that begins with the time.
sed -E 's/"received":[0-9]+/"received":N/; /"type":"layout"/d; s/"window":[0-9]+/"window":W/' $OUT/bar.raw > $OUT/bar; rm $OUT/bar.raw
cp $XDG_RUNTIME_DIR/notify.log $OUT/log; leave
