#!/usr/bin/env bash
# Shows scenes no ordinary client has (turned and stretched buffers, popups at
# the edges, layer surfaces in every corner) in the Rust compositor, twice,
# and in the Blood one, at three scales, and compares pictures and events.
# usage: compositor-probe.sh BLOOD_SCOOT RUST_SCOOT DIR
set -u
BLOOD=$1 RUST=$2 DIR=$3
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../verdict.sh"; there "$BLOOD" "$RUST"
rm -rf "$DIR"; mkdir -p "$DIR/build/scoot/protocol"
# The probe speaks with the compositor's own generated code.
top=$(realpath "$HERE/../../src"); cp "$top"/scoot/{wire,sys}.blood "$HERE/../probes/compositor-probe/probe.blood" "$DIR/build/scoot/"
cp "$top"/scoot/protocol/*.blood "$DIR/build/scoot/protocol/"; cp -r "$top"/scoot{kit,-common,-system} "$DIR/build/"; sed -i '/test_deps: \[/d' "$DIR"/build/scoot{kit,-common,-system}/package.blood
mv "$DIR/build/scoot/protocol/ask_tests.blood" "$DIR/build/scoot/protocol/ask.blood"
echo 'Workspace { members: ["scoot", "scootkit", "scoot-common", "scoot-system"] }' > "$DIR/build/workspace.blood"
sed -e 's/entry: "scoot.main"/entry: "scoot.probe.main"/' -e 's|^    deps: .*|    deps: [Dep { name: "scootkit", source: .Path { path: "../scootkit" }, allow_ffi: true }]|' -e '/test_deps: \[/d' "$top/scoot/package.blood" > "$DIR/build/scoot/package.blood"
(cd "$DIR/build/scoot" && unset BLOOD_DB && blood pkg lock > /dev/null && blood build scoot.probe.main -o "$DIR/probe") > "$DIR/build.log" 2>&1
[ -x "$DIR/probe" ] || { tail -30 "$DIR/build.log"; echo "the probe did not build"; exit 1; }

shoot() { # who, binary
    export XDG_RUNTIME_DIR; XDG_RUNTIME_DIR=$(mktemp -d "$DIR/run.XXXXXX")
    export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
    mkdir -p "$XDG_CONFIG_HOME/scoot" "$DIR/$1"; : > "$XDG_CONFIG_HOME/scoot/config.toml"
    unset WAYLAND_DISPLAY
    "$2" --headless --width 600 --height 500 --socket "$SCOOT_SOCKET" 2> "$DIR/$1/server.err" &
    local server=$!
    for _ in $(seq 50); do [ -S "$SCOOT_SOCKET" ] && break; sleep 0.1; done
    export WAYLAND_DISPLAY=wayland-1
    for scale in 1 1.25 1.5; do
        "$RUST" msg output-scale 1 $scale > /dev/null
        for scene in turned viewed stacked popups layers stubborn; do
            local at="$DIR/$1/$scene-$scale"
            timeout 20 "$DIR/probe" $scene > "$at.events" &
            local probe=$!
            sleep 0.3
            "$RUST" msg wait-idle --quiet-ms 150 --timeout-ms 3000 > /dev/null
            "$RUST" msg screenshot --no-cursor --out "$at.png" > /dev/null 2>&1 || "$RUST" msg screenshot "$at.png" > /dev/null
            "$RUST" msg windows | grep -v '"pid"\|"icon"' > "$at.windows"
            for place in "30 30" "60 45" "100 120" "20 70" "300 250" "590 490"; do
                "$RUST" msg pointer move $place > /dev/null
                "$RUST" msg pointer click $place > /dev/null
            done
            "$RUST" msg pointer scroll 0 15 > /dev/null
            "$RUST" msg type a > /dev/null
            sleep 0.2
            kill $probe; wait $probe 2> /dev/null
            sleep 0.1
        done
    done
    kill -0 $server && kill $server || echo "$1: the compositor is gone"
    wait $server 2> /dev/null
    rm -rf "$XDG_RUNTIME_DIR"
}
shoot rust "$RUST"; shoot again "$RUST"; shoot blood "$BLOOD"

quiet=0
for f in "$DIR"/rust/*.png; do
    n=$(basename "$f" .png)
    said=""
    # Nothing heard is a scene that never ran, not one that agrees.
    for who in rust again blood; do [ -s "$DIR/$who/$n.events" ] || { said="$said NOTHING HEARD ($who)"; quiet=1; }; done
    # Events as sets of different lines: how often a size is told, and in
    # which order surfaces enter, no two compositors share.
    for who in rust again blood; do sort -u "$DIR/$who/$n.events" > "$DIR/$who/$n.set"; done
    cmp -s "$DIR/rust/$n.set" "$DIR/again/$n.set" || said="$said (events differ from Rust to Rust)"
    said="$said $(comm -23 "$DIR/rust/$n.set" "$DIR/blood/$n.set" | wc -l) only Rust, $(comm -13 "$DIR/rust/$n.set" "$DIR/blood/$n.set" | wc -l) only Blood,"
    printf '%-16s %s\n' "$n" "$said"
done
[ $quiet = 0 ] || exit 1
# Rust shows the wrong part of a buffer that is both turned and viewed (RUST-BUGS.md, S31), and the
# two round otherwise what is turned and stretched.
NEAR=3 alike "$DIR" 18 '(\.events|\.set|\.err)$|^viewed-.*\.png$'
