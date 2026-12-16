#!/usr/bin/env bash
# Drives scoot end to end over IPC only: start it, open a terminal inside it,
# type into that terminal, and capture the screen. Backend-agnostic by design
# -- IPC input/introspection works the same regardless of how the compositor
# presents itself, so this is the regression net for every backend, not just
# --headless.
#
# The number of `ok:` lines is environment-dependent, so do not quote it as a
# fixed target: the dmabuf check needs `wayland-info` and the ANSI check needs
# `$LOG` to be a regular file, so a run can legitimately report one or two
# fewer than another on the same commit. `rc=0` is the pass condition.
#
# MODE selects the backend (default --headless); RENDERER selects which
# renderer draws the frames it checks (default auto, which resolves to `cpu`
# under --headless/--nested; or `cpu`/`gpu` explicitly), e.g. RENDERER=gpu
# scripts/smoke-test.sh. For
# --nested, run this script itself inside a host compositor, e.g.:
#   WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
#     cage -- env MODE=--nested scripts/smoke-test.sh
# so scoot's own Connection::connect_to_env() (nested.rs) finds cage's
# WAYLAND_DISPLAY when it starts, not this shell's.
#
# Every temp path this script uses derives from one overridable prefix, so
# two concurrent runs (e.g. two agents verifying different branches on the
# same VM) can't collide: run one as SMOKE_PREFIX=/tmp/smoke-a
# scripts/smoke-test.sh and the other as SMOKE_PREFIX=/tmp/smoke-b
# scripts/smoke-test.sh and every socket, log, screenshot, config and
# scratch file below becomes /tmp/smoke-a* vs /tmp/smoke-b*. Two runs
# sharing one prefix still collide -- prefixes must differ. An explicit
# SOCKET/SHOT/LOG/CONFIG/TYPED still wins over the prefix-derived default
# for that one path, so existing callers that set SOCKET/LOG/MODE/SCOOT
# keep working; with SMOKE_PREFIX unset every default is exactly the
# hardcoded path below. A trailing slash on the prefix is stripped, a
# nonexistent parent dir is created (mkdir -p), and every expansion is
# quoted so a prefix containing spaces works.
#
# SCOOT picks which binary this run tests: an explicit value always wins;
# otherwise SCOOT defaults to the invoking tree
# ($CARGO_TARGET_DIR/debug/scoot when set, else
# <this repo>/target/debug/scoot resolved from this script's own location,
# so the script runs from any cwd). The client under test is that same
# binary's `msg` (`scoot msg ...` is the only client): a compositor from
# one tree driven by a client from another is the wrong-verdict class this
# default exists to prevent. A bare name not on PATH fails loudly before
# anything launches, and the run's first lines print the binary's path,
# source and mtime -- read them and confirm the binary is your build,
# especially where CARGO_TARGET_DIR is shared between checkouts.
#
# SCOOTBG is the wallpaper daemon the [wallpaper] section runs (default: the
# scootbg next to SCOOT, the same build; `cargo build -p scootbg`). Without
# one, the wallpaper section is skipped with a message, unless
# SMOKE_REQUIRE_SCOOTBG=1 (CI sets it), which makes a missing scootbg a
# failure rather than a silent skip.
set -euo pipefail

MODE=${MODE:---headless}
# Which binary this run tests. An explicit SCOOT always wins, so
# existing callers and CI (which set it) see no change.
#
# The SCOOT default is the invoking tree, never a machine-specific absolute
# path: $CARGO_TARGET_DIR/debug/scoot when that is set (the builder's real
# output dir -- export a private one and the default follows your build),
# else <this-script's-repo>/target/debug/scoot, resolved from this script's
# own location rather than the cwd, so the script runs from anywhere. A
# globally shared CARGO_TARGET_DIR (the dev VM points every checkout at
# /var/cargo-target) still resolves to the shared binary -- the header below
# then shows exactly which file that is, so read it and confirm it is your
# build before trusting a green run.
#
# A bare SCOOT (found on PATH rather than naming a file) is pinned to its
# full path first, so the checks and the header all see one file --
# dirname of a bare name would be ".", i.e. the cwd, which is the wrong tree
# by construction.
#
# A missing binary, not a regular file, or not executable fails loudly
# here, before anything launches, instead of testing someone else's binary
# -- or nothing at all -- and calling it green.
if [ -n "${SCOOT:-}" ]; then
    SCOOT_SRC="environment"
elif [ -n "${CARGO_TARGET_DIR:-}" ]; then
    SCOOT="$CARGO_TARGET_DIR/debug/scoot"
    SCOOT_SRC="default from CARGO_TARGET_DIR"
else
    SCOOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../target/debug/scoot"
    SCOOT_SRC="default from the invoking tree"
fi
case "$SCOOT" in
    */*) ;;
    *)
        SCOOT_ON_PATH=$(command -v "$SCOOT" || true)
        if [ -z "$SCOOT_ON_PATH" ]; then
            echo "error: SCOOT='$SCOOT' names no file and is not on PATH -- set SCOOT to the compositor binary to test"
            exit 1
        fi
        case "$SCOOT_ON_PATH" in
            */*) SCOOT="$SCOOT_ON_PATH" ;;
            *) SCOOT="$PWD/$SCOOT_ON_PATH" ;;
        esac
        SCOOT_SRC="$SCOOT_SRC (on PATH at $SCOOT)"
        ;;
esac
if [ ! -f "$SCOOT" ] || [ ! -x "$SCOOT" ]; then
    echo "error: no compositor binary at SCOOT=$SCOOT ($SCOOT_SRC) -- set SCOOT explicitly or build first (cargo build -p scoot)"
    exit 1
fi
if [ -n "${SCOOTCTL:-}" ]; then
    echo "error: SCOOTCTL is gone -- the standalone client was removed, \`scoot msg\` (from SCOOT above) is the only client; unset SCOOTCTL"
    exit 1
fi
echo "--- binary ---"
echo "SCOOT=$SCOOT ($SCOOT_SRC)"
ls -l "$SCOOT"
if [ -n "${SCOOTBG:-}" ]; then
    SCOOTBG_SRC="environment"
else
    SCOOTBG="$(dirname "$SCOOT")/scootbg"
    SCOOTBG_SRC="default next to SCOOT (same build)"
fi
if [ -f "$SCOOTBG" ] && [ -x "$SCOOTBG" ]; then
    echo "SCOOTBG=$SCOOTBG ($SCOOTBG_SRC)"
    ls -l "$SCOOTBG"
elif [ "${SMOKE_REQUIRE_SCOOTBG:-}" = 1 ]; then
    echo "error: SMOKE_REQUIRE_SCOOTBG=1 but there is no scootbg at SCOOTBG=$SCOOTBG ($SCOOTBG_SRC) -- build it (cargo build -p scootbg) or set SCOOTBG"
    exit 1
else
    echo "SCOOTBG=$SCOOTBG ($SCOOTBG_SRC): not there -- the [wallpaper] section will be skipped (build it with cargo build -p scootbg)"
    SCOOTBG=""
fi
# RENDERER picks which renderer composites the frames this run checks
# (`cpu`, `gpu` (which needs --headless or --nested), or `auto`; see README).
# Unset means the flag is not passed at all, so the default run exercises
# the `auto` default (which resolves to `cpu` here) with byte-for-byte the
# command shape this script has always used. Only the main compositor below takes it: the config-fallback
# launches further down check config parsing, not pixels.
RENDERER=${RENDERER:-}
RENDERER_ARGS=()
if [ -n "$RENDERER" ]; then
    RENDERER_ARGS=(--renderer "$RENDERER")
fi
SMOKE_PREFIX=${SMOKE_PREFIX:-}
while [ -n "$SMOKE_PREFIX" ] && [ "$SMOKE_PREFIX" != "/" ] && [ "${SMOKE_PREFIX%/}" != "$SMOKE_PREFIX" ]; do
    SMOKE_PREFIX=${SMOKE_PREFIX%/}
done
if [ -n "$SMOKE_PREFIX" ]; then
    mkdir -p "$(dirname "$SMOKE_PREFIX")"
    SOCKET=${SOCKET:-"$SMOKE_PREFIX.sock"}
    SHOT=${SHOT:-"$SMOKE_PREFIX.png"}
    LOG=${LOG:-"$SMOKE_PREFIX.log"}
    CONFIG=${CONFIG:-"$SMOKE_PREFIX-appearance.toml"}
    TYPED_DEFAULT="$SMOKE_PREFIX-typed.txt"
    KILLED="$SMOKE_PREFIX-killed.png"
    CONFIG_SOCK="$SMOKE_PREFIX-config.sock"
    CONFIG_LOG="$SMOKE_PREFIX-config.log"
    CAPITAL_SOCK="$SMOKE_PREFIX-capital.sock"
    CAPITAL_LOG="$SMOKE_PREFIX-capital.log"
    SCROLL_SOCK="$SMOKE_PREFIX-scroll.sock"
    SCROLL_LOG="$SMOKE_PREFIX-scroll.log"
    SCROLL_TEMPLATE="$SMOKE_PREFIX-scroll-XXXXXX.toml"
    BROKEN_SOCK="$SMOKE_PREFIX-broken.sock"
    BROKEN_LOG="$SMOKE_PREFIX-broken.log"
    CONFIG_TEMPLATE="$SMOKE_PREFIX-config-XXXXXX.toml"
    CAPITAL_TEMPLATE="$SMOKE_PREFIX-capital-XXXXXX.toml"
    BROKEN_TEMPLATE="$SMOKE_PREFIX-broken-XXXXXX.toml"
    XWAYLAND_SOCK="$SMOKE_PREFIX-xwayland.sock"
    XWAYLAND_LOG="$SMOKE_PREFIX-xwayland.log"
    XWAYLAND_DISPLAY_MARKER="$SMOKE_PREFIX-xdisplay.txt"
    NOX_SOCK="$SMOKE_PREFIX-nox.sock"
    NOX_LOG="$SMOKE_PREFIX-nox.log"
    WALLPAPER_SOCK="$SMOKE_PREFIX-wp.sock"
    WALLPAPER_LOG="$SMOKE_PREFIX-wp.log"
    WALLPAPER_DIR="$SMOKE_PREFIX-wp"
    LOOKS_SOCK="$SMOKE_PREFIX-looks.sock"
    LOOKS_LOG="$SMOKE_PREFIX-looks.log"
    LOOKS_DIR="$SMOKE_PREFIX-looks"
