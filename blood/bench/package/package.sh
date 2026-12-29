#!/usr/bin/env bash
# package.sh: the Nix packages of the programs in Blood, as they are installed.
# Builds them, then a second time from nothing to compare, and looks at what
# an install brings along. Needs Nix on Linux; run it from any folder.
# usage: package.sh [--once] [RUST_BIN_DIR]    with the Rust programs, --version must agree
#        package.sh --lists                    only warns of lists in order/ that are old, and stops nobody
# FROM is another flake to build than this checkout.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
again=yes; [ "${1:-}" = --once ] && { again=; shift; }
rust=${1:-}
bad=0; wrong() { echo "FAILED $*"; bad=$((bad + 1)); }
nix() { command nix --option accept-flake-config false "$@" 2> >(grep -v 'untrusted flake\|accept-flake-config\|uncommitted' >&2); }
# From a git checkout Nix takes what git knows. From a plain folder it copies
# everything, and Blood's store is hundreds of MB.
if [ -n "${FROM:-}" ]; then from=$FROM; elif [ -e .git ]; then from=$PWD; else
    [ ! -d blood/.blood ] || { echo "move blood/.blood away first: Nix would copy it"; exit 2; }
    from=path:$PWD
fi
# How old the lists in blood/order are, as the build counted it (PACKAGE.md, "The order of functions"). One that
# is far too old, or that nobody counted, is refused here; the package itself only warns of it.
lists() {
    local told; told=$(nix build "$from#scoot-blood-all^told" --no-link --print-out-paths) && [ -n "$told" ] || { echo "FAILED nobody counted how old the lists in blood/order are"; return; }
    # No package has scootctl; its list is for whoever builds it.
    local names; read -ra names <<<"$(basename -s .txt blood/order/*.txt | grep -vx scootctl | tr '\n' ' ')"
    bash blood/link.sh --held "$told" "${names[@]}" | grep -v '^  gone: ' || :
}
[ -z "${GITHUB_ACTIONS:-}" ] && here='warning: ' || here=::warning::
if [ "${1:-}" = --lists ]; then lists | sed -E "s/^(warning:|FAILED) /$here/"; exit 0; fi
all=$(nix build "$from#scoot-blood-all" --no-link --print-out-paths | head -1)
[ -z "$again" ] || timeout 1800 nix build --rebuild "$from#scoot-blood-all" --no-link || wrong "the second build differs from the first"
# CI's greeter and lab jobs take two programs that are built without the others.
[ -z "$again" ] || timeout 1800 nix build "$from#scoot-blood-all.tests.alone" --no-link || wrong "a program built alone differs from the package's"
timeout 900 nix build "$from#scoot-blood-all.tests.fonts" --no-link || wrong "the bar finds no font on a stock NixOS"
timeout 900 nix build "$from#scoot-blood-all.tests.site" --no-link -L || wrong "the site's help or keys, a look target or an add-on look (scripts/check-site-copy)"
timeout 900 nix build "$from#scoot-blood-all.tests.smoke" --no-link -L || wrong "scripts/smoke-test.sh"
[ -n "${ORDER_TEST:-}" ] || bash blood/bench/package/order-test.sh || wrong "blood/link.sh"
# A change that renames a function is only told; at night and before a release that is a fault too.
said=$(lists)
while read -r word line; do case $word in
    FAILED) wrong "$line" ;;
    warning:) if [ -n "$again" ]; then wrong "$line"; else echo "$here$line"; fi ;;
    *) echo "$word $line" ;;
esac; done <<<"$said"
version=$(<VERSION)
for link in "$all"/bin/*; do
    [ -e "$link" ] || { wrong "there is no program in $all"; break; }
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
