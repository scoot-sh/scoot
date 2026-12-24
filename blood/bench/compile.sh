#!/usr/bin/env bash
# compile.sh: wall seconds, 3 rounds. Run inside the scoot dev shell with blood on PATH.
# Sources copied from a machine whose clock is ahead look newer than every build, and cargo rebuilds them each time.
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_TARGET_DIR=~/bar-rust-ct CARGO_NET_OFFLINE=true
t() { local a=$(date +%s.%N); "${@:2}" >/tmp/ab-compile.log 2>&1 || { echo "FAILED $1"; tail -5 /tmp/ab-compile.log; }; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}')"; }
F="-p scootbar --no-default-features --features clock,workspaces"
cd ~; rm -rf ~/bar-blood-ct; cp -r ~/bar-blood ~/bar-blood-ct; rm -rf $(find ~/bar-blood-ct -name .blood)
for r in 1 2 3; do
  cd ~/bar-rust; rm -rf $CARGO_TARGET_DIR
  t rust-release-clean cargo build --release $F
  sed -i "s/^pub const DEFAULT_FONT_SIZE: u32 = [0-9]*;/pub const DEFAULT_FONT_SIZE: u32 = $((14+r));/" crates/scootbar/src/config.rs
  t rust-release-edit cargo build --release $F
  t rust-dev-clean cargo build $F
  sed -i "s/^pub const DEFAULT_FONT_SIZE: u32 = [0-9]*;/pub const DEFAULT_FONT_SIZE: u32 = $((20+r));/" crates/scootbar/src/config.rs
  t rust-dev-edit cargo build $F
  cargo check $F >/dev/null 2>&1
  sed -i "s/^pub const DEFAULT_FONT_SIZE: u32 = [0-9]*;/pub const DEFAULT_FONT_SIZE: u32 = $((30+r));/" crates/scootbar/src/config.rs
  t rust-check-edit cargo check $F
  cd ~/bar-blood-ct/scootbar; rm -rf $(find ~/bar-blood-ct -name .blood)
  export XDG_CACHE_HOME=$(mktemp -d /tmp/ab-cache.XXXX)
  t blood-release-clean blood build -o /tmp/ct-blood
  sed -i "s/^const PADDING: i64 = [0-9]*/const PADDING: i64 = $((10+r))/" bar.blood
  t blood-release-edit blood build -o /tmp/ct-blood
  rm -rf $(find ~/bar-blood-ct -name .blood); export XDG_CACHE_HOME=$(mktemp -d /tmp/ab-cache.XXXX)
  t blood-dev-clean blood build --dev -o /tmp/ct-blood-dev
  sed -i "s/^const PADDING: i64 = [0-9]*/const PADDING: i64 = $((20+r))/" bar.blood
  t blood-dev-edit blood build --dev -o /tmp/ct-blood-dev
  sed -i "s/^const PADDING: i64 = [0-9]*/const PADDING: i64 = $((30+r))/" bar.blood
  t blood-check-edit blood check
  ls -A $XDG_CACHE_HOME | head -3
  unset XDG_CACHE_HOME
done
sed -i "s/^pub const DEFAULT_FONT_SIZE: u32 = [0-9]*;/pub const DEFAULT_FONT_SIZE: u32 = 14;/" ~/bar-rust/crates/scootbar/src/config.rs
cd ~/bar-rust; echo "crates $(cargo tree $F -e normal --prefix none 2>/dev/null | sort -u | wc -l)"
