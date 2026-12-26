#!/usr/bin/env bash
# notify-draw-cost.sh RUST BLOOD: what drawing costs each daemon, in a headless
# scoot of its own at 1280 by 800: memory at rest, with cards and with the center,
# and CPU of all its threads for a card that comes and goes, one that slides in, a
# pointer over the cards, and the center opened and closed. SCALE, LOOK, ROUNDS.
set -u; HERE=$(dirname "$(realpath "$0")"); . $HERE/notify-session.sh
R=$(realpath "$1") B=$(realpath "$2") SC=${SCALE:-1}
cpu() { cat /proc/$DP/task/*/schedstat | awk '{s+=$1}END{printf "%d", s/1000}'; }
pss() { awk '/^Pss:/{print $2}' /proc/$DP/smaps_rollup; }
spent() { local a=$(cpu); "$@"; sleep .3; echo $((($(cpu)-a)/TIMES)); }
come_and_go() { for i in $(seq $TIMES); do tell mail 0 "" "Something new $i" "A body of <b>some</b> length, so that it takes two lines" "2 default Open" 0 60 > /dev/null; sleep .1; done; }
stay() { for i in $(seq $TIMES); do tell mail 1 "" "Something new $i" "A body of <b>some</b> length, so that it takes two lines" 0 0 0 > /dev/null; sleep .03; done; }
wave() { for i in $(seq $TIMES); do $M msg pointer move $((1100 + i % 2 * 60)) $((60 + i % 90)) > /dev/null; done; }
drawer() { for i in $(seq $TIMES); do "$P" msg center open > /dev/null; sleep .1; "$P" msg center close > /dev/null; sleep .1; done; }
for round in $(seq ${ROUNDS:-3}); do for who in RUST BLOOD; do
  P=$R; [ $who = BLOOD ] && P=$B
  session $(perl -e "print int(1280*$SC)") $(perl -e "print int(800*$SC)") 1
  ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null
  [ -n "${LOOK:-}" ] && cp $LOOK $XDG_STATE_HOME/scoot/look/notify.toml
  printf 'rate_burst = 1000\nrate_per_sec = 1000\n' > $XDG_CONFIG_HOME/scoot/notify.toml
  bus; daemon $P || exit 1; DP=${DP:-$D}; sleep 1; r0=$(pss)
  TIMES=1; cold=0; for k in 1 2 3; do sleep ${COLD:-6}; c=$(spent come_and_go); cold=$((cold+c)); done; cold=$((cold/3))
  TIMES=60; one=$(spent come_and_go); sleep 9; r1=$(pss)
  tell mail 0 "" "One" "body" "4 a Reply b Later" 0 0 > /dev/null; tell chat 0 "" "Two" "body" 0 0 0 > /dev/null; tell chat 0 "" "Three" "body" 0 0 0 > /dev/null; sleep 1; r2=$(pss)
  TIMES=300; over=$(spent wave); $M msg pointer move 5 790 > /dev/null; "$P" msg dismiss --all > /dev/null; sleep 1
  TIMES=20; open=$(spent drawer); "$P" msg center open > /dev/null; sleep 1; r3=$(pss); "$P" msg center close > /dev/null; sleep 9; r4=$(pss)
  echo "$who at $SC: PSS KB: fresh $r0, at rest after 60 cards $r1, with 3 cards $r2, with the center $r3, at rest after it $r4; CPU us: a card that comes and goes $one, one after 6 quiet seconds $cold, a pointer move over cards $over, the center opened and closed $open; load $(cut -d' ' -f1 /proc/loadavg)"
  leave; unset DP
done; done
