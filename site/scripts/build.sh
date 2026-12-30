#!/bin/sh
# Build the docs site into site/dist, and with --check run every gate on it.
#
#     site/scripts/build.sh [--check]
#
# Needs `redpen` (or its path in $REDPEN) at the version nix/redpen.nix pins,
# and Node; the gates also need Python 3.11+, bash and nix. With LAB=DIR the
# design lab's build is copied to dist/lab first, as nix/docs-site.nix does.
set -eu
cd "$(dirname "$0")/.."

rm -rf dist
"${REDPEN:-redpen}" build .
node scripts/finish.mjs
if [ -n "${LAB:-}" ]; then cp -r --no-preserve=mode "$LAB" dist/lab; fi
if [ "${1:-}" != --check ]; then exit 0; fi

failed=
for gate in check-audit check-llms check-md-links test-check-md-links \
    check-assets test-check-assets test-snippets test-snippet-names \
    check-nix test-tour-hero test-search test-polish test-page-script; do
    node "scripts/$gate.mjs" || failed="$failed $gate"
done
if [ -n "$failed" ]; then
    echo "build.sh: failed:$failed" >&2
    exit 1
fi
