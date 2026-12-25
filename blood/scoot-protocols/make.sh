#!/usr/bin/env bash
# Makes blood/scoot/protocol/*.blood again from xml/. With --check, only says
# whether what is checked in is what would be made.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Built outside the workspace: there, a broken file among those it makes would
# keep it from being built.
mkdir "$work/gen" "$work/out"
cp main.blood parse.blood print.blood "$work/gen/"
# What only its tests need is not there.
grep -v '^    test_deps:' package.blood > "$work/gen/package.blood"
(export BLOOD_DB="$work/store"; cd "$work/gen" && blood pkg lock && blood build scoot_protocols.main -o ../run) > "$work/said" 2>&1 || { cat "$work/said" >&2; exit 1; }
"$work/run" xml "$work/out"
if [ "${1:-}" = --check ]; then
    diff -r "$work/out" ../scoot/protocol && echo "up to date"
else
    mkdir -p ../scoot/protocol
    cp "$work"/out/* ../scoot/protocol/
fi
