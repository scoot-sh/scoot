#!/usr/bin/env bash
# notify-shapes.sh RUST BLOOD FONT [SEED [COUNT]]: lays out the same random stacks
# with both programs (examples/shapes of notify-shapes.rs, scootnotify.shapes) and
# compares every place and every row.
set -eu
dir=$(mktemp -d /tmp/blood-notify-shapes-XXXXXX); trap 'rm -rf "$dir"' EXIT
perl "$(dirname "$0")/notify-shapes.pl" "${4:-1}" "${5:-2000}" >"$dir/cases"
"$1" "$3" <"$dir/cases" >"$dir/rust"; "$2" "$3" <"$dir/cases" >"$dir/blood"
# One stack a line, so that differing stacks can be counted.
for who in rust blood; do awk '/^stack/{if(n++)print "";printf "%s",$0;next}{printf "\036%s",$0}END{print ""}' "$dir/$who" >"$dir/$who.1"; done
total=$(wc -l <"$dir/cases"); differ=$(paste -d '\n' "$dir/rust.1" "$dir/blood.1" | awk 'NR%2{a=$0;next}a!=$0{n++}END{print n+0}')
echo "$((total-differ)) of $total stacks the same ($(wc -l <"$dir/rust") lines)"
[ "$(wc -l <"$dir/rust")" -gt "$total" ] || { echo "stacks without rows: proves nothing"; exit 75; }
[ "$differ" = 0 ] || { diff <(tr '\036' '\n' <"$dir/rust.1") <(tr '\036' '\n' <"$dir/blood.1") | head -${LINES_:-40}; exit 1; }
