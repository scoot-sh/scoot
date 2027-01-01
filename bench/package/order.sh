#!/usr/bin/env bash
# order.sh DESKTOP [PROGRAM...]: writes the lists in src/order again (order.py says what
# they are), from this code. For after a release or a large change: each function of a start
# that a list lacks may cost 64 KB of memory. With blood, foot, dbus-daemon, perl, magick
# and python3 on PATH (order.py names what else its scenes use), in `nix develop .#blood-ci` or alike; FONT, LOOKS, and BUILT, a folder
# that keeps the programs with lld's maps (100 MB), so that a part can run again. The programs are
# linked with BLOOD_CC, or clang, and with LLD, or ld.lld. TO=DIR writes the lists there. LISTS=DIR
# traces nothing: it only builds into BUILT with the lists of that folder, for order-cost.py.
# What the lists in src/order have stays in the new ones, as other machines run other functions:
# HAD= (empty) starts from nothing, for when they have grown much longer than what is traced.
# DESKTOP is the folder of a package in Blood, that the programs are played on. Another one is refused,
# and TMPDIR is /var/tmp when the one that is set lies on another disk than /: a start would run other functions.
set -eu
R=$(realpath "$1"); shift; cd "$(dirname "$0")/../.."
if [ -z "${LISTS:-}" ]; then
    [ "$(stat -c %d "${TMPDIR:-/tmp}")" = "$(stat -c %d /)" ] || export TMPDIR=/var/tmp
    python3 -B bench/package/order_list.py --fits "$R"
fi
D=${BUILT:-$(mktemp -d)}; [ -n "${BUILT:-}" ] || trap 'rm -rf "$D"' EXIT; mkdir -p "$D"
# Blood refuses a store that was made for another checkout, and the programs in there would be that one's.
[ "$(cat "$D/of" 2>/dev/null || echo "$PWD")" = "$PWD" ] || { echo "order.sh: $D holds programs of $(cat "$D/of"): take another BUILT" >&2; exit 2; }
echo "$PWD" >"$D/of"
# As the packages are built: which functions there are depends on the level, and on --symbols.
printf '#!/usr/bin/env bash\nfor w in "$@"; do [ "$w" != -c ] || exec "%s" "$@"; done\nexec bash "%s/link.sh" "%s" --ld-path="%s" "$@"\n' \
    "${BLOOD_CC:-clang}" "$PWD/src" "${BLOOD_CC:-clang}" "${LLD:-$(command -v ld.lld)}" >"$D/cc"; chmod +x "$D/cc"
# A store of its own: a program that was linked before is not linked again, and leaves no map. And a cache of its own,
# as the package's build has: a cache remembers what the C compiler answered, and the code is cut by that (PACKAGE.md).
export BLOOD_PKG_CACHE=${BLOOD_PKG_CACHE:-${BLOOD_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/blood}/v1/pkgs}
export BLOOD_CC=$D/cc BLOOD_DB=$D/store BLOOD_CACHE_DIR=$D/cache BLOOD_CPU=generic
awk '/^    [a-z]+ = \{/ { if (e) print n, e, o; n = $1; e = ""; o = 3 } / entry = / { split($3, w, "\""); e = w[2] } / binary = / { split($3, w, "\""); n = w[2] } / opt = / { split($3, w, "\""); o = w[2] } /^  binaryOf/ { print n, e, o; exit }' nix/blood-apps.nix |
while read -r name entry opt; do
    [ "$name" != scoot-look ] || continue
    [ $# = 0 ] || [[ " $* " = *" $name "* ]] || continue
    [ -x "$D/$name" ] || BLOOD_ORDER=${LISTS:+$LISTS/$name.txt} BLOOD_MAP=$D/$name.map blood build "$entry" --release --opt="$opt" -o "$D/$name" >&2 </dev/null
    if [ "$name" = scoot-globalshortcuts-portal ] && [ ! -x "$D/portal-probe" ]; then blood build ./bench/probes/portal-probe --release -o "$D/portal-probe" >&2 </dev/null; fi
    # The checker beside the lock is one with a made-up PAM: this machine's is never asked.
    if [ "$name" = scootlock ]; then
        [ -x "$D/lock-check" ] || BLOOD_MAP=$D/lock-check.map blood build ./bench/probes/lock-check --release --opt="$opt" -o "$D/lock-check" >&2 </dev/null
        printf '#!/bin/sh\nexec "%s/lock-check" check\n' "$D" >"$D/scootlock-check"; chmod +x "$D/scootlock-check"
    fi
done
[ -z "${LISTS:-}" ] || exit 0
# No package has scootctl, but it puts the looks on the desktops that are played.
[ -x "$D/scootctl" ] || BLOOD_MAP=$D/scootctl.map blood build scootctl_main.main --release -o "$D/scootctl" >&2 </dev/null
unshare -rm "$(command -v python3)" bench/package/order.py "$D" "$R" "${TO:-src/order}" "$@"
