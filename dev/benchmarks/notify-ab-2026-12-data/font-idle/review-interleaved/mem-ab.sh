#!/usr/bin/env bash
# run under: unshare -m bash mem-ab.sh OUTDIR
OUT=$1; mkdir -p $OUT
RO=/tmp/r1185b/rofonts
mount --make-rprivate / && mount --bind $RO $RO && mount -o remount,ro,bind $RO
P=/tmp/r1185b/scripts/probe-bursts.sh
for r in 1 2 3; do for c in 0 1 5; do for mode in mapped read; do for v in base head; do
  if [ $mode = mapped ]; then F=$RO/DejaVuSans.ttf; else F=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf; fi
  f=$OUT/$mode-$v-c$c-r$r.txt
  FONT=$F dbus-run-session -- bash $P /tmp/r1185b/bins/$v $f $c >/dev/null 2>&1
  printf "%s %s c%s r%s load=%s " $mode $v $c $r "$(cut -d' ' -f1 /proc/loadavg)"
  awk '/^## smaps_rollup/{f=1;next} /^## smaps$/{f=0} f && /^(Rss|Pss|Anonymous):/{printf "%s %s ",$1,$2}' $f
  printf "fontmaps=%s\n" "$(grep -c 'DejaVuSans' $f)"
done; done; done; done
echo MEM-DONE
