#!/usr/bin/env bash
# rust-now.sh SOURCE COMMIT OUT [NAME...]: builds the Rust programs and the Rust
# halves of the probes here, to compare with, from a copy of SOURCE, a checkout of
# COMMIT, and puts them in OUT beside a file COMMIT. A target folder of its own
# (3 GB) goes when it ends. One package at a time: together they would get each
# other's features. Not here: bg-ways.sh and cursor-shapes.sh build their own.
set -euo pipefail
from=$(realpath "$1") commit=$2; mkdir -p "$3"; out=$(realpath "$3"); shift 3
bench=$(cd "$(dirname "$0")" && pwd)
mains="scoot scootbar scootbg scootlaunch scootnotify scootlock scootgreet scoot-look scoot-globalshortcuts-portal"
[ $# -gt 0 ] || set -- $mains a11y-probe dbus-probe small-probe lock-probe lock-pixels look-probe ctl-probe notify-shapes core-replay greet-probe
if [ -d "$from/.git" ] || [ -f "$from/.git" ]; then
  [ "$(git -C "$from" rev-parse "$commit")" = "$(git -C "$from" rev-parse HEAD)" ] && [ -z "$(git -C "$from" status --porcelain -- crates Cargo.toml Cargo.lock)" ] || { echo "$from is not at $commit"; exit 1; }
fi
work=$(mktemp -d "${WORK:-$HOME}/blood-rust-now.XXXXXX"); trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR=$work/target RUSTC_WRAPPER= CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-5}
bad=0 done_with=$work/target/release
build() { # NAME BINARY CARGO_WORDS...
  local name=$1 made=$2; shift 2
  if nix develop -c cargo build --release "$@" > "$work/log" 2>&1; then cp "$done_with/$made" "$out/$name"; echo "$name built"; else echo "FAILED $name"; grep -A8 "^error" "$work/log" | head -24 || true; bad=1; fi
}
# Every one gets sources nobody changed.
fresh() { rm -rf "$work/src"; mkdir "$work/src"; tar -C "$from" --exclude ./target --exclude ./.git --exclude ./blood -cf - . | tar -C "$work/src" -xf -; cd "$work/src"; }
for name; do
  fresh
  case $name in
    a11y-probe | dbus-probe | small-probe) cp -r "$bench/probes/$name-rust" crates/$name; build $name $name -p $name ;;
    lock-probe | lock-pixels | look-probe | ctl-probe)
      where=$bench/probes/$name-rust; [ $name != ctl-probe ] || where=$bench/ctl/rust-probe
      cp -r "$where" probe; sed -i "s#path = \"[./]*bar-rust/crates#path = \"$PWD/crates#; s#path = \"[./]*/crates#path = \"$PWD/crates#; s#SCOOT_LOOK#$PWD/crates/scoot-look#" probe/Cargo.toml
      [ -f probe/Cargo.lock ] || cp Cargo.lock probe/
      build $name $name --manifest-path probe/Cargo.toml ;;
    notify-shapes) mkdir -p crates/scootnotify/examples; cp "$bench/probes/notify-shapes.rs" crates/scootnotify/examples/shapes.rs; build $name examples/shapes -p scootnotify --example shapes ;;
    core-replay) patch -p1 -s < "$bench/probes/core-replay/scoot-core.patch"; build $name replay -p scoot-core --bin replay ;;
    greet-probe)
      g=crates/scootgreet/src; cp "$bench/probes/greet-probe-rust/probe.rs" $g/
      sed -i 's/^mod choice;/pub mod choice;/; s/^mod config;/pub mod config;/' $g/screen.rs
      sed -i '0,/^mod /s//mod probe;\nmod /; /^fn run(argv/a\    if argv.get(1).is_some_and(|a| a == "probe") { return probe::run(\&argv[2..]); }' $g/main.rs
      build $name scootgreet -p scootgreet ;;
    *) build $name $name --locked -p $name ;;
  esac
done
echo "$commit" > "$out/COMMIT"
exit $bad
