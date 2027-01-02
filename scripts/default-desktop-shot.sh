#!/bin/sh
# Zero-config full-desktop screenshots: one shipped look applied, no user
# config file anywhere, three windows, the bar, live notification cards,
# the launcher open, then the notification center open. "The default is
# the product" (CLAUDE.md, Fixed decisions): a visual change is judged on these,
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
# Writes OUT/LOOK-desktop.png (cards and launcher), OUT/LOOK-switcher.png
# (the cards and the window switcher held open) and OUT/LOOK-center.png
# (the cards put away, the center open). LOOK `from-image` is not a
# shipped look: it runs `scoot look new photo --from-image WALLPAPER` in
# the scratch HOME and applies what that makes (WALLPAPER is required).
# Environment:
#   BIN        directory holding scoot, scoot-look, scootbg, scootbar,
#              scootnotify and scootlaunch (default: result/bin beside
#              this script, which `nix build .#scoot-blood-all` makes); scoot starts scootbg for the look's wallpaper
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
#   WALLPAPER  an image file to show instead of the look's own wallpaper
#              (`scootbg set FILE --mode fill`, as a user dropping in a
#              photo would). The file is only read by scootbg and
#              `scootbg sample-image`: never executed, never copied out.
#   LOOKS_DIR  the looks catalog (default: looks/ beside this script)
#   GAP        a layout gap to compare against the default: writes
#              `[layout] gap = GAP` to the scratch scoot config, the one
#              setting the bar's inset and the notification stack follow
#              (no longer zero-config; unset leaves no config file at all)
#   CENTER     `rich` fills the center's history with more samples before
#              opening it (a group of three, a progress row, a critical
#              row), and also writes LOOK-center-go.png (the pointer on an
#              entry: where a click goes), LOOK-center-dismiss.png (the
#              pointer on that entry's dismiss button), then clears the
#              entry under it and writes LOOK-center-leaving.png at once
#              (the row sliding out, the gap closing) and
#              LOOK-center-left.png once it has landed
#   BELL       `center` moves the bar's bell to the bar's center section (a
#              bar.toml in the scratch config, so no longer zero-config):
#              the notification center opens under it rather than in its
#              corner
#   PICKER     `1` also opens the look picker (`scootlaunch --looks`) over
#              the desktop after the center: LOOK-picker.png (open on the
#              applied look), LOOK-picker-moved.png (two looks right and
#              one wallpaper down, previewed live), LOOK-picker-state.json
#              (its `state` reply), then Escape puts the look back. Each
#              picker shot waits for the picker's `thumbs_drawn` state
#              (at most THUMBS_WAIT tenths of a second, default 600) and
#              fails rather than shoot blank thumbnails
#   CLIPBOARD  `1` also opens the clipboard picker over the desktop after
#              the center, as `Super+v` runs it (`scootlaunch --dmenu` on
#              a made-up `cliphist list`: `id<TAB>text`, newest first):
#              LOOK-clipboard.png, the docs' clipboard-picker.png
#   POWER      `1` also opens the bar's power menu with a click on its
#              icon, the pointer on its first row: LOOK-power.png; then
#              arms Shut down (`scootbar msg invoke power poweroff`, the
#              first of its two clicks): LOOK-power-armed.png, and the
#              module's `query` as LOOK-power.json. Nothing is performed
#   AGENT      `1` also has an agent say what it does and point at a window
#              beside the focused one: LOOK-agent.png (its ring, pointer and
#              chip in the bar), and the bar's `query agent` as
#              LOOK-agent.json
#   QUIT       `1` also presses the quit keys: LOOK-quit.png (the card that
#              asks back, over the windows), and takes the answer no
#   SETTINGS   `1` also opens the settings window over the desktop, as its
#              launcher entry does: LOOK-settings.png on Displays, and
#              LOOK-settings-PAGE.png for the other pages (BIN needs
#              scootsettings)
#   ACTIVITY   `1` also has three apps tell how far their work is, the
#              pointer on the first: LOOK-activity.png (their rings in the
#              bar and a tooltip), and the bar's `query activities` as
#              LOOK-activity.json
#   MEASURE    `1` also writes what lab/scripts/photo-contrast.mjs reads
#              to measure text contrast on the composited pixels: each
#              surface shot over exactly what lies under it
#              (LOOK-m-bare.png: the wallpaper alone; -m-base.png: windows
#              and bar; -m-cards.png: plus the cards; LOOK-desktop.png:
#              plus the launcher; -m-launch-gone.png: the launcher closed
#              again; LOOK-center.png; then the same over an empty
#              workspace: -m-empty-base.png, -m-empty-cards.png,
#              -m-empty-launch.png), and the geometry and colors as JSON
#              (LOOK-m-geometry.json).
#
# Determinism: fresh HOME and XDG dirs per run, synthetic desktop entries,
# client-set notification timeouts of an hour so no card expires mid-shot.
# The clock shows the run time. Cleanup kills exactly the PIDs it started.
set -eu
LOOK=${1:?look name}; OUT=${2:?output dir}
W=${W:-1920}; H=${H:-1080}
REPO=$(cd "$(dirname "$0")/.." && pwd)
BIN=${BIN:-$REPO/result/bin}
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
LOOKS=${LOOKS_DIR:-$REPO/looks}
export SCOOT_SOCKET=$RT/scoot.sock SCOOT_LOOKS_DIR=$LOOKS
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

