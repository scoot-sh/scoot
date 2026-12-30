#!/usr/bin/env bash
# build-rounds.sh RUST_SOURCES BLOOD_SOURCES SAVE [short|edits]: every row of build-times.py that
# SPEED.md has, Rust and Blood in turns: two and a quarter hours, and the gaps (GAP=2: a quarter). Each finished step is kept in SAVE;
# cut off and given again it goes on with the next. `short` tries one step of each kind.
# `edits` has the edits alone, all set to build fast and the bar's also as it ships, twelve rounds, and as many with their files out of memory: 25 minutes.
# TURN runs a command when the machine is free, such as "turn alone"; it must grant 900 s.
# What a part leaves is deleted before the next: 7 GB of disk at most, not 11 (Rust's TARGET, Blood's stores).
# GAP seconds (20) are left to others after each step, ten times as many after a long one.
# Run it in Rust's dev shell with blood on PATH, as build-times.py.
set -euo pipefail
[ $# -ge 3 ] || { sed -n '2,9s/^# //p' "$0" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
rust=$1 blood=$2 save=$3 short=${4:-}
export TARGET=${TARGET:-$rust/target} LIMIT=880
rounds=5 whole=3 few=3
[ "$short" != short ] || rounds=1 whole=1 few=1
# What one does most comes first. Three are plenty where one takes minutes.
plan() {
    local r k
    for r in $(seq $whole); do echo "rust fast-nothing"; echo "blood fast-nothing"; echo "rust programs-nothing long"; echo "blood programs-nothing"; done
    for r in $(seq $rounds); do for k in same leaf scoot shared apps; do
        echo "rust fast-$k"
        echo "blood fast-$k"
        [ "$r" -gt "$few" ] || echo "rust programs-$k long"
        echo "blood programs-$k"
    done; done
    echo "- drop"
    for r in $(seq $whole); do echo "rust suite-nothing long"; echo "blood suite-nothing"; done
    for r in $(seq $whole); do for k in same leaf shared; do echo "rust suite-$k long"; echo "blood suite-$k"; done; done
    echo "- drop"
    # The first of each builds all, and is kept as bar-first.
    for r in $(seq $((rounds + 1))); do echo "rust bar-leaf"; echo "blood bar-leaf"; done
    echo "- drop"
}
# Who is first changes each round.
edits() {
    local r k cold side
    echo "rust fast-nothing"; echo "blood fast-nothing"; echo "blood programs-nothing"
    for cold in "" -cold; do for r in $(seq 12); do for k in leaf scoot shared apps; do
        side=("rust fast-$k$cold" "blood fast-$k$cold")
        [ $k != leaf ] || side+=("blood programs-$k$cold")
        [ $((r % 2)) = 1 ] || side=("${side[@]:1}" "${side[0]}")
        printf '%s\n' "${side[@]}"
    done; done; done
    echo "- drop"
}
# Cargo goes by the dates of files: an edit for one way to build would be built the other way too.
# So what ships has sources and a folder of its own.
ship=$rust-ship
[ -d "$ship" ] || { mkdir "$ship"; tar -C "$rust" --exclude ./target --exclude ./.git -cf - . | tar -C "$ship" -xf -; }
steps=$save.steps
touch "$steps"
n=0
while read -r who step long; do
    n=$((n + 1))
    [ "$n" -gt "$(wc -l <"$steps")" ] || continue
    if [ "$step" = drop ]; then
        rm -rf "$TARGET" "$TARGET-ship" "$TARGET-desk" "$(realpath "$blood")-times/whole" "$(realpath "$blood")-times/fast"
        echo "$who $step" >>"$steps"
        continue
    fi
    from=$rust target=$TARGET
    case "$who $step" in "rust programs-"*) from=$ship target=$TARGET-ship ;; esac
    for try in 1 2 3 4 5 6; do
        r=0
        # shellcheck disable=SC2086 # Several words.
        WHO=$who TARGET=$target ${TURN:-} python3 "$here/build-times.py" "$from" "$blood" "$save" "$step" </dev/null || r=$?
        # 75: not done yet, or not run.
        [ $r = 75 ] || break
        sleep 5
    done
    [ $r = 0 ] || { echo "$who $step: exit $r after $try tries; given again it goes on here" >&2; exit $r; }
    echo "$who $step" >>"$steps"
    gap=${GAP:-20}; [ -z "$long" ] || gap=$((gap * 10))
    sleep "$gap"
done < <(if [ "$short" = edits ]; then edits; else plan; fi)
python3 "$here/build-times.py" show "$save"
