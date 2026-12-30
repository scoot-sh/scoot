#!/usr/bin/env bash
# bg-copies.sh RUST BLOOD: whether both wallpaper daemons leave the same blurred
# pictures for the lock screen and for frosted cards, for pictures of many shapes.
# PNG files are compared by their pixels: two compressors may differ. SHAPES, some of them only.
set -u; . "$(dirname "$(realpath "$0")")/../lock-session.sh"; bad=0 n=0; R=$(realpath "$1") B=$(realpath "$2"); there "$R" "$B"
O=$(mktemp -d /tmp/blood-bg-copies.XXXX); trap 'rm -rf $O' EXIT
mkdir $O/said; for s in ${SHAPES:-1920x1080 301x203 64x900 3x2 2600x400}; do magick -seed ${#s} -size $s plasma:tomato-steelblue -strip $O/$s.png; done
for size in "1920 1080" "1000 700" "300 900"; do for who in R B; do for pic in $O/*.png; do
  session $size 1; "${!who}" daemon --no-restore > /dev/null 2>&1 & P=$!; :
  for _ in $(seq 200); do "${!who}" query > /dev/null 2>&1 && break; sleep .02; done
  "${!who}" set $pic > /dev/null; sleep 1.2; kill -0 $P || { echo "no daemon" >&2; bad=1; }
  (cd $XDG_RUNTIME_DIR; for f in scootbg-*.*/*; do [ -f $f ] || continue; case $f in */index) wc -l < $f;; *) if [ "$(head -c 4 $f | tail -c 3)" = PNG ]; then magick png:$f -format "%wx%h " info:; magick png:$f -depth 8 rgba:- | sha256sum; continue; fi; sha256sum < $f;; esac; echo "$(dirname $f)"; done | sort) > "$O/said/$who $size $(basename $pic)"
  kill $P; wait $P 2> /dev/null; close
done; done; done
for f in $O/said/R\ *; do n=$((n + 1)); [ $(wc -l < "$f") -gt 3 ] || { echo "nothing was left: ${f##*/}"; bad=1; }; cmp -s "$f" "${f/\/R //B }" || { echo "DIFFERENT: ${f##*/}"; diff "$f" "${f/\/R //B }" | head -6; bad=1; }; done
echo "$n compared, bad: $bad"; exit $bad
