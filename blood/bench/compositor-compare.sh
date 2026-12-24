#!/usr/bin/env bash
# The Rust compositor against the Blood one: the same windows and actions,
# then every picture pixel by pixel and every answer word by word. The Rust
# one also runs twice, to show what differs between two runs of anything.
#
#   compositor-compare.sh BLOOD_SCOOT RUST_SCOOT BAR DIR
set -u
here=$(cd "$(dirname "$0")" && pwd)
blood=$1 rust=$2 bar=$3 dir=$4
if [ -z "${ONLY_BLOOD:-}" ]; then
    timeout 120 bash "$here/compositor-run.sh" "$rust" "$dir/rust" "$bar"
    timeout 120 bash "$here/compositor-run.sh" "$rust" "$dir/again" "$bar"
fi
timeout 120 bash "$here/compositor-run.sh" "$blood" "$dir/blood" "$bar"
# Three runs that all failed look alike too.
for run in rust again blood; do
    [ "$(ls "$dir/$run"/*.png 2> /dev/null | wc -l)" = 35 ] && [ "$(cat "$dir/$run/bar.state")" = $'bar lives\ncompositor lives' ] || { echo "$run did not play the 35 steps to the end: see $dir/$run"; exit 1; }
done
pixels() { compare -metric AE "$1" "$2" null: 2>&1 | awk '{print $1}'; }
where() { magick "$1" "$2" -compose difference -composite -alpha off -format '%[fx:round(255*maxima)] %@' info: 2> /dev/null; }
printf '%-16s %12s %12s  %s\n' step 'rust/rust' 'rust/blood' 'largest difference, and where'
for f in "$dir"/rust/*.png; do
    n=$(basename "$f" .png)
    d=$(pixels "$f" "$dir/blood/$n.png")
    printf '%-16s %12s %12s  %s\n' "$n" "$(pixels "$f" "$dir/again/$n.png")" "$d" "$([ "$d" = 0 ] || where "$f" "$dir/blood/$n.png")"
done
same=0; other=0
for f in "$dir"/rust/*.windows "$dir"/rust/*.said "$dir"/rust/outputs; do
    n=$(basename "$f")
    if diff <(grep -v '"pid"' "$f") <(grep -v '"pid"' "$dir/blood/$n") > "$dir/$n.diff"; then same=$((same+1)); rm "$dir/$n.diff"; else other=$((other+1)); echo "differs: $n"; fi
done
echo "answers: $same the same, $other different"
paste "$dir/rust/memory" "$dir/blood/memory"
cat "$dir/rust/bar.state" "$dir/blood/bar.state" "$dir/blood/errors"