if [ -n "${GAP:-}" ]; then
  case "$GAP" in *[!0-9]*|'') echo "default-desktop-shot: GAP takes a whole number"; exit 2 ;; esac
  mkdir -p "$XDG_CONFIG_HOME/scoot"
  printf '[layout]\ngap = %s\n' "$GAP" >"$XDG_CONFIG_HOME/scoot/config.toml"
fi
if [ "${BELL:-}" = center ]; then
  mkdir -p "$XDG_CONFIG_HOME/scoot"
  printf '%s\n' 'left = ["workspaces", "minimap", "window-title"]' 'center = ["notifications"]' \
    'right = ["network", "volume", "battery", "bluetooth", "media", "brightness", "tray", "clock"]' \
    '' '[bar]' 'margin = "gap"' 'radius = 14' 'opacity = 0.86' '' '[bell.notifications]' \
    >"$XDG_CONFIG_HOME/scoot/bar.toml"
fi
APPLY=$LOOK
if [ "$LOOK" = from-image ]; then
  [ -n "${WALLPAPER:-}" ] || { echo "default-desktop-shot: LOOK from-image needs WALLPAPER"; exit 2; }
  scoot look new photo --from-image "$WALLPAPER" >"$RT/look-new.log" 2>&1 ||
    { cat "$RT/look-new.log"; exit 1; }
  APPLY=photo
  # The look carries the image as its own wallpaper: no `scootbg set`.
  SET_WALLPAPER=
else
  SET_WALLPAPER=${WALLPAPER:-}
fi
scoot look apply "$APPLY" --no-toolkit --no-helix --no-btop >"$RT/look.log" 2>&1
scoot --headless --width "$W" --height "$H" --socket "$SCOOT_SOCKET" >"$RT/scoot.log" 2>&1 &
SCOOT_PID=$!
i=0; until scoot msg outputs >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 150 ] || { tail "$RT/scoot.log"; exit 1; }; sleep 0.1; done
WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' "$RT/scoot.log" | head -1)
[ -n "$WAYLAND_DISPLAY" ] || { echo "default-desktop-shot: no Wayland socket in the log"; exit 1; }
export WAYLAND_DISPLAY
# A headless session seeds a private look state and hands it to its own
# children: everything started from here on uses it too, so a look the
# picker previews reaches the compositor, the bar and the wallpaper alike.
if [ -d "$RT/scoot-look-$WAYLAND_DISPLAY" ]; then
  export SCOOT_LOOK_STATE=$RT/scoot-look-$WAYLAND_DISPLAY
fi
MEASURE=${MEASURE:-}
shot() { # name
  scoot msg screenshot --no-cursor --out "$OUT/$LOOK-$1.png" >/dev/null
}

if [ -n "$SET_WALLPAPER" ]; then
  # Once the look's own scootbg run has started, as a user's `scootbg
  # set` would come after it.
  i=0; until scootbg query >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 100 ] || { echo "default-desktop-shot: scootbg did not start"; exit 1; }; sleep 0.1; done
  scootbg set "$SET_WALLPAPER" --mode fill >"$RT/bg-set.log" 2>&1 || { cat "$RT/bg-set.log"; exit 1; }
fi
if [ -n "${WALLPAPER:-}" ]; then
  # Until the image is on screen (the look's own copy, or the one set
  # above): a bare shot of the fill color would measure nothing.
  i=0; until scootbg query 2>/dev/null | grep -q '"shows":{"image"'; do
    i=$((i + 1)); [ $i -lt 150 ] || { echo "default-desktop-shot: the wallpaper never showed"; exit 1; }; sleep 0.1
  done
fi
sleep 1.5
[ -n "$MEASURE" ] && shot m-bare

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
scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
sleep 0.5
[ -n "$MEASURE" ] && shot m-base

