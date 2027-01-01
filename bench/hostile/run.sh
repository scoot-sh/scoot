#!/usr/bin/env bash
# run.sh BIN [PART[:TEXT]...]: hostile clients, files and programs against the scoot and
# the apps in the folder BIN, each within 1 GB and with a limit of time. It says "ok" or
# "BAD" for each case and ends with 1 if one is BAD, 2 if something is missing. It is for
# the nightly run and takes about a quarter of an hour.
#
#   TEXT          only the cases with it in their name (svg: at its start); more with ","
#   SEED          of the three that try at random (printed; else drawn)
#   SECONDS_EACH  how long each of those runs (wild 100, the others 60)
#   KEEP          where they keep what fails (/tmp/hostile-kept)
#   LOOKS         the folder of the looks that come with scoot, if not this one's
#   ICONS, FONTS  folders of real ones for svgfuzz and fontfuzz
#
# Run it inside `nix develop .#blood-ci`. The probes and scootctl, which no package
# has, are built if BIN has none.
set -u
[ $# -gt 0 ] && [ -d "$1" ] || { sed -n '2,16s/^# \{0,1\}//p' "$0" >&2; exit 2; }
bin=$(cd "$1" && pwd); shift
here=$(cd "$(dirname "$0")" && pwd)
export PYTHONDONTWRITEBYTECODE=1 SEED=${SEED:-$((RANDOM * 32768 + RANDOM))} TMPDIR=/tmp
# A session of the caller's is not to be touched.
unset WAYLAND_DISPLAY DISPLAY SCOOT_SOCKET DBUS_SESSION_BUS_ADDRESS
all=(wire control wild bus numbers look font fontfuzz picture entry svg svgfuzz)
[ $# -gt 0 ] || set -- "${all[@]}"

missing=0
need() { for p in "$@"; do [ -x "$bin/$p" ] || { echo "$bin has no $p" >&2; missing=1; }; done; }
tool() { command -v "$1" >/dev/null || { echo "$1 is not on PATH" >&2; missing=1; }; }
tool python3
probes=()
for part; do
    case ${part%%:*} in
    wire | control | wild) need scoot ;;
    bus) need scoot scootnotify scootbar; tool dbus-daemon; [ -f "${SCOOT_TEST_FONTS:-}/dejavu/DejaVuSans.ttf" ] || { echo "SCOOT_TEST_FONTS is not set" >&2; missing=1; } ;;
    numbers) need scoot scootnotify scootbar scoot-globalshortcuts-portal; probes+=(lock-check:bench/probes/lock-check); tool dbus-daemon; [ -f "${SCOOT_TEST_FONTS:-}/dejavu/DejaVuSans.ttf" ] || { echo "SCOOT_TEST_FONTS is not set" >&2; missing=1; } ;;
    look) need scootbg; probes+=(scootctl:src/scootctl-main) ;;
    font | fontfuzz | picture | entry) probes+=(hostile-probe:bench/hostile/probe) ;;
    svg | svgfuzz) probes+=(svg-probe:bench/probes/svg-probe); type -P time >/dev/null || { echo "the program time is not on PATH" >&2; missing=1; } ;;
    *) echo "no part ${part%%:*}: there are ${all[*]}" >&2; missing=1 ;;
    esac
done
[ $missing = 0 ] || exit 2

for p in $(printf '%s\n' ${probes[@]+"${probes[@]}"} | sort -u); do
    [ -x "$bin/${p%%:*}" ] && continue
    tool blood; [ $missing = 0 ] || exit 2
    entry=$(sed -n 's/^ *entry: "\(.*\)".*/\1/p' "$here/../../${p#*:}/package.blood")
    (cd "$here/../.." && timeout 900 blood build "$entry" --release -o "$bin/${p%%:*}") || { echo "${p%%:*} was not built" >&2; exit 2; }
done

echo "seed $SEED"
bad=0 running=
# Who stops this script stops what it runs.
room=$(mktemp -d)
trap 'rm -rf "$room"' EXIT
trap '[ -z "$running" ] || kill "$running"; exit 130' INT TERM HUP
part() {
    echo "== $1"
    rm -f "$room/ended"
    ENDED=$room/ended ONLY=$only timeout -k 5 "$2" python3 "$here/$3.py" "${@:4}" &
    running=$!
    # Each writes there that it came to its end: a tool that does nothing would look well.
    if wait $running && [ -s "$room/ended" ]; then echo "ok  == $1"; else r=$?; bad=1; echo "BAD == $1$([ $r = 1 ] || echo ": ended with $r, after $2 s at most")"; fi
    running=
}
for p; do
    only=
    case $p in *:*) only=${p#*:} ;; esac
    case ${p%%:*} in
    wire) part wire 900 wire "$bin/scoot" ;;
    control) part control 300 control "$bin/scoot" ;;
    wild) part wild $((${SECONDS_EACH:-100} + 400)) wild "$bin/scoot" ;;
    bus) part bus 600 busbomb "$bin/scoot" "$bin/scootnotify" "$bin/scootbar" ;;
    numbers) part numbers 400 busnumbers "$bin" ;;
    look) part look 600 lookbomb "$bin/scootctl" "${LOOKS:-$here/../../looks}" ;;
    font) part font 300 fontbomb "$bin/hostile-probe" ;;
    fontfuzz) part fontfuzz $((${SECONDS_EACH:-60} + 100)) fontfuzz "$bin/hostile-probe" ;;
    picture) part picture 600 picbomb "$bin/hostile-probe" ;;
    entry) part entry 60 entrybomb "$bin/hostile-probe" ;;
    svg) part svg 900 ../launch/svg-hostile "$room" "$bin/svg-probe" 16,48,256 "$only" ;;
    svgfuzz) part svgfuzz $((${SECONDS_EACH:-60} + 400)) svgfuzz "$bin/svg-probe" ;;
    esac
done
[ $bad = 0 ] && echo "all ok, seed $SEED" || echo "some are BAD, seed $SEED"
exit $bad
