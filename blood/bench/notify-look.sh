#!/usr/bin/env bash
# notify-look.sh OUT PROGRAM [SCALE [LOOK [CONFIG]]]: shows scenes of cards by one
# daemon in a headless scoot and keeps a picture of each. LOOK and CONFIG are
# files. Times of day would differ: cards tell their age.
set -u; . "$(dirname "$(realpath "$0")")/notify-session.sh"
OUT=$1 P=$(realpath $2) SC=${3:-1}; mkdir -p $OUT; rm -f $OUT/*.png
W=$(perl -e "print int(1000*$SC)") H=$(perl -e "print int(700*$SC)")
session $W $H 1; ID=$(m outputs | grep -oE '"id": ?[0-9]+' | head -1 | grep -oE "[0-9]+"); m output-scale $ID $SC > /dev/null; sleep .3
[ -n "${4:-}" ] && cp $4 $XDG_STATE_HOME/scoot/look/notify.toml
[ -n "${5:-}" ] && cp $5 $XDG_CONFIG_HOME/scoot/notify.toml
bus; daemon $P || exit 1
pic() { sleep ${WAIT:-.5}; shot $OUT/$1.png; "$P" msg stack > $OUT/$1.json 2>&1; }
clean() { "$P" msg dismiss --all > /dev/null; sleep .4; }
tell org.example.Mail 0 "" "One <b>&amp;" 'a <b>bold</b> <i>slanted</i> <u>under</u> &lt;x&gt; and a line that is long enough to be broken into several rows of the card, twice or so' '4 default Open del Delete' '1 urgency y 1' 0; pic one
tell chat 0 "" "A second title that is much too long for a single line and has to go on in the next one" "short" '6 default Open a Answer b Mark' '1 urgency y 1' 0; pic two
tell disk 0 "" "Disk is full" "Nothing can be saved" 0 '1 urgency y 2' 0; pic critical
tell more 0 "" "Fourth" "" 0 0 0; tell more 0 "" "Fifth" "body" 0 0 0; pic many; clean
tell volume 0 "" "Volume" "" 0 '1 value i 40' 0; pic value; tell job 0 "" "Copying" "3 of 9" '2 stop Stop' '2 value i 33 urgency y 2' 0; pic bar; clean
tell pix 0 "" "With pixels" "and a body" 0 '1 image-data (iiibiiay) 2 2 8 true 8 4 16 255 0 0 255 0 255 0 255 0 0 255 255 255 255 0 128' 0; pic image; clean
cat $XDG_RUNTIME_DIR/notify.log > $OUT/log; leave
