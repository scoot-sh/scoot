#!/usr/bin/env bash
# Promo screenshots and clips: native scoot on one shipped look, running
# real apps (fastfetch, Helix, btop, yazi, lazygit, git) in foot, plus the
# bar, the launcher, notification cards, the window switcher, the login
# screen (ReGreet with the look's sheet) and the lock screen (scootlock).
# How to run it and what each file shows: dev/promo-shots.md.
#
#   scripts/promo-shots.sh stills afterglow /tmp/promo
#   scripts/promo-shots.sh clips  afterglow /tmp/promo
#   scripts/promo-shots.sh all    afterglow /tmp/promo
#
# stills writes OUT/LOOK/SIZE/NAME.png (lossless) for SIZE in 4k (3840x2160
# at scale 2), 1080p (1920x1080) and ultrawide (3440x1440), NAME in hero,
# duo, trio, launcher, notification, switcher, login and lock.
# clips writes OUT/LOOK/clips/NAME.{mp4,gif,webp} at 1920x1080, NAME in
# login, columns, switcher-alt, switcher-super, launcher, lock, plus
# clips/capture.txt (how many distinct frames each clip caught per second).
# Each session's logs land in a logs/ dir beside its output.
#
# Environment:
#   BIN        directory holding scoot, scoot-look, scootbg, scootbar,
#              scootnotify, scootlaunch and scootlock (default:
#              $CARGO_TARGET_DIR/debug, else target/debug beside this script)
#   SIZES      which sizes `stills` shoots, space-separated (default: all
#              three)
#   CLIP_SIZE  the size `clips` records at (default 1080p)
#   NIXPKGS    the nixpkgs the apps, fonts and tools come from (default: the
#              rev flake.nix pins, as a shallow git+https ref)
#   SETTLE     seconds to let a new window's app draw before waiting for the
#              screen to go quiet (default 2)
#
# Neutral by construction: the whole run happens inside fresh user, mount,
# UTS, PID and network namespaces. There the user is `scoot` (uid 0 mapped
# to the caller), the hostname `scoot`, HOME a scratch dir, /etc/passwd and
# /etc/group a fake, the system bus and nscd hidden, the only network a
# placeholder `eth0`, and the only processes the session's own. /etc/pam.d
# is a throwaway copy holding one `scootlock` service that accepts the
# password `scoot` (for the unlock clip); the real one is never touched.
# The git repo the apps show is a fresh copy of this checkout's last few
# commits, re-committed as `scoot <scoot@scoot>`. Nothing from the caller's
# home, accounts, hostname, Wi-Fi or process list can reach a shot. If the
# namespaces cannot be made, the script stops rather than shoot without them.
set -euo pipefail

die() { echo "promo-shots: $*" >&2; exit 1; }
usage="usage: promo-shots.sh stills|clips|all LOOK OUT"

