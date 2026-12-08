#!/usr/bin/env sh
# Run the fast Kani harnesses against the real scoot-core layout source.
set -eu
cd "$(dirname "$0")"

if [ -z "${KANI_DRIVER:-}" ]; then
    KANI_DRIVER=$(command -v kani-driver 2>/dev/null || true)
fi
if [ -z "${KANI_DRIVER:-}" ]; then
    KANI_DRIVER=$(ls -d "$HOME"/.local/share/scoot-formal/kani-*/bin/kani-driver 2>/dev/null | head -n 1 || true)
fi
if [ -z "${KANI_DRIVER:-}" ]; then
    echo "no kani-driver found: set KANI_DRIVER, or run formal/scripts/fetch-tools.sh" >&2
    exit 1
fi
# kani-driver shells out to goto-cc/cbmc, which live beside it.
PATH=$(dirname "$KANI_DRIVER"):$PATH
export PATH

for harness in \
    proofs::column_width_never_panics \
    proofs::starts_one_column \
    proofs::starts_two_columns \
    proofs::starts_three_columns \
    proofs::scroll_into_view_clamps_and_reveals \
    proofs::scroll_into_view_reveals_an_oversized_span
do
    echo "=== $harness"
    "$KANI_DRIVER" src/lib.rs --harness "$harness" --default-unwind 10
done
