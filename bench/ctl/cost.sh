#!/usr/bin/env bash
# What building and testing the two languages' halves cost: wall and CPU
# seconds and the peak memory of all processes together, clean and after an
# edit; then what one run of each program costs.
#
# $SETS names the sets to run, all of them by default.
#
# usage: cost.sh BLOOD_DIR RUST_TREE TARGET_DIR RUST BLOOD
#   BLOOD_DIR is the src/ of a checkout; both trees are copies and are changed (RUST_TREE: ../rust-now.sh OUT sources); TARGET_DIR is emptied.
set -u
blood_dir=$1 rust_dir=$2 target=$3 rust=$4 program=$5
work=$(mktemp -d /tmp/blood-ctl-cost.XXXXXX)
trap 'rm -rf "$work" "$target"' EXIT
cat > "$work/inner.sh" <<'E'
cg=/sys/fs/cgroup$(cut -d: -f3- /proc/self/cgroup)
( m=0; while :; do while read -r k v; do [ "$k" = anon ] && { [ "$v" -gt "$m" ] && { m=$v; echo "$m" > "$OUT.mem"; }; break; }; done < "$cg/memory.stat"; sleep 0.05; done ) & s=$!
a=$(date +%s.%N); "$@" > "$OUT.log" 2>&1; rc=$?; b=$(date +%s.%N)
kill $s
awk -v a="$a" -v b="$b" -v m="$(cat "$OUT.mem")" -v rc=$rc -v n="$NAME" '/^usage_usec/{u=$2/1e6} END{printf "%-22s wall %5.1f  cpu %5.1f  peak %4.0f MB  exit %d\n", n, b-a, u, m/1048576, rc}' "$cg/cpu.stat"
[ $rc = 0 ] || tail -5 "$OUT.log"
E
# A full disk would hurt everybody on the machine, and makes nonsense of times.
room() { [ "$(df -m --output=avail "$rust_dir" | tail -1)" -gt 2500 ] || { echo "less than 2.5 GB free: stopped"; exit 1; }; }
m() { room; local name=$1; shift; echo 0 > "$work/m.mem"; NAME=$name OUT="$work/m" systemd-run --user --scope --quiet bash "$work/inner.sh" "$@"; }

echo "load $(cut -d' ' -f1-3 /proc/loadavg), $(nproc) cores"
real_home=$HOME
n=$(date +%s)
edit_blood() { n=$((n + 1)); echo "const TIMED: u64 = $n" > "$work/line"; sed -i '/^const TIMED/d' "$blood_dir/scoot-ipc/read.blood"; cat "$work/line" >> "$blood_dir/scoot-ipc/read.blood"; }
fresh() { find "$blood_dir" -name .blood -prune -exec rm -rf {} +; export HOME="$work/home$1"; mkdir -p "$HOME"; cd "$blood_dir/scootctl-main" || exit 1; blood pkg fetch > /dev/null 2>&1; }
want() { [[ " ${SETS:-blood-release blood-dev blood-tests rust-release rust-dev rust-tests} " == *" $1 "* ]]; }
if want blood-release; then
fresh 1
m 'Blood release, clean' blood build --release -o "$work/out"
for _ in 1 2 3; do edit_blood; m 'Blood release, edit' blood build --release -o "$work/out"; done
fi
if want blood-dev; then
fresh 2
m 'Blood dev, clean' blood build --dev -o "$work/out-dev"
for _ in 1 2 3; do edit_blood; m 'Blood dev, edit' blood build --dev -o "$work/out-dev"; done
fi
if want blood-tests; then
fresh 3
cd "$blood_dir" || exit 1
# By directory: named by namespace (`ipc`) the runner first spends half a minute
# and 1 GB on finding what else is reached.
m 'Blood tests, clean' blood test scoot-ipc scootctl
for _ in 1 2 3; do edit_blood; m 'Blood tests, edit' blood test scoot-ipc scootctl; done
fi
export HOME=$real_home

cd "$rust_dir" || exit 1
export RUSTC_WRAPPER= CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=$target
source=crates/scoot-ipc/src/lib.rs
cp "$source" "$work/lib.rs"
edit_rust() { n=$((n + 1)); cp "$work/lib.rs" "$source"; echo "const _: u64 = $n;" >> "$source"; }
rust_set() { local name=$1; shift; rm -rf "$target"; m "$name, clean" "$@"; for _ in 1 2; do edit_rust; m "$name, edit" "$@"; done; }
# The probe is the smallest program with both parsers and the codec in it.
cd "$rust_dir/blood/bench/ctl/rust-probe" || exit 1
source=$rust_dir/crates/scoot-ipc/src/lib.rs
! want rust-release || rust_set 'Rust release' cargo build --release
! want rust-dev || rust_set 'Rust dev' cargo build
cd "$rust_dir" || exit 1
! want rust-tests || rust_set 'Rust tests' cargo test -p scoot-ipc -p scootctl
cp "$work/lib.rs" "$rust_dir/crates/scoot-ipc/src/lib.rs"

echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
ls -l "$rust" "$program" | awk '{print "size", $5, $NF}'
for p in "$rust" "$program"; do
    perl -MTime::HiRes=time -e '
        my $p = shift; my @t; open(STDOUT, ">", "/dev/null");
        for (1 .. 300) { my $a = time; system($p, "msg", "help", "--json"); push @t, time - $a }
        @t = sort { $a <=> $b } @t;
        printf STDERR "%s: 300 runs of msg help --json, median %.2f ms, best %.2f ms\n", $p, $t[150] * 1000, $t[0] * 1000' "$p"
done
