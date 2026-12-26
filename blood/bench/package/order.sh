#!/usr/bin/env bash
# order.sh RUST_DIR [PROGRAM...]: writes the lists in blood/order again (order.py says what
# they are), from this code. For after a release or a large change: each function of a start
# that a list lacks may cost 64 KB of memory. With blood, foot, dbus-daemon, perl, magick
# and python3 on PATH, in `nix develop .#blood-ci` or alike; FONT, LOOKS, and BUILT, a folder
# that keeps the programs with their names (300 MB), so that a part can run again.
set -eu
R=$(realpath "$1"); shift; cd "$(dirname "$0")/../.."
D=${BUILT:-$(mktemp -d)}; [ -n "${BUILT:-}" ] || trap 'rm -rf "$D"' EXIT; mkdir -p "$D"
# As the packages are built: which functions are left depends on the level.
awk '/^    [a-z]+ = \{/ { if (e) print n, e, o; n = $1; e = ""; o = 3 } / entry = / { split($3, w, "\""); e = w[2] } / binary = / { split($3, w, "\""); n = w[2] } / opt = / { split($3, w, "\""); o = w[2] } /^  binaryOf/ { print n, e, o; exit }' ../nix/blood-apps.nix |
while read -r name entry opt; do
    [ "$name" != scoot-look ] || continue
    [ $# = 0 ] || [[ " $* " = *" $name "* ]] || continue
    [ -x "$D/$name" ] || blood build "$entry" --release --symbols --opt="$opt" -o "$D/$name" >&2 </dev/null
    # The checker beside the lock is one with a made-up PAM: this machine's is never asked.
    if [ "$name" = scootlock ]; then
        [ -x "$D/lock-check" ] || blood build ./bench/probes/lock-check --release -o "$D/lock-check" >&2 </dev/null
        printf '#!/bin/sh\nexec "%s/lock-check" check\n' "$D" >"$D/scootlock-check"; chmod +x "$D/scootlock-check"
    fi
done
unshare -rm "$(command -v python3)" bench/package/order.py "$D" "$R" order "$@"
