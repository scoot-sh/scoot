#!/usr/bin/env bash
# The docs site's homepage tour and the README's poster, from a promo set
# (scripts/promo-shots.sh). How and when to run it: dev/promo-shots.md.
#
#   scripts/promo-site-assets.sh --built-from COMMIT [--poster-at SECONDS] SET
#
# SET is a promo set (OUT/LOOK/latest) made with release binaries, a pinned
# PROMO_COMMIT and a clean checkout, in afterglow (the captions credit its
# wallpaper). COMMIT is the commit the binaries were built from; it must be
# a commit in this repo. The script writes:
#
#   site/public/tour/tour.webm         VP9, 1280x720, no audio
#   site/public/tour/tour.mp4          H.264, 1280x720, no audio, faststart
#   site/public/tour/tour-poster.webp  the frame at --poster-at (default 9.5 s)
#   site/public/tour/tour.json         provenance: COMMIT, the set's run.json
#   docs/assets/tour-poster.webp       the same frame with a play badge
#
# and points the commit link in the site homepage's (HTML) and the README's
# (Markdown) tour captions at COMMIT. It encodes into a scratch dir and moves the files
# into place only once every one is made and within its budget, so a
# refused or failed run writes nothing. --built-from must be on origin/main
# when the clone has that ref.
#
# Environment:
#   PROMO_SITE_REPO            the repo to write into (default: this
#                              script's checkout)
#   PROMO_SITE_MAX_VIDEO_BYTES the budget for each video (default 3000000,
#                              the same as site/scripts/test-tour-hero.mjs)
set -euo pipefail

die() { echo "promo-site-assets: $*" >&2; exit 1; }
usage="usage: promo-site-assets.sh --built-from COMMIT [--poster-at SECONDS] SET"
REPO=${PROMO_SITE_REPO:-$(cd "$(dirname "$0")/.." && pwd)}
MAX_VIDEO=${PROMO_SITE_MAX_VIDEO_BYTES:-3000000}
MAX_POSTER=250000
WIDTH=1280 HEIGHT=720
INDEX=site/src/content/docs/index.md
README=README.md
# The caption's commit link, as Markdown (README) or as HTML (the homepage).
# shellcheck disable=SC2016 # the backticks are Markdown, not expansions
MD_LINK='\[`[0-9a-f]{8}`\]\(https://github\.com/scoot-sh/scoot/commit/[0-9a-f]{40}\)'
HTML_LINK='<a href="https://github\.com/scoot-sh/scoot/commit/[0-9a-f]{40}"><code>[0-9a-f]{8}</code></a>'

built_from="" poster_at=9.5 set=""
while [ $# -gt 0 ]; do
  case "$1" in
    --built-from) built_from=${2:-}; shift 2 || die "$usage" ;;
    --poster-at) poster_at=${2:-}; shift 2 || die "$usage" ;;
    -h|--help) echo "$usage"; exit 0 ;;
    -*) die "unknown option '$1'; $usage" ;;
    *) [ -z "$set" ] || die "$usage"; set=$1; shift ;;
  esac
done
[ -n "$built_from" ] && [ -n "$set" ] || die "$usage"
[[ "$poster_at" =~ ^[0-9]+(\.[0-9]+)?$ ]] || die "--poster-at takes seconds, not '$poster_at'"
for tool in ffmpeg ffprobe jq git; do
  command -v "$tool" >/dev/null || die "needs $tool on PATH"
done

# --- What the set is: refuse anything the captions would misdescribe. ---
[ -d "$set" ] || die "no set at $set"
[ -f "$set/clips/tour.mp4" ] || die "$set has no clips/tour.mp4 (make it with promo-shots.sh clips or --stitch)"
[ -f "$set/run.json" ] || die "$set has no run.json, so where it came from is unknown"
run=$set/run.json
# Checked once here: a die inside field()'s $(...) would only end that
# subshell, and the refusal that follows would blame the wrong thing.
jq empty "$run" 2>/dev/null || die "$run is not JSON"
jq -se 'length == 1 and (.[0] | type == "object")' "$run" >/dev/null 2>&1 \
  || die "$run is not one JSON object"
field() { jq -r "$1 | if . == null then \"\" else tostring end" "$run"; }
[ "$(field .binaries)" = release ] \
  || die "$set was not made with release binaries (run.json binaries: '$(field .binaries)'); a --stitch set records none, so pass the set that recorded the clips"
[ "$(field .commit_pinned)" = true ] \
  || die "$set shows an unpinned commit; re-run promo-shots.sh with PROMO_COMMIT set to a good-looking one"
[ "$(field .checkout_had_uncommitted_changes)" = false ] \
  || die "$set was made from a checkout with uncommitted changes; make it from a clean main"
[ "$(field .look)" = afterglow ] \
  || die "$set is in look '$(field .look)'; the captions credit afterglow's wallpaper, so only an afterglow set fits"
full=$(git -C "$REPO" rev-parse --verify --quiet "$built_from^{commit}") \
  || die "--built-from '$built_from' is not a commit in $REPO"
# The tour must come from main. Checked against origin/main when this clone
# has it (a fetch keeps it current); a clone without it skips the check.
if git -C "$REPO" rev-parse --verify --quiet refs/remotes/origin/main >/dev/null; then
  git -C "$REPO" merge-base --is-ancestor "$full" refs/remotes/origin/main \
    || die "--built-from ${full:0:8} is not on origin/main; record the tour from main (git fetch first if it just landed)"