else
    SOCKET=${SOCKET:-/run/user/$(id -u)/scoot-smoke.sock}
    SHOT=${SHOT:-/tmp/scoot-smoke.png}
    LOG=${LOG:-/tmp/scoot-smoke.log}
    CONFIG=${CONFIG:-/tmp/scoot-smoke-appearance.toml}
    TYPED_DEFAULT=/tmp/scoot-smoke-typed.txt
    KILLED=/tmp/scoot-smoke-killed.png
    CONFIG_SOCK="/run/user/$(id -u)/scoot-smoke-config.sock"
    CONFIG_LOG=/tmp/scoot-smoke-config.log
    CAPITAL_SOCK="/run/user/$(id -u)/scoot-smoke-capital.sock"
    CAPITAL_LOG=/tmp/scoot-smoke-capital.log
    SCROLL_SOCK="/run/user/$(id -u)/scoot-smoke-scroll.sock"
    SCROLL_LOG=/tmp/scoot-smoke-scroll.log
    SCROLL_TEMPLATE=/tmp/scoot-smoke-scroll-XXXXXX.toml
    BROKEN_SOCK="/run/user/$(id -u)/scoot-smoke-broken.sock"
    BROKEN_LOG=/tmp/scoot-smoke-broken.log
    CONFIG_TEMPLATE=/tmp/scoot-smoke-config-XXXXXX.toml
    CAPITAL_TEMPLATE=/tmp/scoot-smoke-capital-XXXXXX.toml
    BROKEN_TEMPLATE=/tmp/scoot-smoke-broken-XXXXXX.toml
    XWAYLAND_SOCK="/run/user/$(id -u)/scoot-smoke-xwayland.sock"
    XWAYLAND_LOG=/tmp/scoot-smoke-xwayland.log
    XWAYLAND_DISPLAY_MARKER=/tmp/scoot-smoke-xdisplay.txt
    NOX_SOCK="/run/user/$(id -u)/scoot-smoke-nox.sock"
    NOX_LOG=/tmp/scoot-smoke-nox.log
    WALLPAPER_SOCK="/run/user/$(id -u)/scoot-smoke-wp.sock"
    WALLPAPER_LOG=/tmp/scoot-smoke-wp.log
    WALLPAPER_DIR=/tmp/scoot-smoke-wp
    LOOKS_SOCK="/run/user/$(id -u)/scoot-smoke-looks.sock"
    LOOKS_LOG=/tmp/scoot-smoke-looks.log
    LOOKS_DIR=/tmp/scoot-smoke-looks
fi
export SCOOT_SOCKET="$SOCKET"

rm -f "$SOCKET" "$SHOT" "$LOG" "$CONFIG"

# A deliberately distinctive, non-default [appearance] -- so the pixel checks
# below can't pass by accident against whatever the built-in defaults happen
# to be. gap stays at its own default (12): RING_WIDTH is exactly half of
# that, right at the clamp boundary (see decorations.rs's
# Appearance::clamped) without tripping it, so this also doubles as a check
# that a legal, non-clamped width isn't clamped anyway.
#
# A single variable, not a literal repeated in the config below and again in
# the pixel-sampling math further down -- two independent copies of "6" would
# only need one of them edited to silently break the sampling geometry.
RING_WIDTH=6
cat >"$CONFIG" <<EOF
[appearance]
focus_ring_width = $RING_WIDTH
focus_ring_active_color = "#ff00ff"
focus_ring_inactive_color = "#00ffff"
background_color = "#123456"
EOF

# Reads one pixel out of a PNG as "R G B" (0-255), via whichever of
# magick/convert is on PATH, falling back to a throwaway `nix shell` when
# neither is (e.g. before vm/configuration.nix's `pkgs.imagemagick` addition
# has been picked up by a VM rebuild -- see that file's comment on this).
magick_cmd() {
    if command -v magick >/dev/null 2>&1; then
        magick "$@"
    elif command -v convert >/dev/null 2>&1; then
        convert "$@"
    else
        nix shell nixpkgs#imagemagick -c magick "$@"
    fi
}

read_pixel() {
    local png="$1" x="$2" y="$3"
    local raw inner
    # -depth 8 forces 0-255 integer channel output regardless of this
    # ImageMagick build's own default quantum depth (some builds are Q16,
    # which without this would print e.g. percentages or a 16-bit scale
    # instead) -- our own PNGs (screenshot.rs) are already 8-bit, so this is
    # a no-op for them and only guards against a differently-built magick.
    raw=$(magick_cmd "$png" -depth 8 -format '%[pixel:p{'"$x"','"$y"'}]' info:)
    inner=${raw#*(}
    inner=${inner%)*}
    IFS=',' read -r -a channels <<<"$inner"
    echo "${channels[0]} ${channels[1]} ${channels[2]}"
}

