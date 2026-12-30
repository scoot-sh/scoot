#!/usr/bin/env bash
# What scoot prints without a session, the Rust one against the Blood one, byte
# for byte: the help pages, the default config (also placed as a file), and
# the words for mistakes. The version differs by the label of the build only.
#   scoot-texts.sh RUST BLOOD [CONFIG_KEYS]
# CONFIG_KEYS is site/config-keys/config.toml.txt: every key of the printed
# file has to be in it, and every one of its keys in the file.
set -uo pipefail
[ $# -ge 2 ] || { echo "usage: scoot-texts.sh RUST BLOOD [CONFIG_KEYS]" >&2; exit 2; }
rust=$1 blood=$2 keys=${3:-}
dir=$(mktemp -d) || exit 1
trap 'rm -rf "$dir"' EXIT
wrong=0 count=0
# What Rust has not: scoot locks before the machine sleeps.
own() { sed -i '/^# The machine sleeps only once/,/^# before_sleep = /d' "$1"; }
# What Rust, and only Rust, says of itself: where its site was, and that Xwayland is a Cargo feature, for which Blood names the binary.
theirs() {
    sed -i -e 's,site/src/content/docs/,site/content/docs/,g' -e '/^# Needs a build with the `xwayland` Cargo feature/,/^# effect on restart\.$/c\
# Without that binary scoot warns and the session runs Wayland-only.\
# `enabled` takes effect on restart.' "$1"
}
one() {
    local side=$1 bin=$2; shift 2
    HOME=$dir/$side/home XDG_CONFIG_HOME=$config timeout 10 "$bin" "$@" </dev/null >"$dir/$side.out" 2>"$dir/$side.err"
    echo $? >>"$dir/$side.err"
    own "$dir/$side.out"; [ $side = b ] || theirs "$dir/$side.out"
    sed -i "s|$dir/$side|DIR|g; s/^scoot [0-9][^ ]* (ipc/scoot VERSION (ipc/" "$dir/$side.out" "$dir/$side.err"
}
same() {
    local config
    config=$dir/r/config; one r "$rust" "$@"
    config=$dir/b/config; one b "$blood" "$@"
    count=$((count + 1))
    if ! cmp -s "$dir/r.out" "$dir/b.out" || ! cmp -s "$dir/r.err" "$dir/b.err"; then
        wrong=$((wrong + 1)); echo "WRONG: scoot $*"
        diff "$dir/r.out" "$dir/b.out" | head -10; diff "$dir/r.err" "$dir/b.err" | head -4
        [ $wrong -lt 10 ] || { echo "10 are wrong: that is enough"; exit 1; }
    fi
}
mkdir -p "$dir/r/home" "$dir/b/home"
same
for a in --help -h help "help help" "help --json" "help config" "help look" --version "--version x" --print-default-config; do same $a; done
topics=$("$rust" help --json | sed -n '/^  "client"/,/^  }/s/^ *"\(name\|topics\)": "\([a-z-]*\)".*/\2/p' | sort -u)
[ "$(echo "$topics" | wc -l)" -gt 20 ] || { echo "no topics found in Rust's help"; exit 1; }
for t in requests actions exit-codes environment $topics; do same help "$t"; same msg help "$t"; done
for a in "record --help" "record --output" "record --outptu x" "record x" "help conifg" "help a b" "--help x y" "--print-default-config --wrte" "--print-default-config --write x" "--print-default-config x --write" foo --headles "" "msg" "msg help x" \
    "--headless --wdth 3" "--headless --width" "--headless --width 0" "--headless --width x" "--headless --renderer pixman" "--tty --mode 3" "--tty --gpu" "--nested --outputs 9" "--headless --bogus"; do same $a; done
# The file: made with its folders, private, and never over anything.
mode() { stat -c %a "$dir/$1/config/scoot/config.toml"; }
same --print-default-config --write
for s in r b; do own "$dir/$s/config/scoot/config.toml"; done; theirs "$dir/r/config/scoot/config.toml"; cmp "$dir/r/config/scoot/config.toml" "$dir/b/config/scoot/config.toml" && [ "$(mode r) $(mode b)" = "600 600" ] || { wrong=$((wrong + 1)); echo "WRONG: the file placed"; }
same --print-default-config --write
for s in r b; do rm "$dir/$s/config/scoot/config.toml"; ln -s /nowhere/x "$dir/$s/config/scoot/config.toml"; done
same --print-default-config --write
for s in r b; do rm -r "$dir/$s/config"; echo x >"$dir/$s/config"; done
same --print-default-config --write
if [ -n "$keys" ]; then
    "$blood" --print-default-config | sed -n 's/^\[\([a-z_]*\)\]$/[\1]/p; s/^# \(\[*[a-z_]*\]*\)$/\1/p; s/^# \([a-z_-]*\) = .*/\1/p' |
        awk '/^\[/ { gsub(/[][]/, ""); t = $0; print t; next } /./ { print t "." $0 }' | sort -u >"$dir/have"
    grep -v '\*' "$keys" | grep -v '^global_shortcuts$' | sort -u >"$dir/want"
    count=$((count + 1))
    comm -13 "$dir/have" "$dir/want" >"$dir/missing"
    grep -vxFf "$dir/want" "$dir/have" | grep -v '^wallpaper\.' >"$dir/unknown"
    if [ -s "$dir/missing" ] || [ -s "$dir/unknown" ]; then wrong=$((wrong + 1)); echo "WRONG: keys missing: $(tr '\n' ' ' <"$dir/missing") unknown: $(tr '\n' ' ' <"$dir/unknown")"; fi
fi
echo "$count texts, $wrong wrong"
[ $wrong = 0 ]
