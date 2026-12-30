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
. "$here/../verdict.sh"; there "$blood" "$rust"
[ -z "${ONLY_BLOOD:-}" ] && for run in rust again; do timeout 240 bash "$here/xwayland-try.sh" "$rust" "$dir/$run" "$here/${SCENES:-xwayland-scenes.sh}"; done > "$dir.noise" 2>&1
timeout 240 bash "$here/xwayland-try.sh" "$blood" "$dir/blood" "$here/${SCENES:-xwayland-scenes.sh}" >> "$dir.noise" 2>&1
want=$(grep -oE '\bstep [0-9]+' "$here/${SCENES:-xwayland-scenes.sh}" | wc -l)
for run in rust again blood; do
    [ "$(ls "$dir/$run"/*.png 2> /dev/null | wc -l)" = "$want" ] && [ "$(cat "$dir/$run/state")" = "compositor lives" ] || { echo "$run did not play the $want steps to the end: see $dir/$run"; exit 1; }
done
CUT='/"pid"/d' alike "$dir" "$want" '^(log|memory|play.sh|.*err)$'
