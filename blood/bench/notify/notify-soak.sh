#!/usr/bin/env bash
# notify-soak.sh DAEMON [SESSIONS [AT ONCE]]: the daemon through cards, quiet times,
# a pointer over the cards and the center opened and closed, with motion, again and
# again and several at once, as heap damage shows only under load. Says for each
# session whether the daemon lived; ends with 1 if one did not.
set -u; HERE=$(dirname "$(realpath "$0")"); P0=$(realpath "$1")
if [ -z "${SOAK:-}" ]; then
  T=$(mktemp -d); for j in $(seq ${3:-5}); do SOAK=$j bash "$HERE/notify-soak.sh" "$P0" ${2:-6} > $T/$j 2>&1 & done; wait
  cat $T/*; echo "$(cat $T/* | grep -c ' lived$') lived, $(cat $T/* | grep -c DIED) died"; [ "$(cat $T/* | grep -c ' lived$')" = $((${2:-6} * ${3:-5})) ]; s=$?; rm -r $T; exit $s
fi
. $HERE/notify-session.sh; . $HERE/../verdict.sh
one() { tell mail 0 "" "Something new $1" "A body of <b>some</b> length, so that it takes two lines" "2 default Open" 0 60; }
ok() { kill -0 $D 2> /dev/null || { at="$*"; return 1; }; }
run() {
  sleep 1; m screenshot --no-cursor --out $XDG_RUNTIME_DIR/none.png > /dev/null; tell mail 0 "" "Something new" "A body" 0 0 0; sleep .8; m screenshot --no-cursor --out $XDG_RUNTIME_DIR/card.png > /dev/null
  seen $XDG_RUNTIME_DIR/none.png $XDG_RUNTIME_DIR/card.png || { at="its first card, which nobody sees"; return; }
  "$P0" msg dismiss --all > /dev/null
  for k in 1 2 3; do sleep 6; one 1; sleep .4; ok cold $k || return; done
  for i in $(seq 60); do one $i; sleep .1; done; ok cards || return; sleep 6; ok quiet || return
  tell mail 0 "" "One" "body" "4 a Reply b Later" 0 0; tell chat 0 "" "Two" "body" 0 0 0; tell chat 0 "" "Three" "body" 0 0 0; sleep 1
  for i in $(seq 300); do m pointer move $((1100 + i % 2 * 60)) $((60 + i % 90)) > /dev/null; done; m pointer move 5 790 > /dev/null
  "$P0" msg dismiss --all > /dev/null; sleep 1; ok pointer || return
  for i in $(seq 20); do for how in open close; do "$P0" msg center $how > /dev/null 2>&1; sleep .1; ok $how $i || return; done; done
  # The cards leave while the center comes in.
  for i in $(seq 10); do tell mail 0 "" "One" "body" 0 0 0; tell chat 0 "" "Two" "body" 0 0 0; sleep .5; "$P0" msg dismiss --all > /dev/null; "$P0" msg center open > /dev/null 2>&1; sleep .6; ok both $i || return; "$P0" msg center close > /dev/null 2>&1; sleep .1; done
  sleep 6; ok rest
}
for r in $(seq $2); do
  session 1280 800 1; cp $HERE/notify-looks/moving.toml $XDG_STATE_HOME/scoot/look/notify.toml
  printf 'rate_burst = 1000\nrate_per_sec = 1000\n' > $XDG_CONFIG_HOME/scoot/notify.toml
  bus; daemon $P0; at=; run
  if [ -n "$at" ]; then kill $D 2> /dev/null; wait $D; echo "$SOAK.$r DIED at $at, status $?"; grep -v 'cannot reach the bar' $XDG_RUNTIME_DIR/notify.log | head -40; else echo "$SOAK.$r lived"; fi
  leave 2> /dev/null
done