# Asserts the pixel at ($x,$y) in $png is $want_hex ("#rrggbb"), within a
# small tolerance (compositing/format round-tripping, not a hue difference)
# -- a hard mismatch is a real bug, not compositor noise.
expect_pixel_color() {
    local png="$1" x="$2" y="$3" want_hex="$4" label="$5"
    local want_r want_g want_b got_r got_g got_b
    want_r=$((16#${want_hex:0:2}))
    want_g=$((16#${want_hex:2:2}))
    want_b=$((16#${want_hex:4:2}))
    read -r got_r got_g got_b < <(read_pixel "$png" "$x" "$y")
    local dr dg db
    dr=$(( want_r > got_r ? want_r - got_r : got_r - want_r ))
    dg=$(( want_g > got_g ? want_g - got_g : got_g - want_g ))
    db=$(( want_b > got_b ? want_b - got_b : got_b - want_b ))
    if [ "$dr" -gt 2 ] || [ "$dg" -gt 2 ] || [ "$db" -gt 2 ]; then
        echo "BUG: $label pixel at ($x,$y) is rgb($got_r,$got_g,$got_b), expected #$want_hex (rgb($want_r,$want_g,$want_b))"
        return 1
    fi
    echo "ok: $label pixel at ($x,$y) matches #$want_hex"
}

# The newest process named exactly $2 among $1's descendants, or nothing.
# State::spawn starts children directly (Command::new, no shell), but a
# wrapper that forks rather than execs would put one more level between, so
# this walks the whole tree rather than only $1's direct children.
descendant_named() {
    local parents="$1" frontier="$1" next
    while next=$(pgrep -d, -P "$frontier") && [ -n "$next" ]; do
        parents="$parents,$next"
        frontier=$next
    done
    pgrep -n -x -P "$parents" "$2" || true
}

# text_has TEXT [GREP-OPTION...] PATTERN: does TEXT hold a matching line?
# Use it instead of `producer | grep -q`. Under pipefail that pipeline can
# report "no match" when grep matched: grep -q exits at its first match,
# a producer still writing dies of SIGPIPE (141), and the pipeline takes
# its status. Capture the producer's output first, then search it.
text_has() {
    local text=$1
    shift
    grep -q "$@" <<<"$text"
}

"$SCOOT" "$MODE" --width 1200 --height 800 "${RENDERER_ARGS[@]}" --socket "$SOCKET" \
    --config "$CONFIG" >"$LOG" 2>&1 &
compositor=$!
trap 'kill "$compositor" 2>/dev/null || true' EXIT

for _ in $(seq 1 60); do
    [ -S "$SOCKET" ] && break
    sleep 0.1
done
if [ ! -S "$SOCKET" ]; then
    echo "the control socket never appeared; compositor log:"
    tail -20 "$LOG"
    exit 1
fi

echo "--- version ---"
"$SCOOT" msg version

echo "--- the log is plain text, since it is going to a file and not a terminal ---"
# `$LOG` is a redirected stdout, so `init_logging`'s `IsTerminal` gate must
# have turned color off. Guarded here because the un-guarded version of this
# bug was not cosmetic: escapes between a field name and its value made
# `scanout="gpu"` unmatchable by an obvious grep, and the Asahi Test 4 harness
# duly reported the presentation tier as absent on a run where it had come up
# (see Asahi.md's Test 4 traps). Every log consumer in scripts/ greps this
# shape, and a one-line regression would silently break all of them.
# Only when `$LOG` really is a file. It is caller-overridable, and a caller
# who points it at `/dev/tty` or `/dev/stdout` from a terminal makes color
# legitimately *on* -- asserting against that would fail correct behaviour.
if [ -f "$LOG" ]; then
    if grep -qa "$(printf '\033')" "$LOG"; then
        echo "BUG: the compositor wrote ANSI escapes to a redirected log"
        grep -a "$(printf '\033')" "$LOG" | head -3 | cat -v
        exit 1
    fi
    echo "ok: no ANSI escapes in the redirected log"
else
    echo "skipped: \$LOG is not a regular file, so color may legitimately be on"
fi

echo "--- opening a terminal ---"
"$SCOOT" msg action spawn foot

echo "--- waiting for it to appear as a window ---"
mapped=0
for _ in $(seq 1 100); do
    if windows_json=$("$SCOOT" msg windows) && text_has "$windows_json" '"app_id"'; then
        mapped=1
        break
    fi
    sleep 0.2
done
if [ "$mapped" -ne 1 ]; then
    echo "foot never mapped a window; compositor log:"
    tail -30 "$LOG"
    exit 1
fi
"$SCOOT" msg windows

echo "--- client requests and errors over a live session ---"
# One client only (`scoot msg`): these pin that a request answered live is
# well-formed on stdout with exit 0, and that malformed arguments fail
# loudly (non-zero exit, the error on stderr) rather than reaching the
# compositor. `windows` runs here, with two terminals mapped, so the reply
# is non-empty.
request_ok() {
    desc=$1; shift
    prefix=${SMOKE_PREFIX:-/tmp/scoot-smoke}
    out="$prefix-client.out"
    code=0
    "$SCOOT" msg "$@" >"$out" || code=$?
    if [ "$code" != "0" ]; then
        echo "BUG: $desc failed live with exit $code"
        exit 1
    fi
}
request_ok "version" version
request_ok "windows" windows
request_ok "outputs" outputs
# Screenshots of the same settled screen must be well-formed PNG bytes.
"$SCOOT" msg wait-idle --quiet-ms 500 --timeout-ms 10000
request_ok "screenshot bytes" screenshot
# `action` replies and malformed-arg errors, same treatment.
request_ok "an action reply" action focus-column left
for bad in "frobnicate" "pointer move x 1" "action focus-column sideways"; do
    # `|| code=$?` (not a bare capture): a failing client inside `$(...)`
    # trips `set -e` on the assignment itself, so the exit code is taken in
    # the guard. `$bad` splits on purpose -- each entry is a word list.
    code=0
    # shellcheck disable=SC2086
    err=$("$SCOOT" msg $bad 2>&1) || code=$?
    if [ "$code" = "0" ]; then
        echo "BUG: '$bad' unexpectedly succeeded with exit 0"
        exit 1
    fi
    if [ -z "$err" ]; then
        echo "BUG: '$bad' failed silently with exit $code and empty stderr"
        exit 1
    fi
done
echo "ok: the client answers requests and refuses bad arguments"

echo "--- checking the spawned terminal got an activation token ---"
# State::spawn mints an xdg-activation token per child
# (XDG_ACTIVATION_TOKEN). Exactly one foot descends from this compositor
# this early in the script, so the newest match among its descendants is
# unambiguous. A system-wide `pgrep` is not: another session's foot (a
# desktop the test runs nested in, a second smoke run) can be newer.
foot_pid=$(descendant_named "$compositor" foot)
if [ -z "$foot_pid" ]; then
    echo "BUG: no foot process descends from the compositor (pid $compositor)"
    exit 1
fi
# One read of foot's environment serves this check and the next.
if ! foot_env=$(tr '\0' '\n' <"/proc/$foot_pid/environ"); then
    echo "BUG: cannot read the environment of foot (pid $foot_pid)"
    exit 1
fi
if ! text_has "$foot_env" '^XDG_ACTIVATION_TOKEN=.\+$'; then
    echo "BUG: the foot State::spawn started carries no XDG_ACTIVATION_TOKEN"
    exit 1
fi
echo "ok: the spawned terminal carries XDG_ACTIVATION_TOKEN"

echo "--- checking the spawned terminal got the session environment ---"
# State::spawn settles the session-identity environment per child
# (XDG_CURRENT_DESKTOP unconditionally, XDG_SESSION_TYPE/_DESKTOP where no
# logind set them). Same foot, same /proc technique, so this proves the
# variables rode along to a real child, not just onto a Command.
if ! text_has "$foot_env" '^XDG_CURRENT_DESKTOP=scoot$'; then
    echo "BUG: the foot State::spawn started carries no XDG_CURRENT_DESKTOP=scoot"
    exit 1
fi
for var in XDG_SESSION_TYPE XDG_SESSION_DESKTOP; do
    if ! text_has "$foot_env" "^$var=.\+$"; then
        echo "BUG: the foot State::spawn started carries no $var"
        exit 1
    fi
done
echo "ok: the spawned terminal carries the session environment"

echo "--- typing ---"
"$SCOOT" msg type 'hello from scoot'
"$SCOOT" msg wait-idle --quiet-ms 500 --timeout-ms 10000

echo "--- checking the typed text actually reached the client ---"
"$SCOOT" msg screenshot --out "$SHOT.check1" >/dev/null
"$SCOOT" msg type 'x'
"$SCOOT" msg wait-idle --quiet-ms 500 --timeout-ms 10000
"$SCOOT" msg screenshot --out "$SHOT.check2" >/dev/null
if cmp -s "$SHOT.check1" "$SHOT.check2"; then
    echo "BUG: the screen did not change after typing -- input is not reaching the client"
    echo "(this is the flush_clients bug from 2026-09-11 if it ever comes back)"
    exit 1
fi
rm -f "$SHOT.check1" "$SHOT.check2"
echo "ok: the screen changed after typing"

echo "--- typing text with an embedded newline ---"
# xkb::utf32_to_keysym has no mapping for control characters, so a literal
# '\n' used to fail to find a key at all and abort the rest of the string
# (the 2026-09-12 keysym_for_char bug, if it ever comes back).
"$SCOOT" msg type "$(printf 'echo one\necho two')"
"$SCOOT" msg wait-idle --quiet-ms 500 --timeout-ms 10000

echo "--- typing shifted characters, round-tripped back out of the terminal ---"
# Every category the level-0 shift bug got wrong (2026-09-13): capitals and
# shifted punctuation each arrived as their unshifted twin -- `AbC` as `abc`,
# `!` as `1` -- with no error, because the shift decision asked a Smithay
# helper that only ever reports level 0. A screenshot can't catch that (the
# wrong text is still text), so this reads the characters back out of the
# shell running in the terminal and compares them byte for byte. The `>`
# redirect is itself a shifted character, so the check could not even be
# written without the fix.
NEWLINE=$'\n'
SHIFTED='AbC_xyz !?~:|@#$%^&*()+{}<>"'
TYPED=${TYPED:-"$TYPED_DEFAULT"}
rm -f "$TYPED"
# The steps above left `echo two` sitting at the prompt unexecuted; run it so
# this one starts on an empty command line.
"$SCOOT" msg type "$NEWLINE"
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
"$SCOOT" msg type "printf '%s' '$SHIFTED' > \"$TYPED\"$NEWLINE"
"$SCOOT" msg wait-idle --quiet-ms 500 --timeout-ms 10000
for _ in $(seq 1 50); do
    [ -s "$TYPED" ] && break
    sleep 0.2
done
if [ ! -s "$TYPED" ]; then
    echo "BUG: the command typed into the terminal never wrote $TYPED"
    echo "(the shell in the terminal saw something other than what was typed)"
    exit 1
fi
if [ "$(cat "$TYPED")" != "$SHIFTED" ]; then
    echo "BUG: typed text came back wrong"
    echo "  typed:    $SHIFTED"
    echo "  received: $(cat "$TYPED")"
    exit 1
fi
echo "ok: every shifted character arrived exactly as typed"
rm -f "$TYPED"

focused_window() {
    "$SCOOT" msg windows | jq -r '.windows[] | select(.focused) | .id'
}

echo "--- opening a second terminal, to exercise keybindings ---"
"$SCOOT" msg action spawn foot
mapped=0
for _ in $(seq 1 100); do
    if [ "$("$SCOOT" msg windows | jq '.windows | length')" -eq 2 ]; then
        mapped=1
        break
    fi
    sleep 0.2
done
if [ "$mapped" -ne 1 ]; then
    echo "the second foot never mapped a window; compositor log:"
    tail -30 "$LOG"
    exit 1
fi
# A new column opens to the right and takes focus (see world.rs's placement).
second_id=$(focused_window)
first_id=$("$SCOOT" msg windows | jq -r --argjson id "$second_id" '.windows[] | select(.id != $id) | .id')

echo "--- a bare 'h' has no binding: it types into the focused terminal, focus stays put ---"
"$SCOOT" msg key h
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
if [ "$(focused_window)" != "$second_id" ]; then
    echo "BUG: a bare 'h' (no modifier) moved focus -- keybindings must not fire without Super"
    exit 1
fi
echo "ok: focus unchanged by a bare 'h'"

echo "--- super+h moves focus to the column on the left (Action::FocusColumn) ---"
"$SCOOT" msg key super+h
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
if [ "$(focused_window)" != "$first_id" ]; then
    echo "BUG: super+h did not move focus to the other column; keybindings may be broken"
    "$SCOOT" msg windows
    exit 1
fi
echo "ok: super+h moved focus from window $second_id to window $first_id"

echo "--- the window switcher: alt+tab and super+tab flip to the previous window, IPC drives it ---"
# An injected combo presses the modifier, taps Tab and releases: the
# keyboard path's commit-on-release, with no UI ever shown (a tap).
"$SCOOT" msg key alt+Tab
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
if [ "$(focused_window)" != "$second_id" ]; then
    echo "BUG: alt+Tab did not flip to the previous window ($second_id)"
    "$SCOOT" msg windows
    exit 1
fi
"$SCOOT" msg key super+Tab
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
if [ "$(focused_window)" != "$first_id" ]; then
    echo "BUG: super+Tab did not flip back to window $first_id"
    exit 1
fi
recent=$("$SCOOT" msg windows | jq -r --argjson id "$second_id" '.windows[] | select(.id == $id) | .recent')
if [ "$recent" != 1 ]; then
    echo "BUG: windows reports rank '$recent' for the previous window, not 1"
    exit 1
fi
"$SCOOT" msg action switcher next >/dev/null
state=$("$SCOOT" msg switcher)
if [ "$(echo "$state" | jq -r '.open and .visible')" != true ] ||
    [ "$(echo "$state" | jq -r '.selected_id')" != "$second_id" ] ||
    [ "$(echo "$state" | jq -r '.windows | length')" != 2 ]; then
    echo "BUG: an IPC switcher did not open visible on the previous window: $state"
    exit 1
fi
"$SCOOT" msg action switcher cancel >/dev/null
if [ "$(focused_window)" != "$first_id" ] || [ "$("$SCOOT" msg switcher | jq -r '.open')" != false ]; then
    echo "BUG: switcher cancel moved focus or left the switcher open"
    exit 1
fi
"$SCOOT" msg action focus-recent 1 >/dev/null
"$SCOOT" msg action focus-recent 1 >/dev/null
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
if [ "$(focused_window)" != "$first_id" ]; then
    echo "BUG: focus-recent 1 twice did not come back to window $first_id"
    exit 1
fi
echo "ok: alt+Tab, super+Tab, switcher next/cancel and focus-recent all follow the focus history"

# At this point (after the super+h test above) $first_id is focused and
# $second_id is not. Sampling the *top* of each window's ring rather than a
# side facing the other window sidesteps needing to reason about which side
# has a neighbor nearby -- the layout always leaves a full gap above every
# window on a single row, focused or not, regardless of how many columns
# there are or which one is scrolled into view.
windows_json=$("$SCOOT" msg windows)
read -r focused_x focused_y focused_w focused_h < <(
    echo "$windows_json" | jq -r --argjson id "$first_id" \
        '.windows[] | select(.id == $id) | "\(.rect.x) \(.rect.y) \(.rect.width) \(.rect.height)"'
)
read -r unfocused_x unfocused_y unfocused_w < <(
    echo "$windows_json" | jq -r --argjson id "$second_id" \
        '.windows[] | select(.id == $id) | "\(.rect.x) \(.rect.y) \(.rect.width)"'
)

echo "--- parking the pointer clear of everything sampled below ---"
# A screenshot draws the pointer on every backend (the IPC default -- see
# site/src/content/docs/msg/screenshots.md), wherever it is; it was once only --tty's frames that did, and
# with the pointer at the output's origin the built-in arrow's opaque black
# outline ran diagonally straight through the background sample at (3,3)
# below (rgb(0,0,0) under --tty alone). Parking the pointer is what makes
# that sample measure the background; moving the sample instead would bake
# today's cursor placement and size into a coordinate that has no reason to
# know them. The focused window's middle is hundreds of pixels from all three
# sampled pixels, and motion never moves keyboard focus here (input.rs has no
# focus-follows-mouse), so the ring colors below still describe the focus
# super+h left behind.
"$SCOOT" msg pointer move "$((focused_x + focused_w / 2))" "$((focused_y + focused_h / 2))"
"$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000

echo "--- screenshot ---"
"$SCOOT" msg screenshot --out "$SHOT"

echo "=== decorations: focus ring + background render the configured colors ==="
ring_ok=1
expect_pixel_color "$SHOT" \
    "$((focused_x + focused_w / 2))" "$((focused_y - RING_WIDTH / 2))" \
    "ff00ff" "the focused window's ring" || ring_ok=0
expect_pixel_color "$SHOT" \
    "$((unfocused_x + unfocused_w / 2))" "$((unfocused_y - RING_WIDTH / 2))" \
    "00ffff" "the unfocused window's ring" || ring_ok=0
# Halfway between the output's own corner and the *outer* edge of the
# focused window's ring (not the window's own rect -- landing exactly on
# that boundary would sample the ring itself, not the background past it).
# $focused_x/$focused_y equal the layout's gap here (the leftmost/topmost
# column sits exactly `gap` from the output's edge), so this stays clear of
# both the top and left ring segments regardless of what gap or
# focus_ring_width actually are, rather than assuming today's defaults.
expect_pixel_color "$SHOT" \
    "$(((focused_x - RING_WIDTH) / 2))" "$(((focused_y - RING_WIDTH) / 2))" \
    "123456" "the background" || ring_ok=0
if [ "$ring_ok" -ne 1 ]; then
    echo "BUG: one or more decoration pixel checks failed -- see above"
    exit 1
fi

echo "--- clients killed mid-screenshot do not wedge the compositor ---"
# Each iteration asks for a screenshot and is killed at once: depending on
# the race the client dies before connecting, mid-encode (the orphaned
# capture is dropped when its reply finds a dead peer), or after its reply
# already arrived. All three are safe by construction; what must hold
# afterwards is that the compositor still answers. The harness suite pins
# the mid-encode case deterministically (a_client_that_disconnects_mid_encode);
# this hammers every interleaving end to end instead.
for _ in $(seq 1 20); do
    "$SCOOT" msg screenshot --out "$KILLED" >/dev/null 2>&1 &
    killer=$!
    killed="${killed-} $killer"
    kill -9 "$killer" 2>/dev/null || true
done
# Only these: a bare `wait` would also wait for the compositor itself, which
# never exits on its own, and hang the script.
# shellcheck disable=SC2086
wait $killed 2>/dev/null || true
rm -f "$KILLED"
"$SCOOT" msg version >/dev/null || {
    echo "BUG: the compositor stopped answering after clients were killed mid-screenshot"
    tail -30 "$LOG"
    exit 1
}
echo "ok: the compositor still answers after 20 clients killed mid-screenshot"

echo "--- checking clients see zwp_linux_dmabuf_v1 ---"
# The dmabuf advertisement (see dmabuf.rs) is bind-time state with no IPC
# surface, so the only end-to-end proof the global is really advertised is
# asking the registry itself. The Wayland socket name is auto-assigned and
# logged at startup ("scoot is up" carries it as `wayland="..."`).
if command -v wayland-info >/dev/null 2>&1; then
    # `|| true`: with `pipefail` an empty grep would exit the script here,
    # before the BUG message below gets its say. The socket is read off the
    # "scoot is up" line only: Smithay's own startup lines also match
    # `wayland...".*"` (e.g. `smithay::wayland::output ... "headless"` sorts
    # earlier in the log), so an unanchored `head -1` grabs one of those and
    # the name extraction below comes up empty -- that misread failed the
    # whole script on any machine with wayland-info installed. The first
    # pattern tolerates ANSI escapes between a field name and its value; the
    # second then pulls the bare socket name out of that match. A current
    # build writes no escapes to a redirected log at all (`init_logging` gates
    # color on `IsTerminal`), so that tolerance is now only for logs from
    # older builds -- and the assertion below keeps it that way.
    wayland_socket=$(grep 'scoot is up' "$LOG" | grep -o 'wayland[^"]*"[^"]*"' | head -1 | grep -o 'wayland-[0-9]*' || true)
    if [ -z "$wayland_socket" ]; then
        echo "BUG: could not find the Wayland socket name in $LOG"
        tail -30 "$LOG"
        exit 1
    fi
    if ! globals=$(WAYLAND_DISPLAY="$wayland_socket" wayland-info) \
        || ! text_has "$globals" 'zwp_linux_dmabuf_v1'; then
        echo "BUG: zwp_linux_dmabuf_v1 is not advertised -- the dmabuf global is missing"
        WAYLAND_DISPLAY="$wayland_socket" wayland-info | grep -c interface
        exit 1
    fi
    echo "ok: zwp_linux_dmabuf_v1 is advertised"
else
    echo "wayland-info not found -- skipping the dmabuf advertisement check"
fi

echo "--- checking foot no longer falls back to client-side decorations ---"
# Every prior smoke-test run on this project has shown foot logging this on
# startup (it's stderr, captured into $LOG along with everything else foot
# prints) because nothing ever answered zxdg_decoration_manager_v1 before
# this feature. Its absence now is the actual proof the protocol negotiation
# succeeded -- not just that `XdgDecorationState::new` didn't panic.
if grep -q "no decoration manager available" "$LOG"; then
    echo "BUG: foot is still falling back to client-side decorations -- zxdg_decoration_manager_v1 negotiation did not take effect"
    grep "no decoration manager available" "$LOG"
    exit 1
fi
echo "ok: foot's CSD-fallback warning is gone -- server-side decoration was negotiated"

echo "--- compositor log (tail) ---"
tail -20 "$LOG"

# The two scenarios below each start their own, separate compositor (a fresh
# --config only means anything at startup), always --headless -- config
# loading is backend-agnostic, so there's no need to repeat these under
# --nested/--tty too, the way the IPC-driven test above deliberately covers
# every backend.

echo "=== config file: a user bind actually takes effect ==="
run_config_bind_test() {
    local socket="$CONFIG_SOCK"
    local log="$CONFIG_LOG"
    local cfg
    cfg=$(mktemp "$CONFIG_TEMPLATE")
    # super+n is bound to nothing by default (see keybindings.rs) -- an
    # otherwise-unused combo, so this only passes if the config file's bind
    # is what moved focus, not some default binding coincidentally doing it.
    cat >"$cfg" <<'EOF'
[binds]
"super+n" = "focus-column right"
EOF
    rm -f "$socket" "$log"

    "$SCOOT" --headless --width 1200 --height 800 --socket "$socket" --config "$cfg" \
        >"$log" 2>&1 &
    # Not `local`: the EXIT trap below fires as this subshell itself exits,
    # which is after this function has already returned -- by which point a
    # `local` would already be out of scope, and `set -u` would fail the
    # trap itself with "pid: unbound variable", silently skipping the kill
    # it exists to do (this combination broke exactly that way during
    # development). A plain assignment lives for the rest of this subshell
    # (this function's only caller), exactly as long as the trap needs it.
    pid=$!
    # EXIT, not RETURN. This function's only caller wraps it as
    # `( run_config_bind_test ) || exit 1`, and a subshell on the left side
    # of `||` has errexit suppressed for everything it runs -- confirmed
    # empirically -- so an unguarded command failing below doesn't actually
    # abort the function early the way it would if this were called
    # directly. RETURN would therefore already fire correctly as written
    # here today. EXIT is used anyway, since it doesn't depend on that
    # wrapping detail staying exactly as written -- a future edit to the
    # call site could otherwise silently regress this cleanup with no
    # signal that it happened. Same pattern as the top-level $compositor
    # trap above.
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"

    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "config-bind test: the control socket never appeared; compositor log:"
        tail -20 "$log"
        return 1
    fi

    "$SCOOT" msg action spawn foot
    "$SCOOT" msg action spawn foot
    local mapped=0
    for _ in $(seq 1 100); do
        if [ "$("$SCOOT" msg windows | jq '.windows | length')" -eq 2 ]; then
            mapped=1
            break
        fi
        sleep 0.2
    done
    if [ "$mapped" -ne 1 ]; then
        echo "config-bind test: the two windows never mapped; compositor log:"
        tail -30 "$log"
        return 1
    fi

    # The second window opens to the right and takes focus (same placement
    # rule the main test above already relies on).
    local right_id left_id
    right_id=$("$SCOOT" msg windows | jq -r '.windows[] | select(.focused) | .id')
    left_id=$("$SCOOT" msg windows | jq -r --argjson id "$right_id" '.windows[] | select(.id != $id) | .id')

    # Move left with the default binding first, so the only way super+n can
    # bring focus back to the right column is if it really is bound to
    # focus-column right -- not e.g. a no-op at an already-rightmost column.
    "$SCOOT" msg key super+h
    "$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
    if [ "$(focused_window)" != "$left_id" ]; then
        echo "config-bind test: super+h did not move focus left; compositor log:"
        tail -30 "$log"
        return 1
    fi

    "$SCOOT" msg key super+n
    "$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
    if [ "$(focused_window)" != "$right_id" ]; then
        echo "BUG: the config file's super+n -> focus-column right bind did not take effect"
        "$SCOOT" msg windows
        return 1
    fi
    echo "ok: the config file's super+n bind (focus-column right) moved focus as configured"
}
( run_config_bind_test ) || exit 1

echo "=== config file: a capital-letter bind fires on the unshifted key ==="
run_capital_bind_test() {
    local socket="$CAPITAL_SOCK"
    local log="$CAPITAL_LOG"
    local cfg
    cfg=$(mktemp "$CAPITAL_TEMPLATE")
    # A lone "A" names the unshifted `a` key, not shift+a (see the [binds]
    # reference): injecting a bare `a` must close the window, and loading
    # the file must log the warning that says so.
    cat >"$cfg" <<'EOF'
[binds]
"A" = "close"
EOF
    rm -f "$socket" "$log"

    "$SCOOT" --headless --width 1200 --height 800 --socket "$socket" --config "$cfg" \
        >"$log" 2>&1 &
    # Not `local` -- and EXIT, not RETURN -- see run_config_bind_test's
    # identical trap for why.
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"

    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "capital-bind test: the control socket never appeared; compositor log:"
        tail -20 "$log"
        return 1
    fi

    if ! grep -q "a single capital letter in \[binds\]" "$log"; then
        echo "BUG: no warning about the capital-letter bind -- the fold happened with no signal"
        tail -30 "$log"
        return 1
    fi
    echo "ok: the capital-letter fold was logged"

    "$SCOOT" msg action spawn foot
    local mapped=0
    for _ in $(seq 1 100); do
        if [ "$("$SCOOT" msg windows | jq '.windows | length')" -eq 1 ]; then
            mapped=1
            break
        fi
        sleep 0.2
    done
    if [ "$mapped" -ne 1 ]; then
        echo "capital-bind test: the window never mapped; compositor log:"
        tail -30 "$log"
        return 1
    fi

    "$SCOOT" msg key a
    "$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
    if [ "$("$SCOOT" msg windows | jq '.windows | length')" -ne 0 ]; then
        echo "BUG: the config file's \"A\" -> close bind did not fire on an unshifted 'a'"
        "$SCOOT" msg windows
        return 1
    fi
    echo "ok: the config file's \"A\" bind (close) fired on an unshifted 'a'"
}
( run_capital_bind_test ) || exit 1

echo "=== config file: scroll binds fire on an injected scroll and swallow it ==="
run_scroll_bind_test() {
    local socket="$SCROLL_SOCK"
    local log="$SCROLL_LOG"
    local cfg
    cfg=$(mktemp "$SCROLL_TEMPLATE")
    # Bare scroll binds: `pointer scroll` presses no modifier, so a bind
    # that needs one could not be driven from here. The misspelt direction
    # must be skipped and listed, not take the file down.
    cat >"$cfg" <<'EOF'
[binds]
"scroll-left" = "focus-column left"
"scroll-right" = "focus-column right"
"super+scroll-sideways" = "close"
EOF
    rm -f "$socket" "$log"

    "$SCOOT" --headless --width 1200 --height 800 --socket "$socket" --config "$cfg" \
        >"$log" 2>&1 &
    # Not `local`, EXIT not RETURN: see run_config_bind_test's trap.
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"

    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "scroll-bind test: the control socket never appeared; compositor log:"
        tail -20 "$log"
        return 1
    fi

    local binds
    binds=$("$SCOOT" msg binds --json)
    if [ "$(echo "$binds" | jq -r '[.bindings[] | select(.combo == "scroll-left" and .source == "config")] | length')" -ne 1 ]; then
        echo "BUG: the scroll-left bind is not listed as a config bind"
        echo "$binds"
        return 1
    fi
    if [ "$(echo "$binds" | jq -r '[.skipped[] | select(.bind == "super+scroll-sideways")] | length')" -ne 1 ]; then
        echo "BUG: the misspelt scroll direction was not listed as skipped"
        echo "$binds"
        return 1
    fi
    echo "ok: scroll binds are listed, and the misspelt direction is skipped with a reason"

    "$SCOOT" msg action spawn foot
    "$SCOOT" msg action spawn foot
    local mapped=0
    for _ in $(seq 1 100); do
        if [ "$("$SCOOT" msg windows | jq '.windows | length')" -eq 2 ]; then
            mapped=1
            break
        fi
        sleep 0.2
    done
    if [ "$mapped" -ne 1 ]; then
        echo "scroll-bind test: the two windows never mapped; compositor log:"
        tail -30 "$log"
        return 1
    fi
    local right_id left_id
    right_id=$("$SCOOT" msg windows | jq -r '.windows[] | select(.focused) | .id')
    left_id=$("$SCOOT" msg windows | jq -r --argjson id "$right_id" '.windows[] | select(.id != $id) | .id')

    # One wheel click left (15 units = one detent): focus moves left. It is
    # a scroll, not a key, so only the scroll bind can have done it.
    "$SCOOT" msg pointer scroll -15 0
    "$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
    if [ "$(focused_window)" != "$left_id" ]; then
        echo "BUG: scroll-left did not move focus left"
        "$SCOOT" msg windows
        return 1
    fi
    "$SCOOT" msg pointer scroll 15 0
    "$SCOOT" msg wait-idle --quiet-ms 300 --timeout-ms 10000
    if [ "$(focused_window)" != "$right_id" ]; then
        echo "BUG: scroll-right did not move focus right"
        "$SCOOT" msg windows
        return 1
    fi
    echo "ok: scroll-left / scroll-right moved focus, one step per wheel click"
}
( run_scroll_bind_test ) || exit 1

echo "=== config file: a malformed file falls back to defaults instead of blocking startup ==="
run_broken_config_test() {
    local socket="$BROKEN_SOCK"
    local log="$BROKEN_LOG"
    local cfg
    cfg=$(mktemp "$BROKEN_TEMPLATE")
    printf 'this is not valid toml [[[\n' >"$cfg"
    rm -f "$socket" "$log"

    "$SCOOT" --headless --width 1200 --height 800 --socket "$socket" --config "$cfg" \
        >"$log" 2>&1 &
    # Not `local` -- and EXIT, not RETURN -- see run_config_bind_test's
    # identical trap for why.
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"

    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "BUG: a malformed --config file prevented startup -- this is the lockout scenario"
        echo "config.rs's failure-semantics rule exists specifically to prevent this"
        tail -30 "$log"
        return 1
    fi
    echo "ok: the compositor started despite a malformed config file"

    if ! grep -qi "could not parse config file" "$log"; then
        echo "BUG: no log message about the malformed config -- the fallback happened with no signal"
        tail -30 "$log"
        return 1
    fi
    echo "ok: the fallback to defaults was logged"

    "$SCOOT" msg version
    "$SCOOT" msg action spawn foot
    local mapped=0
    for _ in $(seq 1 100); do
        if [ "$("$SCOOT" msg windows | jq '.windows | length')" -eq 1 ]; then
            mapped=1
            break
        fi
        sleep 0.2
    done
    if [ "$mapped" -ne 1 ]; then
        echo "BUG: normal operation did not proceed after falling back to defaults"
        tail -30 "$log"
        return 1
    fi
    echo "ok: normal operation (spawning a window) works after the fallback"
}
( run_broken_config_test ) || exit 1

echo "=== [wallpaper]: scoot hands the section to scootbg, and reloads re-apply it ==="
# A compositor of its own with two outputs and a [wallpaper] section, and
# its own XDG_STATE_HOME so scootbg's saved state is scratch, never yours.
# `command` is a wrapper that records the file descriptors it was started
# with, then execs scootbg: the fd audit below reads that record. Always
# --headless: it needs two outputs, and config handling is backend-agnostic.
run_wallpaper_test() {
    local socket="$WALLPAPER_SOCK"
    local log="$WALLPAPER_LOG"
    local dir="$WALLPAPER_DIR"
    rm -rf "$dir"
    mkdir -p "$dir/state"
    rm -f "$socket" "$log"
    export XDG_STATE_HOME="$dir/state"

    local cmd="$dir/scootbg-wrapper"
    {
        echo '#!/bin/sh'
        echo "out='$dir/fds.'\$\$"
        echo 'for f in /proc/$$/fd/*; do'
        echo '    printf "%s %s\n" "${f##*/}" "$(readlink "$f")"'
        echo 'done >"$out.tmp"'
        echo 'mv "$out.tmp" "$out"'
        echo "exec '$SCOOTBG' \"\$@\""
    } >"$cmd"
    chmod +x "$cmd"

    # Distinctive colors, none of them the compositor's own background.
    local top="2a7f62" out2="7f2a4c" changed="4c2a7f" picked="c8b400" bg="123456"
    local cfg="$dir/config.toml"
    write_section() {
        printf '[appearance]\nbackground_color = "#%s"\n\n' "$bg" >"$cfg"
        printf '[wallpaper]\ncommand = "%s"\ncolor = "#%s"\n\n' "$cmd" "$1" >>"$cfg"
        printf '[wallpaper.output."headless-2"]\ncolor = "#%s"\n' "$out2" >>"$cfg"
    }
    write_section "$top"

    "$SCOOT" --headless --outputs 2 --width 400 --height 300 --socket "$socket" \
        --config "$cfg" >"$log" 2>&1 &
    # Not `local` -- and EXIT, not RETURN -- see run_config_bind_test's
    # identical trap for why.
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"
    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "wallpaper test: the control socket never appeared; compositor log:"
        tail -20 "$log"
        return 1
    fi

    # Polls output $1 until two far-apart pixels are $2, for 15 s.
    local shot="$dir/shot.png"
    wait_pixel() {
        local output="$1" want="$2" what="$3"
        for _ in $(seq 1 75); do
            if "$SCOOT" msg screenshot --output "$output" --no-cursor --out "$shot" >/dev/null 2>&1 \
                && expect_pixel_color "$shot" 20 20 "$want" "$what" >/dev/null 2>&1 \
                && expect_pixel_color "$shot" 380 280 "$want" "$what" >/dev/null 2>&1; then
                echo "ok: output $output shows $what (#$want)"
                return 0
            fi
            sleep 0.2
        done
        expect_pixel_color "$shot" 20 20 "$want" "$what (output $output)" || true
        echo "BUG: output $output never showed $what; compositor log:"
        tail -30 "$log"
        return 1
    }
    applied_count() {
        grep -c 'scootbg applied the \[wallpaper\] section' "$log" || true
    }
    wait_applied() {
        local want="$1"
        for _ in $(seq 1 75); do
            [ "$(applied_count)" -ge "$want" ] && return 0
            sleep 0.2
        done
        echo "BUG: scootbg apply-config never reported success ($want expected, $(applied_count) seen); compositor log:"
        tail -30 "$log"
        return 1
    }

    echo "--- at startup: the section on each output ---"
    wait_pixel 1 "$top" "the [wallpaper] color" || return 1
    wait_pixel 2 "$out2" "the per-output [wallpaper] color" || return 1
    wait_applied 1 || return 1
    # A headless session keeps its own saved state, never the `scoot`
    # profile a real --tty login restores.
    # (scootbg saves off its loop: give the write a moment.)
    for _ in $(seq 1 50); do
        [ -f "$dir/state/scootbg/scoot-headless" ] && break
        sleep 0.1
    done
    if [ ! -f "$dir/state/scootbg/scoot-headless" ] || [ -e "$dir/state/scootbg/scoot" ]; then
        echo "BUG: expected scootbg state under the scoot-headless profile only:"
        ls -la "$dir/state/scootbg" || true
        return 1
    fi
    echo "ok: the headless session's wallpaper state is its own (profile scoot-headless)"

    echo "--- apply-config inherits no descriptor of scoot's but stdio ---"
    # Every descriptor the compositor holds past stdio, by what it points at
    # (a socket's inode, a memfd's name, a file's path), minus whatever the
    # compositor itself inherited from this shell (not its to close). None of
    # them may be in the list the wrapper recorded at its start, which is
    # exactly what `apply-config` got from scoot.
    local record
    record=$(find "$dir" -maxdepth 1 -name 'fds.*' ! -name '*.tmp' | head -1)
    if [ -z "$record" ]; then
        echo "BUG: the [wallpaper] command wrapper never ran"
        tail -30 "$log"
        return 1
    fi
    if ! grep -q '^1 ' "$record"; then
        echo "BUG: the fd record lists no stdout -- the probe observes nothing: $(cat "$record")"
        return 1
    fi
    local inherited ours leaked="" n target
    inherited=$(for f in /proc/$$/fd/*; do readlink "$f"; done 2>/dev/null | sort -u)
    ours=$(for f in /proc/"$pid"/fd/*; do
        n=${f##*/}
        if [ "$n" -gt 2 ]; then readlink "$f"; fi
    done 2>/dev/null | sort -u)
    if [ -z "$ours" ]; then
        echo "BUG: could not read the compositor's own descriptors -- the audit would pass vacuously"
        return 1
    fi
    while read -r n target; do
        [ "$n" -gt 2 ] || continue
        [ -n "$target" ] || continue
        if text_has "$ours" -xF -- "$target" \
            && ! text_has "$inherited" -xF -- "$target"; then
            leaked="$leaked fd $n -> $target;"
        fi
    done <"$record"
    if [ -n "$leaked" ]; then
        echo "BUG: apply-config inherited compositor descriptors:$leaked"
        echo "record: $(tr '\n' ' ' <"$record")"
        return 1
    fi
    echo "ok: apply-config started with stdio and nothing of scoot's ($(wc -l <"$record") fds in its table; $(printf '%s\n' "$ours" | wc -l) compositor targets checked)"

    echo "--- a reload that changes the section ---"
    write_section "$changed"
    local reply
    reply=$("$SCOOT" msg reload)
    if ! printf '%s' "$reply" | jq -e '.applied | index("wallpaper")' >/dev/null; then
        echo "BUG: a changed [wallpaper] was not reported applied: $reply"
        return 1
    fi
    echo "ok: the reload reported the section applied"
    wait_pixel 1 "$changed" "the changed [wallpaper] color" || return 1
    wait_pixel 2 "$out2" "the per-output color, unchanged" || return 1
    wait_applied 2 || return 1

    echo "--- a scootbg set survives a reload that leaves the section unchanged ---"
    local wayland
    wayland=$(grep 'scoot is up' "$log" | grep -o 'wayland-[0-9]*' | head -1)
    WAYLAND_DISPLAY="$wayland" "$SCOOTBG" set "#$picked"
    wait_pixel 1 "$picked" "the scootbg set color" || return 1
    reply=$("$SCOOT" msg reload)
    if [ "$(printf '%s' "$reply" | jq -c '.applied')" != "[]" ]; then
        echo "BUG: an unchanged reload reported something applied: $reply"
        return 1
    fi
    # The unchanged reload still ran apply-config (that is what brings back
    # a crashed daemon); wait for it to finish before looking.
    wait_applied 3 || return 1
    wait_pixel 1 "$picked" "the scootbg set color, after the unchanged reload" || return 1
    wait_pixel 2 "$picked" "the scootbg set color, after the unchanged reload" || return 1

    echo "--- a reload that removes the section clears the wallpaper ---"
    printf '[appearance]\nbackground_color = "#%s"\n' "$bg" >"$cfg"
    reply=$("$SCOOT" msg reload)
    if ! printf '%s' "$reply" | jq -e '.applied | index("wallpaper")' >/dev/null; then
        echo "BUG: removing [wallpaper] was not reported applied: $reply"
        return 1
    fi
    wait_applied 4 || return 1
    wait_pixel 1 "$bg" "the compositor's background (the wallpaper cleared)" || return 1
    wait_pixel 2 "$bg" "the compositor's background (the wallpaper cleared)" || return 1

    if grep -q 'scootbg apply-config failed\|scootbg refused\|cannot run scootbg\|scootbg apply-config was killed' "$log"; then
        echo "BUG: a wallpaper run failed:"
        grep 'scoot::compositor::wallpaper' "$log" | tail -5
        return 1
    fi
    echo "ok: every apply-config run succeeded ($(applied_count) runs)"
}
if [ -n "$SCOOTBG" ]; then
    ( run_wallpaper_test ) || exit 1
else
    echo "skipped: no scootbg binary (see the binaries header above)"
fi

echo "=== looks: scoot look applies two looks and the background pixel of each ==="
# Its own headless session with an empty config (no [appearance], no
# [wallpaper]), so the looks show through unshadowed, and its own state,
# cache and config homes, so no developer's real look is in reach (R3).
# Always --headless: only headless sessions keep a private look state the
# CLI can target with --state; config handling is backend-agnostic.
# Needs scootbg beside SCOOT: an image wallpaper with no daemon to show it
# refuses the swap and rolls it back.
run_looks_test() {
    local socket="$LOOKS_SOCK"
    local log="$LOOKS_LOG"
    local dir="$LOOKS_DIR"
    rm -rf "$dir"
    mkdir -p "$dir/state" "$dir/cache" "$dir/config" "$dir/runtime"
    chmod 700 "$dir/runtime"
    rm -f "$socket" "$log"
    export XDG_STATE_HOME="$dir/state"
    export XDG_CACHE_HOME="$dir/cache"
    export XDG_CONFIG_HOME="$dir/config"
    export XDG_RUNTIME_DIR="$dir/runtime"

    # Hermetic fonts: CI runners have no Nerd Fonts, so the shipped looks
    # must not depend on host font names. A PATH-prepended stub fc-match
    # answers the shipped families with a real font file and the same
    # family name, and every other family the way real fc-match answers a
    # missing one (a fallback file with a different family), so the
    # production family comparison still refuses unknown fonts. The file
    # must really load: the bar's daemon --check opens it. Resolved before
    # the prepend (first the host fc-match, then a filesystem scan), so
    # this section also passes with a restricted FONTCONFIG_FILE.
    # Production font check untouched.
    local stub_dir="$dir/stub-bin"
    mkdir -p "$stub_dir"
    local font_file="" fam root cand
    for fam in "DejaVu Sans" "DejaVu Sans Mono" "sans-serif"; do
        if command -v fc-match >/dev/null 2>&1; then
            cand=""
            cand=$(fc-match --format='%{file}\n' "$fam" 2>/dev/null | tr -d '\n' || true)
            if [ -n "$cand" ] && [ -f "$cand" ]; then
                font_file="$cand"
                break
            fi
        fi
    done
    if [ -z "$font_file" ]; then
        for root in /usr/share/fonts /run/current-system/sw/share/fonts \
            /run/current-system/sw/share/X11/fonts \
            "$HOME/.local/share/fonts" "$HOME/.fonts"; do
            if [ -d "$root" ]; then
                cand=""
                cand=$(find "$root" -type f \( -iname '*.ttf' -o -iname '*.otf' \) 2>/dev/null | head -1 || true)
                if [ -n "$cand" ] && [ -f "$cand" ]; then
                    font_file="$cand"
                    break
                fi
            fi
        done
    fi
    if [ -z "$font_file" ]; then
        echo "BUG: no loadable font file for the looks stub (tried fc-match and the usual font roots)"
        return 1
    fi
    {
        cat <<EOF
#!/bin/sh
# \$1 is --format=%{file} or --format=%{family} (with a trailing newline),
# \$2 is the family. Match on the field name, never the exact flag.
fmt="\${1:-}"
fam="\${2:-}"
case "\$fam" in
  "DroidSansM Nerd Font Propo"|"DejaVu Sans"|"FiraCode Nerd Font"|"DejaVu Sans Mono")
    case "\$fmt" in
      *file*) printf '%s\n' "$font_file" ;;
      *) printf '%s\n' "\$fam" ;;
    esac
    ;;
  *)
    case "\$fmt" in
      *file*) printf '%s\n' "$font_file" ;;
      *) printf 'DejaVu Sans\n' ;;
    esac
    ;;
esac
EOF
    } >"$stub_dir/fc-match"
    chmod +x "$stub_dir/fc-match"
    # The looks under test are image wallpapers (every shipped look
    # bundles its own), which the session's compositor serves through `scootbg`
    # by command name. CI's daemon is not named `scootbg`, so a wrapper of
    # that name rides PATH beside the stub.
    if [ -n "$SCOOTBG" ]; then
        printf '#!/bin/sh\nexec %s "$@"\n' "'$SCOOTBG'" >"$stub_dir/scootbg"
        chmod +x "$stub_dir/scootbg"
    fi
    export PATH="$stub_dir:$PATH"

    local repo
    repo="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/.."
    export SCOOT_LOOKS_DIR="$repo/looks"
    : >"$dir/config.toml"

    # UTC, so the wallpaper variant for the time of day is known (above).
    TZ=UTC "$SCOOT" --headless --width 800 --height 600 --socket "$socket" \
        --config "$dir/config.toml" >"$log" 2>&1 &
    # Not `local` -- and EXIT, not RETURN -- see run_config_bind_test's
    # identical trap for why.
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"
    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "looks test: the control socket never appeared; compositor log:"
        tail -20 "$log"
        return 1
    fi
    # The session's private look state: the one scoot-look-*/ dir in its
    # own runtime dir. --headless always keeps one; without it the CLI
    # would act on the developer's real look.
    local runtime state
    runtime="$dir/runtime"
    state=$(echo "$runtime"/scoot-look-*/)
    if [ ! -d "$state" ]; then
        echo "BUG: no private look state in $runtime:"
        ls -la "$runtime" || true
        return 1
    fi

    local shot="$dir/shot.png"
    # A wallpaper pixel at 800x600, as scootbg draws it: the files are
    # fixed bytes and scootbg's scaling is pure Rust, so the pixel is the
    # same on every machine. Both looks list aspects, and 800x600 (4:3)
    # is nearest 16:10, so scootbg shows wallpaper.16x10.webp. Afterglow
    # at (120,180), a smooth stretch of its violet sky, gives 212131 from
    # that file where the 16:9 crop gives about 312c40, so this proves the
    # aspect choice too (the dark top-left corner is nearly the same in
    # both). Linen at (240,340) is a smooth stretch of its pale wall.
    # Neither has a time-of-day variant: the same file shows day and night.
    local AFTERGLOW_SKY=212131 LINEN_WALL=ebdede
    wait_wallpaper_pixel() {
        local want="$1" what="$2" x="${3:-10}" y="${4:-10}"
        local wants="$want"
        for _ in $(seq 1 75); do
            if "$SCOOT" msg screenshot --no-cursor --out "$shot" >/dev/null 2>&1; then
                for one in $wants; do
                    if expect_pixel_color "$shot" "$x" "$y" "$one" "$what" >/dev/null 2>&1; then
                        echo "ok: the screen shows $what (#$one)"
                        return 0
                    fi
                done
            fi
            sleep 0.2
        done
        echo "BUG: the screen never showed $what:"
        expect_pixel_color "$shot" "$x" "$y" "$want" "$what (after two looks)" || true
        tail -30 "$log"
        return 1
    }

    echo "--- an unknown look refuses with exit 1 and touches nothing ---"
    if "$SCOOT" look apply nosuchlook --state "$state" --socket "$socket" >/dev/null 2>&1; then
        echo "BUG: applying an unknown look succeeded"
        return 1
    fi
    if [ -e "$state/look.json" ]; then
        echo "BUG: a refused apply recorded a choice"
        return 1
    fi
    echo "ok: an unknown look refuses and records nothing"

    echo "--- afterglow, then linen, each pixel-checked ---"
    if ! "$SCOOT" look apply afterglow --state "$state" --socket "$socket" >"$dir/apply.out" 2>&1; then
        echo "BUG: applying afterglow failed:"
        cat "$dir/apply.out"
        tail -30 "$log"
        return 1
    fi
    wait_wallpaper_pixel "$AFTERGLOW_SKY" "afterglow's bundled wallpaper" 120 180 || return 1
    if ! "$SCOOT" look apply linen --state "$state" --socket "$socket" >"$dir/apply.out" 2>&1; then
        echo "BUG: applying linen failed:"
        cat "$dir/apply.out"
        tail -30 "$log"
        return 1
    fi
    wait_wallpaper_pixel "$LINEN_WALL" "linen's bundled wallpaper" 240 340 || return 1
    if ! current=$("$SCOOT" look current --state "$state") || ! text_has "$current" "linen"; then
        echo "BUG: current does not name the applied look"
        return 1
    fi
    echo "ok: two looks applied, each background pixel checked"

    echo "--- a retired look name applies the look that replaced it ---"
    if ! "$SCOOT" look apply hearth --state "$state" --socket "$socket" >"$dir/apply.out" 2>&1; then
        echo "BUG: applying the retired hearth failed:"
        cat "$dir/apply.out"
        return 1
    fi
    if ! grep -q "using \`afterglow\`" "$dir/apply.out"; then
        echo "BUG: the retired name applied without naming its replacement:"
        cat "$dir/apply.out"
        return 1
    fi
    if ! current=$("$SCOOT" look current --state "$state") || ! text_has "$current" "^afterglow"; then
        echo "BUG: the retired name did not apply afterglow"
        "$SCOOT" look current --state "$state" || true
        return 1
    fi
    wait_wallpaper_pixel "$AFTERGLOW_SKY" "afterglow, applied by its retired name" 120 180 || return 1
    echo "ok: hearth applied afterglow and said so"

    echo "--- msg look-apply swaps through IPC and answers when it lands ---"
    if ! "$SCOOT" msg look-apply linen >"$dir/msg-apply.out" 2>&1; then
        echo "BUG: msg look-apply failed:"
        cat "$dir/msg-apply.out"
        tail -30 "$log"
        return 1
    fi
    if ! grep -q '"name": "linen"' "$dir/msg-apply.out"; then
        echo "BUG: msg look-apply answered without the applied look:"
        cat "$dir/msg-apply.out"
        return 1
    fi
    wait_wallpaper_pixel "$LINEN_WALL" "linen over IPC" 240 340 || return 1
    if ! looks=$("$SCOOT" msg looks) || ! text_has "$looks" "linen"; then
        echo "BUG: msg looks does not name the applied look"
        return 1
    fi
    echo "ok: the IPC swap landed, pixel-checked, and looks names it"
    echo "--- next steps the catalog, --for previews and reverts ---"
    # Order-independent: the IPC section above leaves linen
    # active, and catalog order is not pinned here, so the step target
    # is whatever neighbor comes next -- only that it moved, and that a
    # preview of the look just left reverts to it.
    before="$("$SCOOT" look current --state "$state" --socket "$socket" | head -1)"
    before_name="${before%% *}"
    # Each apply below is timed: the preview's revert is one more apply,
    # so the wait for it is bounded by what applies cost on this box.
    local t0 next_ms preview_ms
    t0=$(date +%s%N)
    if ! "$SCOOT" look next --state "$state" --socket "$socket" >"$dir/apply.out" 2>&1; then
        echo "BUG: look next failed:"
        cat "$dir/apply.out"
        return 1
    fi
    next_ms=$((($(date +%s%N) - t0) / 1000000))
    stepped="$("$SCOOT" look current --state "$state" --socket "$socket" | head -1)"
    stepped_name="${stepped%% *}"
    if [ "$stepped_name" = "$before_name" ]; then
        echo "BUG: look next stayed on $before_name"
        return 1
    fi
    if ! catalog=$("$SCOOT" look list) || ! text_has "$catalog" "^$stepped_name"; then
        echo "BUG: look next landed outside the catalog: $stepped"
        return 1
    fi
    echo "ok: next stepped from $before_name to $stepped_name"
    local preview_secs=2
    t0=$(date +%s%N)
    if ! "$SCOOT" look apply "$before_name" --for "$preview_secs" --state "$state" --socket "$socket" >"$dir/apply.out" 2>&1; then
        echo "BUG: preview apply failed:"
        cat "$dir/apply.out"
        return 1
    fi
    preview_ms=$((($(date +%s%N) - t0) / 1000000))
    # The detached reverter's clock starts before the preview's apply
    # returns; it sleeps the delay, then runs one full apply back. So the
    # revert lands within the delay plus one apply. The bound doubles the
    # slowest apply seen here (a loaded box varies run to run) and adds
    # 5 s for the reverter's start and `look current` itself. Polling,
    # not a fixed sleep: a fast box moves on as soon as it lands.
    t0=$(date +%s%N)
    if ! current=$("$SCOOT" look current --state "$state") || ! text_has "$current" "$before_name"; then
        echo "BUG: current does not name the preview"
        return 1
    fi
    local slowest_ms=$((next_ms > preview_ms ? next_ms : preview_ms))
    local bound_ms=$((preview_secs * 1000 + 2 * slowest_ms + 5000))
    local waited_ms reverted=0
    while :; do
        if current=$("$SCOOT" look current --state "$state") && text_has "$current" "^$stepped_name"; then
            reverted=1
        fi
        waited_ms=$((($(date +%s%N) - t0) / 1000000))
        if [ "$reverted" = 1 ] || [ "$waited_ms" -ge "$bound_ms" ]; then
            break
        fi
        sleep 0.2
    done
    local timing
    timing="after $((waited_ms / 1000)).$((waited_ms % 1000 / 100))s (bound $((bound_ms / 1000)).$((bound_ms % 1000 / 100))s: ${preview_secs}s delay, applies took ${next_ms}ms and ${preview_ms}ms)"
    if [ "$reverted" != 1 ]; then
        echo "BUG: the preview did not revert to $stepped_name $timing:"
        "$SCOOT" look current --state "$state" || true
        return 1
    fi
    echo "ok: the preview reverted to $stepped_name $timing"
}
if [ "${SMOKE_SKIP_LOOKS:-}" = 1 ]; then
    # Packaging proof containers install to /usr/bin, where the system's
    # fc-match sits beside the binary and shadows this script's PATH stub,
    # and the Nerd families the shipped looks name have no distro package
    # there — so the apply would refuse. The stubbed looks path stays
    # covered in the source-tree runs; the packaging proof keeps the
    # backend stages.
    echo "skipped: SMOKE_SKIP_LOOKS=1 (no Nerd fonts beside the installed binaries)"
