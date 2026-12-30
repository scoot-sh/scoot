#!/bin/sh
# The site's look screenshots: one shipped look with its example desktop
# (docs/examples/LOOK/, copied where each program reads its config, as the
# Theming page tells a user to), two 1/3 foot columns (a staged fetch
# printout and a staged code listing, the second focused; WINDOWS=1 keeps
# the first alone), the example bar and one notification card, captured
# with `scoot msg screenshot`.
#
# Usage:
#
#   sh scripts/look-preview-shot.sh linen /tmp/shots
#
# The evergreen add-on's shots take one column, so the fir in its photo's
# right third stays clear:
#
#   LOOKS=addons/looks EX=addons/examples/evergreen WINDOWS=1 \
#     sh scripts/look-preview-shot.sh evergreen /tmp/shots
#
# Writes OUT/LOOK.png at W x H (default 1920x1080). The site files are
# downscaled from it:
#   site/static/images/LOOK-preview.webp   1280x720
#   site/static/looks/LOOK-480.webp     480x270
# for example with Pillow:
#   python3 -c 'import sys; from PIL import Image as I; im=I.open(sys.argv[1]).convert("RGB")
#   im.resize((1280,720),I.LANCZOS).save(sys.argv[2],quality=82,method=6)
#   im.resize((480,270),I.LANCZOS).save(sys.argv[3],quality=80,method=6)' OUT/LOOK.png PREVIEW THUMB
# The afterglow desktop shot (site/static/images/afterglow-desktop.webp) is
# OUT/afterglow.png at full size,
# through cwebp with spatial noise shaping and the loop filter off, which
# keep the hard-edged palette swatches and text from smearing:
#   cwebp -q 90 -m 6 -sns 0 -f 0 -segments 2 OUT/afterglow.png -o DESKTOP
#
# Environment:
#   BIN    directory holding scoot, scoot-look, scootbg, scootbar and
#          scootnotify (default: result/bin of this checkout, which
#          `nix build .#scoot-blood-all` makes)
#   W, H   output size (default 1920x1080)
#   CLOCK  the bar clock's wall time, HH:MM (default 20:32, the time the
#          committed shots show), set through TZ for the session only
#   LOOKS  the directory the look is in (default: looks/ beside this
#          script); EX, its example desktop (default: docs/examples/LOOK).
#          An add-on look: LOOKS=addons/looks EX=addons/examples/evergreen
#   WINDOWS  how many 1/3 foot columns, 2 (default: the fetch printout and
#          the code listing) or 1 (the fetch printout alone, focused, on
#          the left, leaving two thirds of the wallpaper bare)
#   SYMBOLS_FONT  a Nerd Fonts symbols file (SymbolsNerdFont-Regular.ttf;
#          NixOS: pkgs.nerd-fonts.symbols-only), added as the bar's
#          fallback-fonts as the example bar.toml says to; without it the
#          bar's icons draw as missing glyphs, so it is required
#
# Run it inside `devenv shell --` (foot, busctl and dbus-daemon on PATH).
# It starts its own session bus (a private dbus-daemon in its scratch dir)
# and points DBUS_SESSION_BUS_ADDRESS there, so the operator's bus is never
# used. Fresh HOME and XDG dirs per run; the card's timeout is an hour so it
# cannot expire mid-shot. Cleanup, on exit or Ctrl-C, kills exactly the PIDs
# it started and removes the scratch dir.
set -eu
LOOK=${1:?look name}; OUT=${2:?output dir}
W=${W:-1920}; H=${H:-1080}; CLOCK=${CLOCK:-20:32}; WINDOWS=${WINDOWS:-2}
case "$WINDOWS" in 1|2) ;; *) echo "look-preview-shot: WINDOWS takes 1 or 2"; exit 2 ;; esac
REPO=$(cd "$(dirname "$0")/.." && pwd)
BIN=${BIN:-$REPO/result/bin}
LOOKS=${LOOKS:-$REPO/looks}
EX=${EX:-$REPO/docs/examples/$LOOK}
[ -d "$EX" ] || { echo "look-preview-shot: no example desktop at $EX"; exit 2; }
for b in scoot scoot-look scootbg scootbar scootnotify; do
  [ -x "$BIN/$b" ] || { echo "look-preview-shot: $BIN/$b missing"; exit 2; }
done
for t in foot busctl dbus-daemon; do
  command -v "$t" >/dev/null 2>&1 || { echo "look-preview-shot: needs $t on PATH"; exit 2; }
