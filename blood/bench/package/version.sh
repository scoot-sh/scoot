#!/usr/bin/env bash
# version.sh: what blood/label.sh calls a build, in repositories made up here.
# The rules are those of crates/scoot-version/build_label.rs.
# usage: version.sh [LABEL_SH]
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
label=$(realpath "${1:-$here/../../label.sh}")
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=a GIT_AUTHOR_EMAIL=a@a GIT_COMMITTER_NAME=a GIT_COMMITTER_EMAIL=a@a
bad=0 ran=0
is() { # NAME WANTED(a pattern) ROOT
    ran=$((ran + 1))
    local got; got=$(LABEL_ROOT=$3 "$label") || got="exit $?"
    # shellcheck disable=SC2053
    [[ $got == $2 ]] || { echo "FAILED $1: $got, not $2"; bad=$((bad + 1)); }
}
tree() { mkdir -p "$1"; printf '[package]\nname = "x"\n[workspace.package]\nversion = "%s"\n[dependencies]\nversion = "9.9.9"\n' "$2" >"$1/Cargo.toml"; }
repo() { tree "$1" "$2"; git -C "$1" init -q; git -C "$1" add -A; more "$1"; }
more() { git -C "$1" commit -q --allow-empty -m c; }
sha() { git -C "$1" rev-parse --short=7 HEAD; }

tree "$T/plain" 0.9.0;                          is "no git" 0.9.0 "$T/plain"
repo "$T/new" 0.9.0; more "$T/new";             is "no tag: all commits" "0.9.0+2.g$(sha "$T/new")" "$T/new"
repo "$T/at" 0.9.0; git -C "$T/at" tag v0.9.0;  is "at the tag" 0.9.0 "$T/at"
more "$T/at"; more "$T/at";                     is "after it" "0.9.0+2.g$(sha "$T/at")" "$T/at"
git -C "$T/at" tag v0.10.0-rc.1;                is "a pre-release tag is none" "0.9.0+2.g$(sha "$T/at")" "$T/at"
git -C "$T/at" tag nightly;                     is "nor is another word" "0.9.0+2.g$(sha "$T/at")" "$T/at"
# The version was raised and the tag not made yet: the last release counts.
repo "$T/up" 0.9.0; git -C "$T/up" tag v0.8.1; more "$T/up"
is "raised, not tagged" "0.8.1+1.g$(sha "$T/up")" "$T/up"
repo "$T/odd" 0.9.0; git -C "$T/odd" tag v0.8.1
is "another version's tag, right here" "0.8.1+0.g$(sha "$T/odd")" "$T/odd"
tree "$T/up/inner" 0.9.0;                       is "unpacked inside another repository" 0.9.0 "$T/up/inner"

# With a command it builds under that name, and the file is as before,
# also when the command fails.
cp -r "$(dirname "$label")/scootkit/version.blood" "$T/before" 2>/dev/null || cp "$here/../../scootkit/version.blood" "$T/before"
mkdir -p "$T/copy/blood/scootkit"; cp "$label" "$T/copy/blood/label.sh"; cp "$T/before" "$T/copy/blood/scootkit/version.blood"
tree "$T/copy" 1.2.3
told=$("$T/copy/blood/label.sh" cat "$T/copy/blood/scootkit/version.blood"); ran=$((ran + 3))
case $told in *'"1.2.3"'*) ;; *) echo "FAILED the build does not see its name"; bad=$((bad + 1));; esac
if "$T/copy/blood/label.sh" false; then echo "FAILED a failed build passes"; bad=$((bad + 1)); fi
cmp -s "$T/before" "$T/copy/blood/scootkit/version.blood" || { echo "FAILED version.blood is changed"; bad=$((bad + 1)); }
echo "$((ran - bad)) of $ran as wanted"; [ $bad = 0 ]
