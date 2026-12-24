#!/usr/bin/env bash
# What scoot draws around windows, in the Rust compositor, twice, and in the
# Blood one: every look below, taken up while windows are open, at every
# scale, pixel by pixel. Also what each says of the change.
#   frames.sh BLOOD_SCOOT RUST_SCOOT DIR [OTHER_BLOOD_RUN]
# QUICK=1 leaves out the second Rust run. RENDERER=gpu adds that to the config of the Blood one.
set -u
blood=$1 rust=$2 dir=$3
msg=$rust
rm -rf "$dir"; mkdir -p "$dir"
looks=(
    'corner_radius = 12'
    'corner_radius = 12\ncorner_profile = "continuous"'
    'corner_radius = 30\ncorner_profile = "continuous"\nfocus_ring_width = 5\nfocus_ring_inactive_width = 1'
    'corner_radius = 9\nfocus_ring_width = 0'
    'corner_radius = 7\ncorner_profile = "continuous"\nfocus_ring_width = 0'
    'corner_radius = 14\nfocus_ring_active_color = "#ff880080"\nfocus_ring_inactive_color = "#20c040a0"'
    'corner_radius = 21\ncorner_profile = "continuous"\nfocus_ring_active_color = "#ff8800c0"'
    'corner_radius = 400'
    'window_shadow = "soft"'
    'window_shadow = "deep"\ncorner_radius = 10'
    'window_shadow = "deep"\ncorner_radius = 16\ncorner_profile = "continuous"\nfocus_ring_width = 1'
    'window_shadow = "glow"\ncorner_radius = 8'
    'focus_ring_glow = 1.0'
    'focus_ring_glow = 0.35\ncorner_radius = 12'
    'focus_ring_glow = 0.8\ncorner_radius = 12\nfocus_ring_active_color = "#a0ff60b0"\nwindow_shadow = "soft"'
    'focus_ring_app_tint = 0.5'
    'focus_ring_app_tint = 1.0\ncorner_radius = 12\nfocus_ring_glow = 0.6\nwindow_shadow = "deep"'
    'prefer_no_csd = false\ncorner_radius = 10'
    'prefer_no_csd = false\nwindow_shadow = "soft"'
    ''
)
play() { # who, binary, more config
    XDG_RUNTIME_DIR=$(mktemp -d "$dir/run.XXXXXX"); export XDG_RUNTIME_DIR
    export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config XDG_STATE_HOME=$XDG_RUNTIME_DIR/state SCOOT_SOCKET=$XDG_RUNTIME_DIR/ipc.sock
    mkdir -p "$XDG_CONFIG_HOME/scoot" "$XDG_CONFIG_HOME/foot" "$dir/$1"
    printf 'font=DejaVu Sans Mono:size=11\n' > "$XDG_CONFIG_HOME/foot/foot.ini"
    printf '%b' "$3" > "$XDG_CONFIG_HOME/scoot/config.toml"
    unset WAYLAND_DISPLAY
    NO_COLOR=1 "$2" --headless --width 1000 --height 640 --socket "$SCOOT_SOCKET" > "$dir/$1/log" 2>&1 & local server=$!
    for _ in $(seq 100); do [ -S "$SCOOT_SOCKET" ] && break; sleep .05; done
    export WAYLAND_DISPLAY=wayland-1
    local mine=() n
    still() { timeout 8 "$msg" msg wait-idle --quiet-ms 150 --timeout-ms 5000 > /dev/null 2>&1; }
    for n in one org.x.two firefox float; do
        # The last draws its own frame, if it is let.
        foot -a "$n" -T "$n" $([ $n = float ] && echo -o csd.preferred=client) sh -c "for i in 1 2 3 4 5 6 7 8 9; do echo \"$n line \$i\"; done; exec cat" > /dev/null 2>&1 & mine+=($!)
        still
        [ $n = firefox ] && "$msg" msg action cycle-column-width > /dev/null
    done
    "$msg" msg action toggle-floating > /dev/null; still
    local i=0
    for look in "${looks[@]}"; do
        i=$((i + 1)); n=$(printf %02d $i)
        printf '%b[appearance]\n%b\n' "$3" "$look" > "$XDG_CONFIG_HOME/scoot/config.toml"
        "$msg" msg reload > "$dir/$1/$n.said" 2>&1
        for scale in 1 1.25 1.5 2; do
            "$msg" msg output-scale 1 $scale > /dev/null; still
            "$msg" msg screenshot --no-cursor --out "$dir/$1/$n-$scale.png" > /dev/null 2>&1
            # And with a tiled window in focus.
            "$msg" msg action focus-column left > /dev/null; still
            # Rust recolors a ring wrongly when the focus moves; FRESH makes
            # it build that ring again.
            if [ -n "${FRESH:-}" ]; then
                printf '%b[appearance]\nfocus_ring_width = 11\n' "$3" > "$XDG_CONFIG_HOME/scoot/config.toml"; "$msg" msg reload > /dev/null; still
                printf '%b[appearance]\n%b\n' "$3" "$look" > "$XDG_CONFIG_HOME/scoot/config.toml"; "$msg" msg reload > /dev/null
                "$msg" msg output-scale 1 $scale > /dev/null; still
            fi
            "$msg" msg screenshot --no-cursor --out "$dir/$1/$n-$scale-tiled.png" > /dev/null 2>&1
            "$msg" msg action focus-column right > /dev/null; still
        done
    done
    kill -0 $server && echo lives > "$dir/$1/state"
    for p in "${mine[@]}" $server; do kill "$p" 2> /dev/null; done; wait 2> /dev/null
    rm -rf "$XDG_RUNTIME_DIR"
}
play rust "$rust" ''; [ -n "${QUICK:-}" ] || play again "$rust" ''
play blood "$blood" "$([ "${RENDERER:-}" = gpu ] && printf '[renderer]\\nbackend = "gpu"\\n')"
where() { magick "$1" "$2" -compose difference -composite -alpha off -format '%[fx:round(255*maxima)] %@' info: 2> /dev/null; }
pixels() { compare -metric AE "$1" "$2" null: 2>&1 | awk '{print $1}'; }
same=0 other=0 shaky=0
for f in "$dir"/rust/*.png; do
    n=$(basename "$f")
    [ -z "${QUICK:-}" ] && [ "$(pixels "$f" "$dir/again/$n")" != 0 ] && { shaky=$((shaky + 1)); echo "rust differs from itself: $n"; }
    d=$(pixels "$f" "$dir/blood/$n")
    if [ "$d" = 0 ]; then same=$((same + 1)); else other=$((other + 1)); echo "$n: $d pixels, largest $(where "$f" "$dir/blood/$n")"; fi
done
echo "pictures: $same the same, $other different; Rust differs from itself in $shaky"
for f in "$dir"/rust/*.said; do n=$(basename "$f"); diff -q "$f" "$dir/blood/$n" > /dev/null || { echo "says otherwise: $n"; diff "$f" "$dir/blood/$n" | head -6; }; done
cat "$dir"/*/state | tr '\n' ' '
