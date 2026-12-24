#!/usr/bin/env bash
# compile-blood.sh: as compile.sh, for Blood: a new HOME for each clean build, and no edit value used twice.
# Packages are fetched before the clock starts, as cargo's were.
t() { local a=$(date +%s.%N); "${@:2}" >/tmp/ab-compile.log 2>&1 || { echo "FAILED $1"; tail -5 /tmp/ab-compile.log; }; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}')"; }
N=$(( $(date +%s) % 100000 * 10 ))
edit() { N=$((N+1)); sed -i "s/^const STRIP: i64 = [0-9]*/const STRIP: i64 = $N/" bar.blood; grep -q "STRIP: i64 = $N" bar.blood || echo "EDIT FAILED"; }
clean() { rm -rf /tmp/cc; cp -r ~dev/bar-blood /tmp/cc; find /tmp/cc -name .blood -prune -exec rm -rf {} +; cd /tmp/cc/scootbar; export HOME=$(mktemp -d /tmp/h.XXXX); blood pkg fetch > /dev/null 2>&1; }
for r in 1 2 3; do
  clean; t blood-release-clean blood build --release -o /tmp/cc/out
  edit; t blood-release-edit blood build --release -o /tmp/cc/out
  edit; t blood-release-edit blood build --release -o /tmp/cc/out
  clean; t blood-dev-clean blood build --dev -o /tmp/cc/out
  edit; t blood-dev-edit blood build --dev -o /tmp/cc/out
  edit; t blood-dev-edit blood build --dev -o /tmp/cc/out
  blood check >/dev/null 2>&1; edit; t blood-check-edit blood check
done
