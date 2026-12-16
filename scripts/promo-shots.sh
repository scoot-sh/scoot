#!/usr/bin/env bash
# Promo screenshots and clips: native scoot on one shipped look, running
# real apps (fastfetch, Helix, btop, yazi, lazygit, git) in foot, plus the
# bar, the launcher, notification cards, the window switcher and the lock
# screen (scootlock).
# How to run it and what each file shows: dev/promo-shots.md.
#
#   scripts/promo-shots.sh stills afterglow /tmp/promo
#   scripts/promo-shots.sh clips  afterglow /tmp/promo
#   scripts/promo-shots.sh all    afterglow /tmp/promo
#
# Every run writes a new set, OUT/LOOK/runs/STAMP, and moves OUT/LOOK/latest
# to it once the run succeeds; --replace then deletes the look's older sets,
# --only NAME[,NAME...] shoots just those, and --stitch OUT/LOOK re-makes
# the tour from the newest clips. SET below is that set.
#
# stills writes SET/SIZE/NAME.png (lossless) for SIZE in 4k (3840x2160
# at scale 2), 1080p (1920x1080) and ultrawide (3440x1440), NAME in hero,
# duo, trio, launcher, notification, switcher and lock.
# clips writes SET/clips/NAME.{mp4,gif,webp} at 1920x1080, NAME in
# opening, notification, columns, switcher-alt, switcher-super, launcher,
# lock; clips/tour.{mp4,webm}, the opening, notification, columns,
# switcher-super and lock clips joined into one silent video; and
# clips/capture.txt (how many fresh frames and hitches each clip caught).
# Each session's logs land in a logs/ dir beside its output.
#
# Environment:
#   BIN        directory holding scoot, scoot-look, scootbg, scootbar,
#              scootnotify, scootlaunch and scootlock (default: release/
#              under $CARGO_TARGET_DIR, else under target/ beside this
#              script, if all seven are there; debug/ otherwise)
#   SIZES      which sizes `stills` shoots, space-separated (default: all
#              three)
#   CLIP_SIZE  the size `clips` records at (default 1080p)
#   NIXPKGS    the nixpkgs the apps, fonts and tools (scripts/promo-packages)
#              come from (default: the rev flake.nix pins, as a shallow
#              git+https ref)
#   PROMO_APPS the same packages already built, as space-separated store
#              paths: nothing is fetched and nix is not needed. The NixOS VM
#              (nix/promo.nix) sets it
#   SETTLE     seconds to let a new window's app draw before waiting for the
#              screen to go quiet (default 2)
#   PROMO_COMMIT  the commit whose last eight commits the apps show
#              (default HEAD)
#
# Neutral by construction: the whole run happens inside fresh user, mount,
# UTS, PID and network namespaces. There the user is `scoot` (uid 0 mapped
# to the caller), the hostname `scoot`, HOME a scratch dir, /etc/passwd and
# /etc/group a fake, the system bus and nscd hidden, the only network a
# placeholder `eth0`, and the only processes the session's own. /etc/pam.d
# is a throwaway copy holding one `scootlock` service that accepts the
# password `scoot` (for the unlock clip); the real one is never touched.
# The git repo the apps show is a fresh copy of this checkout's last few
# commits, re-committed as `scoot <scoot@scoot>`. Before the session starts,
# the script re-runs itself from fixed paths (/tmp/scoot, /tmp/src,
# /tmp/out), so no command line holds the caller's home, checkout or
# scratch path, and every shot and clip first checks that none does. If the
# namespaces cannot be made, the script stops rather than shoot without them.
set -euo pipefail

die() { echo "promo-shots: $*" >&2; exit 1; }
usage="usage: promo-shots.sh [--replace] [--only NAME[,NAME...]] [--config FILE] [--bar FILE] stills|clips|all LOOK OUT
  (LOOK: a shipped look's name, or a path to a look directory)"
STILLS="hero duo trio launcher notification switcher lock"
CLIPS="opening notification columns switcher-alt switcher-super launcher lock tour"

# check_cmdlines NEEDLE...: fails, naming the process, if any command line
# under /proc holds one of the paths. A path that is one of the neutral
# roots, or a parent of one, is no leak and is skipped. So is the session's
# own home, /tmp/scoot/home/scoot, which holds the home of a caller who is
# really called scoot.
check_cmdlines() {
  local f cmd n roots=" /tmp/scoot/ /tmp/src/ /tmp/out/"
  for f in /proc/[0-9]*/cmdline; do
    cmd=$(tr '\0' ' ' 2>/dev/null <"$f") || continue
    cmd=${cmd//\/tmp\/scoot\/home\//}
    for n in "$@"; do
      n=${n%/}
      [ -n "$n" ] || continue
      case "$roots" in *" $n/"*) continue ;; esac
      case "$cmd" in
        *"$n"*)
          echo "promo-shots: pid ${f//[^0-9]/} shows '$n' in its command line: $cmd" >&2
          return 1 ;;
      esac
    done
  done
}

# check_request MODE ONLY: refuses a mode, an --only name or a SIZES or
# CLIP_SIZE value there is no such thing as. promo-nixos.sh asks it too,
# before it boots a VM.
check_request() {
  local known n s
  case "$1" in
    stills) known=$STILLS ;;
    clips) known=$CLIPS ;;
    all) known="$STILLS $CLIPS" ;;
    *) die "$usage" ;;
  esac
  for n in ${2//,/ }; do
    case " $known " in *" $n "*) ;; *) die "unknown name '$n' for $1 (one of: $known)" ;; esac
  done
  [ -z "$2" ] || [ -n "${2//,/}" ] || die "--only needs at least one name"
  for s in ${SIZES:-4k 1080p ultrawide} ${CLIP_SIZE:-1080p}; do
    case "$s" in 4k|1080p|ultrawide) ;; *) die "unknown size '$s' (4k, 1080p, ultrawide)" ;; esac
  done
}

# check_look_log LOG: stops if `scoot look apply` (its output is LOG) had no
# fc-match: the bar and the terminals then draw some other font.
check_look_log() {
  ! grep -F 'font files unchecked' "$1" >&2 || die "the look's fonts were not found"
}