done
SYMBOLS_FONT=${SYMBOLS_FONT:-}
[ -f "$SYMBOLS_FONT" ] || { echo "look-preview-shot: set SYMBOLS_FONT to a Nerd Fonts symbols file (see the header)"; exit 2; }
case "$SYMBOLS_FONT" in *\"*|*\|*|*\\*) echo "look-preview-shot: SYMBOLS_FONT path has a quote, pipe or backslash"; exit 2 ;; esac
case "$CLOCK" in [01][0-9]:[0-5][0-9]|2[0-3]:[0-5][0-9]) ;; *) echo "look-preview-shot: CLOCK takes HH:MM, 00:00 to 23:59"; exit 2 ;; esac
mkdir -p "$OUT"

PIDS="" BUS_PID="" SCOOT_PID="" RT=""
cleanup() {
  for p in $PIDS; do kill "$p" 2>/dev/null || true; done
  [ -n "$BUS_PID" ] && kill "$BUS_PID" 2>/dev/null || true
  [ -n "$SCOOT_PID" ] && { scoot msg action quit >/dev/null 2>&1 || kill "$SCOOT_PID" 2>/dev/null || true; }
  wait 2>/dev/null || true
  [ -n "$RT" ] || return 0
  for f in "$RT"/*.log; do [ -f "$f" ] && cp "$f" "$OUT/$LOOK-$(basename "$f")"; done
  rm -rf "$RT"
}
# dash runs no EXIT trap on a signal: turn each into an exit, so Ctrl-C
# still stops what the script started and removes the scratch dir. Set
# before anything is created, so no step runs without it.
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
RT=$(mktemp -d "${TMPDIR:-/tmp}/scoot-preview-XXXXXX")
chmod 700 "$RT"
export LC_ALL=C.UTF-8 # foot warns into the terminal under a non-UTF-8 locale
export XDG_RUNTIME_DIR="$RT" HOME="$RT/home"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
export XDG_STATE_HOME="$HOME/.local/state" XDG_CACHE_HOME="$HOME/.cache"
mkdir -p "$XDG_CONFIG_HOME/scoot" "$XDG_CONFIG_HOME/foot" "$XDG_DATA_HOME" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
export SCOOT_SOCKET="$RT/scoot.sock" SCOOT_LOOKS_DIR="$LOOKS"
export SCOOT_LOOK_STATE="$XDG_STATE_HOME/scoot"
export PATH="$BIN:$PATH"

# The bar clock reads CLOCK: a fixed UTC offset, in seconds, that makes the
# session's local time exactly CLOCK:00 now. A run takes well under a
# minute, so the shot shows CLOCK whatever second the script starts at.
seconds() { # HH:MM[:SS]; one leading zero dropped from each part, or 08 reads as octal
  h=${1%%:*} rest=${1#*:}
  m=${rest%%:*} s=00
  [ "$rest" != "$m" ] && s=${rest#*:}
  echo $(( ${h#0} * 3600 + ${m#0} * 60 + ${s#0} ))
}
off=$(( $(seconds "$CLOCK") - $(seconds "$(date -u +%H:%M:%S)") ))
off=$(( (off + 86400 + 43200) % 86400 - 43200 )) # -12 h <= off < 12 h east of UTC
sign=-; [ "$off" -lt 0 ] && { sign=+; off=$(( -off )); }
TZ=$(printf 'SHOT%s%02d:%02d:%02d' "$sign" $((off / 3600)) $((off / 60 % 60)) $((off % 60)))
export TZ

# The example desktop, where the Theming page says to copy it.
cp "$EX/scoot.toml" "$XDG_CONFIG_HOME/scoot/config.toml"
cp "$EX/bar.toml" "$XDG_CONFIG_HOME/scoot/bar.toml"
# The fallback the example's header asks for, so its icons draw.
sed -i "s|^\[bar\]\$|[bar]\nfallback-fonts = [\"$SYMBOLS_FONT\"]|" "$XDG_CONFIG_HOME/scoot/bar.toml"
grep -q '^fallback-fonts' "$XDG_CONFIG_HOME/scoot/bar.toml" || { echo "look-preview-shot: bar edit failed"; exit 2; }
cp "$EX/notify.toml" "$XDG_CONFIG_HOME/scoot/notify.toml"
cp "$EX/foot.ini" "$XDG_CONFIG_HOME/foot/foot.ini"

# A private session bus, never the operator's.
cat >"$RT/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$RT/bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
# In the foreground of a background job, so $! is its PID at once (a
# --fork daemon's PID arrives later, through a pipe a signal can cut).
dbus-daemon --config-file="$RT/bus.conf" --nofork >"$RT/bus.log" 2>&1 & BUS_PID=$!
export DBUS_SESSION_BUS_ADDRESS="unix:path=$RT/bus"
unset DBUS_SYSTEM_BUS_ADDRESS
i=0; until [ -S "$RT/bus" ]; do i=$((i + 1)); [ $i -lt 50 ] || { echo "look-preview-shot: the private bus did not start"; exit 1; }; sleep 0.1; done

scoot look apply "$LOOK" --no-toolkit --no-helix --no-btop >"$RT/look.log" 2>&1
scoot --headless --width "$W" --height "$H" --socket "$SCOOT_SOCKET" >"$RT/scoot.log" 2>&1 &
SCOOT_PID=$!
i=0; until scoot msg outputs >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 150 ] || { tail "$RT/scoot.log"; exit 1; }; sleep 0.1; done
WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' "$RT/scoot.log" | head -1)
[ -n "$WAYLAND_DISPLAY" ] || { echo "look-preview-shot: no Wayland socket in the log"; exit 1; }
export WAYLAND_DISPLAY
# The look's own wallpaper, on screen before anything is drawn over it.
i=0; until scootbg query 2>/dev/null | grep -q '"shows":{"image"'; do
  i=$((i + 1)); [ $i -lt 150 ] || { echo "look-preview-shot: the wallpaper never showed"; exit 1; }; sleep 0.1
done

scootbar daemon >"$RT/bar.log" 2>&1 & PIDS="$PIDS $!"
scootnotify daemon >"$RT/notify.log" 2>&1 & PIDS="$PIDS $!"

# Staged terminal text: fixed, no hostnames, no paths from this box.
E=$(printf '\033')
{
  printf '  %s[1;34mguest@scoot%s[0m\n' "$E" "$E"
  printf '  ───────────\n'
  for kv in "look:$LOOK" "shell:sh" "terminal:foot" "compositor:scoot (Wayland)"; do
    printf '  %s[1m%-11s%s[0m%s\n' "$E" "${kv%%:*}" "$E" "${kv#*:}"
  done
  printf '\n'
  for base in 40 100; do
    n=0; while [ $n -lt 8 ]; do printf '%s[%dm   ' "$E" $((base + n)); n=$((n + 1)); done
    printf '%s[0m\n' "$E"
  done
  printf '\n%s[32m~/src/scoot%s[0m  %s[35mmain%s[0m\n%s[33m❯%s[0m ' "$E" "$E" "$E" "$E" "$E" "$E"
} >"$RT/fetch.txt"
{
  d="${E}[90m" k="${E}[31m" f="${E}[34m" p="${E}[36m" t="${E}[35m" n="${E}[33m" s="${E}[32m" c="${E}[3;90m" r="${E}[0m"
  printf ' %s1%s %sfn%s %sfocus_column%s(%sstrip%s: &%sStrip%s, %sstep%s: %si32%s) {\n' "$d" "$r" "$k" "$r" "$f" "$r" "$p" "$r" "$t" "$r" "$p" "$r" "$t" "$r"
  printf ' %s2%s     %slet%s next = strip.focused + step;\n' "$d" "$r" "$k" "$r"
  printf ' %s3%s     %s// clamp to the columns that exist%s\n' "$d" "$r" "$c" "$r"
  printf ' %s4%s     strip.focused = next.clamp(%s0%s, strip.len() - %s1%s);\n' "$d" "$r" "$n" "$r" "$n" "$r"
  printf ' %s5%s     strip.scroll_into_view(%s"focus"%s);\n' "$d" "$r" "$s" "$r"
  printf ' %s6%s }\n' "$d" "$r"
} >"$RT/code.txt"
term() { # text file
  # Through the compositor, as a keybinding would: scoot reaps it on quit.
  scoot msg action spawn foot sh -c "cat '$1'; exec sleep 600" >/dev/null
  sleep 1
  scoot msg action set-column-width 0 >/dev/null
  sleep 0.3
}
term "$RT/fetch.txt"
[ "$WINDOWS" = 1 ] || term "$RT/code.txt"

# The body is the card's text, so its ~ stays literal.
# shellcheck disable=SC2088
busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
  org.freedesktop.Notifications Notify 'susssasa{sv}i' \
  grim 0 "" "Screenshot saved" "~/Pictures/scoot-$LOOK.png" 0 0 3600000 >/dev/null
scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
sleep 2
scoot msg windows >"$RT/windows.log"
scoot msg screenshot --no-cursor --out "$OUT/$LOOK.png" >/dev/null
ls -l "$OUT/$LOOK.png"
