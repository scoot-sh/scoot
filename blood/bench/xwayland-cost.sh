#!/usr/bin/env bash
# What X programs cost each compositor: memory in kB of its own (Pss),
# processor time in ms from the scheduler's own count, wakeups, and ms until
# something is seen. X is switched on in all but the first number.
#   TOOLS=PREFIX xwayland-cost.sh BLOOD_SCOOT RUST_SCOOT [ROUNDS]
set -u
here=$(cd "$(dirname "$0")" && pwd)
blood=$1 rust=$2 rounds=${3:-5}
out=$(mktemp -d /tmp/blood-xwayland-cost.XXXXXX); trap 'rm -rf "$out"' EXIT
cat > "$out/play.sh" << 'END'
PATH=$TOOLS-xterm/bin:$PATH
pss() { awk '/^Pss:/ {print $2}' /proc/$1/smaps_rollup 2> /dev/null || echo 0; }
server() { pgrep -P $pid -f "Xwayland :"; }
spent() { cat /proc/$1/task/*/schedstat 2> /dev/null | awk '{s += $1} END {printf "%.1f", s / 1000000}'; }
woken() { cat /proc/$1/task/*/status 2> /dev/null | awk '/^voluntary/ {s += $2} END {print s + 0}'; }
less() { awk -v a="$1" -v b="$2" 'BEGIN {printf "%.1f", b - a}'; }
put() { line="$line $1=$2"; }
line=
sleep 1
put pss-idle $(pss $pid); s=$(server); put x-pss-idle $(pss ${s:-0})
a=$(woken $pid); t=$(spent $pid); sleep 5; put wakes-5s $(($(woken $pid) - a)); put ms-5s $(less $t $(spent $pid))
# From the start of the program to a picture that is another.
seen() { local n=$1; shift; local a=$(date +%s%N); "$@" > /dev/null 2>&1 & mine+=($!)
    while [ "$(say windows | grep -c '"visible": true')" -lt $n ]; do :; done
    while say screenshot --no-cursor --out "$out/now.png" > /dev/null; cmp -s "$out/now.png" "$out/was.png"; do :; done
    echo $((($(date +%s%N) - a) / 1000000)) > "$out/ms"; }
say screenshot --no-cursor --out "$out/was.png" > /dev/null
seen 1 xeyes; put first-app-ms $(cat "$out/ms"); sleep 1
say screenshot --no-cursor --out "$out/was.png" > /dev/null
seen 2 xterm -e cat; put next-app-ms $(cat "$out/ms"); sleep 1.5
x=$(server)
put pss-two $(pss $pid); put x-pss-two $(pss ${x:-0})
a=$(woken $pid); t=$(spent $pid); sleep 5; put wakes-two-5s $(($(woken $pid) - a)); put ms-two-5s $(less $t $(spent $pid))
t=$(spent $pid); for i in $(seq 200); do say pointer move $((i * 5)) $((i * 3)) > /dev/null; done; sleep .3; put 200-moves-ms $(less $t $(spent $pid))
t=$(spent $pid); for i in $(seq 40); do say type abcdefghij > /dev/null; done; sleep .3; put 400-keys-ms $(less $t $(spent $pid))
t=$(spent $pid); for i in $(seq 20); do say action focus-column left > /dev/null; say action focus-column right > /dev/null; done; sleep .5; put 40-focus-ms $(less $t $(spent $pid))
echo "$WHO$line"
END
for r in $(seq "$rounds"); do for who in rust blood; do WHO=$who bash "$here/xwayland-try.sh" "${!who}" "$out/run" "$out/play.sh" 2>&1 | grep '^\(rust\|blood\)'; done; done > "$out/all"
# The median of each.
awk '{for (i = 2; i <= NF; i++) {split($i, p, "="); if (!(p[1] in seen)) {seen[p[1]] = ++n; name[n] = p[1]}; v[$1, p[1], ++c[$1, p[1]]] = p[2]}}
function mid(w, k,  i, j, t, m) {m = c[w, k]; for (i = 1; i <= m; i++) for (j = i + 1; j <= m; j++) if (v[w, k, j] + 0 < v[w, k, i] + 0) {t = v[w, k, i]; v[w, k, i] = v[w, k, j]; v[w, k, j] = t}; return v[w, k, int((m + 1) / 2)] " (" v[w, k, 1] ".." v[w, k, m] ")"}
END {for (i = 1; i <= n; i++) printf "%-16s rust %-26s blood %s\n", name[i], mid("rust", name[i]), mid("blood", name[i])}' "$out/all"
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
