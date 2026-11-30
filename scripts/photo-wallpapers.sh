#!/bin/sh
# Fetches the photo wallpaper test set (lab/photos.json) into a cache, for
# the design lab's photo scene and scripts/default-desktop-shot.sh
# (WALLPAPER=...). Unsplash License photos: test examples only, never
# shipped (see lab/README.md, Photo wallpapers).
#
# Usage:
#
#   sh scripts/photo-wallpapers.sh            # fetch what is missing
#   sh scripts/photo-wallpapers.sh --list     # print id and path, one a line
#
# Each photo lands in its own directory, CACHE/ID/photo.jpg, made empty
# before the download and checked against the sha256 pinned in
# lab/photos.json; a file that does not match is deleted, not kept.
# Nothing in the cache is ever executed. CACHE is
# ${SCOOT_PHOTO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/scoot-lab/photos}.
set -eu
REPO=$(cd "$(dirname "$0")/.." && pwd)
CACHE=${SCOOT_PHOTO_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/scoot-lab/photos}
MANIFEST=$REPO/lab/photos.json
command -v curl >/dev/null 2>&1 || { echo "photo-wallpapers: needs curl"; exit 2; }
command -v sha256sum >/dev/null 2>&1 || { echo "photo-wallpapers: needs sha256sum"; exit 2; }
# id, url and sha256 a line, read with the shell alone (no jq): the
# manifest keeps each photo on one line for this.
entries=$(sed -n 's/.*"id": "\([a-z-]*\)".*"image": "\([^"]*\)", "sha256": "\([0-9a-f]*\)".*/\1 \2 \3/p' "$MANIFEST")
[ -n "$entries" ] || { echo "photo-wallpapers: no photos in $MANIFEST"; exit 1; }
if [ "${1:-}" = --list ]; then
  echo "$entries" | while read -r id _ _; do echo "$id $CACHE/$id/photo.jpg"; done
  exit 0
fi
echo "$entries" | while read -r id url sum; do
  dir=$CACHE/$id
  if [ -f "$dir/photo.jpg" ] && echo "$sum  $dir/photo.jpg" | sha256sum -c --status; then
    echo "$id: cached"
    continue
  fi
  rm -rf "$dir"; mkdir -p "$dir"
  curl -sS -f -m 120 --max-filesize 20000000 -o "$dir/photo.jpg" "$url"
  if ! echo "$sum  $dir/photo.jpg" | sha256sum -c --status; then
    rm -rf "$dir"
    echo "photo-wallpapers: $id does not match its pinned sha256 (the CDN's bytes changed): refresh lab/photos.json"
    exit 1
  fi
  echo "$id: fetched"
done
