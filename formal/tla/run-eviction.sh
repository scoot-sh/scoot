#!/usr/bin/env sh
# Model-check the output eviction/restore protocol in `ScootEviction.tla`.
# Default: three windows, three output ids, at most two live workspaces.
# `small`: two windows; finishes in minutes.
set -eu
cd "$(dirname "$0")"

config=ScootEviction.cfg
case "${1:-}" in
    ""|full) ;;
    small) config=ScootEvictionSmall.cfg ;;
    prefix|pre-fix) config=ScootEvictionPreFix.cfg ;;
    *.cfg) config=$1 ;;
    *) config=$1.cfg ;;
esac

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

mkdir -p states
metadir="states/$(date +%s)-$$"
mkdir -p "$metadir"

exec "$JAVA" -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -metadir "$metadir" \
    -workers auto -config "$config" ScootEviction.tla
