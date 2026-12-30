#!/usr/bin/env bash
# launch-index.sh ROUNDS PROGRAM...: processor time of a launcher from its start
# until it shows, with COUNT programs to read (2,000), in turns. The least and the
# median. With COLD=1 what an earlier start kept is taken away before each. With two
# programs also in how many rounds the second took less. ROWS=FILE keeps every round.
# Each has a cache of its own: what one version kept, another throws away.
set -eu; . "$(dirname "$(realpath "$0")")/../lock-session.sh"; N=$1; shift; for p in "$@"; do [ -x "$p" ] || { echo "no $p" >&2; exit 1; }; done
session 1000 700 1; A=$XDG_CONFIG_HOME/share/applications; mkdir -p $A; export XDG_DATA_HOME=$XDG_CONFIG_HOME/share XDG_DATA_DIRS=/nowhere
perl -e 'for my $i (1..$ARGV[1]) { open my $f, ">", "$ARGV[0]/p$i.desktop"; print $f "[Desktop Entry]\nType=Application\nName=Program $i\n", (map "Name[$_]=Name $i in $_\nComment[$_]=What $i does, in $_\n", qw(de fr es it pl ru ja zh_CN pt_BR nl)), "Exec=true $i %U\nIcon=icon$i\nCategories=Utility;\nKeywords=a;b;c;\n[Desktop Action new]\nName=New\nExec=true new\n" }' $A ${COUNT:-2000}
# What was read of files younger than two seconds is read once more when they are older.
sleep 3
once() { # PROGRAM
  local n=0 x f cache=$XDG_CONFIG_HOME/cache${1//\//-}; mkdir -p $cache; [ -z "${COLD:-}" ] || rm -rf $cache/scootlaunch
  XDG_CACHE_HOME=$cache "$1" --font $FONT > $XDG_RUNTIME_DIR/lock.log 2>&1 & L=$!; sleep ${REST:-.8}; kill -0 $L || { echo "$1 does not run" >&2; cat $XDG_RUNTIME_DIR/lock.log >&2; exit 1; }
  for f in /proc/$L/task/*/schedstat; do read -r x _ < $f; n=$((n + x)); done; echo "$1 $((n / 1000))"; kill $L; wait $L 2> /dev/null || true; L=
}
for p in "$@"; do once $p > /dev/null; done
for _ in $(seq $N); do for p in "$@"; do once $p; done; done > $XDG_RUNTIME_DIR/rounds
[ -z "${ROWS:-}" ] || cp $XDG_RUNTIME_DIR/rounds "$ROWS"
[ $# != 2 ] || awk 'NR % 2 { a = $2; next } { n++; if ($2 < a) w++ } END { print "the second took less in " w + 0 " of " n }' $XDG_RUNTIME_DIR/rounds
sort -k1,1 -k2,2n $XDG_RUNTIME_DIR/rounds | awk '{ if ($1 != p) { p = $1; c++; names[c] = p } a[c, ++n[c]] = $2 } END { for (i = 1; i <= c; i++) print names[i] ": least " a[i, 1] " median " a[i, int((n[i] + 1) / 2)] " us" }'
close