scootnotify daemon >"$RT/notify.log" 2>&1 & PIDS="$PIDS $!"
sleep 1
notify() { # app, summary, body, hints...
  app=$1 summary=$2 body=$3; shift 3
  busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
    org.freedesktop.Notifications Notify susssasa{sv}i "$app" 0 "" "$summary" "$body" 0 "$@" 3600000 >/dev/null
  sleep 0.4
}
cards() {
  notify Firefox "Download complete" "scoot-default-desktop.png, 2.4 MB" 0
  notify claude "Waiting for your review" "3 files changed in crates/scootui" 0
  notify foot "Compiling scoot" "212 of 336 crates" 1 value i 63
  sleep 1
}
cards
[ -n "$MEASURE" ] && shot m-cards

scootlaunch >"$RT/launch.log" 2>&1 & LAUNCH_PID=$!; PIDS="$PIDS $LAUNCH_PID"
sleep 2
scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
sleep 0.5
scoot msg screenshot --out "$OUT/$LOOK-desktop.png"
kill "$LAUNCH_PID" 2>/dev/null || true
if [ -n "$MEASURE" ]; then
  sleep 1
  shot m-launch-gone
  geo=$RT/geometry
  mkdir -p "$geo"
  scootbar msg layout >"$geo/bar.json" 2>/dev/null || echo null >"$geo/bar.json"
  scoot msg windows >"$geo/windows.json"
  scootnotify msg list --json >"$geo/cards.json"
  scoot look show "$APPLY" --json >"$geo/look.json"
  if [ "$LOOK" = from-image ]; then cp "$XDG_DATA_HOME/scoot/user-looks/photo/look.toml" "$OUT/$LOOK-m-look.toml"
  else cp "$LOOKS/$LOOK/look.toml" "$OUT/$LOOK-m-look.toml"; fi
fi
# The window switcher, held open over the desktop (as Alt+Tab held past
# its show delay looks): driven over IPC, which shows at once. scoot starts
# its UI (scootlaunch --switcher, from BIN on PATH) on the first open; the
# first open waits for it to come up, the second is the shot.
scoot msg action switcher next >/dev/null
i=0; until [ -n "$(pgrep -f 'scootlaunch --switcher' 2>/dev/null)" ]; do i=$((i + 1)); [ $i -lt 50 ] || break; sleep 0.1; done
sleep 3
scoot msg action switcher cancel >/dev/null
scoot msg action switcher next >/dev/null
sleep 2
scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
sleep 0.5
scoot msg screenshot --out "$OUT/$LOOK-switcher.png"
scoot msg action switcher cancel >/dev/null
sleep 0.5
# Put the cards away (into the history the center shows), then open it.
scootnotify msg dismiss --all >/dev/null
if [ "${CENTER:-}" = rich ]; then
  notify foot "Tests passed" "333 tests run: 333 passed, 0 skipped" 0
  notify foot "cargo clippy" "No warnings in 14 crates" 0
  notify Power "Battery low" "6% left. Plug in within 10 minutes." 1 urgency y 2
  sleep 0.5
  scootnotify msg dismiss --all >/dev/null
fi
sleep 1
scootnotify msg center open >/dev/null
sleep 1
scoot msg screenshot --out "$OUT/$LOOK-center.png"
[ -n "$MEASURE" ] && scootnotify msg center --json >"$geo/center.json"
if [ "${CENTER:-}" = rich ]; then
  # The pointer on the first foot entry's text, then on its dismiss button.
  entry=$(scootnotify msg center | jq -c '[.rows[] | select(.kind == "entry" and .app == "foot")][0].targets')
  go=$(printf '%s' "$entry" | jq -r '.[] | select(.target == "entry") | .global | "\(.[0] + 40) \(.[1] + 14)"')
  dismiss=$(printf '%s' "$entry" | jq -r '.[] | select(.target == "dismiss") | .global | "\(.[0] + .[2] / 2) \(.[1] + .[3] / 2)"')
  # shellcheck disable=SC2086 # two numbers
  scoot msg pointer move $go >/dev/null
  sleep 0.5
  scoot msg screenshot --out "$OUT/$LOOK-center-go.png"
  # shellcheck disable=SC2086
  scoot msg pointer move $dismiss >/dev/null
  sleep 0.5
  scoot msg screenshot --out "$OUT/$LOOK-center-dismiss.png"
  scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
  sleep 0.3
  key=$(printf '%s' "$entry" | jq -r '.[] | select(.target == "entry") | .entry')
  scootnotify msg clear "$key" >/dev/null
  sleep 0.12
  scoot msg screenshot --out "$OUT/$LOOK-center-leaving.png"
  sleep 1
  scoot msg screenshot --out "$OUT/$LOOK-center-left.png"
