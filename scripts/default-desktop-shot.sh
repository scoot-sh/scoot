#!/bin/sh
# Zero-config full-desktop screenshots: one shipped look applied, no user
# config file anywhere, three windows, the bar, live notification cards,
# the launcher open, then the notification center open. "The default is
# the product" (CLAUDE.md, Vision): a visual change is judged on these,
# not on the component alone.
#
# Usage:
#
#   sh scripts/default-desktop-shot.sh afterglow /tmp/shots
#
# The script starts its own session bus (a private dbus-daemon on a socket
# in its scratch dir, killed on exit) and refuses to run if the bus address
# it would use is still this user's real session bus
# (unix:path=/run/user/$(id -u)/bus): the notification daemon it starts
# never touches the operator's.
#
# Writes OUT/LOOK-desktop.png (cards and launcher) and OUT/LOOK-center.png
# (the cards put away, the center open). Environment:
#   BIN        directory holding scoot, scoot-look, scootbg, scootbar,
#              scootnotify and scootlaunch (default: target/debug beside
#              this script); scoot starts scootbg for the look's wallpaper
#   W, H       output size (default 1920x1080)
#   FONT_DIRS  colon-separated extra font directories, searched before the
#              system's (point it at Inter and JetBrains Mono when the box
#              has no fontconfig entry for them); JetBrains Mono is
#              preferred for `monospace`, as the desktop profile ships it
#   PROFILE    `laptop` runs the bar in a user and mount namespace whose
#              /sys/class holds one battery (80%, discharging) and one
#              backlight (42%), so the shot shows what a laptop's bar does
#              (needs unprivileged user namespaces); `desktop` (or unset)
#              runs it against the box's own /sys/class. Either way the
#              output names carry no profile: pass a different OUT.
#
# Determinism: fresh HOME and XDG dirs per run, synthetic desktop entries,
# client-set notification timeouts of an hour so no card expires mid-shot.
# The clock shows the run time. Cleanup kills exactly the PIDs it started.
set -eu
LOOK=${1:?look name}; OUT=${2:?output dir}
W=${W:-1920}; H=${H:-1080}
REPO=$(cd "$(dirname "$0")/.." && pwd)
BIN=${BIN:-$REPO/target/debug}
for b in scoot scoot-look scootbg scootbar scootnotify scootlaunch; do
  [ -x "$BIN/$b" ] || { echo "default-desktop-shot: $BIN/$b missing"; exit 2; }
done
command -v foot >/dev/null 2>&1 || { echo "default-desktop-shot: needs foot on PATH"; exit 2; }
command -v busctl >/dev/null 2>&1 || { echo "default-desktop-shot: needs busctl on PATH"; exit 2; }
command -v dbus-daemon >/dev/null 2>&1 || { echo "default-desktop-shot: needs dbus-daemon on PATH"; exit 2; }
mkdir -p "$OUT"

RT=$(mktemp -d "${TMPDIR:-/tmp}/scoot-shot-XXXXXX"); chmod 700 "$RT"
export XDG_RUNTIME_DIR=$RT HOME=$RT/home
export XDG_CONFIG_HOME=$HOME/.config XDG_DATA_HOME=$HOME/.local/share
export XDG_STATE_HOME=$HOME/.local/state XDG_CACHE_HOME=$HOME/.cache
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
export SCOOT_SOCKET=$RT/scoot.sock SCOOT_LOOKS_DIR=$REPO/looks
export SCOOT_LOOK_STATE=$XDG_STATE_HOME/scoot
export PATH="$BIN:$PATH"

# Fonts: the extra directories first, then the system's configuration.
{
  echo '<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig>'
  IFS=:; for d in ${FONT_DIRS:-}; do [ -n "$d" ] && echo "<dir>$d</dir>"; done; unset IFS
  echo '<alias><family>monospace</family><prefer><family>JetBrains Mono</family></prefer></alias>'
  echo '<include ignore_missing="yes">/etc/fonts/fonts.conf</include>'
  echo "<cachedir>$RT/fc</cachedir></fontconfig>"
} >"$RT/fonts.conf"
export FONTCONFIG_FILE=$RT/fonts.conf

# Synthetic apps, no icons: the launcher draws letter tiles in each app's color.
APPS=$RT/apps/applications; mkdir -p "$APPS"
for name in Firefox Foot Files Claude Code Spotify Calculator Slack; do
  id=$(echo "$name" | tr 'A-Z' 'a-z')
  printf '[Desktop Entry]\nType=Application\nName=%s\nExec=/bin/true\n' "$name" >"$APPS/$id.desktop"
done
export XDG_DATA_DIRS=$RT/apps

