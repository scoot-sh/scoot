#!/usr/bin/env bash
# build.sh BLOOD DIR: a workspace in DIR of the panel and the pkg/ui of a
# checkout of Blood in BLOOD. Blood 0.0.20 turns off inline assembly in the C of
# a package from outside, which pkg/ui's Linux host needs, so it builds only as
# source of the same workspace; layer surfaces are newer than 0.0.20 too.
set -eu
T=$(cd "$(dirname "$0")/.."; pwd) UP=$(readlink -f "$1"); mkdir -p "$2"; cd "$2"
mkdir -p pkg; for p in ui abi fuzzy verify; do rsync -a --delete "$UP/pkg/$p/" pkg/$p/; done
rsync -a "$T/items" "$T/panel" "$T/gpu" .
sed -i 's/Dep { name: "\([a-z]*\)", source: \.[A-Za-z]* *\({[^}]*}\)\?/Dep { name: "\1"/; s/, allow_callbacks: \[[^]]*\]//' items/package.blood panel/package.blood
echo 'Workspace { members: ["items", "panel", "gpu", "pkg/ui", "pkg/ui/authority", "pkg/ui/doc", "pkg/ui/handoff", "pkg/ui/render_plan", "pkg/ui/tokens", "pkg/abi", "pkg/fuzzy", "pkg/verify"] }' > workspace.blood