elif [ -n "$SCOOTBG" ]; then
    ( run_looks_test ) || exit 1
else
    echo "skipped: no scootbg binary (see the binaries header above)"
fi

echo "=== xwayland: the opt-in server starts and maps X windows, or falls back loudly ==="
run_xwayland_test() {
    local socket="$XWAYLAND_SOCK"
    local log="$XWAYLAND_LOG"
    local marker="$XWAYLAND_DISPLAY_MARKER"
    rm -f "$socket" "$log" "$marker"

    # Under --tty the main session above still holds the seat (it is only
    # killed by the end-of-script trap), and a second --tty compositor is
    # refused EPERM. The opt-in path is backend-agnostic -- the server, the
    # DISPLAY export and window mapping are the same on every backend -- so
    # this section runs --headless there rather than fighting for the seat.
    local mode="$MODE"
    if [ "$mode" = "--tty" ]; then
        mode="--headless"
        echo "(MODE=--tty: this section runs --headless; the main session holds the seat)"
    fi

    "$SCOOT" "$mode" --width 1200 --height 800 "${RENDERER_ARGS[@]}" --xwayland \
        --socket "$socket" >"$log" 2>&1 &
    # Not `local` -- and EXIT, not RETURN -- see run_config_bind_test's
    # identical trap for why.
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"

    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "xwayland test: the control socket never appeared; compositor log:"
        tail -20 "$log"
        return 1
    fi

    # What the build under test does with --xwayland decides which branch
    # applies -- not whether `Xwayland` happens to be on PATH (cage's
    # wrapper puts it there under --nested, whatever the build). Each of the
    # three outcomes logs its own line at startup: READY, the no-feature
    # warning, or the spawn failure.
    local outcome=""
    for _ in $(seq 1 100); do
        if grep -q "XWayland is ready" "$log"; then
            outcome=ready
        elif grep -q "has no xwayland support" "$log"; then
            outcome=unbuilt
        elif grep -q "could not be started" "$log"; then
            outcome=nobinary
        fi
        [ -n "$outcome" ] && break
        sleep 0.2
    done
    case "$outcome" in
        unbuilt)
            echo "skipped -- this build has no xwayland feature (the loud Wayland-only warning was logged)"
            ;;
        nobinary)
            if command -v Xwayland >/dev/null 2>&1; then
                echo "BUG: the Xwayland binary is on PATH but the server could not be started; compositor log:"
                tail -30 "$log"
                return 1
            fi
            if ! grep -q "continuing Wayland-only" "$log"; then
                echo "BUG: --xwayland with no binary did not say it continues Wayland-only; compositor log:"
                tail -30 "$log"
                return 1
            fi
            echo "ok: the missing binary fell back loudly to a Wayland-only session"
            ;;
        ready)
            echo "ok: the XWayland server reached READY under --xwayland"

            # DISPLAY reaches spawned children: the child writes what it saw.
            "$SCOOT" msg action spawn sh -c 'echo $DISPLAY > '"$marker"
            local seen=""
            for _ in $(seq 1 100); do
                if [ -f "$marker" ]; then
                    seen=$(cat "$marker")
                    break
                fi
                sleep 0.2
            done
            case "$seen" in
                :[0-9]*)
                    echo "ok: a spawned child saw DISPLAY=$seen"
                    ;;
                *)
                    echo "BUG: a spawned child did not see the session's DISPLAY (saw '$seen')"
                    tail -30 "$log"
                    return 1
                    ;;
            esac

            # An X window enters the layout, listed under its WM_CLASS
            # class -- where an X client is on PATH to open one.
            if command -v xeyes >/dev/null 2>&1; then
                "$SCOOT" msg action spawn xeyes
                local listed=""
                for _ in $(seq 1 100); do
                    listed=$("$SCOOT" msg windows | jq -r '.windows[] | select(.app_id == "XEyes") | .id' | head -1)
                    [ -n "$listed" ] && break
                    sleep 0.2
                done
                if [ -z "$listed" ]; then
                    echo "BUG: a spawned xeyes never appeared in the window list"
                    "$SCOOT" msg windows
                    tail -30 "$log"
                    return 1
                fi
                echo "ok: an X window (xeyes) is listed as window $listed"
                "$SCOOT" msg action close
                for _ in $(seq 1 100); do
                    [ "$("$SCOOT" msg windows | jq '.windows | length')" -eq 0 ] && break
                    sleep 0.2
                done
                if [ "$("$SCOOT" msg windows | jq '.windows | length')" -ne 0 ]; then
                    echo "BUG: closing the X window left it in the window list"
                    "$SCOOT" msg windows
                    return 1
                fi
                echo "ok: closing the X window took it out of the layout"
            else
                echo "no xeyes on PATH -- skipping the X-window half"
            fi
            ;;
        *)
            echo "BUG: --xwayland neither became ready nor said why not; compositor log:"
            tail -30 "$log"
            return 1
            ;;
    esac

    # Whatever the branch, the session underneath is a working compositor:
    # it answers, and lists no window nobody left open.
    "$SCOOT" msg version >/dev/null || return 1
    if [ "$("$SCOOT" msg windows | jq '.windows | length')" -ne 0 ]; then
        echo "BUG: the xwayland session lists windows nobody left open"
        "$SCOOT" msg windows
        return 1
    fi
    echo "ok: the xwayland session answers with an empty window list"
}
( run_xwayland_test ) || exit 1

