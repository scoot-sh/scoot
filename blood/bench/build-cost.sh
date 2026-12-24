#!/usr/bin/env bash
# build-cost.sh: what each build uses: wall and CPU seconds, peak memory of all its processes together, disk left behind.
# Memory is the cgroup's anonymous memory, sampled every 50 ms, so page cache does not count.
# Run inside the scoot dev shell with blood on PATH.
cat > /tmp/ab-inner.sh <<'E'
cg=/sys/fs/cgroup$(cut -d: -f3- /proc/self/cgroup)
exec 9<> <(:)
( m=0; echo 0 > $OUT.mem; while :; do while read -r k v; do [ "$k" = anon ] && { [ $v -gt $m ] && { m=$v; echo $m > $OUT.mem; }; break; }; done < $cg/memory.stat; read -t 0.05 -u 9; done ) & s=$!
a=$(date +%s.%N); "$@" > $OUT.log 2>&1; rc=$?; b=$(date +%s.%N)
kill $s
awk -v a=$a -v b=$b -v m=$(cat $OUT.mem) -v rc=$rc -v n="$NAME" '/^usage_usec/{u=$2/1e6} END{printf "%-24s wall %.1f cpu %.1f cores %.1f peakMB %.0f rc=%d\n", n, b-a, u, u/(b-a), m/1048576, rc}' $cg/cpu.stat
[ $rc = 0 ] || tail -5 $OUT.log
E
m() { NAME=$1 OUT=/tmp/ab-bc systemd-run --user --scope --quiet bash /tmp/ab-inner.sh "${@:2}"; }
find ~/bar-rust -newermt now -not -path "*/.git/*" -exec touch {} +
export RUSTC_WRAPPER= CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=~/bar-rust-ct
SRC=~/bar-rust/crates/scootbar/src/config.rs; cp $SRC /tmp/ab-config.rs; OLDHOME=$HOME
trap 'cp /tmp/ab-config.rs $SRC; rm -rf $CARGO_TARGET_DIR /tmp/cc /tmp/h.*' EXIT
N=0; redit() { N=$((N+1)); cp /tmp/ab-config.rs $SRC; echo "const _: u32 = $N; // bench" >> $SRC; }
M=$(( $(date +%s) % 100000 * 10 )); bedit() { M=$((M+1)); sed -i "s/^const STRIP: i64 = [0-9]*/const STRIP: i64 = $M/" bar.blood; }
echo "cores $(nproc) $(free -m | awk '/Mem:/{print "ramMB", $2}')"
fresh() { rm -rf /tmp/cc; cp -r $OLDHOME/bar-blood /tmp/cc; find /tmp/cc -name .blood -prune -exec rm -rf {} +; cd /tmp/cc/scootbar; export HOME=$(mktemp -d /tmp/h.XXXX); blood pkg fetch > /dev/null 2>&1; }
disk() { echo "$1 diskMB $(du -scm "${@:2}" 2>/dev/null | tail -1 | cut -f1)"; }
fresh; m blood-release-clean blood build --release -o /tmp/cc/out; disk blood-release $HOME /tmp/cc/scootbar/.blood
for r in 1 2 3; do bedit; m blood-release-edit blood build --release -o /tmp/cc/out; done
fresh; m blood-dev-clean blood build --dev -o /tmp/cc/out; for r in 1 2 3; do bedit; m blood-dev-edit blood build --dev -o /tmp/cc/out; done
fresh; m blood-test-clean blood test; for r in 1 2 3; do bedit; m blood-test-edit blood test; done; disk blood-test $HOME /tmp/cc/scootbar/.blood
export HOME=$OLDHOME; cd ~/bar-rust
F="-p scootbar --no-default-features --features clock,workspaces"
rust() { local n=$1; shift; rm -rf $CARGO_TARGET_DIR; redit; m $n-clean "$@"; disk $n $CARGO_TARGET_DIR; redit; m $n-edit "$@"; redit; m $n-edit "$@"; }
off() { CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 "$@"; }
rust rust-dev cargo build $F
rust rust-test cargo nextest run $F --bins --no-fail-fast
off rust rust-release-off cargo build --release $F
rust rust-release-fat cargo build --release $F
off rust full-release-off cargo build --release -p scootbar
rust full-release-fat cargo build --release -p scootbar
echo COSTDONE
