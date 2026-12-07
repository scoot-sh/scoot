#!/usr/bin/env sh
# Install the exact tool versions the formal trials were run with, outside the
# checkout. Linux and macOS are handled; the TLA+ jar and the JDK are handled
# by formal/tla/run.sh.
set -eu

ROOT=${SCOOT_FORMAL_TOOLS:-"$HOME/.local/share/scoot-formal"}
mkdir -p "$ROOT"

os=$(uname -s)
arch=$(uname -m)

case "$os" in
Darwin)
    case "$arch" in
    arm64) lean_asset=lean-4.36.0-darwin_aarch64.tar.zst; kani_asset=kani-0.68.0-aarch64-apple-darwin.tar.gz; kani_toolchain=nightly-2026-08-21-aarch64-apple-darwin ;;
    x86_64) lean_asset=lean-4.36.0-darwin.tar.zst; kani_asset=kani-0.68.0-x86_64-apple-darwin.tar.gz; kani_toolchain=nightly-2026-08-21-x86_64-apple-darwin ;;
    *) echo "unsupported macOS architecture: $arch" >&2; exit 1 ;;
    esac
    ;;
Linux)
    case "$arch" in
    x86_64) lean_asset=lean-4.36.0-linux.tar.zst; kani_asset=kani-0.68.0-x86_64-unknown-linux-gnu.tar.gz; kani_toolchain=nightly-2026-08-21-x86_64-unknown-linux-gnu ;;
    aarch64) lean_asset=lean-4.36.0-linux_aarch64.tar.zst; kani_asset=kani-0.68.0-aarch64-unknown-linux-gnu.tar.gz; kani_toolchain=nightly-2026-08-21-aarch64-unknown-linux-gnu ;;
    *) echo "unsupported Linux architecture: $arch" >&2; exit 1 ;;
    esac
    ;;
*)
    echo "unsupported operating system: $os" >&2
    exit 1
    ;;
esac

cd "$ROOT"

if [ ! -x "$ROOT"/lean-4.36.0-*/bin/lean ]; then
    echo "fetching Lean 4.36.0 ($lean_asset)"
    curl -L -o lean.tar.zst "https://github.com/leanprover/lean4/releases/download/v4.36.0/$lean_asset"
    tar --zstd -xf lean.tar.zst
fi

if [ ! -x "$ROOT"/kani-0.68.0/bin/kani-driver ]; then
    echo "fetching Kani 0.68.0 ($kani_asset)"
    curl -L -o kani.tar.gz "https://github.com/model-checking/kani/releases/download/kani-0.68.0/$kani_asset"
    tar xzf kani.tar.gz
fi

# Kani's bundle expects its matching rustc next to it.
if [ ! -e "$ROOT/kani-0.68.0/toolchain" ]; then
    rustup toolchain install "$kani_toolchain" --profile minimal
    ln -s "$(rustup toolchain list -v | awk -v t="$kani_toolchain" '$1 == t {print $2}')" "$ROOT/kani-0.68.0/toolchain"
fi

if [ ! -f "$(dirname "$0")/../tla/tla2tools.jar" ]; then
    echo "fetching tla2tools.jar 1.7.4"
    curl -L -o "$(dirname "$0")/../tla/tla2tools.jar" \
        "https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar"
fi

echo "tools are in $ROOT"