if [ "${PROMO_STAGE:-}" != inner ]; then
  # --- Outer stage: resolve binaries and tools, then re-enter isolated. ---
  MODE=${1:?$usage} LOOK=${2:?$usage} OUT=${3:?$usage}
  case "$MODE" in stills|clips|all) ;; *) die "$usage" ;; esac
  REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
  if [ -z "${BIN:-}" ]; then
    if [ -n "${CARGO_TARGET_DIR:-}" ]; then BIN=$CARGO_TARGET_DIR/debug; else BIN=$REPO/target/debug; fi
  fi
  for b in scoot scoot-look scootbg scootbar scootnotify scootlaunch scootlock; do
    [ -x "$BIN/$b" ] || die "$BIN/$b missing (build with: cargo build -p scoot -p scoot-look -p scootbg -p scootbar -p scootnotify -p scootlaunch -p scootlock)"
  done
  BIN=$(cd "$BIN" && pwd)
  [ -f "$REPO/looks/$LOOK/look.toml" ] || die "no shipped look named '$LOOK' in $REPO/looks"
  for s in ${SIZES:-4k 1080p ultrawide} ${CLIP_SIZE:-1080p}; do
    case "$s" in 4k|1080p|ultrawide) ;; *) die "unknown size '$s' (4k, 1080p, ultrawide)" ;; esac
  done
  command -v nix >/dev/null 2>&1 || die "needs nix on PATH (the apps come from the pinned nixpkgs)"
  command -v unshare >/dev/null 2>&1 || die "needs unshare (util-linux) on PATH"
  REV=$(sed -n 's|^ *inputs\.nixpkgs\.url = "github:NixOS/nixpkgs/\([0-9a-f]*\)";|\1|p' "$REPO/flake.nix")
  [ -n "$REV" ] || die "could not read the nixpkgs rev from flake.nix"
  NIXPKGS=${NIXPKGS:-"git+https://github.com/NixOS/nixpkgs?rev=$REV&shallow=1"}
  PKGS="foot fastfetch btop helix yazi lazygit git bashInteractive file dbus systemdMinimal jq
    iproute2 coreutils procps inter jetbrains-mono nerd-fonts.symbols-only regreet linux-pam
    accountsservice adwaita-icon-theme grim wtype ffmpeg"
  args=()
  for p in $PKGS; do args+=("$NIXPKGS#$p"); done
  echo "promo-shots: fetching apps, fonts and tools from $NIXPKGS"
  STORE=$(nix build --no-link --print-out-paths "${args[@]}") || die "nix build of the apps failed"
  TOOLS="" FONTS="" DATA="" ICONS="" PAM="" ACCOUNTS=""
  for path in $STORE; do
    [ -d "$path/bin" ] && TOOLS="$TOOLS:$path/bin"
    [ -d "$path/share/fonts" ] && FONTS="$FONTS:$path/share/fonts"
    [ -d "$path/share/applications" ] && DATA="$DATA:$path/share"
    [ -d "$path/share/icons/Adwaita" ] && ICONS="$ICONS:$path/share"
    [ -f "$path/lib/security/pam_exec.so" ] && PAM=$path/lib/security
    [ -x "$path/libexec/accounts-daemon" ] && ACCOUNTS=$path/libexec/accounts-daemon
  done
  mkdir -p "$OUT"
  OUT=$(cd "$OUT" && pwd)
  SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/scoot-promo-XXXXXX")
  chmod 700 "$SCRATCH"
  trap 'rm -rf "$SCRATCH"' EXIT
  export PROMO_STAGE=inner PROMO_MODE=$MODE PROMO_LOOK=$LOOK PROMO_OUT=$OUT PROMO_REPO=$REPO
  export PROMO_BIN=$BIN PROMO_TOOLS=${TOOLS#:} PROMO_FONTS=${FONTS#:} PROMO_DATA=${DATA#:} PROMO_ICONS=${ICONS#:}
  export PROMO_PAM=$PAM PROMO_ACCOUNTS=$ACCOUNTS PROMO_SCRATCH=$SCRATCH PROMO_SIZES=${SIZES:-4k 1080p ultrawide}
  export PROMO_CLIP_SIZE=${CLIP_SIZE:-1080p} PROMO_SETTLE=${SETTLE:-2}
  rc=0
  PATH="$PROMO_TOOLS:$PATH" unshare --user --map-root-user --mount --uts --pid --net --fork \
    --mount-proc --kill-child bash "${BASH_SOURCE[0]}" || rc=$?
  [ $rc -eq 0 ] || die "the isolated run failed (rc=$rc); see the logs under $OUT/$LOOK"
  echo "promo-shots: done: $OUT/$LOOK"
  exit 0
fi

# --- Inner stage: inside the namespaces. ---
LOOK=$PROMO_LOOK OUT=$PROMO_OUT/$PROMO_LOOK REPO=$PROMO_REPO S=$PROMO_SCRATCH
mkdir -p "$OUT"
# The binaries under a neutral path, so no process list shows the caller's.
mkdir -p "$S/bin"
mount --bind "$PROMO_BIN" "$S/bin"
export PATH="$S/bin:$PROMO_TOOLS:/usr/bin:/bin"

# A sleep that is not a process, so btop's list holds only the session.
mkfifo "$S/never"
exec 9<>"$S/never"
pause() { read -r -t "$1" -u 9 || true; }

# Identity: user and group `scoot` for uid 0 (and 1000, the greeter's list),
# host `scoot`, files-only NSS.
hostname scoot
printf 'scoot:x:0:0:scoot:%s:/bin/sh\nscoot:x:1000:1000:scoot:%s:/bin/sh\nnobody:x:65534:65534:nobody:/:/bin/false\n' \
  "$S/home" "$S/home" >"$S/passwd"
printf 'scoot:x:0:\nscoot:x:1000:\nnogroup:x:65534:\n' >"$S/group"
printf 'passwd: files\ngroup: files\nhosts: files\n' >"$S/nsswitch.conf"
mount --bind "$S/passwd" /etc/passwd
mount --bind "$S/group" /etc/group
mount --bind "$S/nsswitch.conf" /etc/nsswitch.conf
# The system bus (Bluetooth device names, the network daemon) and nscd's
# cache of the real accounts: hidden behind empty mounts.
for d in /run/dbus /var/run/dbus /run/nscd /var/run/nscd; do
  if [ -d "$d" ] && [ ! -L "$d" ]; then mount -t tmpfs none "$d"; fi
done
[ "$(id -un)" = scoot ] && [ "$(hostname)" = scoot ] || die "the neutral identity did not take"
# An empty /var/lib for the login screen's account service and ReGreet's
# state file, so neither reads or writes the host's.
if [ -d /var/lib ]; then
  mount -t tmpfs none /var/lib
  mkdir -p /var/lib/AccountsService/users /var/lib/AccountsService/icons /var/lib/regreet
fi

# PAM: a throwaway /etc/pam.d with one service, `scootlock`, that accepts
# the password `scoot`. Only this namespace sees it.
UNLOCK=""
if [ -n "$PROMO_PAM" ] && [ -d /etc/pam.d ]; then
  mkdir -p "$S/pam.d"
  # shellcheck disable=SC2016 # the $(...) belongs to the written script
  printf '#!/bin/sh\n[ "$(head -c 64 | tr -d "\\000\\n")" = scoot ]\n' >"$S/pam-check"
  chmod 755 "$S/pam-check"
  printf 'auth required %s/pam_exec.so expose_authtok quiet %s\naccount required %s/pam_permit.so\n' \
    "$PROMO_PAM" "$S/pam-check" "$PROMO_PAM" >"$S/pam.d/scootlock"
  mount --bind "$S/pam.d" /etc/pam.d
  UNLOCK=1
fi

# Network: loopback plus one placeholder wired link, so the bar shows a
# neutral `eth0` rather than the host's interfaces or Wi-Fi name.
ip link set lo up
made_eth=""
for kind in dummy "veth peer name eth1" bridge; do
  # shellcheck disable=SC2086 # the kind's words are separate arguments
  if ip link add eth0 type $kind 2>/dev/null; then made_eth=$kind; break; fi
done
if [ -n "$made_eth" ]; then
  ip link set eth0 up
  ip addr add 192.168.1.20/24 dev eth0
  ip route add default via 192.168.1.1 dev eth0 2>/dev/null || true
else
  echo "promo-shots: no placeholder link could be made; the bar's network module will read offline" >&2
fi

# Home: everything a session reads lives under the scratch dir.
export HOME=$S/home USER=scoot LOGNAME=scoot
export XDG_CONFIG_HOME=$HOME/.config XDG_DATA_HOME=$HOME/.local/share
export XDG_STATE_HOME=$HOME/.local/state XDG_CACHE_HOME=$HOME/.cache
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
export SCOOT_LOOKS_DIR=$REPO/looks
export COLORTERM=truecolor LANG=C.UTF-8 TZ=UTC GIT_PAGER=cat
export XDG_DATA_DIRS=$PROMO_DATA
unset DBUS_SYSTEM_BUS_ADDRESS SSH_AUTH_SOCK GPG_AGENT_INFO DISPLAY WAYLAND_DISPLAY \
  STARSHIP_CONFIG EDITOR VISUAL GIT_DIR GIT_WORK_TREE
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=$XDG_CONFIG_HOME/git/config
mkdir -p "$XDG_CONFIG_HOME/git"
printf '[user]\n\tname = scoot\n\temail = scoot@scoot\n[init]\n\tdefaultBranch = main\n[safe]\n\tdirectory = *\n' \
  >"$GIT_CONFIG_GLOBAL"

# Fonts: the look's (Inter, JetBrains Mono) and the Nerd symbols the
# terminal apps draw icons with, ahead of the system's.
{
  echo '<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig>'
  IFS=:; for d in $PROMO_FONTS; do [ -n "$d" ] && echo "<dir>$d</dir>"; done; unset IFS
  echo '<alias><family>monospace</family><prefer><family>JetBrains Mono</family><family>Symbols Nerd Font Mono</family></prefer></alias>'
  echo '<alias><family>JetBrains Mono</family><prefer><family>Symbols Nerd Font Mono</family></prefer></alias>'
  echo '<alias><family>sans-serif</family><prefer><family>Inter</family></prefer></alias>'
  echo '<include ignore_missing="yes">/etc/fonts/fonts.conf</include>'
  echo "<cachedir>$XDG_CACHE_HOME/fontconfig</cachedir></fontconfig>"
} >"$S/fonts.conf"
export FONTCONFIG_FILE=$S/fonts.conf

# The repo the apps show: this checkout's last commits, re-committed with
# the neutral identity (subjects and dates kept), the newest commit's change
# left in the working tree so lazygit and git have a diff to show.
WORK=$HOME/scoot
git init -q "$WORK"
git -C "$WORK" fetch -q --depth=8 "file://$REPO" HEAD
mapfile -t commits < <(git -C "$WORK" rev-list --first-parent --reverse FETCH_HEAD)
newest=${commits[-1]}
parent=""
for c in "${commits[@]:0:${#commits[@]}-1}"; do
  subject=$(git -C "$WORK" log -1 --format=%s "$c")
  date=$(git -C "$WORK" log -1 --format=%aI "$c")
  tree=$(git -C "$WORK" rev-parse "$c^{tree}")
  parent=$(GIT_AUTHOR_DATE=$date GIT_COMMITTER_DATE=$date \
    git -C "$WORK" commit-tree "$tree" ${parent:+-p "$parent"} -m "$subject")
done
git -C "$WORK" update-ref refs/heads/main "$parent"
git -C "$WORK" symbolic-ref HEAD refs/heads/main
git -C "$WORK" reset -q --hard main
git -C "$WORK" checkout -q "$newest" -- .
git -C "$WORK" reset -q
rm -f "$WORK/.git/FETCH_HEAD" "$WORK/.git/shallow"
git -C "$WORK" reflog expire --expire=now --all
git -C "$WORK" gc -q --prune=now 2>/dev/null || true
if git -C "$WORK" log --format='%an <%ae>' | sort -u | grep -qv '^scoot <scoot@scoot>$'; then
  die "the copied repo still carries another identity"
fi

# App configs: colours from the look's own app leaves where it has them
# (Helix, btop), the terminal palette everywhere else.
mkdir -p "$XDG_CONFIG_HOME/helix/themes" "$XDG_CONFIG_HOME/btop/themes" \
  "$XDG_CONFIG_HOME/lazygit" "$XDG_CONFIG_HOME/fastfetch"
printf 'theme = "scoot-look"\n\n[editor]\ntrue-color = true\ncursorline = true\nbufferline = "always"\n\n[editor.indent-guides]\nrender = true\n' \
  >"$XDG_CONFIG_HOME/helix/config.toml"
cat >"$XDG_CONFIG_HOME/btop/btop.conf" <<EOF
color_theme = "$XDG_CONFIG_HOME/btop/themes/scoot-look.theme"
theme_background = False
truecolor = True
rounded_corners = True
update_ms = 2000
shown_boxes = "cpu mem net proc"
proc_sorting = "memory"
net_iface = "eth0"
show_disks = False
EOF
cat >"$XDG_CONFIG_HOME/lazygit/config.yml" <<'EOF'
disableStartupPopups: true
notARepository: skip
update:
  method: never
gui:
  nerdFontsVersion: "3"
  showRandomTip: false
  showBottomLine: false
git:
  autoFetch: false
  autoRefresh: false
EOF
cat >"$XDG_CONFIG_HOME/fastfetch/config.jsonc" <<'EOF'
{
  "display": { "separator": "  " },
  "modules": [
    "title", "separator", "os", "kernel", "uptime", "packages", "shell",
    "display", "wm", "terminal", "terminalfont",
    "cpu", "memory", "break", "colors"
  ]
}
EOF
# A prompt in the terminal palette, `$` whatever the uid inside. PROMO_RUN
# is the command line the terminal starts with.
cat >"$S/bashrc" <<'EOF'
PS1='\[\e[32m\]scoot@scoot\[\e[0m\] \[\e[34m\]\w\[\e[0m\] $ '
HISTFILE=/dev/null
run() { printf '%s' "${PS1@P}"; printf '%s\n' "$*"; "$@"; }
if [ -n "${PROMO_RUN:-}" ]; then
  cmd=$PROMO_RUN
  unset PROMO_RUN
  eval "$cmd"
fi
EOF

# The login screen: ReGreet in demo mode with the look's sheet, its dark
# setting, its sans at 12 pt and its wallpaper behind the card, as the NixOS
# greeter module builds it.
GREETER=""
if [ -f "$REPO/docs/examples/$LOOK/regreet.css" ] && [ -n "$PROMO_ACCOUNTS" ] && [ -d /var/lib/AccountsService ]; then
  wall=$(sed -n 's/^image = "\(.*\)"$/\1/p' "$REPO/looks/$LOOK/look.toml" | head -1)
  sans=$(sed -n 's/^sans = "\(.*\)"$/\1/p' "$REPO/looks/$LOOK/look.toml" | head -1)
  polarity=$(sed -n 's/^polarity = "\(.*\)"$/\1/p' "$REPO/looks/$LOOK/look.toml" | head -1)
  mkdir -p "$S/greeter"
  bg=""
  if [ -n "$wall" ] && ffmpeg -loglevel error -i "$REPO/looks/$LOOK/$wall" "$S/greeter/background.png"; then
    bg="[background]
path = \"$S/greeter/background.png\"
fit = \"Cover\""
  fi
  cat >"$S/greeter/regreet.toml" <<EOF
$bg

[GTK]
application_prefer_dark_theme = $([ "$polarity" = dark ] && echo true || echo false)
font_name = "${sans:-Inter} 12"

[commands]
reboot = ["true"]
poweroff = ["true"]
EOF
  # The sessions it offers: scoot alone (ReGreet reads both dirs under
  # each XDG_DATA_DIRS entry and fails on a missing one).
  mkdir -p "$S/greeter/data/wayland-sessions" "$S/greeter/data/xsessions"
  printf '[Desktop Entry]\nName=scoot\nExec=scoot --tty\nType=Application\nDesktopNames=scoot\n' \
    >"$S/greeter/data/wayland-sessions/scoot.desktop"
  GREETER=1
else
  echo "promo-shots: no regreet.css for $LOOK, or no account service; no login screen" >&2
fi

# Sizes: name, width, height, scale.
size_spec() {
  case "$1" in
    4k) echo "3840 2160 2" ;;
    1080p) echo "1920 1080 1" ;;
    ultrawide) echo "3440 1440 1" ;;
  esac
}

