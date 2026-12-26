#!/usr/bin/env bash
# What building and testing costs, Blood package against Rust crate, cold and
# after an edit. Run it on a quiet machine: it prints the load.
# usage: dbus-cost.sh BLOOD_WORKSPACE RUST_COPY TARGET_DIR   (in the Rust dev shell)
set -euo pipefail
blood=$1 rust=$2 export_target=$3
export CARGO_TARGET_DIR=$export_target
TIMEFORMAT='%R s, %U s of CPU'
step() { local what=$1; shift; echo -n "$what: "; { time "$@" >/tmp/blood-dbus-cost.log 2>&1; } 2>&1 || { echo FAILED; tail -5 /tmp/blood-dbus-cost.log; }; }
echo "load: $(cut -d' ' -f1-3 /proc/loadavg)"

cd "$blood/scoot-dbus"
cp conn.blood /tmp/blood-dbus-conn
export BLOOD_DB; BLOOD_DB=$(mktemp -d); trap 'rm -rf "$BLOOD_DB"' EXIT
step "blood check, cold" blood check
step "blood test, cold" timeout 120 blood test --timeout 10
# A change of behaviour: one that means the same would come from the cache.
sed -i 's/READ: u64 = 16_384/READ: u64 = 16_400/' conn.blood
step "blood check, conn edited" blood check
step "blood test, conn edited" timeout 120 blood test --timeout 10
step "blood test, nothing edited" timeout 120 blood test --timeout 10
cp /tmp/blood-dbus-conn conn.blood
cd ../bench/dbus-probe
step "blood probe --release" blood build --release -o /tmp/blood-dbus-cost-probe
sed -i 's/READ: u64 = 16_384/READ: u64 = 16_416/' ../../scoot-dbus/conn.blood
step "blood probe --release, conn edited" blood build --release -o /tmp/blood-dbus-cost-probe
cp /tmp/blood-dbus-conn ../../scoot-dbus/conn.blood

cd "$rust"
rm -rf "$CARGO_TARGET_DIR"
step "cargo check, cold" cargo check --offline -j3 -p scoot-dbus
step "cargo test, cold" timeout 300 cargo test --offline -j3 -p scoot-dbus --lib
grep "test result" /tmp/blood-dbus-cost.log || true
edit_rust() { sed -i 's/pub const MAX_PENDING: usize = \(.*\);/pub const MAX_PENDING: usize = \1 + 0;/' crates/scoot-dbus/src/conn.rs; }
cp crates/scoot-dbus/src/conn.rs /tmp/blood-dbus-conn.rs
edit_rust; step "cargo check, conn edited" cargo check --offline -j3 -p scoot-dbus
edit_rust; step "cargo test, conn edited" timeout 300 cargo test --offline -j3 -p scoot-dbus --lib
step "cargo test, nothing edited" timeout 300 cargo test --offline -j3 -p scoot-dbus --lib
for profile in release fast-release; do
    step "rust probe --profile $profile, cold" cargo build --offline -j3 --profile $profile -p dbus-probe
    edit_rust; step "rust probe --profile $profile, conn edited" cargo build --offline -j3 --profile $profile -p dbus-probe
done
cp /tmp/blood-dbus-conn.rs crates/scoot-dbus/src/conn.rs
ls -l /tmp/blood-dbus-cost-probe "$CARGO_TARGET_DIR"/*release/dbus-probe | awk '{print $5, $9}'
rm -f /tmp/blood-dbus-c*
echo "load: $(cut -d' ' -f1-3 /proc/loadavg)"
