#!/usr/bin/env bash
# fonts-stay.sh: the tests of fonts that stay as they are, with /nix/store read-only for
# them alone, as NixOS has it. Elsewhere Nix leaves it writable, and no test there sees
# that a program leaves a font's outlines in its file. Inside `nix develop .#blood-ci`,
# on Linux, as root or with a sudo that asks nothing.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -n "${SCOOT_TEST_FONTS:-}" ] || { echo "fonts-stay: run it inside \`nix develop .#blood-ci\`" >&2; exit 2; }
root=()
[ "$(id -u)" = 0 ] || root=(sudo -n --preserve-env env "PATH=$PATH" "HOME=$HOME")
# Who called runs the tests: what they leave in the cache is theirs.
# shellcheck disable=SC2016
said=$("${root[@]}" unshare -m bash -euc '
    mount --bind /nix/store /nix/store
    mount -o remount,ro,bind /nix/store
    exec setpriv --reuid "$1" --regid "$2" --clear-groups scripts/blood-fresh blood test src/scootui/draw/still_tests.blood
' - "$(id -u)" "$(id -g)" 2>&1) || { printf '%s\n' "$said"; exit 1; }
printf '%s\n' "$said" | tail -n 1
grep -q 'passed=[1-9]' <<<"$said" || { echo "fonts-stay: no test ran" >&2; exit 1; }
