#!/usr/bin/env bash
# profiles.sh: release builds with twelve modules: Rust as it ships, Rust with
# a "fast-release" profile (for fast rebuilds), and Blood. Run inside the scoot dev shell with
# blood on PATH. It changes only this copy's Cargo.toml, and puts it back.
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_TARGET_DIR=~/bar-rust-ct CARGO_NET_OFFLINE=true
F="-p scootbar --no-default-features --features clock,workspaces,volume,microphone,battery,brightness,window-title,minimap,button,push,exec,network"
t() { local a=$(date +%s.%N); /usr/bin/env time -f "%U %S %M" -o /tmp/ab-time "${@:2}" > /tmp/ab-e.log 2>&1; local rc=$?; echo "$1 $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN{printf "%.2f", b-a}')s rc=$rc cpu/sys/peakKB=$(tail -1 /tmp/ab-time) load=$(cut -d' ' -f1 /proc/loadavg)"; }
[ "${PROFILES:-x}" = none ] && PROFILES=" "
cd ~/bar-rust; SRC=crates/scootbar/src/modules/volume/mod.rs; cp $SRC /tmp/ab-src.rs; cp Cargo.toml /tmp/ab-Cargo.toml
trap 'cp /tmp/ab-src.rs ~/bar-rust/$SRC; cp /tmp/ab-Cargo.toml ~/bar-rust/Cargo.toml' EXIT
printf '\n[profile.fast-release]\ninherits = "release"\nopt-level = 2\ncodegen-units = 256\nlto = false\nincremental = true\n' >> Cargo.toml
N=0
# Each edit changes a number that running code uses: in the module, in the
# large config file, and in the toolkit that every scoot app shares.
kinds() { # LABEL FILE NAME VALUE COMMAND...
  local label=$1 file=$2 name=$3 value=$4; shift 4; cp $file /tmp/ab-edit
  for r in 1 2 3; do N=$((N+1)); sed "s/\($name: [a-z0-9]* = \)$value/\1$((value+N))/" /tmp/ab-edit > $file; cmp -s $file /tmp/ab-edit && echo "NO EDIT $label"; t $label "$@"; done; cp /tmp/ab-edit $file; }
rust() { # PROFILE
  t $1-clean cargo build --profile $1 $F
  kinds $1-module crates/scootbar/src/modules/volume/mod.rs "const FRAMES_PER_TURN" 16 cargo build --profile $1 $F
  kinds $1-config crates/scootbar/src/config.rs "const DEFAULT_FONT_SIZE" 14 cargo build --profile $1 $F
  kinds $1-toolkit crates/scootui/src/class.rs "const MAX_TEXT" 256 cargo build --profile $1 $F; }
rm -rf $CARGO_TARGET_DIR; for p in ${PROFILES:-fast-release release}; do rust $p; done; du -sh $CARGO_TARGET_DIR; rm -rf $CARGO_TARGET_DIR
rm -rf /tmp/eleven; cp -r ~/bar-blood /tmp/eleven; cd /tmp/eleven; find . -name .blood -prune -exec rm -rf {} +; cd scootbar
t blood-clean blood build scootbar.main --release -o /tmp/eleven-out
kinds blood-module volume.blood "const READS" 16 blood build scootbar.main --release -o /tmp/eleven-out
kinds blood-config config.blood "const MAX" 1024 blood build scootbar.main --release -o /tmp/eleven-out
kinds blood-toolkit ../scootkit/text.blood "const MAX_TEXT" 256 blood build scootbar.main --release -o /tmp/eleven-out
rm -rf /tmp/eleven /tmp/eleven-out
