#!/usr/bin/env bash
# package.sh: the Nix packages of the programs in Blood, as they are installed.
# Builds them, then a second time from nothing to compare, and looks at what
# an install brings along. Needs Nix on Linux; run it from any folder.
# usage: package.sh [--once] [RUST_BIN_DIR]    with the Rust programs, --version must agree
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
again=yes; [ "${1:-}" = --once ] && { again=; shift; }
rust=${1:-}
bad=0; wrong() { echo "FAILED $*"; bad=$((bad + 1)); }
nix() { command nix --option accept-flake-config false "$@" 2> >(grep -v 'untrusted flake\|accept-flake-config\|uncommitted' >&2); }
# From a git checkout Nix takes what git knows. From a plain folder it copies
# everything, and Blood's store is hundreds of MB.
if [ -e .git ]; then from=$PWD; else
    [ ! -d blood/.blood ] || { echo "move blood/.blood away first: Nix would copy it"; exit 2; }
    from=path:$PWD
fi
all=$(nix build "$from#scoot-blood-all" --no-link --print-out-paths | head -1)
[ -z "$again" ] || timeout 1800 nix build --rebuild "$from#scoot-blood-all" --no-link || wrong "the second build differs from the first"
timeout 900 nix build "$from#scoot-blood-all.tests.fonts" --no-link || wrong "the bar finds no font on a stock NixOS"
bash blood/bench/package/order-test.sh || wrong "blood/link.sh"
# Lists that grow old (PACKAGE.md, "The order of functions") cost memory, and break nothing: a
# change that renames a function is only told, at night and before a release it is a fault.
said=$(command nix log "$all" 2>/dev/null | grep '^order/.* names are gone$\|^warning: order/') && echo "$said" || echo "no log of the build here: not known how old the lists in order/ are"
old=$(sed -n 's/^warning: //p' <<<"$said"); [ -z "$old" ] || if [ -n "$again" ]; then wrong "$old"; else sed "s/^/$([ -n "${GITHUB_ACTIONS:-}" ] && echo ::warning:: || echo 'warning: ')/" <<<"$old"; fi
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
for link in "$all"/bin/*; do
    name=$(basename "$link") file=$(readlink -f "$link"); package=${file%/bin/*}
    holds=$(command nix path-info -r "$package" 2>/dev/null)
    grep -E '/[a-z0-9]{32}-(blood-|clang|llvm-[0-9]|scoot-blood-packages)' <<<"$holds" && wrong "$name brings the compiler along"
    # The licenses of what is compiled in: Blood's own, and each protocol's.
    texts=$package/share/licenses/scoot-blood
    cmp -s NOTICE "$texts/NOTICE" && cmp -s LICENSE "$texts/LICENSE" && grep -q 'UNICODE LICENSE' "$texts/THIRD-PARTY-LICENSES" || wrong "$name lacks its licenses"
    for xml in blood/scoot-protocols/xml/*.xml; do grep -qx "$(basename "$xml"):" "$texts/THIRD-PARTY-LICENSES" || wrong "$name lacks the license of $(basename "$xml")"; done
    [ "$name" != scoot ] || grep -q -- '-xwayland-' <<<"$holds" || wrong "scoot does not bring Xwayland"
    size=$(command nix path-info -S "$package" 2>/dev/null | awk '{ printf "%.1f", $2 / 1e6 }')
    # A wrapper's own size says nothing.
    inner=$(dirname "$file")/.$(basename "$file")-wrapped
    [ ! -f "$inner" ] || file=$inner
    # Also what is opened by name while it runs lies where the program looks.
    places=$(grep -aoE '/nix/store/[a-z0-9]{32}-[^/:]+/lib' "$file" | sort -u)
    for library in $(grep -aoE 'lib[A-Za-z0-9_+-]+\.so\.[0-9]+' "$file" | sort -u); do
        found=; for place in $places; do [ ! -e "$place/$library" ] || found=yes; done
        [ -n "$found" ] || wrong "$name finds no $library"
    done
    printf '%-30s %9d bytes, closure %6s MB, %d paths\n' "$name" "$(stat -c %s "$file")" "$size" "$(wc -l <<<"$holds")"
    case $name in scootlock-check | scoot-look) continue ;; esac
    told=$(env -i "$link" --version 2>&1) || wrong "$name --version ends with $?"
    [[ $told == "$name $version"* ]] || wrong "$name says $told, not $version"
    [ -z "$rust" ] || [ ! -x "$rust/$name" ] || [ "$told" = "$("$rust/$name" --version 2>&1)" ] || wrong "$name: Rust says $("$rust/$name" --version 2>&1)"
done
echo "$bad wrong"; [ $bad = 0 ]
