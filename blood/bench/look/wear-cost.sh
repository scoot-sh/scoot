#!/usr/bin/env bash
# wear-cost.sh RUST_DIR BLOOD_DIR LOOKS_DIR [ROUNDS]: what a change of look costs
# the bar at once and with a fade of 200 ms, what a bar at rest costs, and what the
# launcher and its gallery cost to open: processor time by the kernel's count and
# PSS, in turns, medians with the least and the most. Rust's compositor runs under
# both. PART=bar or PART=launch takes only that half.
set -u
RUST=$(realpath "$1") BLOOD=$(realpath "$2") LOOKS=$(realpath "$3") N=${4:-7}
d=$(mktemp -d /tmp/blood-wear-cost.XXXXXX); mine=(); finish() { for p in "${mine[@]}"; do kill "$p" 2> /dev/null; done; wait 2> /dev/null; rm -rf "$d"; }; trap finish EXIT
export XDG_RUNTIME_DIR=$d HOME=$d/home XDG_CONFIG_HOME=$d/c XDG_STATE_HOME=$d/s XDG_CACHE_HOME=$d/k SCOOT_SOCKET=$d/ipc.sock SCOOT_LOOKS_DIR=$LOOKS SCOOT_LOOK_STATE=$d/look-state
export DBUS_SESSION_BUS_ADDRESS=unix:path=$d/none DBUS_SYSTEM_BUS_ADDRESS=unix:path=$d/none PATH=$RUST:$PATH
mkdir -p "$HOME" $d/c/scoot $d/look-state; unset WAYLAND_DISPLAY DISPLAY
"$RUST/scoot" --headless --width 1920 --height 1080 --socket $SCOOT_SOCKET > /dev/null 2>&1 & mine+=($!)
until [ -S $SCOOT_SOCKET ]; do sleep .05; done; export WAYLAND_DISPLAY=$(cd $d; ls -d wayland-? | head -1)
for l in afterglow linen; do "$RUST/scoot" look build $LOOKS/$l --out $d/look-state/$l > /dev/null 2>&1; done
wear() { ln -sfn $1 $d/look-state/look; }
cpu() { local t=0 n f; for f in /proc/$1/task/*/schedstat; do read -r n _ < $f; t=$((t + n)); done; echo $t; }
woke() { cat /proc/$1/task/*/status | awk '/^voluntary/ { t += $2 } END { print t }'; }
pss() { awk '/^Pss:/ { print $2 }' /proc/$1/smaps_rollup; }
tell() { perl -MIO::Socket::UNIX -e 'my $s = IO::Socket::UNIX->new(Peer => $ARGV[0]) or die; print $s "$ARGV[1]\n"; $s->flush; <$s>' "$SOCK" "$1"; }
keep() { echo "$3" >> "$d/$1.$2"; }
for ((r = 0; r < N; r++)); do for w in rust blood; do
  dir=$RUST; [ $w = blood ] && dir=$BLOOD
  wear afterglow; if [ "${PART:-bar}" = bar ]; then "$dir/scootbar" daemon > /dev/null 2>&1 & b=$!; sleep 1.2; SOCK=$d/scootbar-$WAYLAND_DISPLAY.sock
  a=$(cpu $b); for i in 1 2 3 4 5; do wear linen; tell '{"protocol":1,"type":"reload-look"}'; sleep .1; wear afterglow; tell '{"protocol":1,"type":"reload-look"}'; sleep .1; done; keep $w "1 bar: change of look, us" $((($(cpu $b) - a) / 10000))
  a=$(cpu $b); for i in 1 2; do wear linen; tell '{"protocol":1,"type":"reload-look","fade-ms":200,"easing":"ease-out"}'; sleep .4; wear afterglow; tell '{"protocol":1,"type":"reload-look","fade-ms":200,"easing":"ease-out"}'; sleep .4; done; keep $w "2 bar: change with a fade, us" $((($(cpu $b) - a) / 4000))
  a=$(cpu $b); v=$(woke $b); sleep 5; keep $w "3 bar: 5 s at rest after it, us" $((($(cpu $b) - a) / 1000)); keep $w "4 bar: wakeups in them" $(($(woke $b) - v)); keep $w "5 bar: PSS, KB" $(pss $b); kill $b; wait $b 2> /dev/null; fi
  [ "${PART:-launch}" = launch ] || continue
  for g in "" --looks; do name=launcher; [ -n "$g" ] && name=gallery
    "$dir/scootlaunch" $g > /dev/null 2>&1 & b=$!; sleep 2.5; keep $w "6 $name: open, us" $(($(cpu $b) / 1000)); keep $w "7 $name: PSS, KB" $(pss $b)
    a=$(cpu $b); v=$(woke $b); sleep 2; keep $w "8 $name: wakeups in 2 s at rest" $(($(woke $b) - v)); kill $b; wait $b 2> /dev/null; sleep .1; done
done; done
mid() { sort -n "$1" | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] " (" a[1] "-" a[NR] ")" }'; }
echo "median of $N, load $(cut -d' ' -f1 /proc/loadavg)"
for f in $d/rust.*; do n=${f#$d/rust.}; printf '%-34s rust %-24s blood %s\n' "${n#? }" "$(mid "$f")" "$(mid "$d/blood.$n")"; done
