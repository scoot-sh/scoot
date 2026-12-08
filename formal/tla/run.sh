#!/usr/bin/env sh
# Model-check the daemon claim protocol. `tamper` runs the variant where an
# external actor deletes the lock file; it is expected to find the boundary.
set -eu
cd "$(dirname "$0")"

if [ ! -f tla2tools.jar ]; then
    echo "missing tla2tools.jar: run formal/scripts/fetch-tools.sh" >&2
    exit 1
fi

if [ -z "${JAVA:-}" ]; then
    JAVA=$(command -v java 2>/dev/null || true)
fi
if [ -z "${JAVA:-}" ] || ! "$JAVA" -version >/dev/null 2>&1; then
    JAVA="$(nix build nixpkgs#jdk --print-out-paths --no-link)/bin/java"
fi

config=ScootBgClaim.cfg
if [ "${1:-}" = tamper ]; then
    config=ScootBgClaimTamper.cfg
fi
mkdir -p states
metadir="states/$(date +%s)-$$"
mkdir -p "$metadir"

exec "$JAVA" -cp tla2tools.jar tlc2.TLC -metadir "$metadir" -config "$config" ScootBgClaim.tla
