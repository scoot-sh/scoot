#!/usr/bin/env sh
# Check the Lean model and every proof in ScootLayout.lean.
set -eu
cd "$(dirname "$0")"

if [ -z "${LEAN:-}" ]; then
    LEAN=$(command -v lean 2>/dev/null || true)
fi
if [ -z "${LEAN:-}" ]; then
    LEAN=$(ls -d "$HOME"/.local/share/scoot-formal/lean-*/bin/lean 2>/dev/null | head -n 1 || true)
fi
if [ -z "${LEAN:-}" ]; then
    echo "no lean found: set LEAN, or run formal/scripts/fetch-tools.sh" >&2
    exit 1
fi
exec "$LEAN" ScootLayout.lean
