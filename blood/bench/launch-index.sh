#!/usr/bin/env bash
# launch-index.sh ROUNDS PROGRAM...: processor time of a launcher from its start
# until it shows, with COUNT programs to read (2,000). Medians. With COLD=1 what an
# earlier start kept is taken away before each: Rust's keeps an index.
set -u; . "$(dirname "$(realpath "$0")")/lock-session.sh"; N=$1; shift; for p in "$@"; do [ -x "$p" ] || { echo "no $p" >&2; exit 1; }; done
session 1000 700 1; A=$XDG_CONFIG_HOME/share/applications; mkdir -p $A; export XDG_DATA_HOME=$XDG_CONFIG_HOME/share XDG_DATA_DIRS=/nowhere
perl -e 'for my $i (1..$ARGV[1]) { open my $f, ">", "$ARGV[0]/p$i.desktop"; print $f "[Desktop Entry]\nType=Application\nName=Program $i\n", (map "Name[$_]=Name $i in $_\nComment[$_]=What $i does, in $_\n", qw(de fr es it pl ru ja zh_CN pt_BR nl)), "Exec=true $i %U\nIcon=icon$i\nCategories=Utility;\nKeywords=a;b;c;\n[Desktop Action new]\nName=New\nExec=true new\n" }' $A ${COUNT:-2000}
for p in "$@"; do for _ in $(seq $N); do [ -z "${COLD:-}" ] || rm -rf $XDG_CONFIG_HOME/.cache/scootlaunch; lock $p; sleep .8; kill -0 $L || { echo "$p does not run" >&2; cat $XDG_RUNTIME_DIR/lock.log >&2; }; n=0; for f in /proc/$L/task/*/schedstat; do read -r x _ < $f; n=$((n + x)); done; echo $((n / 1000)); kill $L; wait $L 2> /dev/null; done | sort -n | awk -v p=$p '{a[NR]=$1}END{print p": "a[int((NR+1)/2)]" us"}'; done; L=; close
