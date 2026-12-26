#!/usr/bin/env bash
# Runs the Rust scoot-look and the Blood one over the same looks and compares
# all each says and writes. Usage: look.sh RUST BLOOD LOOKS_DIR [RANDOM_LOOKS]
# Two runs of the Rust one are the control. The wording of a TOML error is the
# parser's own, so only the first words of those are compared.
set -u; . "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$1" "$2"
rust=$1 blood=$2 looks=$(realpath "$3") random=${4:-200}
work=$(mktemp -d /tmp/blood-bg-look.XXXXXX)
trap 'rm -rf "$work"' EXIT
here=$(cd "$(dirname "$0")" && pwd)
# One that says the same of a look and of nothing would take the whole time to say so.
tells() { "$1" validate "$looks/afterglow" > /dev/null 2>&1 && ! "$1" validate /nowhere > /dev/null 2>&1; }
tells "$rust" || { echo "Rust's takes a look that is not there, or refuses one that is: proves nothing"; exit 75; }
tells "$blood" || { echo "BAD: Blood's takes a look that is not there, or refuses one that is"; exit 1; }
same=0 differ=0
# From a parser's error on, only that there was one. Ratios are compared to 13
# digits: the last bits of a power differ between the two math libraries.
plain() { sed -E "s#$work/(a|b)#OUT#g; s/ \(os error [0-9]+\)//; s/(\"ratio\":[0-9]+\.[0-9]{12})[0-9]+/\1/g" "$1" | awk '/error: (catalog .*)?look.toml: / { sub(/look.toml: .*/, "look.toml: ..."); print; exit } { print }'; }
compare() {
    local label=$1; shift
    local p args
    for p in a b; do
        rm -rf "${work:?}/$p"; mkdir "$work/$p"
        args=("${@//@OUT@/$work/$p/out}")
        if [ $p = a ]; then "$rust" "${args[@]}"; else "$other" "${args[@]}"; fi >"$work/$p/said" 2>"$work/$p/told"
        echo $? >"$work/$p/code"
        for f in said told; do plain "$work/$p/$f" >"$work/$p/$f.2"; mv "$work/$p/$f.2" "$work/$p/$f"; done
    done
    if [ "$(cat "$work/a/code")" = 0 ]; then good=$((good + 1)); fi
    if diff -r "$work/a" "$work/b" >"$work/diff"; then same=$((same + 1)); else
        differ=$((differ + 1))
        if [ $differ -le "${SHOW:-5}" ]; then echo "DIFFER $label: $*"; head -"${LINES_SHOWN:-12}" "$work/diff"; fi
    fi
}
all() {
    local dir=$1 name
    name=$(basename "$dir")
    for origin in shipped user installed declared; do
        compare "$name" validate "$dir" --origin $origin
        compare "$name" contrast "$dir" --origin $origin
    done
    compare "$name" build "$dir" --out @OUT@
    compare "$name" build "$dir" --out @OUT@ --wallpaper-abs "$dir/wallpaper.webp" --ui-font-file "/a/b c.ttf" --origin shipped
    compare "$name" build "$dir" --out @OUT@ --wallpaper-abs "$dir/wallpaper.webp" --no-popup --catalog "$looks" --origin installed --trust
    compare "$name" build "$dir" --out @OUT@ --wallpaper-abs "$dir/wallpaper.webp" --catalog "$looks" --origin installed
}
run() {
    same=0 differ=0 good=0
    for d in "$looks"/*/; do all "${d%/}"; done
    for args in "" "validate" "nothing" "validate $looks --bad" "build $looks/afterglow" "validate $looks/afterglow --origin no" "validate /nowhere" "validate $looks/afterglow --name other" "build $looks/afterglow --out"; do
        # shellcheck disable=SC2086
        compare usage $args
    done
    for d in "$work"/random/*/; do
        d=${d%/}
        compare random validate "$d" --origin shipped
        compare random contrast "$d"
        compare random build "$d" --out @OUT@ --wallpaper-abs /pictures/w.png --catalog "$looks"
    done
    echo "$1: $same the same, $differ not ($good accepted by Rust)"
}
perl "$here/look-random.pl" "$looks" "$work/random" "$random" "${SEED:-1}"
if [ -z "${NO_CONTROL:-}" ]; then other=$rust; run "Rust against itself"; fi
other=$blood
run "Rust against Blood"
[ $good -gt 0 ] && [ $same -gt $good ] || { [ $differ = 0 ] || exit 1; echo "not some accepted and some refused: proves nothing"; exit 75; }
[ $differ = 0 ]
