#!/usr/bin/env bash
# Wall seconds to build and test the small parts, in Blood and in Rust, from
# nothing and after an edit.
# usage: small-cost.sh RUST_COPY TARGET   (a copy of the repository to edit, and
# a directory for its builds; both in this script's hands)
# The Rust greeter has its screen in it, which Blood's does not have yet.
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd) copy=$(realpath "$1") target=$2 dir=$(mktemp -d /tmp/blood-small-cost-XXXXXX) old=$HOME
trap 'export HOME=$old; rm -rf "$dir"' EXIT
t() { local a=$(date +%s.%N) ok=""; "${@:2}" >$dir/log 2>&1 || ok=" FAILED: $(tail -2 $dir/log)"; echo "$1: $(awk -v a=$a -v b=$(date +%s.%N) 'BEGIN { printf "%.1f", b - a }') s$ok"; }
find "$copy" -newermt now -exec touch {} + 2>/dev/null
echo "load $(cut -d' ' -f1 /proc/loadavg), $(nproc) cores"
for p in scoot-portal:desk:RETRY_MS:20 scoot-greet:talk:MAX_TOLD:10; do IFS=: read -r p file name n <<<"$p"
    edit() { sed -i "s/^\(pub const $name: u[0-9]* = \)[0-9_]*/\1$n$1/" $file.blood; }
    rm -rf $dir/b $dir/home; mkdir $dir/home; cp -r "$here" $dir/b; find $dir/b -name .blood -prune -exec rm -rf {} +; cd $dir/b/$p; export HOME=$dir/home; blood pkg fetch >/dev/null 2>&1
    t "blood $p release, clean" blood build --release -o $dir/out
    for i in 1 2; do edit $i; t "blood $p release, edit" blood build --release -o $dir/out; done
    t "blood $p tests, clean" blood test . --timeout 120
    for i in 3 4; do edit $i; t "blood $p tests, edit" blood test . --timeout 120; done
    export HOME=$old
done
cd "$copy"; export RUSTC_WRAPPER= CARGO_TARGET_DIR=$target CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
[ -n "${ONLY_BLOOD:-}" ] && exit
for p in scoot-globalshortcuts-portal scootgreet; do
    rm -rf "$target"; main=crates/$p/src/main.rs; cp $main $dir/main.rs
    t "rust $p release, clean" cargo build --release -p $p
    for i in 1 2; do echo "const _: u32 = $i;" >>$main; t "rust $p release, edit" cargo build --release -p $p; done
    rm -rf "$target"; t "rust $p tests, clean" cargo nextest run -p $p --bins --no-fail-fast
    for i in 3 4; do echo "const _: u32 = $i;" >>$main; t "rust $p tests, edit" cargo nextest run -p $p --bins --no-fail-fast; done
    cp $dir/main.rs $main
done
rm -rf "$target"
