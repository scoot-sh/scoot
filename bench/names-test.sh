#!/usr/bin/env bash
# names-test.sh: what names.py finds and what it lets through, in a made-up tree. NAMES: another one.
set -u
cd "$(dirname "$0")" || exit 2; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0
mkdir -p "$T"/{bench/card,docs,scripts,src/scoot,.github/workflows}; cp "${NAMES:-names.py}" "$T/bench/names.py" || exit 1; git -C "$T" init -q
touch "$T/bench/plants" "$T/docs/TESTS.md" "$T/docs/HARDWARE.md" "$T/src/scoot/package.blood"
# told NAME WANT FILE TEXT: WANT is what is said of this one line in FILE, or nothing.
told() {
    local got code=0
    printf '%s\n' "$4" >"$T/$3"; got=$(python3 "$T/bench/names.py" 2>&1) || code=1; rm "$T/$3"
    if [ -z "$2" ]; then [ -z "$got" ] && [ $code = 0 ]; else [[ $got == "$3:1: "*"$2"* ]] && [ $code = 1 ]; fi || { echo "FAILED $1: '$got', not '$2'"; bad=1; }
}
told "a script that is there" "" scripts/a 'python3 bench/plants'
told "a script that is not" "there is no bench/gone.sh" scripts/a 'bash bench/gone.sh'
told "a page that is not" "there is no docs/GONE.md" scripts/a '# See docs/GONE.md.'
told "a page by its name alone" "" src/scoot/a.blood '// See TESTS.md.'
told "such a page that is not" "there is no GONE.md" src/scoot/a.blood '// See GONE.md.'
# The way from a file is taken from its own folder.
told "a page by the way to it" "" src/scoot/README.md 'First read `../../docs/HARDWARE.md`.'
told "a page one folder off" "there is no ../HARDWARE.md" src/scoot/README.md 'First read `../HARDWARE.md`.'
told "a page two folders off, in a script" "there is no ../docs/TESTS.md" bench/card/a.sh '# ../docs/TESTS.md'
told "a page beside a script's folder" "" bench/a.sh '# ../docs/TESTS.md'
told "a link" "" docs/README.md '[tests](TESTS.md#nightly), [a card](../bench/plants), [out](https://a.b/c.md), [here](#x)'
told "a link to nothing" "there is no ../src/gone/" docs/README.md '[gone](../src/gone/)'
# The folder of before.
told "an old script" "blood/bench/gone.sh is a name from before" scripts/pre-push 'blood/bench/gone.sh'
told "an old script that is there under its new name" "blood/bench/plants is a name from before" scripts/pre-push 'python3 blood/bench/plants'
told "an old page" "blood/GONE.md is a name from before" scripts/pre-push '# blood/GONE.md says why'
told "an old package" "../blood/scoot is a name from before" .github/workflows/a.yml 'cd ../blood/scoot'
told "an old package behind a variable" "/blood/scoot/ is a name from before" scripts/a 'ls "$top/blood/scoot/a.blood"'
told "the old folder in other words than those allowed" "blood/order is a name from before" scripts/release-pr 'path.startswith("blood/order")'
told "the words that are allowed" "" scripts/release-pr '    if path.startswith("blood/"):'
told "those words in another file" "blood/ is a name from before" scripts/a '    if path.startswith("blood/"):'
told "Blood's own folders" "" scripts/a 'https://github.com/anomalyco/blood/releases ~/.cache/blood/v1/pkgs $out/libexec/blood/share "$dir/blood/memory"'
[ $bad = 0 ] && echo "names.py: ok"
exit $bad
