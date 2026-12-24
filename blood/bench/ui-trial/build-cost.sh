#!/usr/bin/env bash
# build-cost.sh cpu|hand|gpu ...: seconds and CPU of building and testing the
# trial's panels, from nothing and after an edit of the panel's looks. Each
# works on a new copy with a new cache of its own (XDG_CACHE_HOME). gpu needs
# the workspace gpu/build.sh made, in GPU_DIR, and its compiler in GPU_CC. Run
# with blood on PATH and BLOOD_CC set.
set -u
T=$(cd "$(dirname "$0")"; pwd); W=$(mktemp -d /tmp/blood-launch-build.XXXX); trap 'rm -rf "$W"' EXIT
N=$((RANDOM + 1000)) K=1
timed() { local n=$1; shift; TIMEFORMAT="$n: %R s, CPU %U + %S"; time "$@" > $W/log 2>&1 || { echo "FAILED $n"; tail -4 $W/log; }; }
load() { echo "load $(cut -d' ' -f1 /proc/loadavg)"; }
for way in "$@"; do
  from=$T; [ $way = gpu ] && { from=$GPU_DIR; export BLOOD_CC=$GPU_CC; }
  # One copy at a time, and none on a disk that is nearly full.
  new() { cd "$T"; rm -rf "$W/$K"; K=$((K+1)); [ $(df -m --output=avail /tmp | tail -1) -ge 1500 ] || { echo "under 1500 MB free"; exit 1; }; mkdir -p $W/$K; export XDG_CACHE_HOME=$W/$K/cache; rsync -a --exclude .blood --exclude target $from/ $W/$K/ws/; cd $W/$K/ws/$way; blood pkg fetch > $W/log 2>&1 || tail -4 $W/log; }
  edit() { N=$((N+1)); if [ $way = hand ]; then sed -i "s/r: 30, g: 32, b: [0-9]*/r: 30, g: 32, b: $((N%200+20))/" look.blood; else sed -i "s/ink(30, 32, [0-9]*)/ink(30, 32, $((N%200+20)))/" ../panel/panel.blood; fi; }
  new; load; timed "$way release, from nothing" blood build . --release -o $W/out; stat -c 'bytes %s' $W/out; du -scm $W/$K | tail -1
  for i in 1 2 3; do edit; timed "$way release, after an edit" blood build . --release -o $W/out; done
  for i in 1 2 3; do edit; timed "$way dev, after an edit" blood build . --dev -o $W/out; done
  [ $way = gpu ] && continue
  new; timed "$way tests, from nothing" blood test . --timeout 60
  for i in 1 2 3; do edit; timed "$way tests, after an edit" blood test . --timeout 60; done
done; load
