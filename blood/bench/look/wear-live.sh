#!/usr/bin/env bash
# wear-live.sh RUST_DIR BLOOD_DIR LOOKS_DIR OUT: the whole desktop with no
# settings and no --font, once with Rust's programs, once more with them and once
# with Blood's, side by side in headless sessions and on buses of their own. Each
# shipped look is applied while all of it runs. The pictures are compared;
# Rust's against its own say what chance is worth.
#   BLOOD_DIR has Blood's scootctl, scootbar, scootbg, scootlaunch and scootnotify.
#   SCOOT names the compositor under all three (Rust's); RUSTBAR another Rust bar,
#   such as one with popups, a script if it needs a --font. WEAR names the looks to wear.
set -u; . "$(dirname "$(realpath "$0")")/../memory.sh"; . "$(dirname "$(realpath "$0")")/../verdict.sh"
there "$1/scoot" "$1"/scoot{bar,bg,launch,notify} "$2"/scoot{ctl,bar,bg,launch,notify}
RUST=$(realpath "$1") BLOOD=$(realpath "$2") LOOKS=$(realpath "$3") OUT=$4; SCOOT=${SCOOT:-$RUST/scoot}
rm -rf "$OUT"; mkdir -p "$OUT"
one() { # NAME DIR
  local out=$OUT/$1 set=$2 p; mkdir -p "$out"; mine=()
  XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-wear-live.XXXXXX) || exit 1; export XDG_RUNTIME_DIR; local d=$XDG_RUNTIME_DIR
  export HOME=$d/home XDG_CONFIG_HOME=$d/config XDG_STATE_HOME=$d/state XDG_CACHE_HOME=$d/cache SCOOT_SOCKET=$d/ipc.sock SCOOT_LOOKS_DIR=$LOOKS
  export DBUS_SESSION_BUS_ADDRESS=unix:path=$d/bus DBUS_SYSTEM_BUS_ADDRESS=unix:path=$d/none
  mkdir -p "$d/bin" "$HOME" "$XDG_CONFIG_HOME/scoot"; unset WAYLAND_DISPLAY DISPLAY
  for p in scootbar scootbg scootlaunch scootnotify; do ln -s "$set/$p" "$d/bin/$p"; done
  [ "$1" != blood ] && [ -n "${RUSTBAR:-}" ] && ln -sfn "$(realpath "$RUSTBAR")" "$d/bin/scootbar"
  if [ -e "$set/scootctl" ]; then ln -s "$set/scootctl" "$d/bin/scoot"; else ln -s "$set/scoot" "$d/bin/scoot"; fi
  PATH=$d/bin:$PATH
  finish() { for p in "${mine[@]}"; do kill "$p" 2> /dev/null; done; wait 2> /dev/null; rm -rf "$XDG_RUNTIME_DIR"; }
  trap finish EXIT
  run() { local name=$1; shift; "$@" > "$out/$name.log" 2>&1 & mine+=($!); }
  cat > "$d/bus.conf" <<END
