#!/usr/bin/env bash
# How long Blood takes to build and test its compositor: from nothing, and
# after an edit that adds a line to wash.blood. BLOOD_DB is the build cache,
# which must be empty but for its packages. It works on the folder it is in:
# run it in a copy.
#   compositor-build.sh OUT
set -u
cd "$(dirname "$0")/../scoot"
time_of() { local name=$1; shift; local a; a=$(date +%s%N); timeout 900 "$@" > /tmp/blood-build.log 2>&1 || { echo "$name failed"; tail -5 /tmp/blood-build.log; exit 1; }; echo "$name $((($(date +%s%N) - a) / 10000000))0 ms, load $(cut -d' ' -f1 /proc/loadavg)"; }
edit() { n=$((${n:-0} + 1)); printf '\npriv fn edited_%s() -> u32 { %s }\n' "$n" "$n" >> wash.blood; }
time_of release-clean blood build . --release -o "$1"
for _ in 1 2 3; do edit; time_of release-edit blood build . --release -o "$1"; done
time_of dev-clean blood build . --dev -o "$1"
for _ in 1 2 3; do edit; time_of dev-edit blood build . --dev -o "$1"; done
time_of test-clean blood test . --timeout 30
for _ in 1 2 3; do edit; time_of test-edit blood test . --timeout 30; done
