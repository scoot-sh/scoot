#!/usr/bin/env bash
# tests.sh: wall seconds of both test suites, and of Rust release builds without fat LTO.
# Run inside the scoot dev shell with blood on PATH.
# Sources copied from a machine whose clock is ahead look newer than every build, and cargo rebuilds them each time.
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_TARGET_DIR=~/bar-rust-ct CARGO_NET_OFFLINE=true
t() { local a=$(date +%s.%N); "${@:2}" >/tmp/ab-t-$1.log 2>&1 || { echo "FAILED $1"; tail -8 /tmp/ab-t-$1.log; }; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}')"; }
F="-p scootbar --no-default-features --features clock,workspaces"
SRC=~/bar-rust/crates/scootbar/src/config.rs
N=40
redit() { N=$((N+1)); sed -i "s/^pub const MAX_FONT_SIZE: u32 = [0-9]*;/pub const MAX_FONT_SIZE: u32 = $((256+N));/" $SRC; }
M=$(( $(date +%s) % 100000 * 10 ))
bedit() { M=$((M+1)); sed -i "s/^const STRIP: i64 = [0-9]*/const STRIP: i64 = $M/" bar.blood; grep -q "STRIP: i64 = $M" bar.blood || echo EDIT FAILED; }
OLDHOME=$HOME
for r in 1 2 3; do
  rm -rf /tmp/cc; cp -r $OLDHOME/bar-blood /tmp/cc; find /tmp/cc -name .blood -prune -exec rm -rf {} +; cd /tmp/cc/scootbar; export HOME=$(mktemp -d /tmp/h.XXXX); blood pkg fetch > /dev/null 2>&1
  t blood-test-clean blood test; bedit; t blood-test-edit blood test; bedit; t blood-test-edit blood test; t blood-test-again blood test
  tail -1 /tmp/ab-t-blood-test-clean.log; tail -1 /tmp/ab-t-blood-test-edit.log
  # The same bar with the TOML parser cut out, from clean: what the package costs.
  export HOME=$(mktemp -d /tmp/h.XXXX); find /tmp/cc -name .blood -prune -exec rm -rf {} +; blood pkg fetch > /dev/null 2>&1
  sed -i 's/try { toml.parse_bytes(bytes)? }/try { if bytes.len() == 7 { fail toml.Error { line: 1, col: 1, offset: 0, msg: "" } }; toml.Value.Table { entries: [] } }/' config.blood
  t blood-release-clean-notoml blood build --release -o /tmp/cc/out
  export HOME=$OLDHOME
done
cd ~/bar-rust
for r in 1 2; do
  rm -rf $CARGO_TARGET_DIR
  t rust-testbuild-clean cargo nextest run $F --no-run
  t rust-test-run cargo nextest run $F --no-fail-fast
  grep -E "Summary|tests? run" /tmp/ab-t-rust-test-run.log
  redit; t rust-testbuild-edit cargo nextest run $F --no-run
  redit; t rust-unit-edit cargo nextest run $F --bins --no-fail-fast
  grep -E "Summary" /tmp/ab-t-rust-unit-edit.log
  t rust-unit-again cargo nextest run $F --bins --no-fail-fast
  export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
  t rust-nolto-clean cargo build --release $F
  redit; t rust-nolto-edit cargo build --release $F
  redit; t rust-nolto-edit cargo build --release $F
  ls -l $CARGO_TARGET_DIR/release/scootbar | awk '{print "nolto-bytes", $5}'
  unset CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS
done
sed -i "s/^pub const MAX_FONT_SIZE: u32 = [0-9]*;/pub const MAX_FONT_SIZE: u32 = 256;/" $SRC
rm -rf $CARGO_TARGET_DIR /tmp/cc /tmp/h.*
