#!/usr/bin/env bash
# rust-edit.sh: wall seconds of the Rust bar's builds and tests after a one-line edit, and with nothing changed.
# Run inside the scoot dev shell.
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_TARGET_DIR=~/bar-rust-ct CARGO_NET_OFFLINE=true
cd ~/bar-rust; F="-p scootbar --no-default-features --features clock,workspaces"
SRC=crates/scootbar/src/config.rs; cp $SRC /tmp/ab-config.rs
t() { local a=$(date +%s.%N); "${@:2}" >/tmp/ab-e.log 2>&1; local rc=$?; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}') rc=$rc compiled=$(grep -cE "Compiling|Checking" /tmp/ab-e.log)"; }
N=0; edit() { N=$((N+1)); cp /tmp/ab-config.rs $SRC; echo "const _: u32 = $N; // bench" >> $SRC; }
again() { for r in 1 2 3; do edit; t $1-edit "${@:2}"; done; t $1-again "${@:2}"; }
rm -rf $CARGO_TARGET_DIR
t check-clean cargo check $F; again check cargo check $F
t dev-clean cargo build $F; again dev cargo build $F
t test-build-clean cargo nextest run $F --no-run; again test-all cargo nextest run $F --no-fail-fast; again test-unit cargo nextest run $F --bins --no-fail-fast
t release-clean cargo build --release $F; again release cargo build --release $F
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
t nolto-clean cargo build --release $F; again nolto cargo build --release $F
cp /tmp/ab-config.rs $SRC; rm -rf $CARGO_TARGET_DIR