PIDS="" SCOOT_PID="" BUS_PID=""
stop_session() {
  for p in $PIDS; do kill "$p" 2>/dev/null || true; done
  PIDS=""
  if [ -n "$SCOOT_PID" ]; then
    scoot msg action quit >/dev/null 2>&1 || true
    i=0; while kill -0 "$SCOOT_PID" 2>/dev/null && [ $i -lt 50 ]; do i=$((i + 1)); pause 0.1; done
    kill "$SCOOT_PID" 2>/dev/null || true
    SCOOT_PID=""
  fi
  [ -n "$BUS_PID" ] && kill "$BUS_PID" 2>/dev/null || true
  BUS_PID=""
  wait 2>/dev/null || true
}
trap stop_session EXIT

settle() {
  scoot msg wait-idle --quiet-ms 400 --timeout-ms 15000 >/dev/null 2>&1 || true
}
# The id of the newest window whose app id matches $1 (a jq regex).
window_id() {
  scoot msg windows 2>/dev/null |
    jq -r --arg id "$1" '[.windows[]? | select((.app_id | test($id)) and .rect.width > 0) | .id] | max // empty'
}
# Waits until a window whose app id matches $1 is mapped and has drawn:
# listed with a non-empty rect, then SETTLE seconds for its app to fill it,
# then nothing on screen redrawing for 400 ms.
wait_window() {
  i=0
  until [ -n "$(window_id "$1")" ]; do
    i=$((i + 1)); [ $i -lt 300 ] || die "window $1 never appeared"; pause 0.1
  done
  pause "$PROMO_SETTLE"
  settle
}
park_pointer() {
  scoot msg pointer move "$((LW - 2))" "$((LH - 2))" >/dev/null 2>&1 || true
}
shot() { # name
  park_pointer
  settle
  scoot msg screenshot --no-cursor --out "$DIR/$1.png" >/dev/null
  echo "promo-shots: $DIR/$1.png"
}
# A terminal in the copied repo: an interactive bash with the prompt above
# runs the given command line first (`run CMD` echoes the prompt and the
# command before running it, as if typed), then waits at the prompt.
term() { # app id, command line
  scoot msg action spawn env PROMO_RUN="$2" foot --app-id "$1" --working-directory "$WORK" \
    bash --noprofile --rcfile "$S/bashrc" -i >/dev/null
  wait_window "^$1\$"
}
focus_ws() {
  scoot msg action focus-workspace-index "$1" >/dev/null
  settle
}
width() { # index into the column_widths the session config sets
  scoot msg action set-column-width "$1" >/dev/null
  settle
}
notify() { # app, summary, body, hints...
  local app=$1 summary=$2 body=$3; shift 3
  busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
    org.freedesktop.Notifications Notify 'susssasa{sv}i' "$app" 0 "" "$summary" "$body" 0 "$@" 3600000 >/dev/null
}
cards() {
  notify foot "Build finished" "cargo build -p scoot in 41.2 s" 0
  pause 0.3
  notify lazygit "Pushed to origin/main" "3 commits, 12 files changed" 0
  pause 0.3
  notify btop "Memory" "scootbg is using 16 MB" 0
}
card_count() {
  scootnotify msg list --json 2>/dev/null | jq '.notifications | length' 2>/dev/null || echo 0
}