fi
if [ -n "$MEASURE" ]; then
  scootnotify msg center close >/dev/null
  # The same surfaces over the bare wallpaper: an empty workspace.
  scoot msg action focus-workspace down >/dev/null
  sleep 1
  shot m-empty-base
  cards
  shot m-empty-cards
  scootlaunch >"$RT/launch2.log" 2>&1 & LAUNCH_PID=$!; PIDS="$PIDS $LAUNCH_PID"
  sleep 2
  shot m-empty-launch
  kill "$LAUNCH_PID" 2>/dev/null || true
  {
    printf '{"look":"%s","width":%s,"height":%s,"bar":' "$LOOK" "$W" "$H"
    cat "$geo/bar.json"; printf ',"windows":'; cat "$geo/windows.json"
    printf ',"cards":'; cat "$geo/cards.json"; printf ',"center":'; cat "$geo/center.json"
    printf ',"resolved":'; cat "$geo/look.json"; printf '}\n'
  } >"$OUT/$LOOK-m-geometry.json"
fi
if [ "${CLIPBOARD:-}" = 1 ]; then
  scootnotify msg center close >/dev/null 2>&1 || true
  sleep 0.5
  printf '4\tthree-third\n3\ttwo-second\n2\tone-first\n1\tpersist-one\n' |
    scootlaunch --dmenu --prompt='clipboard: ' --no-run-if-empty --only-match \
      >"$RT/clip-out.log" 2>"$RT/clip.log" & CLIP_PID=$!; PIDS="$PIDS $CLIP_PID"
  sleep 2
  scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
  sleep 0.5
  scoot msg screenshot --out "$OUT/$LOOK-clipboard.png"
  kill "$CLIP_PID" 2>/dev/null || true
  ls -l "$OUT/$LOOK-clipboard.png"
fi
if [ "${PICKER:-}" = 1 ]; then
  scootnotify msg center close >/dev/null 2>&1 || true
  sleep 0.5
  scootlaunch --looks >"$RT/picker-out.log" 2>"$RT/picker.log" & PICKER_PID=$!; PIDS="$PIDS $PICKER_PID"
  i=0; until scootlaunch --looks-msg state 2>/dev/null | grep -q '"shown":true'; do
    i=$((i + 1)); [ $i -lt 100 ] || { cat "$RT/picker.log"; exit 1; }; sleep 0.1
  done
  # Every look's wallpaper is sampled by `scootbg sample-image` on a worker
  # thread; `thumbs_drawn` turns true once all have landed and a frame
  # showing them is committed. A loaded box can take seconds: wait for the
  # signal, not a sleep, and refuse to shoot a half-drawn picker.
  thumbs_drawn() {
    i=0; until scootlaunch --looks-msg state 2>/dev/null | grep -q '"thumbs_drawn":true'; do
      i=$((i + 1))
      [ $i -lt "${THUMBS_WAIT:-600}" ] || {
        echo "default-desktop-shot: the picker's thumbnails were not drawn in time"
        scootlaunch --looks-msg state || true; cat "$RT/picker.log"; exit 1
      }
      sleep 0.1
    done
  }
  thumbs_drawn
  scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
  scoot msg screenshot --out "$OUT/$LOOK-picker.png"
  scootlaunch --looks-msg state >"$OUT/$LOOK-picker-state.json"
  scootlaunch --looks-msg 'move right' >/dev/null
  scootlaunch --looks-msg 'move right' >/dev/null
  scootlaunch --looks-msg 'move down' >/dev/null
  # The preview settles, applies, and scootbg draws the new wallpaper.
  i=0; until scootlaunch --looks-msg state 2>/dev/null | grep -q '"previewing":false'; do
    i=$((i + 1)); [ $i -lt 200 ] || break; sleep 0.1
  done
  sleep 2.5
  thumbs_drawn
  scoot msg screenshot --out "$OUT/$LOOK-picker-moved.png"
  scootlaunch --looks-msg state >"$OUT/$LOOK-picker-moved-state.json" || true
  scootbg query >"$OUT/$LOOK-picker-moved-bg.json" 2>&1 || true
  scootlaunch --looks-msg cancel >/dev/null || true
  wait "$PICKER_PID" 2>/dev/null || true
  ls -l "$OUT/$LOOK-picker.png" "$OUT/$LOOK-picker-moved.png"
