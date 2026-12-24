#!/usr/bin/env bash
# X programs in the Rust compositor and in the Blood one: the same scenes,
# then each picture pixel by pixel, each answer word by word, and what the X
# client itself was told. The Rust one runs twice, to show what differs
# between two runs of anything.
#
#   TOOLS=PREFIX xwayland-compare.sh BLOOD_SCOOT RUST_SCOOT DIR
#
# PREFIX-python, PREFIX-xterm, PREFIX-xclip and PREFIX-wlclip are nix builds.
set -u
here=$(cd "$(dirname "$0")" && pwd)
blood=$1 rust=$2 dir=$3
[ -z "${ONLY_BLOOD:-}" ] && for run in rust again; do timeout 240 bash "$here/xwayland-try.sh" "$rust" "$dir/$run" "$here/${SCENES:-xwayland-scenes.sh}"; done > "$dir.noise" 2>&1
timeout 240 bash "$here/xwayland-try.sh" "$blood" "$dir/blood" "$here/${SCENES:-xwayland-scenes.sh}" >> "$dir.noise" 2>&1
want=$(grep -oE '\bstep [0-9]+' "$here/${SCENES:-xwayland-scenes.sh}" | wc -l)
for run in rust again blood; do
    [ "$(ls "$dir/$run"/*.png 2> /dev/null | wc -l)" = "$want" ] && [ "$(cat "$dir/$run/state")" = "compositor lives" ] || { echo "$run did not play the $want steps to the end: see $dir/$run"; }
done
pixels() { compare -metric AE "$1" "$2" null: 2>&1 | awk '{print $1}'; }
for f in "$dir"/rust/*.png; do
    n=$(basename "$f" .png)
    a=$(pixels "$f" "$dir/again/$n.png") d=$(pixels "$f" "$dir/blood/$n.png")
    [ "$a" = 0 ] && [ "$d" = 0 ] && { same=$((${same:-0} + 1)); continue; }
    printf '%-24s rust/rust %8s rust/blood %8s %s\n' "$n" "$a" "$d" "$(magick "$f" "$dir/blood/$n.png" -compose difference -composite -alpha off -format '%[fx:round(255*maxima)] %@' info: 2> /dev/null)"
done
echo "pictures: ${same:-0} the same, of $want"
same=0
for f in "$dir"/rust/*.windows; do
    n=$(basename "$f")
    if diff <(grep -v '"pid"' "$f") <(grep -v '"pid"' "$dir/blood/$n") > "$dir/$n.diff"; then same=$((same+1)); rm "$dir/$n.diff"; else echo "answer differs: $n"; fi
done
echo "answers: $same the same"
diff "$dir/rust/a.events" "$dir/again/a.events" > "$dir/control.diff" && echo "events: two Rust runs are the same" || echo "events: two Rust runs differ by $(grep -c '^[<>]' "$dir/control.diff") lines"
diff "$dir/rust/a.events" "$dir/blood/a.events" > "$dir/events.diff" && echo "events: the same" || echo "events: $(grep -c '^[<>]' "$dir/events.diff") lines differ, see $dir/events.diff"
