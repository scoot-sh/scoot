#!/usr/bin/env bash
# notify-center.sh OUT PROGRAM [SCALE [LOOK [CONFIG]]]: opens the notification
# center of one daemon in a headless scoot, uses it with keys and a pointer, and
# keeps a picture of each step, what the control socket says of it, and what the
# bus and the subscribers heard.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"
OUT=$1 P=$(realpath $2) SC=${3:-1}; mkdir -p $OUT; rm -f $OUT/*
W=$(perl -e "print int(1000*$SC)") H=$(perl -e "print int(700*$SC)")
session $W $H 1; ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null; sleep .3
[ -n "${4:-}" ] && cp $4 $XDG_STATE_HOME/scoot/look/notify.toml
[ -n "${5:-}" ] && cp $5 $XDG_CONFIG_HOME/scoot/notify.toml
bus; daemon $P || exit 1
busctl --address=$DBUS_SESSION_BUS_ADDRESS monitor --json=short --match "type='signal',interface='$N'" > $OUT/bus.raw 2> /dev/null & BM=$!
"$P" msg subscribe > $OUT/events.raw 2> /dev/null & EM=$!
sleep .5
view() { "$P" msg center status --json; }
pic() { sleep ${WAIT:-.7}; shot $OUT/$1.png; view > $OUT/$1.json 2>&1; { echo "== $1"; "$P" msg history --json | jq -c '[.history[]|[.summary,.open,.seen]]'; "$P" msg dnd status; } >> $OUT/steps 2>&1; }
at() { view | jq -r "[$1]|first|\"\(.[0]+(.[2]/2|floor)) \(.[1]+(.[3]/2|floor))\""; }
spot() { local p=$(at "$1"); echo "${p:-5 690}"; }
over() { m pointer move $(spot "$1") > /dev/null; }
click() { m pointer click $(spot "$1") ${2:-left} > /dev/null; }
key() { for k in "$@"; do m key $k > /dev/null; sleep .05; done; }
row() { echo ".rows[]|select(.kind==\"entry\" and .summary==\"$1\")|.targets[]|select(.target==\"$2\")|.global"; }
group() { echo ".rows[]|select(.kind==\"group\" and .app==\"$1\")|.targets[]|select(.target==\"$2\")|.global"; }
top() { echo ".rows[0].targets[]|select(.target==\"$1\")|.global"; }

"$P" msg center open > $OUT/first 2>&1; pic empty; key Escape; pic closed
tell Mail 0 "" "Seen before" "an old one" 0 0 0; sleep .3; "$P" msg dismiss --all > /dev/null; sleep .5
"$P" msg center open > /dev/null; pic one; key Escape; sleep .2
# Told while nobody is to be disturbed, they go straight to the history, open.
"$P" msg dnd on > /dev/null
tell chat 0 "" "Ann" "a <b>bold</b> line that is long enough to go on over more than two rows of the panel, so that something of it is cut off at the end of the second one for sure" '6 default Open a Answer b "Mark_as_read"' 0 0
tell chat 0 "" "Ben" "short" '4 yes Yes no No' 0 0
tell disk 0 "" "Disk is full" "Nothing can be saved" 0 '1 urgency y 2' 0
tell job 0 "" "Copying" "3 of 9" '2 stop Stop' '1 value i 33' 0
tell org.example.Mail 0 "" "Iconic" "" '2 default Open' '1 desktop-entry s org.example.Mail' 0
sleep .3; "$P" msg dnd off > /dev/null; "$P" msg center open > /dev/null; pic full
over "$(group chat group)"; pic hover-group
over "$(row Ann entry)"; pic hover-entry
over "$(row Ben dismiss)"; pic hover-dismiss
over "$(row Ben action)"; pic hover-first
over "$(row Ann action)"; pic hover-button
over "$(row "Disk is full" entry)"; pic hover-critical
over "$(top dnd)"; pic hover-switch
over "$(top clear-all)"; pic hover-clear
m pointer move 5 690 > /dev/null; pic left
for i in 1 2 3 4 5 6; do key Down; done; pic down
key Tab Tab; pic tab
key Home; pic home; key End; pic end
key Page_Up; pic page-up
click "$(top dnd)"; pic quiet; click "$(top dnd)"; pic loud
click "$(group chat group)"; pic folded
click "$(group chat group)"; pic unfolded
click "$(row Ben entry)" right; pic cleared
click "$(row "Seen before" dismiss)"; pic crossed
click "$(row Ann action)"; pic acted
"$P" msg center open > /dev/null; sleep .4; click "$(row Copying entry)"; pic visited; "$P" msg dismiss --all > /dev/null
"$P" msg center open > /dev/null; for i in $(seq 9); do tell app$((i%3)) 0 "" "Number $i" "with a body" 0 0 0; done; pic many
"$P" msg dismiss --all > /dev/null; pic many-seen
m pointer scroll $(spot "$(group app0 group)") 0 9 > /dev/null; pic scrolled
key End; pic last; key Home; pic first
m pointer move 5 690 > /dev/null; key Down Down Return; pic key-fold
key Delete; pic key-clear
click "$(top clear-all)"; pic nothing
"$P" msg center toggle > /dev/null; pic toggled
"$P" msg center open --edge bottom > /dev/null; pic bottom; "$P" msg center close > /dev/null; sleep .2
"$P" msg center open --bell 500,1000 > /dev/null; pic bell; "$P" msg center close > /dev/null; sleep .3
kill $BM $EM; wait $BM $EM 2> /dev/null
jq -c '[.member,.payload.data]' < $OUT/bus.raw | sed -E 's/(ActivationToken",\[[0-9]+,)"[^"]+"/\1"TOKEN"/' > $OUT/bus
jq -c 'del(..|.created?,.shown?,.expires?,.at?)' < $OUT/events.raw > $OUT/events
cp $XDG_RUNTIME_DIR/notify.log $OUT/log; rm $OUT/*.raw; leave