fi
if [ "${POWER:-}" = 1 ]; then
  # The bar's power menu, opened with a real click on the power module
  # (its rectangle from `scootbar msg layout`), with the pointer resting
  # on the menu's first row; then a destructive row armed, as the first
  # click on it does: its inline confirm.
  scootnotify msg center close >/dev/null 2>&1 || true
  sleep 0.5
  rect=$(scootbar msg layout | jq -r '[.outputs[0].modules[] | select(.id == "power")][0] // empty | "\(.x) \(.y) \(.width) \(.height)"')
  [ -n "$rect" ] || { echo "default-desktop-shot: the bar shows no power module"; exit 1; }
  # shellcheck disable=SC2086 # four numbers
  set -- $rect
  px=$(($1 + $3 / 2)) py=$(($2 + $4 / 2))
  scoot msg pointer click "$px" "$py" >/dev/null
  sleep 1
  # Down onto the first row: past the gap under the bar and the popup's
  # top padding, into its first 1.9 em row.
  scoot msg pointer move "$((px - 30))" "$(($2 + $4 + 44))" >/dev/null
  sleep 0.6
  scoot msg screenshot --out "$OUT/$LOOK-power.png"
  scootbar msg invoke power poweroff >/dev/null
  sleep 0.8
  scoot msg screenshot --out "$OUT/$LOOK-power-armed.png"
  scootbar msg query power >"$OUT/$LOOK-power.json" 2>&1 || true
  ls -l "$OUT/$LOOK-power.png" "$OUT/$LOOK-power-armed.png"
fi
if [ "${SETTINGS:-}" = 1 ]; then
  scootnotify msg center close >/dev/null 2>&1 || true
  for page in displays touchpad mouse keyboard; do
    scootsettings --page "$page" >"$RT/settings.log" 2>&1 & SETTINGS_PID=$!; PIDS="$PIDS $SETTINGS_PID"
    sleep 1.5
    scoot msg pointer move "$((W - 4))" "$((H - 4))" >/dev/null 2>&1 || true
    sleep 0.5
    if [ "$page" = displays ]; then name=settings; else name=settings-$page; fi
    scoot msg screenshot --out "$OUT/$LOOK-$name.png"
    kill "$SETTINGS_PID" 2>/dev/null || true
    sleep 0.5
  done
fi
if [ "${QUIT:-}" = 1 ]; then
  scootnotify msg center close >/dev/null 2>&1 || true
  sleep 0.5
  scoot msg key super+shift+e >/dev/null
  sleep 0.5
  scoot msg screenshot --out "$OUT/$LOOK-quit.png" >/dev/null
  scoot msg key Escape >/dev/null
fi
if [ "${AGENT:-}" = 1 ]; then
  # A pointer moved into a window that is not in focus, so that the ring
  # of the agent and that of the focus are both there.
  scootnotify msg center close >/dev/null 2>&1 || true
  sleep 0.5
  spot=$(scoot msg windows | jq -r '[.windows[] | select(.visible and (.focused | not))][0].rect // empty | "\(.x + .width * 58 / 100 | floor) \(.y + .height * 46 / 100 | floor)"')
  [ -n "$spot" ] || { echo "default-desktop-shot: no window beside the focused one"; exit 1; }
  scoot msg agent status "running the tests" >/dev/null
  # shellcheck disable=SC2086 # two numbers
  scoot msg pointer move $spot >/dev/null
  sleep 1
  scoot msg screenshot --out "$OUT/$LOOK-agent.png" >/dev/null
  scootbar msg query agent >"$OUT/$LOOK-agent.json" 2>&1 || true
  scoot msg agent end >/dev/null
  ls -l "$OUT/$LOOK-agent.png"
fi
if [ "${ACTIVITY:-}" = 1 ]; then
  scootnotify msg center close >/dev/null 2>&1 || true
  notify foot "Compiling scoot" "" 1 value i 63
  notify firefox "Downloading blood-1.8.tar.zst" "" 1 value i 24
  notify nautilus "Copying 212 photos" "" 1 value i 88
  sleep 0.8
  # shellcheck disable=SC2046 # two numbers
  scoot msg pointer move $(scootbar msg layout | jq -r '.outputs[0] | .modules[] | select(.id == "activities") | "\(.x + 20) \(.y + .height / 2 | floor)"') >/dev/null
  sleep 1.2
  scoot msg screenshot --out "$OUT/$LOOK-activity.png" >/dev/null
  scootbar msg query activities >"$OUT/$LOOK-activity.json"
  ls -l "$OUT/$LOOK-activity.png"
fi
ls -l "$OUT/$LOOK-desktop.png" "$OUT/$LOOK-switcher.png" "$OUT/$LOOK-center.png"
