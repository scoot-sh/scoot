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
    arm64) lean_asset=lean-4.36.0-darwin_aarch64.tar.zst ;;
    x86_64) lean_asset=lean-4.36.0-darwin.tar.zst ;;
    *) echo "unsupported macOS architecture: $arch" >&2; exit 1 ;;
    esac
    ;;
Linux)
    case "$arch" in
    x86_64) lean_asset=lean-4.36.0-linux.tar.zst ;;
    aarch64) lean_asset=lean-4.36.0-linux_aarch64.tar.zst ;;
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

if [ ! -f "$(dirname "$0")/../tla/tla2tools.jar" ]; then
    echo "fetching tla2tools.jar 1.7.4"
    curl -L -o "$(dirname "$0")/../tla/tla2tools.jar" \
        "https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar"
fi

echo "tools are in $ROOT"
