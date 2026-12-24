#!/usr/bin/env bash
# looks.sh DIR [CASE...]: both bars in every shape, shadow, line, state color,
# workspace display and per-output setting, at two scales: screenshots, the
# layout they tell, and what a click on the bar, its shadow and its corners runs.
set -u
DIR=$1; shift; mkdir -p $DIR; rm -rf $DIR/*
FONT=${FONT:-/nix/store/1l3xh21vqgaivni9jf4gn0v1yyvnnmff-dejavu-fonts-minimal-2.37/share/fonts/truetype/DejaVuSans.ttf}
RUST=${RUST:-~/bar-rust-target/release/scootbar}; BLOOD=${BLOOD:-/tmp/scootbar-blood}; S=~/bar-rust-target/release/scoot
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/ab-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/ab-cfg.XXXX)
mkdir -p $XDG_CONFIG_HOME/scoot; : > $XDG_CONFIG_HOME/scoot/config.toml; C=$XDG_CONFIG_HOME/scoot/bar.toml
export RAN=$XDG_RUNTIME_DIR/ran
$S --headless --outputs 2 --width 700 --height 160 --socket $XDG_RUNTIME_DIR/ipc.sock > $XDG_RUNTIME_DIR/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
NAMES=($($S msg outputs | grep -o '"name":"[^"]*"' | cut -d'"' -f4))
CLICK='{ exec = ["sh", "-c", "echo hit >> $RAN"] }'
# What is in the bar; each case adds to one of the tables.
config() { # bar, colors, workspaces, other
  printf 'left = ["workspaces"%s]\ncenter = ["mid"]\nright = ["one"%s"two", "three"]\n%s\n[bar]\n%s\n[colors]\n%s\n[workspaces]\n%s\n[button.mid]\ntext = "in the middle"\n[button.one]\ntext = "one"\non-click = %s\n[button.two]\ntext = "two"\nmargin = 3\n[button.three]\ntext = "3"\n[button.four]\ntext = "four"\n%s\n' "${LEFT:-}" "${MARK:-, }" "${TOP:-}" "$1" "$2" "$3" "$CLICK" "${4:-}"; }
F='height = 32\nmargin = "14,20,14,20"\nradius = 12\nopacity = 0.8\nspacing = 6'
f() { printf "$F"; }
case_of() { LEFT=; MARK=; TOP=; case $1 in
  plain) config "" "" "" ;;
  dots) config "" "" 'display = "dots"' ;;
  dots-look) config "$(f)" 'accent = "#ff0000"' "$(printf 'display = "dots"\nitem-gap = 5\npill-inset = 2\nactive-color = "#00ff00"\ninactive-color = "#0000ff"\non-right-click = "next"')" ;;
  underline) config 'padding = 10' "" "$(printf 'pill-shape = "underline"\npill-inset = 4\ninactive-color = "#808080"\nactive-color = "#ff8800"')" ;;
  colored) config "" "" "$(printf 'pill-shape = "pill"\ninactive-color = "#808080"\nactive-color = "#ff8800"\non-right-click = "next"')" ;;
  lines) config "$(printf 'spacing = 7\nseparator = 2')" "" "" ;;
  marks) LEFT=', "|", "four"'; MARK=', "|", '; config "$(printf 'spacing = 9\nseparator = 3')" 'dim = "#ff00ff"' "" ;;
  chips) config "$(f; printf '\nchrome = "chips"')" "" "" ;;
  chips-tight) config "$(printf 'height = 20\nchrome = "chips"')" "$(printf 'state-hover = "#ff000080"\nstate-selected = "#00ff00"')" "" ;;
  separators) config "$(f; printf '\nchrome = "separators"')" "" "" ;;
  islands) config "$(f; printf '\nshape = "islands"')" "" "" ;;
  islands-lines) config "$(f; printf '\nshape = "islands"\nchrome = "separators"\nseparator = 2')" 'hairline = "#ff0000"' "" ;;
  island) config "$(f; printf '\nshape = "island"\nchrome = "separators"')" "" "" ;;
  island-round) config "$(printf 'height = 40\nradius = 20\npadding = 4\nshape = "island"\nchrome = "chips"\nfill = "gradient"')" "$(printf 'highlight = "#ffffff80"\nhairline = "#ffffff40"')" "" ;;
  soft) config "$(f; printf '\nshadow = "soft"')" "" "" ;;
  soft-edge) config "$(printf 'shadow = "soft"\nheight = 24')" "" "" ;;
  deep) config "$(f; printf '\nshadow = "deep"\nedge = "bottom"')" "" "" ;;
  deep-opaque) config "$(printf 'height = 30\nradius = 8\nmargin = 4\nshadow = "deep"')" "" "" ;;
  glow) config "$(f; printf '\nshadow = "glow"\nshape = "islands"')" 'accent = "#40ff80"' "" ;;
  gradient) config "$(f; printf '\nfill = "gradient"')" "" "" ;;
  gradient-light) config "$(printf 'fill = "gradient"\nheight = 37')" "$(printf 'background = "#fafafa"\nforeground = "#202020"')" "" ;;
  effects) config "$(f)" "" "" "$(printf '[effects]\nshadow = "soft"\nfill = "gradient"')" ;;
  outputs) TOP=$(printf 'outputs = ["%s"]' "${NAMES[1]}"); config "" "" "" ;;
  output-own) config "$(printf 'spacing = 6\nseparator = 1\nshadow = "soft"\nmargin = 9')" "" "" "$(printf '[output."%s"]\nedge = "bottom"\nheight = 44\nmargin = "5,30"\nfont-size = 20\nleft = ["four", "|", "one"]\nright = ["workspaces"]' "${NAMES[1]}")" ;;
  zone) config "" "" "" "$(printf '[push.x]\nplaceholder = "x"')" | sed 's/"3"/"%Z"/; s/center = \["mid"\]/center = ["clock"]/'; printf '[clock]\nformat = "%%Y %%Z %%z"\n' ;;
  esac; }
CASES=${*:-plain dots dots-look underline colored lines marks chips chips-tight separators islands islands-lines island island-round soft soft-edge deep deep-opaque glow gradient gradient-light effects outputs output-own zone}
for scale in 1 1.5; do for id in 1 2; do $S msg output-scale $id $scale > /dev/null; done; sleep .5; for case in $CASES; do for bar in rust blood again; do
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST); T=$DIR/$bar-$case-$scale; case_of $case > $C; : > $RAN
  shot() { sleep .3; for id in 1 2; do $S msg screenshot --output $id --no-cursor --out $T-$1-$id.png > /dev/null 2>&1; done; }
  ask() { echo "- $*" >> $T.said; $B msg "$@" >> $T.said 2>&1; echo $? >> $T.said; }
  $S msg pointer move 350 100 > /dev/null; $S msg action workspace 1 > /dev/null 2>&1
  TZ=$([ $case = zone ] && echo America/New_York || echo UTC) $B daemon --font $FONT > $T.log 2>&1 & BP=$!; sleep .7; shot first; ask layout; ask query
  $S msg action workspace 2 > /dev/null 2>&1; shot second
  X=$($B msg layout | tr '{' '\n' | grep '"id":"one"' | head -1 | grep -o '"x":[0-9]*' | cut -d: -f2); Y=$($B msg layout | tr '{' '\n' | grep '"id":"one"' | head -1 | grep -o '"y":[0-9]*' | cut -d: -f2); H=$($B msg layout | tr '{' '\n' | grep '"id":"one"' | head -1 | grep -o '"height":[0-9]*' | cut -d: -f2)
  if [ -n "$X" ]; then
    $S msg pointer move $((X+6)) $((Y+5)) > /dev/null; shot lit
    # On it, on its last row, and just above and below the bar.
    for y in $((Y+5)) $((Y+H-1)) $((Y-3)) $((Y+H+2)); do [ $y -lt 0 ] || $S msg pointer click $((X+6)) $y > /dev/null 2>&1; sleep .12; echo "$((y-Y)) $(wc -l < $RAN)" >> $T.clicks; done
    # A dot or a number, and the corners of the first bar.
    W=$($B msg layout | tr '{' '\n' | grep '"id":"workspaces"' | head -1 | grep -o '"x":[0-9]*' | cut -d: -f2)
    $S msg pointer click $((W+12)) $((Y+H/2)) > /dev/null 2>&1; shot switched
    $S msg pointer move $((W+12)) $((Y+H/2)) > /dev/null; shot on-spaces
  fi
  $B msg kill > /dev/null; wait $BP
done; done; done
kill $SP
cd $DIR; for with in again blood; do n=0; bad=0; for f in rust-*; do o=$with-${f#rust-}; case $f in *.png) n=$((n+1)); r=$(magick compare -metric AE $f $o null: 2>&1 | cut -d' ' -f1); [ "$r" = 0 ] || { bad=$((bad+1)); m=$(magick $f $o -compose difference -composite -format '%[fx:maxima*255]' info:); echo "$with: ${f#rust-}: $r pixels differ, by up to $m"; } ;; *) cmp -s $f $o || { echo "$with: ${f#rust-} differs"; diff $f $o | cut -c1-300 | head -8; } ;; esac; done; echo "$with: $n screenshots, $bad differ"; done
rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME
