#!/usr/bin/env bash
# Interleaved idle memory probes, fonts read: $BINS/bin-{base,final} (scoot + scootnotify), 0 and 1 cards, 3 rounds.
P=$(git rev-parse --show-toplevel)/dev/benchmarks/notify-ab-2026-12-data/size-rss/probe.sh
OUT=${OUTS:-/tmp/nab}/${TAG:-read}
mkdir -p $OUT
for r in 1 2 3; do for c in 0 1; do for v in base final; do
  dbus-run-session -- bash $P ${BINS:-/tmp/nab}/bin-$v $OUT/$v-c$c-r$r.txt $c >/dev/null 2>&1
  printf "%s c%s r%s " $v $c $r
  awk '/^## smaps_rollup/{f=1;next} /^## smaps$/{f=0} f && /^(Rss|Pss|Anonymous):/{printf "%s %s ",$1,$2}' $OUT/$v-c$c-r$r.txt; echo
done; done; done