# fastfetch_config LOOK OS_RELEASE: fastfetch's config for the hero. It shows
# only what the session is (compositor, look, terminal, font, shell,
# display). On NixOS (by that os-release file's ID) it also shows the distro,
# with fastfetch's own NixOS logo and OS line. On any other host the distro
# only describes the machine the script ran on, not scoot, so a scoot
# wordmark stands in for the logo. Kernel, CPU, memory and uptime stay out
# everywhere.
fastfetch_config() {
  local id logo os=""
  id=$(sed -n 's/^ID=//p' "$2" 2>/dev/null | tr -d "\"'") || true # none to read: not NixOS
  if [ "$id" = nixos ]; then
    logo='"type": "builtin", "source": "nixos"' os='"os", '
  else
    # shellcheck disable=SC2016 # $1 is fastfetch's first logo color
    logo='"type": "data",
    "source": "$1███████ ███████ ███████ ███████ ████████\n$1██      ██      ██   ██ ██   ██    ██\n$1███████ ██      ██   ██ ██   ██    ██\n$1     ██ ██      ██   ██ ██   ██    ██\n$1███████ ███████ ███████ ███████    ██",
    "color": { "1": "magenta" }'
  fi
  cat <<EOF
{
  "logo": {
    $logo,
    "padding": { "top": 1, "left": 1, "right": 4 }
  },
  "display": { "separator": "  " },
  "modules": [
    "title", "separator", $os"wm",
    { "type": "custom", "key": "Look", "format": "$1" },
    "terminal", "terminalfont", "shell", "display", "break", "colors"
  ]
}
EOF
}

