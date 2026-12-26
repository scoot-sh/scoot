#!/usr/bin/env bash
# notify-hands.sh OUT PROGRAM [SCALE [LOOK [CONFIG]]]: uses the cards with a
# pointer and keeps what the bus and the control socket said, and pictures.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"
OUT=$1 P=$(realpath $2) SC=${3:-1}; mkdir -p $OUT; rm -f $OUT/*
W=$(perl -e "print int(1000*$SC)") H=$(perl -e "print int(700*$SC)")
session $W $H 1; ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null; sleep .3
[ -n "${4:-}" ] && cp $4 $XDG_STATE_HOME/scoot/look/notify.toml
[ -n "${5:-}" ] && cp $5 $XDG_CONFIG_HOME/scoot/notify.toml
bus; daemon $P || exit 1
busctl --address=$DBUS_SESSION_BUS_ADDRESS monitor --json=short --match "type='signal',interface='$N'" > $OUT/bus.raw 2> /dev/null & BM=$!
"$P" msg subscribe > $OUT/events.raw 2> /dev/null & EM=$!
sleep .5; STEP=0
say() { STEP=$((STEP+1)); sleep ${WAIT:-.6}; { echo "== $STEP $1"; "$P" msg list --json | jq -c '[.notifications[]|[.id,.summary,(.expires!=null)]]'; "$P" msg history --json | jq -c '[.history[]|[.id,.open,.seen]]'; "$P" msg stack | jq -c '[.open,.size,[.cards[]|.id]]'; } >> $OUT/steps; }
at() { "$P" msg stack | jq -r "$1|\"\(.[0]+(.[2]*${2:-.5}|floor)) \(.[1]+.[3]/2|floor)\""; }
click() { local p=$(at "$1" ${3:-.5}); m pointer click $p ${2:-left} > /dev/null; }
drag() { local p=($(at '.cards[0].global')); m pointer move ${p[0]} ${p[1]} > /dev/null; m pointer button left press > /dev/null
  for i in $(seq 8); do m pointer move $((p[0]+$1*i/8)) ${p[1]} > /dev/null; sleep .02; done; sleep ${2:-0}; [ -n "${3:-}" ] && shot $OUT/$3.png; m pointer button left release > /dev/null; }
away() { m pointer move 500 690 > /dev/null; }
card() { tell "$1" 0 "" "$2" "body" "${3:-0}" "${4:-0}" "${5:-0}"; }
card a one; card b two '4 default Open del Delete'; card c three '2 yes Yes'; card d four; say shown
click '.cards[0].close.global'; away; say cross
click '.cards[0].buttons[0].global'; away; say button
click '.cards[0].global'; away; say default-action
click '.cards[0].global' middle; away; say middle
card e five '2 default Go'; card f six; card g seven '2 k Keep' '1 resident b true'; say more
click '.cards[0].buttons[0].global'; away; say resident
click '.cards[1].global' right; away; say right
drag 30 .2 held; away; say short-drag
drag 260; away; say long-drag
drag -260; away; say wrong-way
card h eight; card i nine; card j ten; card k eleven; card l twelve; say many
click '.pill.global' left .85; away; say pill
card m short 0 0 700; p=($(at '.cards[0].global')); sleep 1; say expired
card n held 0 0 900; sleep .1; m pointer move $(at '.cards[0].global') > /dev/null; sleep 1.2; say hovered; away; sleep 1; say left
kill $BM $EM; wait $BM $EM 2> /dev/null
jq -c '[.member,.payload.data]' < $OUT/bus.raw | sed -E 's/(ActivationToken",\[[0-9]+,)"[^"]+"/\1"TOKEN"/' > $OUT/bus
jq -c 'del(..|.created?,.shown?,.expires?,.at?)' < $OUT/events.raw > $OUT/events
cp $XDG_RUNTIME_DIR/notify.log $OUT/log; rm $OUT/*.raw; leave