fi
for f in "$INDEX" "$README"; do
  [ -f "$REPO/$f" ] || die "no $f in $REPO"
  grep -Eq "$MD_LINK|$HTML_LINK" "$REPO/$f" || die "$f has no tour caption commit link to update"
done

# --- Encode into scratch; nothing in the repo changes until all is made. ---
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
src=$set/clips/tour.mp4
scale="scale=$WIDTH:$HEIGHT:flags=lanczos,format=yuv420p"
ffmpeg -nostdin -v error -y -i "$src" -an -vf "$scale" \
  -c:v libvpx-vp9 -b:v 0 -crf 40 -row-mt 1 -deadline good -cpu-used 2 "$work/tour.webm" \
  || die "the WebM encode failed"
ffmpeg -nostdin -v error -y -i "$src" -an -vf "$scale" \
  -c:v libx264 -preset slow -crf 26 -movflags +faststart "$work/tour.mp4" \
  || die "the MP4 encode failed"
ffmpeg -nostdin -v error -y -ss "$poster_at" -i "$src" -frames:v 1 \
  -vf "scale=$WIDTH:$HEIGHT:flags=lanczos" -c:v libwebp -quality 82 "$work/tour-poster.webp" \
  || die "no frame at ${poster_at}s for the poster"
# Past the end ffmpeg still exits 0, with an empty image: probe it.
[ "$(ffprobe -v error -show_entries stream=width -of csv=p=0 "$work/tour-poster.webp" 2>/dev/null)" = "$WIDTH" ] \
  || die "no frame at ${poster_at}s for the poster (is the tour shorter?)"
# The README's poster: the same frame under a play badge (a dark disc and a
# white triangle, drawn at 4x and scaled down for smooth edges), so it reads
# as a video on GitHub, which cannot play one from the repo.
badge="color=c=black@0:s=640x640:d=1,format=rgba,geq=r='255*lte(abs(Y-320),(450-X)*0.6)*gte(X,250)':g='255*lte(abs(Y-320),(450-X)*0.6)*gte(X,250)':b='255*lte(abs(Y-320),(450-X)*0.6)*gte(X,250)':a='if(lte(abs(Y-320),(450-X)*0.6)*gte(X,250)*lte(X,450),255,if(lte(hypot(X-320,Y-320),300),165,0))',scale=160:160:flags=area"
ffmpeg -nostdin -v error -y -ss "$poster_at" -i "$src" -f lavfi -i "$badge" -frames:v 1 \
  -filter_complex "[0:v]scale=$WIDTH:$HEIGHT:flags=lanczos[bg];[1:v]format=rgba[b];[bg][b]overlay=(W-w)/2:(H-h)/2:shortest=1" \
  -c:v libwebp -quality 82 "$work/readme-poster.webp" \
  || die "the README poster failed"

size() { stat -c %s "$1"; }
for f in tour.webm tour.mp4; do
  [ "$(size "$work/$f")" -le "$MAX_VIDEO" ] \
    || die "$f is $(size "$work/$f") bytes, over its budget of $MAX_VIDEO; nothing written"
done
for f in tour-poster.webp readme-poster.webp; do
  [ "$(size "$work/$f")" -le "$MAX_POSTER" ] \
    || die "$f is $(size "$work/$f") bytes, over its budget of $MAX_POSTER; nothing written"
done
jq --arg built_from "$full" --arg poster_at "$poster_at" '{
    built_from: $built_from, shown_commit: .commit, look: .look, binaries: .binaries,
    clip_size: .clip_size, recorded: .started, poster_at_seconds: ($poster_at | tonumber)
  }' "$run" >"$work/tour.json"

# --- Stage everything inside the repo, then rename into place. ---
# The captions are edited into the stage too. Copying into the stage is the
# step that can fail (a full disk); it touches nothing in place, and the
# trap removes it. The renames after it are within one filesystem.
short=${full:0:8}
stage=$REPO/.promo-site-assets.stage
rm -rf "$stage"
trap 'rm -rf "$work" "$stage"' EXIT
mkdir -p "$stage" "$REPO/site/public/tour" "$REPO/docs/assets"
cp "$work"/tour.webm "$work"/tour.mp4 "$work"/tour-poster.webp "$work"/tour.json "$work"/readme-poster.webp "$stage/"
for f in "$INDEX" "$README"; do
  sed -E -e "s#$MD_LINK#[\`$short\`](https://github.com/scoot-sh/scoot/commit/$full)#g" \
    -e "s#$HTML_LINK#<a href=\"https://github.com/scoot-sh/scoot/commit/$full\"><code>$short</code></a>#g" \
    "$REPO/$f" >"$stage/caption-${f//\//_}"
done
for f in tour.webm tour.mp4 tour-poster.webp tour.json; do
  mv -f "$stage/$f" "$REPO/site/public/tour/$f"
done
mv -f "$stage/readme-poster.webp" "$REPO/docs/assets/tour-poster.webp"
for f in "$INDEX" "$README"; do
  mv -f "$stage/caption-${f//\//_}" "$REPO/$f"
done
echo "promo-site-assets: the tour from $short is in site/public/tour/ and docs/assets/tour-poster.webp"
for f in "$REPO"/site/public/tour/* "$REPO/docs/assets/tour-poster.webp"; do
  echo "  $(size "$f") ${f#"$REPO"/}"
done