# --- Sets: every run writes a fresh one. ---
# OUT/LOOK/runs/STAMP/ is one run's set (STAMP the UTC start time, with -2,
# -3... for a second run in the same second). A run writes into
# runs/.STAMP.partial and renames it only once everything succeeded, then
# points OUT/LOOK/latest at it; a failed run keeps its .partial (for the
# logs) and never moves latest. MARKER, in the look dir and in every set,
# is how --replace knows a directory is this script's to delete.
MARKER=.promo-shots
mark() { echo "made by scripts/promo-shots.sh; --replace deletes only sets that hold this file" >"$1/$MARKER"; }
# new_set LOOKDIR: makes the next set's .partial dir and prints its path.
new_set() {
  local look=$1 stamp id n=1
  # A runs link would point --replace at someone else's directories.
  [ ! -L "$look/runs" ] || { echo "promo-shots: $look/runs is a symlink; not using it" >&2; return 1; }
  mkdir -p "$look/runs"
  [ -f "$look/$MARKER" ] || mark "$look"
  stamp=$(date -u +%Y%m%dT%H%M%SZ); id=$stamp
  while [ -e "$look/runs/$id" ] || [ -e "$look/runs/.$id.partial" ]; do n=$((n + 1)); id=$stamp-$n; done
  mkdir "$look/runs/.$id.partial"
  mark "$look/runs/.$id.partial"
  echo "$look/runs/.$id.partial"
}
# finish_set PARTIAL: renames it to its stamp and points latest at it. The
# link is swapped by rename, so latest is never missing or half-made.
finish_set() {
  local partial=$1 look id
  look=$(dirname "$(dirname "$partial")")
  id=${partial##*/.}; id=${id%.partial}
  # Each step is checked: set -e does not reach into the $(...) callers
  # run this in, and a latest pointing at nothing must never be reported.
  [ -d "$partial" ] || { echo "promo-shots: $partial is gone (did another run --replace it?)" >&2; return 1; }
  mv "$partial" "$look/runs/$id" || return 1
  ln -sfn "runs/$id" "$look/.latest.new" || return 1
  mv -T "$look/.latest.new" "$look/latest" || return 1
  echo "$look/runs/$id"
}
# drop_other_sets SET: deletes every other set of its look, finished or
# partial, that holds the marker; anything else is left and named.
drop_other_sets() {
  local keep=$1 look d
  look=$(dirname "$(dirname "$keep")")
  [ ! -L "$look/runs" ] || { echo "promo-shots: $look/runs is a symlink; deleting nothing" >&2; return 1; }
  for d in "$look"/runs/* "$look"/runs/.*.partial; do
    [ -e "$d" ] && [ "$d" != "$keep" ] || continue
    if [ -f "$d/$MARKER" ]; then rm -rf "$d"
    else echo "promo-shots: left $d: it has no $MARKER, so this script did not make it" >&2; fi
  done
}

# The tour: the clips that tell the story, in order, joined end to end with
# hard cuts into one silent video. A clip that was not made (no lock clip
# without a throwaway PAM service) is left out and named.
TOUR_CLIPS="opening notification columns switcher-super lock"
# clip_dirs DIR: where tour clips come from, newest first. DIR is a clips
# dir, or a look dir (OUT/LOOK), whose finished sets are read newest first.
clip_dirs() {
  local r
  if [ -d "$1/runs" ]; then
    # Finished sets only: a .STAMP.partial is a failed run, or one still
    # writing. Byte order, so the stamps sort newest first in any locale.
    while IFS= read -r r; do
      case "$r" in .*) continue ;; esac
      [ -f "$1/runs/$r/$MARKER" ] && [ -d "$1/runs/$r/clips" ] && echo "$1/runs/$r/clips"
    done < <(find "$1/runs" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort -r)
  else
    echo "$1"
  fi
  return 0
}
# stitch_plan DIR...: for each tour clip, the newest copy in the DIRs (each
# a clips dir or a look dir, the first the newest).
stitch_plan() {
  local name d found=0 hit dirs=()
  for d in "$@"; do mapfile -t -O "${#dirs[@]}" dirs < <(clip_dirs "$d"); done
  for name in $TOUR_CLIPS; do
    hit=""
    for d in "${dirs[@]}"; do
      if [ -f "$d/$name.mp4" ]; then hit=$d/$name.mp4; break; fi
    done
    if [ -n "$hit" ]; then echo "$hit"; found=1
    else echo "promo-shots: no $name clip; the tour goes on without it" >&2; fi
  done
  [ "$found" = 1 ] || { echo "promo-shots: nothing to stitch in $*" >&2; return 1; }
}
# provenance FILE: the look, look and override hashes from a set's run.json
# (empty without one).
provenance() {
  [ -f "$1" ] || return 0
  sed -n 's/^ *"\(look\|look_sha256\|config_sha256\|bar_sha256\)": *\(.*[^,]\),\{0,1\}$/\1=\2/p' "$1" | tr '\n' ' '
}
# mixed_provenance CLIP...: warns when the clips come from sets made with a
# different look, config or bar, so the tour would not match itself.
mixed_provenance() {
  local f p first="" firstset="" set
  for f in "$@"; do
    set=$(dirname "$(dirname "$f")")
    p=$(provenance "$set/run.json")
    [ -n "$p" ] || continue
    if [ -z "$first" ]; then first=$p firstset=$set
    elif [ "$p" != "$first" ]; then
      echo "promo-shots: the tour mixes sets made with different looks or overrides (${firstset##*/} and ${set##*/}; see their run.json)" >&2
      return 0
    fi
  done
}
# stitch DEST DIR...: writes DEST/tour.mp4 (H.264) and DEST/tour.webm (VP9)
# from the plan, video only. Never overwrites an earlier tour.
stitch() {
  local dest=$1 plan=() n=0 inputs=() chain="" f ext; shift
  for ext in mp4 webm; do
    [ ! -e "$dest/tour.$ext" ] || { echo "promo-shots: $dest/tour.$ext exists; not overwriting it" >&2; return 1; }
  done
  mapfile -t plan < <(stitch_plan "$@") || return 1
  [ "${#plan[@]}" -gt 0 ] || return 1
  mixed_provenance "${plan[@]}"
  for f in "${plan[@]}"; do inputs+=(-i "$f"); chain="${chain}[$n:v]"; n=$((n + 1)); done
  chain="${chain}concat=n=$n:v=1:a=0,fps=60,format=yuv420p[v]"
  mkdir -p "$dest"
  ffmpeg -loglevel error -n "${inputs[@]}" -filter_complex "$chain" -map '[v]' -an \
    -c:v libx264 -preset slow -crf 16 -movflags +faststart "$dest/tour.mp4" || return 1
  ffmpeg -loglevel error -n -i "$dest/tour.mp4" -an -c:v libvpx-vp9 -crf 31 -b:v 0 -row-mt 1 \
    -deadline good -cpu-used 4 "$dest/tour.webm" || return 1
}
# merge_config USER SCALE EXTRA: scoot's config.toml for one session, the
# caller's --config (USER, /dev/null without one) with the keys the shots
# depend on set by the script: [output] scale, [layout] column_widths and
# default_column_width, and EXTRA (the clips' [virtual_input]). USER's own
# values for those, [[outputs]], [virtual_input] and [autostart] are
# dropped: no key is set twice, and the script starts the bar, wallpaper
# and notification daemon itself (an autostarted second bar would be up
# before the opening means it to be). Everything else passes through.
merge_config() {
  awk -v scale="$2" -v extra="$3" '
    function emit_output() { print "scale = " scale; out_done = 1 }
    function emit_layout() {
      print "column_widths = [0.3333, 0.5, 0.6667, 1.0]"
      print "default_column_width = 1"
      lay_done = 1
    }
    skip_array { if ($0 ~ /\]/) skip_array = 0; next }
    /^[ \t]*\[\[?[ \t]*[A-Za-z0-9_."-][A-Za-z0-9_. \t"-]*\]\]?[ \t]*(#.*)?$/ {
      h = $0; sub(/#.*/, "", h); gsub(/[ \t"]/, "", h)
      drop = (h == "[[outputs]]" || h ~ /^\[(virtual_input|autostart)(\.|\])/)
      table = h; gsub(/[][]/, "", table)
      if (drop) next
      print
      if (h == "[output]") emit_output()
      if (h == "[layout]") emit_layout()
      next
    }
    drop { next }
    /^[ \t]*[A-Za-z0-9_."-]+[ \t]*=/ {
      key = $0; sub(/^[ \t]*/, "", key); sub(/[ \t]*=.*/, "", key); gsub(/"/, "", key)
      full = (table == "" ? key : table "." key)
      if (full == "output.scale" || full == "layout.column_widths" ||
          full == "layout.default_column_width" || full ~ /^(virtual_input|autostart|outputs)(\.|$)/) {
        v = $0; sub(/^[^=]*=[ \t]*/, "", v)
        if (v ~ /^\[/ && v !~ /\]/) skip_array = 1
        next
      }
    }
    { print }
    END {
      if (!out_done) { print ""; print "[output]"; emit_output() }
      if (!lay_done) { print ""; print "[layout]"; emit_layout() }
      if (extra != "") print extra
    }' "$1"
}
# tree_sha DIR: one sha256 over every file's path and content under DIR.
tree_sha() {
  (cd "$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum) | sha256sum | cut -d' ' -f1
}
# look_name DIR: the `name` its look.toml gives, if it is a usable one.
look_name() {
  local name
  name=$(sed -n 's/^[ \t]*name[ \t]*=[ \t]*"\([^"]*\)".*/\1/p;T;q' "$1/look.toml")
  [[ "$name" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || return 1
  echo "$name"
}

# `promo-shots.sh --merge-config USER SCALE EXTRA` prints merge_config's
# result, for tests.
if [ "${1:-}" = --merge-config ]; then merge_config "${2:?}" "${3:?}" "${4:-}"; exit $?; fi
# `promo-shots.sh --fastfetch-config LOOK OS_RELEASE` prints
# fastfetch_config's result, for tests.
if [ "${1:-}" = --fastfetch-config ]; then fastfetch_config "${2:?}" "${3:?}"; exit $?; fi
# `promo-shots.sh --check-look-log LOG` runs that check, for tests.
if [ "${1:-}" = --check-look-log ]; then check_look_log "${2:?}"; exit $?; fi
# `promo-shots.sh --check-request MODE ONLY`: see check_request.
if [ "${1:-}" = --check-request ]; then check_request "${2:?}" "${3:-}"; exit 0; fi
# `promo-shots.sh --stitch-plan DIR` prints the tour's clips found in DIR.
# `--stitch DIR` joins them: into DIR itself for a clips dir, or, for a look
# dir (OUT/LOOK), into a new set from the newest copy of each clip.
case "${1:-}" in
  --stitch-plan) stitch_plan "${2:?usage: --stitch-plan DIR}"; exit $? ;;
  --stitch)
    dir=${2:?usage: --stitch DIR}
    if [ -d "$dir/runs" ]; then
      [ -f "$dir/$MARKER" ] || die "$dir has no $MARKER; promo-shots did not make it"
      partial=$(new_set "$dir") || die "could not start a set in $dir"
      stitch "$partial/clips" "$dir" || die "the tour stitch failed; $partial kept"
      # Provenance: the clips it took, relative to the look dir.
      { printf '{\n  "mode": "stitch",\n  "clips": ['
        sep=""
        while IFS= read -r c; do printf '%s\n    "%s"' "$sep" "${c#"$dir"/}"; sep=,; done < <(stitch_plan "$dir" 2>/dev/null)
        printf '\n  ],\n  "made": "%s"\n}\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
      } >"$partial/run.json"
      done=$(finish_set "$partial") || die "could not finish $partial; latest is unchanged"
      echo "promo-shots: $done/clips/tour.mp4"
    else
      stitch "$dir" "$dir"
    fi
    exit $? ;;
esac

# `promo-shots.sh --check-cmdlines [PATH...]` runs that check on this
# machine's process list (default: $HOME), for tests.
if [ "${1:-}" = --check-cmdlines ]; then
  shift
  [ $# -gt 0 ] || set -- "$HOME"
  check_cmdlines "$@"
  exit $?
fi

if [ -z "${PROMO_STAGE:-}" ]; then
  # --- Outer stage: resolve binaries and tools, then re-enter isolated. ---
  REPLACE="" ONLY="" CONFIG_FILE="" BAR_FILE=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --replace) REPLACE=1; shift ;;
      --only) ONLY=${2:?$usage}; shift 2 ;;
      --only=*) ONLY=${1#--only=}; shift ;;
      --config) CONFIG_FILE=${2:?$usage}; shift 2 ;;
      --config=*) CONFIG_FILE=${1#--config=}; shift ;;
      --bar) BAR_FILE=${2:?$usage}; shift 2 ;;
      --bar=*) BAR_FILE=${1#--bar=}; shift ;;
      --*) die "unknown option '$1'; $usage" ;;
      *) break ;;
    esac
  done
  MODE=${1:?$usage} LOOK=${2:?$usage} OUT=${3:?$usage}
  check_request "$MODE" "$ONLY"
  REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
  BINARIES="scoot scoot-look scootbg scootbar scootnotify scootlaunch scootlock"
  have_all() { for b in $BINARIES; do [ -x "$1/$b" ] || return 1; done; }
  # Release builds if they are all there: a debug scootlock takes about
  # 0.4 s to draw its first frame, which the lock clip shows as black.
  if [ -z "${BIN:-}" ]; then
    target=${CARGO_TARGET_DIR:-$REPO/target}
    if have_all "$target/release"; then
      BIN=$target/release
      # A stale release set would win over a fresh debug build unnoticed.
      for b in $BINARIES; do
        if [ "$target/debug/$b" -nt "$BIN/$b" ]; then
          echo "promo-shots: the debug $b is newer than the release one; the run uses release (rebuild with --release, or set BIN)" >&2
          break
        fi
      done
    else BIN=$target/debug; fi
  fi
  for b in $BINARIES; do
    [ -x "$BIN/$b" ] || die "$BIN/$b missing (build with: cargo build --release -p scoot -p scoot-look -p scootbg -p scootbar -p scootnotify -p scootlaunch -p scootlock)"
  done
  BIN=$(cd "$BIN" && pwd)
  echo "promo-shots: binaries from $BIN"
  case "$BIN" in */debug) echo "promo-shots: debug builds draw slowly (the lock clip shows black while scootlock draws); build with --release for promo use" >&2 ;; esac
  # LOOK is a shipped look's name, or (holding a /) a look directory
  # anywhere, copied in under its own name so it shadows a shipped one.
  LOOK_SRC=""
  case "$LOOK" in
    */* | . | ..)
      [ -f "$LOOK/look.toml" ] || die "no look.toml in $LOOK"
      LOOK_SRC=$(cd "$LOOK" && pwd)
      LOOK=$(look_name "$LOOK_SRC") || die "$LOOK_SRC/look.toml needs name = \"...\" (letters, digits, '.', '_', '-')" ;;
    *) [ -f "$REPO/looks/$LOOK/look.toml" ] ||
      die "no shipped look named '$LOOK' in $REPO/looks (give a path, such as ./$LOOK, for your own)" ;;
  esac
  for f in "$CONFIG_FILE" "$BAR_FILE"; do
    [ -z "$f" ] || { [ -f "$f" ] && [ -r "$f" ]; } || die "$f is not a readable file"
  done
  abspath() { [ -z "$1" ] || echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
  CONFIG_FILE=$(abspath "$CONFIG_FILE") BAR_FILE=$(abspath "$BAR_FILE")
  # Each run writes a new set beside the old ones (see new_set); a look dir
  # that holds anything this script did not make is never written into.
  LOOKDIR=$OUT/$LOOK
  # (A glob, not ls: the check must not depend on what is on PATH.)
  entries=()
  if [ -d "$LOOKDIR" ]; then shopt -s nullglob dotglob; entries=("$LOOKDIR"/*); shopt -u nullglob dotglob; fi
  if { [ -e "$LOOKDIR" ] && [ ! -d "$LOOKDIR" ]; } || { [ ! -f "$LOOKDIR/$MARKER" ] && [ ${#entries[@]} -gt 0 ]; }; then
    die "$LOOKDIR holds files promo-shots did not make (no $MARKER)${REPLACE:+, so --replace will not delete them}; pick another OUT"
  fi
  # The commit the apps show: HEAD, or PROMO_COMMIT to pin it.
  COMMIT=""
  if [ -n "${PROMO_COMMIT:-}" ]; then
    git=git
    for path in ${PROMO_APPS:-}; do [ ! -x "$path/bin/git" ] || git=$path/bin/git; done
    command -v "$git" >/dev/null 2>&1 || die "PROMO_COMMIT needs git on PATH"
    COMMIT=$("$git" -C "$REPO" rev-parse --verify --quiet "$PROMO_COMMIT^{commit}") ||
      die "PROMO_COMMIT '$PROMO_COMMIT' is not a commit in $REPO"
  fi
  if [ -n "${PROMO_APPS:-}" ]; then
    for path in $PROMO_APPS; do [ -d "$path" ] || die "PROMO_APPS names $path, which is not a directory"; done
    STORE=$PROMO_APPS
  else
    command -v nix >/dev/null 2>&1 || die "needs nix on PATH (the apps come from the pinned nixpkgs)"
    REV=$(sed -n 's|^ *inputs\.nixpkgs\.url = "github:NixOS/nixpkgs/\([0-9a-f]*\)";|\1|p' "$REPO/flake.nix")
    [ -n "$REV" ] || die "could not read the nixpkgs rev from flake.nix"
    NIXPKGS=${NIXPKGS:-"git+https://github.com/NixOS/nixpkgs?rev=$REV&shallow=1"}
    args=()
    while IFS= read -r p; do
      case "$p" in "" | "#"*) ;; *) args+=("$NIXPKGS#$p") ;; esac
    done <"$REPO/scripts/promo-packages"
    echo "promo-shots: fetching apps, fonts and tools from $NIXPKGS"
    STORE=$(nix build --no-link --print-out-paths "${args[@]}") || die "nix build of the apps failed"
  fi
  TOOLS="" FONTS="" DATA="" PAM=""
  for path in $STORE; do
    [ -d "$path/bin" ] && TOOLS="$TOOLS:$path/bin"
    [ -d "$path/share/fonts" ] && FONTS="$FONTS:$path/share/fonts"
    # The launcher's entries, and the fonts again: scoot's own clients look
    # for the look's font under XDG_DATA_DIRS, not through fontconfig.
    if [ -d "$path/share/applications" ] || [ -d "$path/share/fonts" ]; then DATA="$DATA:$path/share"; fi
    [ -f "$path/lib/security/pam_exec.so" ] && PAM=$path/lib/security
  done
  mkdir -p "$LOOKDIR"
  LOOKDIR=$(cd "$LOOKDIR" && pwd)
  SET=$(new_set "$LOOKDIR") || die "could not start a set in $LOOKDIR"
  SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/scoot-promo-XXXXXX")
  chmod 700 "$SCRATCH"
  trap 'rm -rf "$SCRATCH"' EXIT
  # The overrides go in by copy, so inside they sit at a fixed path and
  # nothing there names where they came from.
  OV=$SCRATCH/scoot/overrides
  mkdir -p "$OV"
  if [ -n "$LOOK_SRC" ]; then
    mkdir -p "$OV/look"; cp -RL "$LOOK_SRC" "$OV/look/$LOOK" || die "could not copy the look in $LOOK_SRC"
  fi
  [ -z "$CONFIG_FILE" ] || cp "$CONFIG_FILE" "$OV/config.toml" || die "could not copy $CONFIG_FILE"
  [ -z "$BAR_FILE" ] || cp "$BAR_FILE" "$OV/bar.toml" || die "could not copy $BAR_FILE"
  case "$BIN" in */release) BIN_KIND=release ;; */debug) BIN_KIND=debug ;; *) BIN_KIND=other ;; esac
  export PROMO_STAGE=inner PROMO_MODE=$MODE PROMO_LOOK=$LOOK PROMO_OUT=$SET PROMO_REPO=$REPO
  export PROMO_ONLY=${ONLY:+,$ONLY,} PROMO_COMMIT_SHA=$COMMIT PROMO_BIN_KIND=$BIN_KIND
  export PROMO_REAL_LOOK=$LOOK_SRC PROMO_REAL_CONFIG=$CONFIG_FILE PROMO_REAL_BAR=$BAR_FILE
  export PROMO_BIN=$BIN PROMO_TOOLS=${TOOLS#:} PROMO_FONTS=${FONTS#:} PROMO_DATA=${DATA#:}
  export PROMO_PAM=$PAM PROMO_SCRATCH=$SCRATCH PROMO_SIZES=${SIZES:-4k 1080p ultrawide}
  export PROMO_CLIP_SIZE=${CLIP_SIZE:-1080p} PROMO_SETTLE=${SETTLE:-2} PROMO_CALLER_HOME=${HOME:-}
  rc=0
  PATH="$PROMO_TOOLS:$PATH" unshare --user --map-root-user --mount --uts --pid --net --fork \
    --mount-proc --kill-child bash "${BASH_SOURCE[0]}" || rc=$?
  [ $rc -eq 0 ] || die "the isolated run failed (rc=$rc); latest is unchanged; logs in $SET"
  # The tour, from this set's clips and, for any it did not re-record, the
  # newest earlier ones.
  if [ "$MODE" != stills ] && { [ -z "$ONLY" ] || [[ ",$ONLY," == *,tour,* ]]; }; then
    PATH="$PROMO_TOOLS:$PATH" stitch "$SET/clips" "$SET/clips" "$LOOKDIR" ||
      die "the tour stitch failed; latest is unchanged; logs in $SET"
  fi
  DONE=$(finish_set "$SET") || die "could not finish $SET; latest is unchanged"
  [ -z "$REPLACE" ] || drop_other_sets "$DONE" || die "--replace deleted nothing; the new set is $DONE"
  echo "promo-shots: done: $DONE (and $LOOKDIR/latest)"
  exit 0
fi

# --- Inner stage, first pass: inside the namespaces, give everything a
# fixed neutral path, then re-run from there. /tmp becomes the scratch dir:
# /tmp/scoot the session (the binaries in /tmp/scoot/bin), /tmp/src the
# checkout, /tmp/out the output. The exec replaces this process's command
# line (which holds the caller's path to the script) before anything starts.
if [ "$PROMO_STAGE" = inner ]; then
  mkdir -p "$PROMO_SCRATCH/scoot/bin" "$PROMO_SCRATCH/scoot/tmp" "$PROMO_SCRATCH/src" "$PROMO_SCRATCH/out"
  mount --bind "$PROMO_BIN" "$PROMO_SCRATCH/scoot/bin"
  mount --bind "$PROMO_REPO" "$PROMO_SCRATCH/src"
  mount --bind "$PROMO_OUT" "$PROMO_SCRATCH/out"
  mount --rbind "$PROMO_SCRATCH" /tmp
  export PROMO_REAL_OUT=$PROMO_OUT PROMO_REAL_REPO=$PROMO_REPO PROMO_REAL_SCRATCH=$PROMO_SCRATCH \
    PROMO_REAL_BIN=$PROMO_BIN
  export PROMO_STAGE=session PROMO_OUT=/tmp/out PROMO_REPO=/tmp/src PROMO_SCRATCH=/tmp/scoot \
    PROMO_BIN=/tmp/scoot/bin TMPDIR=/tmp/scoot/tmp
  cd /
  exec bash /tmp/src/scripts/promo-shots.sh
fi
[ "$PROMO_STAGE" = session ] || die "unknown stage '$PROMO_STAGE'"

# --- Inner stage, second pass: the session. ---
LOOK=$PROMO_LOOK OUT=$PROMO_OUT REPO=$PROMO_REPO S=$PROMO_SCRATCH
# --only: whether a still or clip is one to keep this run (all, without it).
wanted() { [ -z "$PROMO_ONLY" ] || [[ "$PROMO_ONLY" == *",$1,"* ]]; }
any_wanted() { local n; for n in "$@"; do wanted "$n" && return 0; done; return 1; }
# Messages name the caller's output path, not the one in here.
show() { printf '%s' "${1//\/tmp\/out/$PROMO_REAL_OUT}"; }
die() { echo "promo-shots: $(show "$*")" >&2; exit 1; }
note() { echo "promo-shots: $(show "$*")"; }
# Refuses a shot or clip while any command line names a caller path.
no_leaks() {
  check_cmdlines "$PROMO_CALLER_HOME" "$PROMO_REAL_REPO" "$PROMO_REAL_SCRATCH" "$PROMO_REAL_OUT" "$PROMO_REAL_BIN" \
    "$PROMO_REAL_LOOK" "$PROMO_REAL_CONFIG" "$PROMO_REAL_BAR" ||
    die "a caller path would show in the process list; refusing to shoot"
}
mkdir -p "$OUT"
export PATH="$S/bin:$PROMO_TOOLS:/usr/bin:/bin"

# A sleep that is not a process, so btop's list holds only the session.
mkfifo "$S/never"
exec 9<>"$S/never"
pause() { read -r -t "$1" -u 9 || true; }

# Identity: user and group `scoot` for uid 0, host `scoot`, files-only NSS.
# (Not through /proc/sys, which only lets the real root write it.)
hostname scoot
printf 'scoot:x:0:0:scoot:%s:/bin/sh\nnobody:x:65534:65534:nobody:/:/bin/false\n' "$S/home" >"$S/passwd"
printf 'scoot:x:0:\nnogroup:x:65534:\n' >"$S/group"
printf 'passwd: files\ngroup: files\nhosts: files\n' >"$S/nsswitch.conf"
mount --bind "$S/passwd" /etc/passwd
mount --bind "$S/group" /etc/group
mount --bind "$S/nsswitch.conf" /etc/nsswitch.conf
# The system bus (Bluetooth device names, the network daemon) and nscd's
# cache of the real accounts: hidden behind empty mounts.
for d in /run/dbus /var/run/dbus /run/nscd /var/run/nscd; do
  if [ -d "$d" ] && [ ! -L "$d" ]; then mount -t tmpfs none "$d"; fi
done
[ "$(id -un)" = scoot ] && [ "$(uname -n)" = scoot ] || die "the neutral identity did not take"

# PAM: a throwaway /etc/pam.d with one service, `scootlock`, that accepts
# the password `scoot`. Only this namespace sees it.
UNLOCK=""
if [ -n "$PROMO_PAM" ] && [ -d /etc/pam.d ]; then
  mkdir -p "$S/pam.d"
  # shellcheck disable=SC2016 # the $(...) belongs to the written script
  # With its own PATH: pam_exec passes none, and NixOS's sh then finds no tools.
  printf '#!/bin/sh\nPATH="%s"\n[ "$(head -c 64 | tr -d "\\000\\n")" = scoot ]\n' "$PROMO_TOOLS" >"$S/pam-check"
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
# A sysfs of this network namespace, so nothing reads the host's
# interfaces or their traffic counters.
mount -t sysfs none /sys 2>/dev/null ||
  echo "promo-shots: could not mount a fresh /sys; the host's network counters stay readable" >&2

# Home: everything a session reads lives under the scratch dir.
export HOME=$S/home USER=scoot LOGNAME=scoot
export XDG_CONFIG_HOME=$HOME/.config XDG_DATA_HOME=$HOME/.local/share
export XDG_STATE_HOME=$HOME/.local/state XDG_CACHE_HOME=$HOME/.cache
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
export SCOOT_LOOKS_DIR=$REPO/looks
# The overrides the outer stage copied in: a look directory (which shadows
# a shipped look of the same name), --config and --bar.
OV=$S/overrides
if [ -d "$OV/look/$LOOK" ]; then
  mkdir -p "$XDG_DATA_HOME/scoot/user-looks"
  cp -R "$OV/look/$LOOK" "$XDG_DATA_HOME/scoot/user-looks/$LOOK"
fi
if [ -f "$OV/bar.toml" ]; then
  mkdir -p "$XDG_CONFIG_HOME/scoot"
  cp "$OV/bar.toml" "$XDG_CONFIG_HOME/scoot/bar.toml"
  check=$(scootbar daemon --check 2>&1) || die "scootbar refuses the --bar file: $check"
fi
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
git -C "$WORK" fetch -q --depth=8 "file://$REPO" "${PROMO_COMMIT_SHA:-HEAD}"
source_commit=$(git -C "$WORK" rev-parse FETCH_HEAD)

# Provenance: run.json records what this set was made from. Hashes stand
# for the overrides, so it names no caller path.
sha_or_null() { if [ -f "$1" ]; then sha256sum "$1" | cut -d' ' -f1; fi; }
if [ -d "$OV/look/$LOOK" ]; then look_source=path look_dir=$OV/look/$LOOK
else look_source=shipped look_dir=$REPO/looks/$LOOK; fi
only=${PROMO_ONLY#,}; only=${only%,}
dirty=false; [ -z "$(git -C "$REPO" status --porcelain 2>/dev/null)" ] || dirty=true
jq -n --arg look "$LOOK" --arg look_source "$look_source" --arg look_sha256 "$(tree_sha "$look_dir")" \
  --arg config_sha256 "$(sha_or_null "$OV/config.toml")" --arg bar_sha256 "$(sha_or_null "$OV/bar.toml")" \
  --arg commit "$source_commit" --argjson pinned "$([ -n "$PROMO_COMMIT_SHA" ] && echo true || echo false)" \
  --argjson uncommitted "$dirty" --arg mode "$PROMO_MODE" --arg only "$only" \
  --arg sizes "$PROMO_SIZES" --arg clip_size "$PROMO_CLIP_SIZE" --arg binaries "$PROMO_BIN_KIND" \
  --arg started "$(date -u +%Y-%m-%dT%H:%M:%SZ)" '{
    look: $look, look_source: $look_source, look_sha256: $look_sha256,
    config_sha256: ($config_sha256 | if . == "" then null else . end),
    bar_sha256: ($bar_sha256 | if . == "" then null else . end),
    commit: $commit, commit_pinned: $pinned, checkout_had_uncommitted_changes: $uncommitted,
    mode: $mode, only: ($only | if . == "" then [] else split(",") end),
    sizes: ($sizes | split(" ")), clip_size: $clip_size, binaries: $binaries, started: $started
  }' >"$OUT/run.json"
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
authors=$(git -C "$WORK" log --format='%an <%ae>' | sort -u)
if grep -qv '^scoot <scoot@scoot>$' <<<"$authors"; then
  die "the copied repo still carries another identity"
fi

# App configs: colors from the look's own app leaves where it has them
# (Helix, btop), the terminal palette everywhere else.
mkdir -p "$XDG_CONFIG_HOME/helix/themes" "$XDG_CONFIG_HOME/btop/themes" \
  "$XDG_CONFIG_HOME/lazygit" "$XDG_CONFIG_HOME/fastfetch"
printf 'theme = "scoot-look"\n\n[editor]\ntrue-color = true\ncursorline = true\nbufferline = "always"\n\n[editor.indent-guides]\nrender = true\n' \
  >"$XDG_CONFIG_HOME/helix/config.toml"
# btop: the process list only. Its cpu, memory and network boxes describe
# the host (CPU model, RAM, uptime, load, container), not scoot.
cat >"$XDG_CONFIG_HOME/btop/btop.conf" <<EOF
color_theme = "$XDG_CONFIG_HOME/btop/themes/scoot-look.theme"
theme_background = False
truecolor = True
rounded_corners = True
update_ms = 2000
shown_boxes = "proc"
proc_sorting = "memory"
show_uptime = False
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
fastfetch_config "$LOOK" /etc/os-release >"$XDG_CONFIG_HOME/fastfetch/config.jsonc"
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
  wanted "$1" || return 0
  park_pointer
  settle
  no_leaks
  scoot msg screenshot --no-cursor --out "$DIR/$1.png" >/dev/null
  note "$DIR/$1.png"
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
  start_compositor "$1" "$2"
  start_shell
}
# The first half: the bus, the look and scoot itself, before the wallpaper
# and the bar are on screen.
start_compositor() { # size, extra config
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
  # With --config, the caller's file with those keys set by the script.
  user=/dev/null; [ ! -f "$OV/config.toml" ] || user=$OV/config.toml
  merge_config "$user" "$SCALE" "$2" >"$XDG_CONFIG_HOME/scoot/config.toml"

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
  check_look_log "$DIR/logs/look.log"
  scoot --headless --width "$W" --height "$H" --socket "$SCOOT_SOCKET" >"$DIR/logs/scoot.log" 2>&1 &
  SCOOT_PID=$!
  i=0; until scoot msg outputs >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 150 ] || die "scoot did not start (see $DIR/logs/scoot.log)"; pause 0.1; done
  # scoot runs on defaults rather than refuse a config it cannot parse; a
  # shot on defaults would not be the one asked for.
  if grep -q 'could not parse config file' "$DIR/logs/scoot.log"; then
    die "scoot could not parse the config (with --config, check that file); see $DIR/logs/scoot.log"
  fi
  WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' "$DIR/logs/scoot.log" | head -1)
  [ -n "$WAYLAND_DISPLAY" ] || die "no Wayland socket in the log"
  export WAYLAND_DISPLAY
  if [ -d "$RT/scoot-look-$WAYLAND_DISPLAY" ]; then export SCOOT_LOOK_STATE=$RT/scoot-look-$WAYLAND_DISPLAY; fi
  # Helix and btop follow the look's leaves, as `scoot look apply` tells a
  # user to wire them.
  for leaf in helix/themes/scoot-look.toml:helix.toml btop/themes/scoot-look.theme:btop.theme; do
    src=$SCOOT_LOOK_STATE/look/apps/${leaf#*:}
    if [ -f "$src" ]; then ln -sf "$src" "$XDG_CONFIG_HOME/${leaf%%:*}"
    else echo "promo-shots: the look has no apps/${leaf#*:}; that app keeps its own colors" >&2; fi
  done
}
# The second half: the look's wallpaper on screen, then the bar and the
# notification daemon.
start_shell() {
  i=0; until [[ $(scootbg query 2>/dev/null) == *'"shows":{"image"'* ]]; do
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

# --- stills ---
stills() { # size
  DIR=$OUT/$1
  start_session "$1" ""
  # Workspace 1: the hero, fastfetch alone.
  term fastfetch 'run fastfetch'
  width 2
  shot hero

  # Workspace 2: Helix on real code beside btop.
  focus_ws 1
  term helix 'exec hx crates/scoot-core/src/layout.rs:52'
  term btop 'exec btop'
  scoot msg action focus-column left >/dev/null
  shot duo

  # Workspace 3: lazygit (a third), yazi (a half) and the history (a
  # third), wider together than the screen, so the history runs off the
  # right edge: the strip goes on past the output.
  focus_ws 2
  term lazygit 'exec lazygit'
  width 0
  term yazi 'exec yazi crates'
  width 1
  term git 'run git log --graph --oneline --decorate -n 7; run git diff --stat'
  width 0
  # Back to lazygit, which scrolls the view to the strip's start, then yazi,
  # which already fits, so the view stays.
  scoot msg action focus-column left >/dev/null
  scoot msg action focus-column left >/dev/null
  settle
  scoot msg action focus-column right >/dev/null
  settle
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

  # The lock screen, last: it stays locked until the session ends.
  scoot msg lock --wait >/dev/null || die "the session did not lock (see $DIR/logs/scoot.log)"
  pause "$PROMO_SETTLE"
  shot lock
  end_session
}

# --- clips ---
# Records the output from now until record_stop. `scoot record` holds one
# ext-image-copy-capture session for the whole clip and writes a constant
# 60 fps PPM stream timed by the compositor's own frame stamps, so the clip
# plays at the speed it happened whatever the capture costs; a frame it
# could not get in time repeats the one before and counts as a hitch.
# ffmpeg encodes the stream losslessly enough to cut later. The raw file
# starts when the recorder did (REC_T0), so record_stop can cut the clip
# to the action: from just before record_start returned to just after
# record_stop was called.
record_start() { # name
  CLIP=$1 SKIP=""
  # Under --only the actions still run (later clips start from their end
  # state); only the recording is skipped.
  wanted "$CLIP" || { SKIP=1; return 0; }
  no_leaks
  rm -f "$RAW/$CLIP.ppm" && mkfifo "$RAW/$CLIP.ppm"
  ffmpeg -loglevel error -y -f image2pipe -framerate 60 -c:v ppm -i "$RAW/$CLIP.ppm" \
    -c:v libx264 -preset ultrafast -crf 8 "$RAW/$CLIP.mkv" >"$DIR/logs/rec-$CLIP.log" 2>&1 &
  ENC_PID=$!
  REC_T0=$(date +%s.%N)
  scoot record >"$RAW/$CLIP.ppm" 2>"$DIR/logs/rec-$CLIP.stats" &
  REC_PID=$!
  i=0; until [ -s "$RAW/$CLIP.mkv" ]; do
    i=$((i + 1)); [ $i -lt 100 ] || die "the recorder never started (see $DIR/logs/rec-$CLIP.log)"; pause 0.1
  done
  pause 0.5
  ACT_START=$(date +%s.%N)
}
record_stop() {
  [ -z "$SKIP" ] || return 0
  local act_end
  act_end=$(date +%s.%N)
  # Again at the end: the apps a clip starts on camera (the opening's, the
  # launcher) were not running when record_start checked.
  no_leaks
  pause 0.6
  # SIGINT ends the recorder cleanly; ffmpeg then reads to the end and stops.
  kill -INT "$REC_PID" 2>/dev/null || true
  wait "$REC_PID" 2>/dev/null || true
  wait "$ENC_PID" 2>/dev/null || true
  rm -f "$RAW/$CLIP.ppm"
  local raw=$RAW/$CLIP.mkv stats frames fresh hitches secs rate from to
  # "scoot record: wrote N frames of WxH at 60 fps: F fresh, R repeated, H hitches"
  stats=$(grep '^scoot record: wrote' "$DIR/logs/rec-$CLIP.stats" | tail -n 1)
  [ -n "$stats" ] || die "the recorder wrote no summary (see $DIR/logs/rec-$CLIP.stats)"
  frames=$(echo "$stats" | sed -n 's/.*wrote \([0-9]*\) frames.*/\1/p')
  fresh=$(echo "$stats" | sed -n 's/.*: \([0-9]*\) fresh.*/\1/p')
  hitches=$(echo "$stats" | sed -n 's/.* \([0-9]*\) hitches.*/\1/p')
  secs=$(awk -v f="$frames" 'BEGIN { printf "%.2f", f / 60 }')
  rate=$(awk -v f="$fresh" -v s="$secs" 'BEGIN { printf "%.1f", (s > 0 ? f / s : 0) }')
  printf '%-15s %5s frames in %6.2f s: %5s fresh (%4.1f/s), %3s hitches\n' \
    "$CLIP" "$frames" "$secs" "$fresh" "$rate" "$hitches" >>"$DIR/capture.txt"
  # A hitch is a frame one to three slots late on a moving screen: past
  # a few, the motion visibly stutters.
  if [ "$hitches" -gt 3 ]; then
    echo "promo-shots: $CLIP had $hitches hitches; its motion stutters (not promo quality)" |
      tee -a "$DIR/capture.txt" >&2
  fi
  # The action, 0.3 s before it and 0.5 s after: offsets from when the
  # recorder started.
  from=$(awk -v a="$ACT_START" -v t="$REC_T0" 'BEGIN { f = a - 0.3 - t; printf "%.3f", f < 0 ? 0 : f }')
  to=$(awk -v e="$act_end" -v t="$REC_T0" 'BEGIN { printf "%.3f", e + 0.5 - t }')
  # Constant 60 fps H.264, then a looping GIF and WebP for places that
  # take no video.
  ffmpeg -loglevel error -y -ss "$from" -to "$to" -i "$raw" -vf "fps=60,format=yuv420p" -c:v libx264 -preset slow \
    -crf 16 -movflags +faststart "$DIR/$CLIP.mp4"
  ffmpeg -loglevel error -y -i "$DIR/$CLIP.mp4" -vf \
    "fps=25,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a" \
    -loop 0 "$DIR/$CLIP.gif"
  ffmpeg -loglevel error -y -i "$DIR/$CLIP.mp4" -vf "fps=25,scale=960:-1:flags=lanczos" \
    -c:v libwebp -q:v 70 -loop 0 "$DIR/$CLIP.webp"
  note "$DIR/$CLIP.mp4"
}
vkey() { wtype "$@"; }
# Opens a terminal as term does, for the opening clip: on camera there is
# no waiting for the screen to go quiet, only until the window is mapped,
# then a beat for its open animation and its app's first frame.
open_window() { # app id, command line
  scoot msg action spawn env PROMO_RUN="$2" foot --app-id "$1" --working-directory "$WORK" \
    bash --noprofile --rcfile "$S/bashrc" -i >/dev/null
  i=0
  until [ -n "$(window_id "^$1\$")" ]; do
    i=$((i + 1)); [ $i -lt 300 ] || die "window $1 never appeared"; pause 0.05
  done
  pause 1.1
}

clips() {
  DIR=$OUT/clips RAW=$S/raw
  mkdir -p "$DIR" "$RAW"
  : >"$DIR/capture.txt"
  # The virtual keyboard holds Alt or Super across Tab taps: IPC `key`
  # presses and releases a whole combo at once, which would commit the
  # switcher at once. Everything else is IPC input.
  start_compositor "$PROMO_CLIP_SIZE" '
[virtual_input]
enabled = true
binds = true'
  park_pointer

  # The opening: the session coming up on camera. It opens on the wallpaper
  # alone, the bar arrives, then workspace 1's four columns open one at a
  # time with scoot's open animation, more than fit, so the strip scrolls.
  record_start opening
  start_shell
  pause 0.5
  open_window helix 'exec hx crates/scoot-core/src/layout.rs:52'
  open_window btop 'exec btop'
  open_window lazygit 'exec lazygit'
  open_window yazi 'exec yazi crates'
  scoot msg action set-column-width 2 >/dev/null
  pause 0.8
  record_stop

  # Workspace 2: fastfetch.
  focus_ws 1
  term fastfetch 'run fastfetch'
  width 2
  focus_ws 0
  scoot msg action scroll-view-to-column 0 >/dev/null
  park_pointer
  settle

  # A notification: the card slides in, is dismissed, then the notification
  # centre opens under the bell with it in the history, and closes.
  record_start notification
  notify foot "Build finished" "cargo build -p scoot in 41.2 s" 0
  pause 2.2
  scootnotify msg dismiss --all >/dev/null 2>&1 || true
  pause 0.8
  scootnotify msg center open >/dev/null 2>&1 || note "the notification centre did not open"
  pause 1.8
  scootnotify msg center toggle >/dev/null 2>&1 || true
  pause 0.6
  record_stop
  settle

  # Columns: focus walks right to the end of the strip, so the off-screen
  # columns slide in and the first ones leave on the left, then back to the
  # start, then a workspace switch and back. Driven through the default
  # binds over IPC.
  record_start columns
  for _ in 1 2 3; do scoot msg key super+l >/dev/null; pause 0.55; done
  for _ in 1 2 3; do scoot msg key super+h >/dev/null; pause 0.55; done
  scoot msg key super+ctrl+j >/dev/null; pause 0.9
  scoot msg key super+ctrl+k >/dev/null; pause 0.6
  record_stop

  # The switcher: hold the modifier, tap Tab three times, let go.
  for mod in Alt_L Super_L; do
    name=switcher-alt; [ "$mod" = Super_L ] && name=switcher-super
    record_start "$name"
    vkey -P "$mod" -s 200 -k Tab -s 600 -k Tab -s 600 -k Tab -s 700 -p "$mod"
    pause 0.5
    record_stop
  done

  # The launcher opening on a search, then Escape.
  record_start launcher
  scootlaunch >"$DIR/logs/launch.log" 2>&1 & LAUNCH_PID=$!; PIDS="$PIDS $LAUNCH_PID"
  pause 0.6
  for ch in b t o p; do scoot msg type "$ch" >/dev/null; pause 0.15; done
  pause 0.7
  scoot msg key Escape >/dev/null
  wait "$LAUNCH_PID" 2>/dev/null || true
  pause 0.4
  record_stop
  settle

  # Lock, type the password, unlock.
  if [ -n "$UNLOCK" ]; then
    record_start lock
    scoot msg key super+Escape >/dev/null
    i=0; until [[ $(scoot msg locked 2>/dev/null) == *true* ]]; do i=$((i + 1)); [ $i -lt 100 ] || die "did not lock"; pause 0.1; done
    pause 1.2
    for ch in s c o o t; do scoot msg type "$ch" >/dev/null; pause 0.09; done
    pause 0.3
    scoot msg key Return >/dev/null
    i=0; until [[ $(scoot msg locked 2>/dev/null) == *false* ]]; do
      i=$((i + 1)); [ $i -lt 100 ] || die "the test password did not unlock (see $DIR/logs/scoot.log)"; pause 0.1
    done
    pause 1.2
    record_stop
  else
    echo "promo-shots: no throwaway PAM service (no linux-pam or /etc/pam.d); skipping the unlock clip" >&2
  fi

  end_session
}

# shellcheck disable=SC2086 # the lists are words
case "$PROMO_MODE" in stills|all) if any_wanted $STILLS; then for size in $PROMO_SIZES; do stills "$size"; done; fi ;; esac
# shellcheck disable=SC2086
case "$PROMO_MODE" in clips|all) if any_wanted ${CLIPS% tour}; then clips; fi ;; esac