# Starts one session at size $1 with extra config lines $2: a private bus,
# the look applied, scoot, the bar and the notification daemon.
start_session() { # size, extra config
  read -r W H SCALE <<<"$(size_spec "$1")"
  LW=$((W / SCALE)) LH=$((H / SCALE))
  mkdir -p "$DIR/logs"
  RT=$S/rt-$(basename "$DIR")
  mkdir -p "$RT"; chmod 700 "$RT"
  export XDG_RUNTIME_DIR=$RT SCOOT_SOCKET=$RT/scoot.sock
  export SCOOT_LOOK_STATE=$XDG_STATE_HOME/scoot
  mkdir -p "$XDG_CONFIG_HOME/scoot"
  # Zero-config but for the output's scale and thirds among the column
  # widths, so three columns share one screen.
  printf '[output]\nscale = %s\n\n[layout]\ncolumn_widths = [0.3333, 0.5, 0.6667, 1.0]\ndefault_column_width = 1\n%s\n' \
    "$SCALE" "$2" >"$XDG_CONFIG_HOME/scoot/config.toml"

  cat >"$RT/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$RT/bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>
</busconfig>
EOF
  BUS_PID=$(dbus-daemon --config-file="$RT/bus.conf" --fork --print-pid)
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$RT/bus"
  i=0; until [ -S "$RT/bus" ]; do i=$((i + 1)); [ $i -lt 50 ] || die "the private bus did not start"; pause 0.1; done

  scoot look apply "$LOOK" --no-toolkit >"$DIR/logs/look.log" 2>&1 || { cat "$DIR/logs/look.log"; die "look apply failed"; }
  scoot --headless --width "$W" --height "$H" --socket "$SCOOT_SOCKET" >"$DIR/logs/scoot.log" 2>&1 &
  SCOOT_PID=$!
  i=0; until scoot msg outputs >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 150 ] || die "scoot did not start (see $DIR/logs/scoot.log)"; pause 0.1; done
  WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' "$DIR/logs/scoot.log" | head -1)
  [ -n "$WAYLAND_DISPLAY" ] || die "no Wayland socket in the log"
  export WAYLAND_DISPLAY
  if [ -d "$RT/scoot-look-$WAYLAND_DISPLAY" ]; then export SCOOT_LOOK_STATE=$RT/scoot-look-$WAYLAND_DISPLAY; fi
  # Helix and btop follow the look's leaves, as `scoot look apply` tells a
  # user to wire them.
  for leaf in helix/themes/scoot-look.toml:helix.toml btop/themes/scoot-look.theme:btop.theme; do
    src=$SCOOT_LOOK_STATE/look/apps/${leaf#*:}
    if [ -f "$src" ]; then ln -sf "$src" "$XDG_CONFIG_HOME/${leaf%%:*}"
    else echo "promo-shots: the look has no apps/${leaf#*:}; that app keeps its own colours" >&2; fi
  done
  # The look's wallpaper on screen before anything is shot.
  i=0; until scootbg query 2>/dev/null | grep -q '"shows":{"image"'; do
    i=$((i + 1)); [ $i -lt 300 ] || die "the wallpaper never showed (see $DIR/logs/scoot.log)"; pause 0.1
  done
  scootbar daemon >"$DIR/logs/bar.log" 2>&1 & PIDS="$PIDS $!"
  scootnotify daemon >"$DIR/logs/notify.log" 2>&1 & PIDS="$PIDS $!"
  i=0; until busctl --user status org.freedesktop.Notifications >/dev/null 2>&1; do
    i=$((i + 1)); [ $i -lt 100 ] || die "scootnotify did not take the bus name"; pause 0.1
  done
  settle
}
end_session() {
  stop_session
  cp "$RT"/*.log "$DIR/logs/" 2>/dev/null || true
  rm -rf "$RT"
}

# ReGreet, fullscreen over the session. It lists users through
# AccountsService on the system bus, so the greeter gets a private system
# bus with the real accounts-daemon on it, reading the fake passwd above.
# Leaves GREETER_PID and GREETER_WIN.
start_greeter() {
  cat >"$RT/system-bus.conf" <<BUS
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>system</type>
  <listen>unix:path=$RT/system-bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/><allow receive_sender="*"/><allow user="*"/></policy>
</busconfig>
BUS
  SYSBUS_PID=$(dbus-daemon --config-file="$RT/system-bus.conf" --fork --print-pid)
  PIDS="$PIDS $SYSBUS_PID"
  i=0; until [ -S "$RT/system-bus" ]; do i=$((i + 1)); [ $i -lt 50 ] || die "the private system bus did not start"; pause 0.1; done
  DBUS_SYSTEM_BUS_ADDRESS=unix:path=$RT/system-bus "$PROMO_ACCOUNTS" >"$DIR/logs/accounts.log" 2>&1 &
  PIDS="$PIDS $!"
  DBUS_SYSTEM_BUS_ADDRESS=unix:path=$RT/system-bus XDG_DATA_DIRS=$S/greeter/data:$PROMO_ICONS GTK_A11Y=none \
    GSK_RENDERER=cairo GDK_BACKEND=wayland regreet --demo --config "$S/greeter/regreet.toml" \
    --style "$REPO/docs/examples/$LOOK/regreet.css" --logs "$DIR/logs/regreet.log" \
    >"$DIR/logs/regreet.out" 2>&1 &
  GREETER_PID=$!; PIDS="$PIDS $GREETER_PID"
  wait_window 'regreet'
  GREETER_WIN=$(window_id 'regreet')
  scoot msg action set-fullscreen "$GREETER_WIN" on >/dev/null
  pause "$PROMO_SETTLE"
  settle
}
stop_greeter() {
  kill "$GREETER_PID" 2>/dev/null || true
  wait "$GREETER_PID" 2>/dev/null || true
  settle
}

# --- stills ---
stills() { # size
  DIR=$OUT/$1
  start_session "$1" ""
  # Workspace 1: the hero, fastfetch alone.
  term fastfetch 'clear; run fastfetch'
  width 2
  shot hero

  # Workspace 2: Helix on real code beside btop.
  focus_ws 1
  term helix 'exec hx crates/scoot-core/src/layout.rs:52'
  term btop 'exec btop'
  scoot msg action focus-column left >/dev/null
  shot duo

  # Workspace 3: lazygit, yazi and the history, a third each.
  focus_ws 2
  term lazygit 'exec lazygit'
  width 0
  term yazi 'exec yazi crates'
  width 0
  term git 'run git log --graph --oneline --decorate -n 7; run git diff --stat'
  width 0
  scoot msg action focus-column left >/dev/null
  shot trio

  # Over the Helix and btop workspace: the launcher mid-search.
  focus_ws 1
  scootlaunch >"$DIR/logs/launch.log" 2>&1 & LAUNCH_PID=$!; PIDS="$PIDS $LAUNCH_PID"
  pause "$PROMO_SETTLE"; settle
  scoot msg type "he" >/dev/null
  pause 0.5
  shot launcher
  kill "$LAUNCH_PID" 2>/dev/null || true
  wait "$LAUNCH_PID" 2>/dev/null || true
  settle

  # Notification cards over the same workspace.
  cards
  i=0; until [ "$(card_count)" -ge 3 ]; do
    i=$((i + 1)); [ $i -lt 100 ] || die "the cards never showed"; pause 0.1
  done
  pause 1
  shot notification
  scootnotify msg dismiss --all >/dev/null 2>&1 || true
  pause 1

  # The window switcher held open. scoot starts its UI on the first open;
  # the second open is the shot.
  scoot msg action switcher next >/dev/null
  pause "$PROMO_SETTLE"
  scoot msg action switcher cancel >/dev/null
  settle
  scoot msg action switcher next >/dev/null
  pause 1
  shot switcher
  scoot msg action switcher cancel >/dev/null
  settle

  # The login screen, over everything.
  if [ -n "$GREETER" ]; then
    start_greeter
    shot login
    stop_greeter
  fi

  # The lock screen, last: it stays locked until the session ends.
  scoot msg lock --wait >/dev/null || die "the session did not lock (see $DIR/logs/scoot.log)"
  pause "$PROMO_SETTLE"
  shot lock
  end_session
}

# --- clips ---
# Records the output from now until record_stop: grim pulls frames over
# ext-image-copy-capture back to back (uncompressed PPM, no cursor), and
# ffmpeg stamps each with the wall clock as it arrives, so the clip keeps
# real time however many frames the capture manages per second.
record_start() { # name
  CLIP=$1
  ( while :; do grim -t ppm - || exit 0; done ) 2>"$DIR/logs/rec-$CLIP.grim.log" |
    ffmpeg -loglevel error -y -use_wallclock_as_timestamps 1 -f image2pipe -c:v ppm -i - \
      -c:v libx264 -preset ultrafast -crf 8 -fps_mode passthrough "$RAW/$CLIP.mkv" \
      >"$DIR/logs/rec-$CLIP.log" 2>&1 &
  REC_PID=$!
  i=0; until [ -s "$RAW/$CLIP.mkv" ]; do
    i=$((i + 1)); [ $i -lt 100 ] || die "the recorder never started (see $DIR/logs/rec-$CLIP.log)"; pause 0.1
  done
  pause 0.6
}
record_stop() {
  pause 0.6
  # The capture loop ends when ffmpeg, its reader, goes.
  pkill -INT -x ffmpeg 2>/dev/null || true
  wait "$REC_PID" 2>/dev/null || true
  local raw=$RAW/$CLIP.mkv frames secs rate
  frames=$(ffprobe -v error -count_frames -select_streams v:0 -show_entries stream=nb_read_frames -of csv=p=0 "$raw")
  secs=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$raw")
  rate=$(echo "$frames $secs" | awk '{ printf "%.1f", $1 / $2 }')
  printf '%-15s %5s frames in %6.2f s: %5.1f captured frames/s\n' "$CLIP" "$frames" "$secs" "$rate" \
    >>"$DIR/capture.txt"
  if awk -v r="$rate" 'BEGIN { exit !(r < 50) }'; then
    echo "promo-shots: $CLIP caught only $rate frames/s; its slides will stutter (not promo quality)" |
      tee -a "$DIR/capture.txt" >&2
  fi
  # Constant 60 fps H.264 (a frame repeats where nothing changed), then a
  # looping GIF and WebP for places that take no video.
  ffmpeg -loglevel error -y -i "$raw" -vf "fps=60,format=yuv420p" -c:v libx264 -preset slow \
    -crf 16 -movflags +faststart "$DIR/$CLIP.mp4"
  ffmpeg -loglevel error -y -i "$DIR/$CLIP.mp4" -vf \
    "fps=25,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a" \
    -loop 0 "$DIR/$CLIP.gif"
  ffmpeg -loglevel error -y -i "$DIR/$CLIP.mp4" -vf "fps=25,scale=960:-1:flags=lanczos" \
    -c:v libwebp -q:v 70 -loop 0 "$DIR/$CLIP.webp"
  echo "promo-shots: $DIR/$CLIP.mp4"
}
vkey() { wtype "$@"; }

clips() {
  DIR=$OUT/clips RAW=$S/raw
  mkdir -p "$DIR" "$RAW"
  : >"$DIR/capture.txt"
  # The virtual keyboard holds Alt or Super across Tab taps: IPC `key`
  # presses and releases a whole combo at once, which would commit the
  # switcher at once. Everything else is IPC input.
  start_session "$PROMO_CLIP_SIZE" '
[virtual_input]
enabled = true
binds = true'
  # Workspace 1: four columns, more than fit, so focus scrolls the strip.
  term helix 'exec hx crates/scoot-core/src/layout.rs:52'
  term btop 'exec btop'
  term lazygit 'exec lazygit'
  term yazi 'exec yazi crates'
  # Workspace 2: fastfetch.
  focus_ws 1
  term fastfetch 'clear; run fastfetch'
  width 2
  focus_ws 0
  scoot msg action scroll-view-to-column 1 >/dev/null
  park_pointer
  settle

  # Columns: focus walks right across the strip, then a workspace switch
  # and back. Driven through the default binds over IPC.
  record_start columns
  for _ in 1 2 3; do scoot msg key super+l >/dev/null; pause 0.8; done
  scoot msg key super+h >/dev/null; pause 0.8
  scoot msg key super+ctrl+j >/dev/null; pause 1.4
  scoot msg key super+ctrl+k >/dev/null; pause 1
  record_stop

  # The switcher: hold the modifier, tap Tab three times, let go.
  for mod in Alt_L Super_L; do
    name=switcher-alt; [ "$mod" = Super_L ] && name=switcher-super
    record_start "$name"
    vkey -P "$mod" -s 200 -k Tab -s 700 -k Tab -s 700 -k Tab -s 900 -p "$mod"
    pause 1
    record_stop
  done

  # The launcher opening on a search, Escape, then a notification arriving.
  record_start launcher
  scootlaunch >"$DIR/logs/launch.log" 2>&1 & LAUNCH_PID=$!; PIDS="$PIDS $LAUNCH_PID"
  pause 1
  for ch in b t o p; do scoot msg type "$ch" >/dev/null; pause 0.18; done
  pause 1
  scoot msg key Escape >/dev/null
  wait "$LAUNCH_PID" 2>/dev/null || true
  pause 0.6
  notify lazygit "Pushed to origin/main" "3 commits, 12 files changed" 0
  pause 2.4
  record_stop
  scootnotify msg dismiss --all >/dev/null 2>&1 || true
  settle

  # Lock, type the password, unlock.
  if [ -n "$UNLOCK" ]; then
    record_start lock
    scoot msg key super+Escape >/dev/null
    i=0; until scoot msg locked 2>/dev/null | grep -q true; do i=$((i + 1)); [ $i -lt 100 ] || die "did not lock"; pause 0.1; done
    pause 1.6
    for ch in s c o o t; do scoot msg type "$ch" >/dev/null; pause 0.09; done
    pause 0.4
    scoot msg key Return >/dev/null
    i=0; until scoot msg locked 2>/dev/null | grep -q false; do
      i=$((i + 1)); [ $i -lt 100 ] || die "the test password did not unlock (see $DIR/logs/scoot.log)"; pause 0.1
    done
    pause 1.6
    record_stop
  else
    echo "promo-shots: no throwaway PAM service (no linux-pam or /etc/pam.d); skipping the unlock clip" >&2
  fi

  # Login: the login screen, the password typed (ReGreet's demo mode takes
  # `pass`), then the desktop.
  if [ -n "$GREETER" ]; then
    start_greeter
    record_start login
    pause 0.8
    scoot msg key Return >/dev/null
    pause 0.8
    for ch in p a s s; do scoot msg type "$ch" >/dev/null; pause 0.09; done
    pause 0.4
    scoot msg key Return >/dev/null
    pause 0.8
    stop_greeter
    pause 1.6
    record_stop
  fi
  end_session
}

case "$PROMO_MODE" in
  stills) for size in $PROMO_SIZES; do stills "$size"; done ;;
  clips) clips ;;
  all) for size in $PROMO_SIZES; do stills "$size"; done; clips ;;
esac
