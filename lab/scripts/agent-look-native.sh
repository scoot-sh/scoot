#!/bin/sh
# The native half of scripts/agent-look.mjs: the look an agent exported from
# the lab, checked and shown by scoot itself.
#
#   BIN=<dir with scoot, scoot-look, scootbg, scootbar, scootnotify, scootlaunch> \
#     sh lab/scripts/agent-look-native.sh OUTDIR/NAME.zip OUTDIR
#
# BIN is result/bin of this checkout if it is not set, as `nix build` leaves it.
#
# Unpacks the bundle into OUTDIR/looks/ (the zip holds scoot-looks/NAME/),
# runs `scoot look validate` on it (OUTDIR/validate.txt), then takes the
# zero-config default-desktop shot with that look applied
# (scripts/default-desktop-shot.sh with LOOKS_DIR pointing at it):
# OUTDIR/NAME-desktop.png, beside the lab's OUTDIR/lab-desktop.png. Needs
# python3 (to unzip), foot, busctl and dbus-daemon on PATH, as the shot
# script does (`devenv shell` has them all).
set -eu
ZIP=${1:?bundle zip}; OUT=${2:?output dir}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
BIN=${BIN:-$REPO/result/bin}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
rm -rf "$OUT/looks"
mkdir -p "$OUT/looks"
python3 -I -c 'import sys, zipfile
z = zipfile.ZipFile(sys.argv[1])
for n in z.namelist():
    # Only the bundle layout, never a path that leaves the folder.
    if not n.startswith("scoot-looks/") or ".." in n.split("/") or n.startswith("/"):
        sys.exit("unexpected entry in the bundle: " + n)
z.extractall(sys.argv[2])' "$ZIP" "$OUT/looks"
DIR=$(ls -d "$OUT"/looks/scoot-looks/*/ | head -n 1)
NAME=$(basename "$DIR")
# The looks catalog is the bundle's folder: scoot-looks/ holds just this look.
# Not piped through tee: a pipe's status is tee's, and an invalid look must stop here.
status=0
"$BIN/scoot" look validate "$DIR" >"$OUT/validate.txt" 2>&1 || status=$?
cat "$OUT/validate.txt"
if [ "$status" -ne 0 ]; then
  echo "agent-look-native: scoot look validate failed ($status): $DIR" >&2
  exit "$status"
fi
LOOKS_DIR=$OUT/looks/scoot-looks BIN=$BIN sh "$REPO/scripts/default-desktop-shot.sh" "$NAME" "$OUT"
echo "native: $OUT/$NAME-desktop.png"
