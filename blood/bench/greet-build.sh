#!/usr/bin/env bash
# greet-build.sh: seconds to build the login screen and its tests, from nothing
# and after an edit, in Blood and in Rust, in copies of its own. Blood gets a
# cache of its own with nothing but the downloaded packages in it. Rust's tests are built, not run.
W=~/blood-greetui-build; rm -rf $W; mkdir -p $W/cache; cd "$(dirname "$0")"/..; . "${BLOOD_ENV:-$HOME/blood-env-23.sh}"
rsync -a --exclude .blood . $W/blood; rsync -a --exclude target --exclude .git ~/bar-rust/ $W/rust
export BLOOD_PKG_CACHE=${BLOOD_PKG_CACHE:-${BLOOD_CACHE_DIR:-$HOME/.cache/blood}/v1/pkgs}; unset BLOOD_CACHE_DIR BLOOD_DB
TIMEFORMAT='%R s, CPU %U + %S'
t() { local n=$1; shift; printf '%-26s' "$n"; { time "$@" > $W/log 2>&1; } 2>&1 | tr -d '\n'; echo "  $(tail -1 $W/log | cut -c1-90)"; }
bedit() { sed -i "s/^priv const AT_ONCE: u64 = .*/priv const AT_ONCE: u64 = $((32 + $1))/" $W/blood/scoot-greet/greeter.blood; sed -i "s/^pub const GUARD: u64 = .*/pub const GUARD: u64 = 40$1/" $W/blood/scoot-greet/controls.blood; }
redit() { printf '#[allow(dead_code)]\nconst EDIT_%s: u32 = %s;\n' $1 $1 >> $W/rust/crates/scootgreet/src/main.rs; }
b() { (cd $W/blood/scoot-greet && XDG_CACHE_HOME=$W/cache blood "$@"); }
r() { (cd $W/rust && CARGO_TARGET_DIR=$W/target RUSTC_WRAPPER= CARGO_PROFILE_DEV_DEBUG=0 nix develop -c cargo "$@"); }
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
t "blood release clean" b build --release -o $W/a
for i in 1 2 3; do bedit $i; t "blood release edit" b build --release -o $W/a; done
t "blood tests first" b test . --timeout 60
for i in 4 5 6; do bedit $i; t "blood tests edit" b test . --timeout 60; done
r fetch > /dev/null 2>&1
t "rust release clean" r build --release -p scootgreet
for i in 1 2 3; do redit $i; t "rust release edit" r build --release -p scootgreet; done
t "rust tests build first" r test -p scootgreet --no-run
for i in 4 5 6; do redit $i; t "rust tests build edit" r test -p scootgreet --no-run; done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"; rm -rf $W; echo FINISHED