<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=$d/bus</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
END
  run bus dbus-daemon --nofork --config-file "$d/bus.conf"
  run scoot "$SCOOT" --headless --width 1280 --height 800 --socket "$SCOOT_SOCKET"
  for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done
  export WAYLAND_DISPLAY=$(cd "$d"; ls -d wayland-? | head -1); export SCOOT_LOOK_STATE=$d/scoot-look-$WAYLAND_DISPLAY
  say() { timeout 10 "$SCOOT" msg "$@" >> "$out/said" 2>&1 || echo "failed: $*" >> "$out/said"; }
  shot() { say wait-idle --quiet-ms 400 --timeout-ms 5000; say screenshot --no-cursor --out "$out/$1.png"; }
  run scootbg scootbg daemon; run scootbar scootbar daemon; run scootnotify scootnotify daemon; sleep 1.5
  # Without a bar the rest would only be waiting.
  scootbar msg layout 2> /dev/null | grep -q '"modules"' || { touch "$OUT/$1-shows-no-bar"; exit; }
  for i in 1 2; do run "foot$i" foot sh -c "ls /; exec cat"; sleep .7; done
  card() { busctl --address="$DBUS_SESSION_BUS_ADDRESS" call org.freedesktop.Notifications /org/freedesktop/Notifications org.freedesktop.Notifications Notify 'susssasa{sv}i' -- mail 0 "" "A title" "and a body" 2 open Open 0 0 > "$out/notified" 2>&1; sleep .6; }
  popup() { scootbar msg invoke power popup >> "$out/said" 2>&1; sleep .5; }
  notes() { scootnotify msg "$@" >> "$out/said" 2>&1; }
  # Every part of the desktop once, one at a time.
  # The bell shows the app's color for two seconds.
  each() {
    card; shot "$1-card"; sleep 1.5; notes center open; sleep .5; shot "$1-center"; notes center close; notes dismiss --all; sleep .4
    popup; shot "$1-popup"; popup
    scootlaunch > "$out/launch-$1.log" 2>&1 & p=$!; sleep 1.5; say type fo; shot "$1-launcher"; say key Escape; gone $p
    scootlaunch --looks > "$out/looks-$1.log" 2>&1 & p=$!; sleep 4; shot "$1-gallery"; say key Escape; gone $p; sleep .5
  }
  # With a private look state, as a headless scoot has, apply does not tell the notifications. Rust's
  # word about the new look still wears the old one (RUST-BUGS.md, N11): it is waited for.
  wear() { scoot look apply "$1" --no-toolkit >> "$out/apply.log" 2>&1 || echo "apply $1: $?" >> "$out/said"; notes reload; sleep 3.5; }
  shot 0-bare; each 0-none
  local n=0 look
  for look in ${WEAR:-afterglow linen afterglow}; do n=$((n + 1)); wear "$look"; shot "$n-$look-desktop"; each "$n-$look"; done
  # And while all of it is open: the gallery comes last, as its keyboard closes a popup.
  # A card would lie over the popup.
  popup; n=$((n + 1)); wear linen; shot "$n-linen-open"
  card; n=$((n + 1)); wear afterglow; shot "$n-afterglow-open"
  scootlaunch --looks > "$out/looks-open.log" 2>&1 & p=$!; mine+=($p); sleep 4
  n=$((n + 1)); wear linen; shot "$n-linen-open"
  for p in "${mine[@]}"; do [ -r "/proc/$p/smaps_rollup" ] && echo "$(ps -o comm= -p "$p") $(alone "$p") KB"; done > "$out/memory"
  # A popup that is still open is toggled away; one the look closed would open.
  say key Escape; sleep .5; notes dismiss --all; scootbar msg hide >> "$out/said" 2>&1; sleep .3; scootbar msg show >> "$out/said" 2>&1; sleep 1; unset 'mine[-1]'
  shot 9-end
  for p in "${mine[@]}"; do kill -0 "$p" 2> /dev/null && echo "$(ps -o comm= -p "$p") lives" || echo "$p ended"; done > "$out/lives"
  exit 0
}
(one rust "$RUST") & (one again "$RUST") & (one blood "$BLOOD") & wait
for w in rust blood; do echo "$w: $(paste -sd' ' "$OUT/$w/lives")"; echo "$w, with all of it open: $(paste -sd, "$OUT/$w/memory")"; done
[ ! -e "$OUT/rust-shows-no-bar" ] || { echo "Rust's shows no bar: proves nothing"; exit 75; }
[ ! -e "$OUT/blood-shows-no-bar" ] || { echo "BAD: Blood's shows no bar"; exit 1; }
# After a new look Rust's center has no light around its tiles (N11), and its bar closes the popup and
# forgets the count on its bell (B4). FEW: a popup's round corners
# and the icons of the programs, which are held against Rust's closely elsewhere.
CUT='s/"waited_ms": [0-9]+//; s,/(rust|again|blood)/,/,; s/, [0-9]+ bytes//' FEW=${FEW:-30} alike "$OUT" 14 '^(memory|notified|.*\.log|[1-9]-.*-(center|open)\.png)$'
