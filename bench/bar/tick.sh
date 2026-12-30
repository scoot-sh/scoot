#!/usr/bin/env bash
# tick.sh RUST BLOOD SCOOT DIR: three bars, Rust's twice, each on a headless scoot of its own,
# through quick switches of the workspace, two clicks and the end of a minute, compared.
R=$(realpath "$1") B=$(realpath "$2") S=$(realpath "$3") D=$(realpath -m "$4")
cd "$(dirname "$(realpath "$0")")" || exit 2; . ../fonts.sh; . ../verdict.sh; there "$R" "$B" "$S"
rm -rf "$D"; mkdir -p "$D"; P=(); top=$(mktemp -d /tmp/blood-tick.XXXX); trap 'kill "${P[@]}" 2> /dev/null; wait 2> /dev/null; rm -rf "$top"' EXIT
export XDG_CONFIG_HOME=$top/config DBUS_SESSION_BUS_ADDRESS=unix:path=$top/none DBUS_SYSTEM_BUS_ADDRESS=unix:path=$top/none; mkdir -p "$top/config/scoot"; : > "$top/config/scoot/config.toml"
unset WAYLAND_DISPLAY SCOOT_SOCKET
all="rust:$R again:$R blood:$B"
for one in $all; do
  export XDG_RUNTIME_DIR=$top/${one%%:*}; mkdir -m 700 "$XDG_RUNTIME_DIR"
  "$S" --headless --width 1280 --height 200 --socket "$XDG_RUNTIME_DIR/ipc.sock" > /dev/null 2>&1 & P+=($!); soon test -S "$XDG_RUNTIME_DIR/ipc.sock"; soon test -S "$XDG_RUNTIME_DIR/wayland-1"
  SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock WAYLAND_DISPLAY=wayland-1 "${one#*:}" daemon --font "$FONT" > "$top/${one%%:*}.log" 2>&1 & P+=($!)
  # Below an empty workspace there is none.
  WAYLAND_DISPLAY=wayland-1 foot -o cursor.blink=no sleep 200 > /dev/null 2>&1 & P+=($!)
done
m() { local one; for one in $all; do SCOOT_SOCKET=$top/${one%%:*}/ipc.sock timeout 10 "$S" msg "$@" > /dev/null 2>&1; done; }
shot() { local one; for one in $all; do SCOOT_SOCKET=$top/${one%%:*}/ipc.sock timeout 10 "$S" msg screenshot --no-cursor --out "$D/${one%%:*}-$1.png" > /dev/null 2>&1; done; }
quiet() { m wait-idle --quiet-ms 200 --timeout-ms 3000; }
second() { date +%-S; }
sleep 1.5
while [ "$(second)" -gt 40 ]; do sleep .5; done
m pointer move 600 150; quiet; shot 0-start
m action focus-workspace down; quiet; shot 1-down
m action focus-workspace up; quiet; shot 2-up
for _ in 1 2 3 4 5 6 7; do m action focus-workspace down; m action focus-workspace up; done
m action focus-workspace down; quiet; shot 3-quick
m pointer click 35 26; m pointer move 600 150; quiet; shot 4-first
m pointer click 57 26; m pointer move 600 150; quiet; shot 5-second
now=$(date +%M); while [ "$(date +%M)" = "$now" ]; do sleep .3; done; sleep .7; shot 6-minute
for one in $all; do cp "$top/${one%%:*}.log" "$D/${one%%:*}-log"; done
seen "$D"/rust-{0-start,1-down,2-up,3-quick,4-first}.png "$D"/rust-{5-second,6-minute}.png || { echo "Rust's bar did not follow: proves nothing"; exit 75; }
alike "$D" 7
