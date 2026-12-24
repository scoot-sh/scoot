#!/usr/bin/env bash
# lto.sh: the Rust bar's release build under several link settings: wall seconds, then size.
# Leaves each clock+workspaces binary in /tmp/sb-VARIANT. Run inside the scoot dev shell.
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_NET_OFFLINE=true
cd ~/bar-rust; SRC=crates/scootbar/src/config.rs; cp $SRC /tmp/ab-config.rs
trap 'cp /tmp/ab-config.rs ~/bar-rust/$SRC; rm -rf ~/bar-rust-ct' EXIT
t() { local a=$(date +%s.%N); "${@:2}" >/tmp/ab-l.log 2>&1; local rc=$?; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}') rc=$rc compiled=$(grep -c Compiling /tmp/ab-l.log)"; [ $rc = 0 ] || tail -5 /tmp/ab-l.log; }
N=0; edit() { N=$((N+1)); cp /tmp/ab-config.rs $SRC; echo "const _: u32 = $N; // bench" >> $SRC; }
export CARGO_TARGET_DIR=~/bar-rust-ct
variant() { # name lto codegen-units cargo-args...
  export CARGO_PROFILE_RELEASE_LTO=$2 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=$3; local n=$1; shift 3
  rm -rf $CARGO_TARGET_DIR; cp /tmp/ab-config.rs $SRC
  t $n-clean cargo build --release "$@"; cp $CARGO_TARGET_DIR/release/scootbar /tmp/sb-$n; echo "$n-bytes $(stat -c %s /tmp/sb-$n)"
  for r in 1 2 3; do edit; t $n-edit cargo build --release "$@"; done
}
F="-p scootbar --no-default-features --features clock,workspaces"
variant off16 off 16 $F
variant thin16 thin 16 $F
variant off1 off 1 $F
variant full-off16 off 16 -p scootbar
variant full-fat1 fat 1 -p scootbar
echo LTODONE
