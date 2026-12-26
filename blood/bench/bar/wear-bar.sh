#!/usr/bin/env bash
# wear-bar.sh DIR: both bars in every shipped look and in looks made up here,
# as they start and as they are told to change: screenshots, what they answer
# and what they print. Rust against itself is the control. WHICH: "worn" (the shipped looks, files
# and weights), "odd" (looks with something wrong), or both: each takes a minute or two.
set -u
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../fonts.sh"
DIR=$1; mkdir -p $DIR; rm -rf $DIR/*
RUST=${RUST:?a scootbar}; BLOOD=${BLOOD:?the other scootbar}; S=${SCOOT:?scoot}
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../verdict.sh"; there "$RUST" "$BLOOD" "$S"
DEJA=$(dirname "$FONT")
MONO=$JET
R=$(mktemp -d /tmp/blood-wear-run.XXXX); export XDG_RUNTIME_DIR=$R/run XDG_CONFIG_HOME=$R/cfg SCOOT_LOOK_STATE=$R/state HOME=$R/home
mkdir -p $R/run $R/cfg/scoot $R/state $R/home; chmod 700 $R/run; : > $R/cfg/scoot/config.toml; C=$R/cfg/scoot/bar.toml
$S --headless --width 1280 --height 200 --socket $R/run/ipc.sock > $R/scoot.log 2>&1 & SP=$!
sleep 1.5
export WAYLAND_DISPLAY=$(ls $R/run | grep -E '^wayland-[0-9]+$' | head -1) SCOOT_SOCKET=$R/run/ipc.sock
bars
wear() { mkdir -p $R/state/looks-$1; cat > $R/state/looks-$1/bar.toml; ln -sfn looks-$1 $R/state/look; }
shipped() { LOOKS=${LOOKS:?the shipped looks}; [ -d $R/made-$1 ] || $S look build $LOOKS/$1 --out $R/made-$1 > /dev/null 2>&1; wear $1 < $R/made-$1/bar.toml; }
raw() { perl -MIO::Socket::UNIX -e '$s = IO::Socket::UNIX->new(Peer => $ARGV[0]) or die; print $s "$ARGV[1]\n"; $s->shutdown(1); print while <$s>' $R/run/scootbar-$WAYLAND_DISPLAY.sock "$1"; }
clean() { sed "s#$R#R#g; s#/tmp/blood-wear-run[^/]*#R#g"; }
BIG='left = ["workspaces", "one"]
center = ["clock"]
right = ["two", "three"]
[clock]
format = "%Y"
[button.one]
text = "one ünï"
[button.two]
text = "two → x"
[button.three]
text = "3"
'
as() {
  bar=$1
  B=$([ $bar = blood ] && echo $BLOOD || echo $RUST)
  shot() { sleep .25; $S msg screenshot --no-cursor --out $DIR/$bar-$1.png > /dev/null 2>&1; }
  up() { $B daemon > $DIR/$bar-$1.raw 2>&1 & BP=$!; sleep .7; shot $1-start; }
  down() { $B msg kill > /dev/null 2>&1; gone $BP; clean < $DIR/$bar-$1.raw > $DIR/$bar-$1.log; rm $DIR/$bar-$1.raw; }
  say() { echo "- $2" >> $DIR/$bar-$1.said; raw "$2" 2>&1 | clean >> $DIR/$bar-$1.said; }
  AT='{"protocol":1,"type":"reload-look"}'
}
WHICH=${WHICH:-worn odd}; least=0
if [[ $WHICH == *worn* ]]; then least=$((least + 14))
# These show the time: within one minute.
until [ "$(date +%-S)" -lt 20 ]; do sleep .5; done
for who in rust blood again; do as $who
  # The bar nobody wrote a file for, in every shipped look, and from one to the other.
  rm -f $C $R/state/look
  up bare; shipped afterglow; say bare "$AT"; shot bare-afterglow; shipped linen; say bare '{"protocol":1,"type":"reload-look","fade-ms":200,"easing":"ease-out"}'; sleep .4; shot bare-linen; rm $R/state/look; say bare "$AT"; shot bare-none; down bare
  for l in afterglow linen; do shipped $l; up $l; say $l '{"protocol":1,"type":"query"}'; down $l; done
done
for who in rust blood again; do as $who
  # A file of the reader's own under each.
  for l in afterglow linen; do shipped $l; printf '%s\n' "$BIG" > $C; up own-$l; down own-$l; printf '%s\n[colors]\naccent = "#ff0000"\n[bar]\nradius = 3\nfont = "%s/DejaVuSans.ttf"\n' "$BIG" $DEJA > $C; up mine-$l; down mine-$l; done
  # Weights, and letters the font has not.
  for w in 100 400 650 800; do printf '%s\n[bar]\nfont = "%s"\nfont-weight = %s\nfallback-fonts = ["%s"]\n' "${BIG/→ x/→ ★}" "$MONO/JetBrainsMono[wght].ttf" $w $DEJA/DejaVuSans.ttf > $C; up weight-$w; down weight-$w; done
done; fi
if [[ $WHICH == *odd* ]]; then least=$((least + 25)); for who in rust blood again; do as $who
  # Looks with something wrong with them.
  shipped linen; printf '%s\n' "$BIG" > $C
  n=0; while IFS= read -r line; do n=$((n+1)); shipped afterglow; up odd-$n; printf "$line" | wear odd; say odd-$n "$AT"; shot odd-$n-after; down odd-$n; up odd-$n-from; down odd-$n-from; done <<'END'
[colors]\naccent = "red"
[colors]\naccent = "#00ff00"
[colors
[bar]\nheight = 44\nradius = 9\nshadow = "soft"
[bar]\nheight = 4400
[nonsense]\na = 1
a = 1
[bar]\nfont = "/nowhere.ttf"
[bar]\nfont = "relative.ttf"
[bar]\nfallback-fonts = ["/a.ttf", "/b.ttf", "/c.ttf"]
[bar]\nfont-weight = 700
[workspaces]\ndisplay = "dots"
[effects]\nmotion = "spring"
[bar]\nopacity = 0.3
[clock]\nformat = "%%H"
END
  # A layer of its own, by path.
  printf '%s\n[look]\nlayer = "own/layer.toml"\n' "$BIG" > $C; mkdir -p $R/cfg/scoot/own; cp $R/made-linen/bar.toml $R/cfg/scoot/own/layer.toml; up fixed; cp $R/made-afterglow/bar.toml $R/cfg/scoot/own/layer.toml; say fixed "$AT"; shot fixed-after; rm $R/cfg/scoot/own/layer.toml; say fixed "$AT"; down fixed; up fixed-missing; down fixed-missing
  printf '%s\n' "$BIG" > $C
  # Gone, and in a loop.
  up gone; rm -rf $R/state/look; ln -s nowhere $R/state/look; say gone "$AT"; shot gone-after; down gone
  ln -sfn look $R/state/look; up loop; say loop "$AT"; down loop; rm $R/state/look
  up words; for m in '{"protocol":1,"type":"reload-look","fade-ms":-1}' '{"protocol":1,"type":"reload-look","fade-ms":90000}' '{"protocol":1,"type":"reload-look","easing":"wobble"}' '{"protocol":1,"type":"reload-look","fade-ms":5,"easing":7}' '{"protocol":1,"type":"reload"}'; do say words "$m"; done; down words
done; fi
kill $SP
# Each says in its own words that a file cannot be read, and that there is no sound yet; Rust again
# at every change of the look what it leaves out.
CUT='/no sound server at/d; s/look layer:/look layer/; s/ \(os error [0-9]+\)//; s/(look layer:? [^ ]*bar\.toml: ).*(TOML|does not) parse.*/\1does not parse/; /^( *[0-9]* \|.*|unclosed table.*|)$/d; s/malformed request: .*/malformed request/' DIFF=8 alike $DIR $least '^bare\.log$'; said=$?
rm -rf $R
exit $said
