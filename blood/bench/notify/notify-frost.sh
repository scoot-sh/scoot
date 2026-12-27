#!/usr/bin/env bash
# notify-frost.sh OUT PROGRAM [SCALE [LOOK]]: the cards and the center of one
# notification daemon over a wallpaper, in a headless scoot with a bar, in a look
# that frosts them; the wallpaper changes, transparency is reduced, the corner
# moves. Keeps a picture of each step. LOOKS is where the looks are, BG and BAR
# the wallpaper daemon and the bar, TELL the program that builds a look.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"; . "$(dirname "$(realpath "$0")")/../memory.sh"
OUT=$1 P=$(realpath $2) SC=${3:-1} LOOK=${4:-afterglow}; mkdir -p $OUT; rm -f $OUT/*
LOOKS=${LOOKS:-$HOME/bar-rust/looks} BG=${BG:-$HOME/bar-rust-target/release/scootbg} BAR=${BAR:-$HOME/bar-rust-target/release/scootbar} TELL=${TELL:-$HOME/bin22/scootctl}
for f in $LOOKS/$LOOK $BG $BAR $TELL; do [ -e $f ] || { echo "no $f" >&2; exit 2; }; done
W=$(perl -e "print int(1000*$SC)") H=$(perl -e "print int(700*$SC)")
session $W $H 1; ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null; sleep .3
# By itself: beside the apps it would have each of them read its part first.
cp $TELL $XDG_RUNTIME_DIR/tell; env PATH=/nowhere $XDG_RUNTIME_DIR/tell look build $LOOKS/$LOOK --out $XDG_RUNTIME_DIR/look > $XDG_RUNTIME_DIR/look.log 2>&1
cp "$(find $XDG_RUNTIME_DIR/look -name notify.toml | head -1)" $XDG_STATE_HOME/scoot/look/ || { cat $XDG_RUNTIME_DIR/look.log >&2; close; exit 2; }
C=$XDG_CONFIG_HOME/scoot/notify.toml
[ -n "${FLAT:-}" ] && sed -i 's/^backdrop = .*/backdrop = "none"/' $XDG_STATE_HOME/scoot/look/notify.toml
wall() { magick -seed $1 -size 960x540 plasma:$2 -attenuate .3 +noise Gaussian -strip $XDG_RUNTIME_DIR/$1.png; $BG set $XDG_RUNTIME_DIR/$1.png > /dev/null; }
$BG daemon > /dev/null 2>&1 & GP=$!
for _ in $(seq 100); do $BG query > /dev/null 2>&1 && break; sleep .05; done
wall 1 tomato-steelblue; $BAR daemon --font $FONT > /dev/null 2>&1 & AP=$!
for _ in $(seq 100); do [ -s $XDG_RUNTIME_DIR/scootbg-$WAYLAND_DISPLAY.backdrop/index ] && break; sleep .05; done
bus; daemon $P || { kill $AP $GP; leave; exit 1; }; sleep .5
# The bar has a clock: what it shows is left out.
pic() { sleep ${WAIT:-.9}; kill -0 $D 2> /dev/null || echo "NOTHING RUNS at $1"; shot $XDG_RUNTIME_DIR/shot.png; magick $XDG_RUNTIME_DIR/shot.png -crop +0+$(perl -e "print int(60*$SC)") +repage $OUT/$1.png; "$P" msg stack > $OUT/$1.json 2>&1; }
at() { "$P" msg stack | jq -r "$1|\"\(.[0]+.[2]/2|floor) \(.[1]+.[3]/2|floor)\""; }
memory() { alone $D; }
memory > $OUT/idle-first
tell org.example.Mail 0 "" "One" 'a line that is long enough to be broken into several rows of the card, twice or so' '4 default Open del Delete' 0 0; pic one
tell disk 0 "" "Disk is full" "Nothing can be saved" 0 '1 urgency y 2' 0
for i in 1 2 3; do tell chat$i 0 "" "Number $i" "short" 0 0 0; done; pic many
memory > $OUT/cards; m pointer move $(at '.cards[0].global') > /dev/null; pic hover; m pointer move $(at '.pill.global') > /dev/null 2>&1; pic hover-pill; m pointer move 5 690 > /dev/null
wall 2 gold-navy; pic other-wallpaper
printf '[accessibility]\nreduce-transparency = true\n' > $XDG_CONFIG_HOME/scoot/config.toml; m reload > /dev/null; pic reduced
"$P" msg center open > /dev/null; pic center-reduced
: > $XDG_CONFIG_HOME/scoot/config.toml; m reload > /dev/null; pic center; memory > $OUT/center
"$P" msg center close > /dev/null; pic closed
# With none on screen: the Rust one leaves those that are where they were.
"$P" msg dismiss --all > /dev/null; sleep .7; printf 'anchor = "bottom-left"\nstack = "deck"\n' > $C; "$P" msg reload > /dev/null
for i in 1 2 3 4 5; do tell chat$i 0 "" "Number $i" "short" 0 0 0; done; pic bottom
# They fan out away from a pointer that keeps still: the Rust one learns of that when it moves.
set -- $(at '.cards[0].global'); m pointer move $1 $2 > /dev/null; sleep .6; m pointer move $(($1 + 1)) $2 > /dev/null; pic fanned; m pointer move 990 10 > /dev/null
$BG clear > /dev/null; pic no-wallpaper
"$P" msg dismiss --all > /dev/null; sleep 9; memory > $OUT/idle
kill $AP $GP; wait $AP $GP 2> /dev/null; cp $XDG_RUNTIME_DIR/notify.log $OUT/log; leave
