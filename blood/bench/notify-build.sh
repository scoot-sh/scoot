#!/usr/bin/env bash
# notify-build.sh RUST_COPY RUST_TARGET: seconds and CPU of building and testing the
# notification daemon in Blood (a fresh copy of this folder), and of building the
# Rust one after an edit. RUST_COPY is your own: it is edited. Run with blood on PATH.
set -u
here=$(cd "$(dirname "$0")/.." && pwd) copy=$(mktemp -d /tmp/blood-notify-build-XXXXXX); trap 'rm -rf "$copy"' EXIT
timed() { local name=$1; shift; TIMEFORMAT="$name: %R s, CPU %U + %S"; time "$@" >"$copy.log" 2>&1 || { echo "FAILED: $name"; tail -5 "$copy.log"; }; rm -f "$copy.log"; }
load() { echo "load $(cut -d' ' -f1 /proc/loadavg)"; }
rsync -a --exclude .blood "$here/" "$copy/"; cd "$copy/scootnotify"; n=$((RANDOM + 40000))
edit() { n=$((n+1)); sed -i "s/stay_low: u32 = [0-9_]*/stay_low: u32 = $n/" config.blood; }
load; timed "Blood release, clean" blood build scootnotify.main --release -o "$copy/out"
for i in 1 2 3; do edit; timed "Blood release, after an edit" blood build scootnotify.main --release -o "$copy/out"; done
for i in 1 2 3; do edit; timed "Blood dev, after an edit" blood build scootnotify.main --dev -o "$copy/out"; done
cp "$here/scootnotify/config.blood" .
timed "Blood tests, first run" blood test . --timeout 60
for i in 1 2 3; do sed -i "s/^priv const MAX_ERROR: u64 = .*/priv const MAX_ERROR: u64 = $((80+i))/" refused.blood; timed "Blood tests, after an edit" blood test . --timeout 60; done
load; [ $# -ge 2 ] || exit 0
export CARGO_TARGET_DIR=$2 RUSTC_WRAPPER=; cd "$1"; f=crates/scootnotify/src/config.rs; cp $f "$copy/config.rs"
for i in 1 2 3; do cp "$copy/config.rs" $f; echo "const _: u32 = $((n+i));" >>$f; timed "Rust release, after an edit" nix develop -c cargo build --release -p scootnotify; done
cp "$copy/config.rs" $f; load
