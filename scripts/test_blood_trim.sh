#!/usr/bin/env bash
# Whether scripts/blood-trim deletes what it says and nothing else. Its own cache folder,
# with files of a few MB instead of stores; no compiler. About a second.
set -euo pipefail
trim=$(cd "$(dirname "$0")" && pwd)/blood-trim
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export BLOOD_CACHE_DIR=$dir/cache TMPDIR=$dir
v1=$BLOOD_CACHE_DIR/v1
bad=0
ok() { if eval "$2"; then echo "ok: $1"; else bad=1; echo "FAILED: $1"; find "$dir/cache" -maxdepth 5; fi; }
# store FOLDER MINUTES: 600 MB on paper would be slow, so 6 MB, and the limit is scaled below.
store() {
    mkdir -p "$1/k2-cache"
    head -c 6000000 /dev/zero >"$1/k2-cache/memo.pack"
    touch -d "$2 minutes ago" "$1/k2-cache" 2>/dev/null || touch -t "$(date -v-"$2"M +%Y%m%d%H%M)" "$1/k2-cache"
}
origin() { mkdir -p "$1"; printf '{"version":1,"physical_path":"%s"}\n' "$2" >"$1/origin"; }

where=$("$trim" --where)
ok "it names one folder for a checkout" '[ "$where" = "$("$trim" --where)" ] && [ -f "$where/origin" ]'
mkdir -p "$dir/here/scripts" "$dir/else/blood" "$v1/pkgs/some" "$v1/objs/aa" "$where/proved" "$where/programs/bin"
touch "$v1/pkgs/some/file" "$v1/objs/aa/x" "$where/proved/scoot" "$where/programs/bin/scoot"
# A checkout that was seen, by any run, and is gone now.
mkdir -p "$dir/not-there/scripts"; touch "$dir/here/scripts/blood-trim" "$dir/not-there/scripts/blood-trim"
origin "$v1/ws/gone" "$dir/not-there"; store "$v1/ws/gone/f36" 1
"$trim" >/dev/null; rm -r "$dir/not-there"
origin "$v1/ws/here" "$dir/here"; store "$v1/ws/here/f36" 60
# Of the time when the workspace was the folder blood/, which this checkout has no more.
origin "$v1/ws/was" "$dir/here/blood"; store "$v1/ws/was/f36" 1
# Other projects: one that is there, one that is gone, and one that is called like ours.
origin "$v1/ws/other" "$dir/else"; store "$v1/ws/other/f36" 90
origin "$v1/ws/other-gone" "$dir/lost/blood"; store "$v1/ws/other-gone/f36" 90
origin "$v1/ws/other-blood" "$dir/else/blood"; store "$v1/ws/other-blood/f36" 90
others() { [ -e "$v1/ws/other/f36/k2-cache" ] && [ -e "$v1/ws/other-gone/f36/k2-cache" ] && [ -e "$v1/ws/other-blood/f36/k2-cache" ]; }
store "$where/tests/bar" 90; store "$where/programs/kept-scoot" 30; store "$where/tests/ui" 2
mkdir -p "$BLOOD_CACHE_DIR/scoot/half.gone123" "$dir/blood-fresh.old" "$dir/blood-fresh.new"
touch -t 202001010000 "$dir/blood-fresh.old"
"$trim" 1 >"$dir/said"
ok "a store of a checkout that is gone goes" '[ ! -e "$v1/ws/gone" ]'
ok "so does one of a folder blood/ that is gone" '[ ! -e "$v1/ws/was" ]'
ok "what was half deleted goes" '[ ! -e "$BLOOD_CACHE_DIR/scoot/half.gone123" ]'
ok "what a killed run left goes, a fresh one stays" '[ ! -e "$dir/blood-fresh.old" ] && [ -e "$dir/blood-fresh.new" ]'
ok "below the limit all others stay" '[ -e "$v1/ws/here/f36" ] && [ -e "$where/tests/bar" ] && [ -e "$where/programs/kept-scoot" ]'
"$trim" 0 >"$dir/said"
ok "over the limit what is not in use goes" '[ ! -e "$v1/ws/here/f36" ] && [ ! -e "$where/tests/bar" ] && [ ! -e "$where/programs/kept-scoot" ]'
ok "one of the last ten minutes stays" '[ -e "$where/tests/ui/k2-cache/memo.pack" ]'
ok "stores of other projects stay" others
ok "and are not counted" 'grep -q "take 5 MB\|take 6 MB" "$dir/said"'
ok "so do packages, notes and programs" '[ -e "$v1/pkgs/some/file" ] && [ -e "$where/proved/scoot" ] && [ -e "$where/programs/bin/scoot" ]'
# The oldest goes first: two of 600 MB are over one gigabyte, and only one may go.
rm -rf "$where/tests/ui"
for s in "old 90" "new 30"; do
    set -- $s
    mkdir -p "$where/tests/$1/k2-cache"
    big=$where/tests/$1/k2-cache/memo.pack
    # Its room is what counts, not what is in it.
    fallocate -l 600000000 "$big" 2>/dev/null || head -c 600000000 /dev/zero >"$big"
    touch -d "$2 minutes ago" "$where/tests/$1/k2-cache" 2>/dev/null || touch -t "$(date -v-"$2"M +%Y%m%d%H%M)" "$where/tests/$1/k2-cache"
done
"$trim" 1 >"$dir/said"
ok "the one that was not used for longest goes first" '[ ! -e "$where/tests/old" ] && [ -e "$where/tests/new" ]'
# Two runs at once may each put a store of the same name aside: as one name, one moves its into the other's.
rm -rf "$where/tests/new"; mkdir "$dir/bin"
printf '#!/bin/sh\necho "$2" >>"%s/aside"\nexec "%s" "$@"\n' "$dir" "$(command -v mv)" >"$dir/bin/mv"; chmod +x "$dir/bin/mv"
for _ in 1 2; do store "$where/tests/same" 90; PATH=$dir/bin:$PATH "$trim" 0 >"$dir/said"; done
ok "each run puts aside what it deletes under a name of its own" '[ "$(grep -c "/same\.gone" "$dir/aside")" = 2 ] && [ "$(grep "/same\.gone" "$dir/aside" | sort -u | wc -l)" -eq 2 ]'
got=0; "$trim" many 2>/dev/null || got=$?
ok "a limit that is no number is refused" '[ $got = 2 ]'
exit $bad