PIDS=""
cleanup() {
  for p in $PIDS; do kill "$p" 2>/dev/null || true; done
  [ -n "${BUS_PID:-}" ] && kill "$BUS_PID" 2>/dev/null || true
  [ -n "${SCOOT_PID:-}" ] && { scoot msg action quit >/dev/null 2>&1 || kill "$SCOOT_PID" 2>/dev/null || true; }
  wait 2>/dev/null || true
  cp "$RT"/*.log "$OUT/" 2>/dev/null || true
  rm -rf "$RT"
}
trap cleanup EXIT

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
BUS_PID=$(dbus-daemon --config-file="$RT/bus.conf" --fork --print-pid)
export DBUS_SESSION_BUS_ADDRESS="unix:path=$RT/bus"
unset DBUS_SYSTEM_BUS_ADDRESS
case "$DBUS_SESSION_BUS_ADDRESS" in
  "unix:path=/run/user/$(id -u)/bus"*) echo "default-desktop-shot: refusing: the bus address is this user's real session bus"; exit 2 ;;
esac
i=0; until [ -S "$RT/bus" ]; do i=$((i + 1)); [ $i -lt 50 ] || { echo "default-desktop-shot: the private bus did not start"; exit 1; }; sleep 0.1; done

scoot look apply "$LOOK" --no-toolkit --no-helix --no-btop >"$RT/look.log" 2>&1
scoot --headless --width "$W" --height "$H" --socket "$SCOOT_SOCKET" >"$RT/scoot.log" 2>&1 &
SCOOT_PID=$!
i=0; until scoot msg outputs >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 150 ] || { tail "$RT/scoot.log"; exit 1; }; sleep 0.1; done
WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' "$RT/scoot.log" | head -1)
[ -n "$WAYLAND_DISPLAY" ] || { echo "default-desktop-shot: no Wayland socket in the log"; exit 1; }
export WAYLAND_DISPLAY

if [ "${PROFILE:-desktop}" = laptop ]; then
  # A laptop's power supply and backlight, for the bar alone: tmpfs over
  # /sys/class inside its own namespaces, nothing on the host touched.
  unshare -r -m sh -c '
    mount -t tmpfs none /sys/class || exit 1
    mkdir -p /sys/class/power_supply/BAT0 /sys/class/backlight/panel
    cd /sys/class/power_supply/BAT0 && printf "Battery\n" >type && printf "1\n" >present &&
      printf "80\n" >capacity && printf "Discharging\n" >status
    cd /sys/class/backlight/panel && printf "420\n" >brightness && printf "1000\n" >max_brightness &&
      printf "420\n" >actual_brightness
    exec scootbar daemon' >"$RT/bar.log" 2>&1 & PIDS="$PIDS $!"
else
  scootbar daemon >"$RT/bar.log" 2>&1 & PIDS="$PIDS $!"
fi
term() { # app id, text
  # Through the compositor, as a keybinding would: the terminal inherits
  # the session's environment (its XDG_CONFIG_DIRS carries the look's
  # foot default), and scoot reaps it when it quits.
  scoot msg action spawn foot --app-id "$1" sh -c "printf '%b' '$2'; exec sleep 600" >"$RT/foot-$1.log" 2>&1
  sleep 0.8
}
term foot 'guest@scoot ~/scoot $ cargo nextest run -p scootui\n   Compiling scootui v0.7.24\n    Finished test profile\n     Summary 333 tests run: 333 passed\nguest@scoot ~/scoot $ '
term claude 'claude ~/scoot\n\n  > unify the bar and notifications\n\n  Reading crates/scootui/src/surface.rs\n  3 files changed, waiting for review\n'
term firefox 'scoot.sh/docs/scootlaunch/panel\n\n  App colors\n  Each app has one color, the same one\n  its notification cards carry.\n'
scoot msg action focus-column-first >/dev/null 2>&1 || true

scootnotify daemon >"$RT/notify.log" 2>&1 & PIDS="$PIDS $!"
sleep 1
notify() { # app, summary, body, hints...
  app=$1 summary=$2 body=$3; shift 3
  busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
    org.freedesktop.Notifications Notify susssasa{sv}i "$app" 0 "" "$summary" "$body" 0 "$@" 3600000 >/dev/null
  sleep 0.4
}
notify Firefox "Download complete" "scoot-default-desktop.png, 2.4 MB" 0
notify claude "Waiting for your review" "3 files changed in crates/scootui" 0
notify foot "Compiling scoot" "212 of 336 crates" 1 value i 63
sleep 1

scootlaunch >"$RT/launch.log" 2>&1 & LAUNCH_PID=$!; PIDS="$PIDS $LAUNCH_PID"
sleep 2
scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
sleep 0.5
scoot msg screenshot --out "$OUT/$LOOK-desktop.png"
kill "$LAUNCH_PID" 2>/dev/null || true
# Put the cards away (into the history the center shows), then open it.
scootnotify msg dismiss --all >/dev/null
sleep 1
scootnotify msg center open >/dev/null
sleep 1
scoot msg screenshot --out "$OUT/$LOOK-center.png"
ls -l "$OUT/$LOOK-desktop.png" "$OUT/$LOOK-center.png"
