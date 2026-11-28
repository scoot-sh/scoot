#!/usr/bin/env bash
# Check lab-exported looks against scoot's Nix modules.
#
#   scripts/check-nix-export.sh BUNDLE_DIR...
#
# Each BUNDLE_DIR holds what the lab's bundle export writes: look.toml,
# look.nix, the wallpaper and (optionally) wallpaper.scene.json. For each:
#
# 1. `nix-instantiate --parse look.nix` (it is valid Nix);
# 2. a module evaluation (scripts/check-nix-export.nix) of the repository's
#    home-manager modules (home.nix, scootbar-home, scootlaunch-home,
#    scootnotify-home) with the option stubs nix/tests.nix uses for
#    home-manager's own options, plus the bundle's look.nix: every option
#    path it sets must exist and type-check, no assertion may fail, the
#    catalog must link the folder under its manifest name, the declared
#    default must be that name, the wallpaper must sit beside look.toml,
#    and the bar, launcher and notify TOML files must render.
#
# Not covered: building the catalog render (scoot-look runs at build time;
# `pnpm parity` checks the same look.toml against scoot-look), and the real
# home-manager's own options (stubbed, as in nix/tests.nix).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
[ $# -gt 0 ] || { echo "usage: $0 BUNDLE_DIR..." >&2; exit 2; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

dirs=()
for d in "$@"; do
  d=$(cd "$d" && pwd)
  nix-instantiate --parse "$d/look.nix" > /dev/null
  echo "parse ok: $d/look.nix"
  dirs+=("$d")
done

# The stubs nix/tests.nix declares for home-manager's options, extracted
# verbatim (baseStubs and homeStubs), so this check tracks that harness.
{
  echo '{ lib, pkgs }:'
  echo 'let'
  awk '/^  baseStubs = \{$/ {on=1} /^  nixosStubs = \{$/ {on=0} on' "$repo/nix/tests.nix"
  echo 'in { inherit baseStubs homeStubs; }'
} > "$tmp/stubs.nix"
grep -q 'homeStubs = {' "$tmp/stubs.nix" || { echo "could not extract the stubs from nix/tests.nix" >&2; exit 1; }

joined=$(IFS=:; echo "${dirs[*]}")
# Arguments travel as environment variables, so no path needs quoting in Nix.
SCOOT_REPO="$repo" SCOOT_STUBS="$tmp/stubs.nix" SCOOT_BUNDLES="$joined" \
  nix eval --impure --json --expr \
  "import $here/check-nix-export.nix { repo = builtins.getEnv \"SCOOT_REPO\"; stubs = builtins.getEnv \"SCOOT_STUBS\"; bundles = builtins.getEnv \"SCOOT_BUNDLES\"; }"
echo
echo "eval ok: ${#dirs[@]} bundle(s) evaluated against nix/modules/home.nix"
