#!/usr/bin/env bash
# eight.sh: compile and test times with eight modules, for both bars.
# Run inside the scoot dev shell with blood on PATH.
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_TARGET_DIR=~/bar-rust-ct CARGO_NET_OFFLINE=true
F="-p scootbar --no-default-features --features clock,workspaces,volume,microphone,battery,brightness,window-title,minimap"
t() { local a=$(date +%s.%N); "${@:2}" >/tmp/ab-e.log 2>&1; local rc=$?; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}') rc=$rc $(grep -E 'tests run|picked=' /tmp/ab-e.log | tail -1)"; }
cd ~/bar-rust; SRC=crates/scootbar/src/modules/volume/mod.rs; cp $SRC /tmp/ab-src.rs
N=0; edit() { N=$((N+1)); cp /tmp/ab-src.rs $SRC; echo "const _: u32 = $N; // bench" >> $SRC; }
rm -rf $CARGO_TARGET_DIR
t rust-check-clean cargo check $F; for r in 1 2 3; do edit; t rust-check-edit cargo check $F; done
t rust-test-clean cargo nextest run $F --bins --no-fail-fast; for r in 1 2 3; do edit; t rust-test-edit cargo nextest run $F --bins --no-fail-fast; done
cp /tmp/ab-src.rs $SRC
t rust-release-clean cargo build --release $F; cp $CARGO_TARGET_DIR/release/scootbar ~/bar-rust-target/release/scootbar-eight
for r in 1 2 3; do edit; t rust-release-edit cargo build --release $F; done
cp /tmp/ab-src.rs $SRC; rm -rf $CARGO_TARGET_DIR
rm -rf /tmp/eight; cp -r ~/bar-blood/scootbar /tmp/eight; cd /tmp/eight; rm -rf .blood
SRC=volume.blood; cp $SRC /tmp/ab-src.blood
edit() { N=$((N+1)); sed "s/^const READS: u64 = .*/const READS: u64 = $((16+N))/" /tmp/ab-src.blood > $SRC; }
t blood-check-clean blood check; for r in 1 2 3; do edit; t blood-check-edit blood check; done
t blood-test-clean blood test; for r in 1 2 3; do edit; t blood-test-edit blood test; done
t blood-release-clean blood build scootbar.main --release -o /tmp/eight-out; for r in 1 2 3; do edit; t blood-release-edit blood build scootbar.main --release -o /tmp/eight-out; done
