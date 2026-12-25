# Sourced by the lock's scripts: a headless scoot of their own, in folders of
# their own. Nothing here may reach the session of who runs it.
# SCOOT names another compositor than the Rust one, which is still who asks.
. "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/fonts.sh"
S=${SCOOT:-$HOME/bar-rust-target/release/scoot}

# session WIDTH HEIGHT OUTPUTS
session() {
  unset WAYLAND_DISPLAY SCOOT_SOCKET DBUS_SESSION_BUS_ADDRESS DISPLAY
  export XDG_RUNTIME_DIR=$(mktemp -d /tmp/blood-ui-run.XXXX) XDG_CONFIG_HOME=$(mktemp -d /tmp/blood-ui-cfg.XXXX)
  export XDG_STATE_HOME=$XDG_CONFIG_HOME/state HOME=$XDG_CONFIG_HOME LANG=${LOCALE:-C.UTF-8} TZ=UTC
  mkdir -p $XDG_CONFIG_HOME/scoot $XDG_STATE_HOME/scoot/look; : > $XDG_CONFIG_HOME/scoot/config.toml
  export SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
  $S --headless --width $1 --height $2 --outputs $3 --socket $SCOOT_SOCKET > $XDG_RUNTIME_DIR/scoot.log 2>&1 &
  SP=$!
  for _ in $(seq 100); do
    WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -E '^wayland-[0-9]+$' | head -1)
    [ -n "$WAYLAND_DISPLAY" ] && [ -S $SCOOT_SOCKET ] && break
    sleep .05
  done
  export WAYLAND_DISPLAY
  mine || exit 9
}

# passwords DO: for each of passwords.txt, DO NAME PASSWORD KEY... in the place of a scene
# that calls `begin` itself, by which the layout, the locale and the table are there.
passwords() {
  local name layout variant locale own password keys
  while IFS=$'\t' read -r -u 8 name layout variant locale own password keys; do
    case $name in \#*) continue;; esac
    [ -n "$keys" ] || { echo "passwords.txt: $name has no keys: not going on" >&2; exit 9; }
    export XKB_DEFAULT_LAYOUT=$layout XKB_DEFAULT_VARIANT=${variant#-} XKB_DEFAULT_OPTIONS=compose:ralt; OWN=${own#-}
    [ $locale = - ] || LOCALE=$locale
    "$1" $name "$password" $keys
    unset LOCALE OWN XKB_DEFAULT_LAYOUT XKB_DEFAULT_VARIANT XKB_DEFAULT_OPTIONS
  done 8< passwords.txt
}
# own_table: gives the person of this session the table that passwords.txt names.
own_table() { [ -z "$OWN" ] || printf %b "$OWN" > $XDG_CONFIG_HOME/XCompose; }

# there PROGRAM...: two that cannot start look the same, and prove nothing.
there() { local p; for p in "$@"; do [ -x "$p" ] || { echo "no program $p: not run" >&2; exit 9; }; done; }

# Asked before every start of a locker: is this the private session?
mine() {
  case "$XDG_RUNTIME_DIR" in /tmp/blood-ui-run.*) ;; *) echo "not a private session: not locking" >&2; return 1;; esac
  case "$WAYLAND_DISPLAY" in wayland-*) ;; *) echo "no display of our own: not locking" >&2; return 1;; esac
  [ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ] && kill -0 $SP
}

# lock PROGRAM [ARGUMENT...]: starts a locker; its pid is in L.
# BARE leaves the choice of the font to it.
lock() {
  mine || exit 9
  { if [ -n "${BARE:-}" ]; then exec "$@"; else exec "$@" --font $FONT; fi; } > $XDG_RUNTIME_DIR/lock.log 2>&1 &
  L=$!
}

M=$HOME/bar-rust-target/release/scoot
m() { $M msg "$@"; }
locked() { m locked | tr -d ' \n'; }
# A picture of a session whose program has ended compares well and proves nothing.
shot() { [ -z "${L:-}" ] || kill -0 $L 2> /dev/null || echo "NOTHING RUNS at ${1##*/}"; m screenshot --no-cursor --out $1 "${@:2}" > /dev/null; }

# until_locked: waits until the session is locked, at most five seconds.
until_locked() { for _ in $(seq 250); do locked | grep -q true && return 0; sleep .02; done; return 1; }

# ended: waits for the locker and says how it went.
ended() { for _ in $(seq 250); do kill -0 $L 2>/dev/null || break; sleep .02; done; kill -0 $L 2>/dev/null && { echo still-running; return; }; wait $L; echo "exit $?"; }

close() { [ -n "${L:-}" ] && { kill $L 2>/dev/null; wait $L 2>/dev/null; }; kill $SP; wait $SP 2>/dev/null; rm -rf $XDG_RUNTIME_DIR $XDG_CONFIG_HOME; }
