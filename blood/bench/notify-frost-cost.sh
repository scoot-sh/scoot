#!/usr/bin/env bash
# notify-frost-cost.sh RUST BLOOD [ROUNDS]: processor time of either daemon in a
# frosted look and in the same with a plain fill: for a pointer that goes from one
# card to the next, for a card that comes and goes, for a new wallpaper. Medians.
# OUT, a folder that keeps the rounds, so that several short runs make one; HOW, one look only.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"
R=$1 B=$2 T=${TELL:-$HOME/bin22/scootctl} LOOKS=${LOOKS:-$HOME/bar-rust/looks} BG=${BG:-$HOME/bar-rust-target/release/scootbg}
cpu() { local t=0 n; for f in /proc/$D/task/*/schedstat; do read -r n _ < $f; t=$((t + n)); done; echo $t; }
median() { sort -n | awk '{a[NR]=$1}END{print a[int((NR+1)/2)]}'; }
one() { # PROGRAM frosted|none
  session 1920 1080 1; cp $T $XDG_RUNTIME_DIR/tell; env PATH=/nowhere $XDG_RUNTIME_DIR/tell look build $LOOKS/afterglow --out $XDG_RUNTIME_DIR/look > /dev/null 2>&1
  sed "s/^backdrop = .*/backdrop = \"$2\"/" "$(find $XDG_RUNTIME_DIR/look -name notify.toml | head -1)" > $XDG_STATE_HOME/scoot/look/notify.toml
  $BG daemon > /dev/null 2>&1 & GP=$!; for _ in $(seq 100); do $BG query > /dev/null 2>&1 && break; sleep .05; done
  for i in 1 2; do magick -seed $i -size 1920x1080 plasma:tomato-steelblue -strip $XDG_RUNTIME_DIR/$i.png; done; $BG set $XDG_RUNTIME_DIR/1.png > /dev/null
  bus; daemon $1 || exit 1; for i in 1 2 3; do tell app$i 0 "" "Number $i" "a line" 0 0 0; done; sleep 1
  local p q a b c d; read -r p q <<< "$("$1" msg stack | jq -r '[.cards[0,1].global|"\(.[0]+50),\(.[1]+30)"]|join(" ")')"
  a=$(cpu); for i in $(seq 20); do $M msg pointer move ${p/,/ } > /dev/null; sleep .03; $M msg pointer move ${q/,/ } > /dev/null; sleep .03; done; b=$(cpu)
  $M msg pointer move 5 1000 > /dev/null; sleep .3; c=$(cpu); $BG set $XDG_RUNTIME_DIR/2.png > /dev/null; sleep .7; d=$(cpu)
  "$1" msg dismiss --all > /dev/null; sleep 1; local e=$(cpu); for i in 1 2 3 4 5; do tell app 0 "" "Number $i" "a line" 0 0 0; sleep .5; "$1" msg dismiss --all > /dev/null; sleep .5; done; local f=$(cpu)
  echo "$(((b - a) / 40000)) $(((d - c) / 1000)) $(((f - e) / 5000))"; kill $GP; wait $GP 2> /dev/null; leave
}
if [ -n "${OUT:-}" ]; then O=$OUT; mkdir -p $O; else O=$(mktemp -d /tmp/blood-notify-frost-cost.XXXX); trap 'rm -rf $O' EXIT; fi; echo "load $(cut -d' ' -f1 /proc/loadavg)"
for _ in $(seq ${3:-3}); do for who in rust blood; do for how in ${HOW:-frosted none}; do P=$R; [ $who = blood ] && P=$B; one $P $how >> $O/$who-$how 2> /dev/null; done; done; done
for f in $O/*; do echo "$(basename $f): a move to another card $(cut -d' ' -f1 $f | median) us, a new wallpaper $(cut -d' ' -f2 $f | median) us, a card that comes and goes $(cut -d' ' -f3 $f | median) us"; done; echo "load $(cut -d' ' -f1 /proc/loadavg)"
