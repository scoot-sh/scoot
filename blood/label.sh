#!/usr/bin/env bash
# What a build of this checkout is called: 0.9.0 at the tag v0.9.0 or without
# git, else 0.9.0+14.g615608c, 14 commits after the last release.
# usage: label.sh                 prints it
#        label.sh COMMAND [ARGS]  runs a build with it as scootkit's VERSION
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=${LABEL_ROOT:-$(dirname "$here")}

label() {
    local version top told count
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
    # A tree inside someone else's repository has no history of its own.
    top=$(git -C "$root" rev-parse --show-toplevel 2>/dev/null) || top=
    if [ -z "$top" ] || [ ! "$top" -ef "$root" ]; then echo "$version"; return; fi
    told=$(git -C "$root" describe --tags --long --abbrev=7 --match 'v[0-9]*' --exclude 'v*-*' 2>/dev/null) || told=
    if [[ $told =~ ^v([0-9]+\.[0-9]+\.[0-9]+)-([0-9]+)-g([0-9a-f]+)$ ]]; then
        if [ "${BASH_REMATCH[2]}" = 0 ] && [ "${BASH_REMATCH[1]}" = "$version" ]; then echo "$version"; return; fi
        echo "${BASH_REMATCH[1]}+${BASH_REMATCH[2]}.g${BASH_REMATCH[3]}"; return
    fi
    count=$(git -C "$root" rev-list --count HEAD 2>/dev/null) || { echo "$version"; return; }
    echo "$version+$count.g$(git -C "$root" rev-parse --short=7 HEAD)"
}

if [ $# = 0 ]; then label; exit; fi
file=$here/scootkit/version.blood
kept=$(mktemp)
cp "$file" "$kept"
trap 'cp "$kept" "$file"; rm -f "$kept"' EXIT
sed -i.old "s/VERSION: str = \".*\"/VERSION: str = \"$(label)\"/" "$file"
rm -f "$file.old"
"$@"
