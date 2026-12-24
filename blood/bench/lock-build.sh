#!/usr/bin/env bash
# lock-build.sh: seconds (elapsed, and of CPU) to build the lock and its tests,
# from nothing and after an edit, in Blood and in Rust. Rust's tests are built
# but not run: some of them start PAM. Works in copies of its own.
W=~/blood-ui-build; rm -rf $W; mkdir $W; cd "$(dirname "$0")"/..; . ~/blood-env.sh
rsync -a --exclude .blood . $W/blood
rsync -a --exclude target --exclude .git ~/bar-rust/ $W/rust
TIMEFORMAT='%R s, CPU %U + %S'
t() { local n=$1; shift; printf '%-26s' "$n"; { time "$@" > $W/log 2>&1; } 2>&1 | tr -d '\n'; echo; }
bedit() { sed -i "s/The password could not be checked[^\"]*/The password could not be checked. Try again $1/" $W/blood/scootlock/lock.blood; }
redit() { sed -i "s/lost the compositor connection[^\"]*/lost the compositor connection $1/" $W/rust/crates/scootlock/src/lock/mod.rs; }
both() { (cd $W/blood/scootlock && blood build --release -o $W/a) && (cd $W/blood/scootlock-check && blood build --release -o $W/b); }
tests() { (cd $W/blood/scootlock && blood test . --timeout 60); }
t "blood release clean" both; tail -1 $W/log
for i in 1 2 3; do bedit $i; t "blood release edit" both; done
t "blood tests first" tests; tail -1 $W/log
for i in 4 5 6; do bedit $i; t "blood tests edit" tests; done
du -sh $W/blood | cut -f1
export CARGO_TARGET_DIR=$W/target RUSTC_WRAPPER= CARGO_PROFILE_DEV_DEBUG=0
cd $W/rust
r() { nix develop -c cargo "$@"; }
r --version > /dev/null 2>&1
t "rust release clean" r build --release -p scootlock; tail -1 $W/log
for i in 1 2 3; do redit $i; t "rust release edit" r build --release -p scootlock; done
rm -rf $W/target
t "rust tests build first" r test -p scootlock --no-run; tail -1 $W/log
for i in 4 5 6; do redit $i; t "rust tests build edit" r test -p scootlock --no-run; done
rm -rf $W