echo "=== xwayland: a PATH without the Xwayland binary falls back loudly, whatever this machine has ==="
# The section above takes the fallback branch only where the machine has no
# Xwayland -- never in CI's xwayland run, or on the dev VM. This one hides
# the binary from the compositor's PATH (every directory holding one is
# dropped; scoot itself is started by path), which is the `--tty` login
# whose session PATH lacks it: the packaging's safety net.
run_xwayland_missing_test() {
    local socket="$NOX_SOCK"
    local log="$NOX_LOG"
    rm -f "$socket" "$log"
    local mode="$MODE"
    [ "$mode" = "--tty" ] && mode="--headless"

    local no_x_path="" dir
    local -a dirs
    IFS=: read -ra dirs <<<"$PATH"
    for dir in "${dirs[@]}"; do
        [ -n "$dir" ] && [ -e "$dir/Xwayland" ] && continue
        no_x_path="${no_x_path:+$no_x_path:}$dir"
    done
    if PATH="$no_x_path" command -v Xwayland >/dev/null 2>&1; then
        echo "BUG: the filtered PATH still resolves Xwayland: $no_x_path"
        return 1
    fi

    PATH="$no_x_path" "$SCOOT" "$mode" --width 640 --height 480 "${RENDERER_ARGS[@]}" \
        --xwayland --socket "$socket" >"$log" 2>&1 &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    export SCOOT_SOCKET="$socket"

    for _ in $(seq 1 60); do
        [ -S "$socket" ] && break
        sleep 0.1
    done
    if [ ! -S "$socket" ]; then
        echo "BUG: with no Xwayland on PATH the session never came up; compositor log:"
        tail -20 "$log"
        return 1
    fi
    local outcome=""
    for _ in $(seq 1 50); do
        if grep -q "has no xwayland support" "$log"; then
            outcome=unbuilt
        elif grep -q "could not be started" "$log"; then
            outcome=nobinary
        elif grep -q "XWayland is ready" "$log"; then
            outcome=ready
        fi
        [ -n "$outcome" ] && break
        sleep 0.1
    done
    case "$outcome" in
        unbuilt)
            echo "skipped -- this build has no xwayland feature"
            ;;
        nobinary)
            if ! grep -q "continuing Wayland-only" "$log" ||
                ! grep -q "Xwayland. must be on PATH" "$log"; then
                echo "BUG: the missing binary's log line does not say what is missing or what happens next:"
                tail -20 "$log"
                return 1
            fi
            echo "ok: with Xwayland off PATH the session logged why and runs Wayland-only"
            ;;
        *)
            echo "BUG: with Xwayland off PATH the session neither fell back nor said so (outcome '$outcome'):"
            tail -20 "$log"
            return 1
            ;;
    esac
    # Wayland-only, and still a working compositor.
    "$SCOOT" msg version >/dev/null || return 1
    echo "ok: the Wayland-only session answers"
}
( run_xwayland_missing_test ) || exit 1

echo "--- the default session never mentions xwayland ---"
# The main session above runs without --xwayland: nothing in the
# opt-in path may log (or otherwise surface) there. Case-insensitive --
# this catches XWayland, X11Wm, DISPLAY and xdisplay alike. The run's own
# paths are cut out first: the log names the IPC socket, and a SMOKE_PREFIX
# such as CI's `smoke-xwayland` would otherwise be the match.
without_prefix() {
    awk -v prefix="$SMOKE_PREFIX" '
        prefix != "" { while ((at = index($0, prefix)) > 0) $0 = substr($0, 1, at - 1) substr($0, at + length(prefix)) }
        { print }' "$1"
}
if text_has "$(without_prefix "$LOG")" -i "xwayland\|x11wm\|xdisplay"; then
    echo "BUG: the default (Wayland-only) session mentions xwayland:"
    without_prefix "$LOG" | grep -ai "xwayland\|x11wm\|xdisplay" | head -5
    exit 1
fi
echo "ok: the default session's log never mentions xwayland"
