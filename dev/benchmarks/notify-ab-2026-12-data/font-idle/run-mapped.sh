#!/usr/bin/env bash
# Fonts mapped: a 0444 root-owned copy on a read-only bind, in a private mount namespace.
# Run as root: unshare -m run-mapped.sh. ROFONTS holds 0444 copies of DejaVuSans.ttf and DejaVuSans-Bold.ttf.
mount --make-rprivate / && mount --bind ${ROFONTS:-/tmp/nab/rofonts} ${ROFONTS:-/tmp/nab/rofonts} && mount -o remount,ro,bind ${ROFONTS:-/tmp/nab/rofonts}
export FONT=${ROFONTS:-/tmp/nab/rofonts}/DejaVuSans.ttf
OUT=${OUTS:-/tmp/nab}/final-mapped; mkdir -p $OUT
for r in 1 2; do for c in 0 1 5; do for v in base final; do
  dbus-run-session -- bash $(dirname "$0")/probe-bursts.sh ${BINS:-/tmp/nab}/bin-$v $OUT/$v-c$c-r$r.txt $c >/dev/null 2>&1
  printf "%s bursts=%s r%s " $v $c $r
  awk '/^## smaps_rollup/{f=1;next} /^## smaps$/{f=0} f && /^(Rss|Pss|Anonymous):/{printf "%s %s ",$1,$2}' $OUT/$v-c$c-r$r.txt
  printf "font-mappings=%s" "$(grep -c 'rofonts/DejaVu' $OUT/$v-c$c-r$r.txt)"; echo
done; done; done
