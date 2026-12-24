#!/usr/bin/env bash
# launch-times.sh: seconds and CPU of building and testing scootlaunch, from
# nothing and after an edit, on a copy with a store and a cache of its own.
set -u
B=$(cd "$(dirname "$0")/.."; pwd); [ $(df -m --output=avail /tmp | tail -1) -ge 1700 ] || { echo "under 1700 MB free"; exit 1; }
W=$(mktemp -d /tmp/blood-launch-times.XXXX); trap 'rm -rf "$W"' EXIT; cd "$W"
rsync -a --exclude .blood "$B/" ws/; cd ws/scootlaunch
fresh() { rm -rf $W/cache $W/db; export XDG_CACHE_HOME=$W/cache BLOOD_DB=$W/db; blood pkg fetch > $W/log 2>&1 || cat $W/log; }
t() { local n=$1; shift; TIMEFORMAT="$n: %R s, CPU %U + %S"; time "$@" > $W/log 2>&1 || { echo "FAILED $n"; tail -4 $W/log; }; }
N=0; edit() { N=$((N+1)); sed -i "s/further files skipped.*\")/further files skipped $N\")/" files.blood; grep -q "skipped $N\"" files.blood || echo "no edit"; }
load() { echo "load $(cut -d' ' -f1 /proc/loadavg)"; }
load; fresh; t "release, from nothing" blood build . --release -o $W/out
for i in 1 2 3; do edit; t "release, after an edit" blood build . --release -o $W/out; done
for i in 1 2 3; do edit; t "dev, after an edit" blood build . --dev -o $W/out; done
fresh; t "tests, from nothing" blood test . --timeout 60; tail -1 $W/log
for i in 1 2 3; do edit; t "tests, after an edit" blood test . --timeout 60; tail -1 $W/log; done; load
