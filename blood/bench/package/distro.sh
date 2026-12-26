#!/usr/bin/env bash
# distro.sh: the packages for Debian, Fedora and Arch (nix/blood-distro.nix), each
# in a clean system of its own: installed, used, held against the Rust packages,
# removed. Rootless containers with a store of their own; the machine's
# packages and services are not touched. Pictures and logs go to OUT.
# usage: distro.sh PACKAGES OUT SYSTEM...
#   PACKAGES  what `nix build .#legacyPackages.SYSTEM.scoot-blood-distro.arm64` made
#   SYSTEM    debian12, ubuntu24, debian13, fedora43 or arch, with /amd64 for a foreign
#             machine under qemu (Arch has no other image): arch/amd64
#   STORE     a folder for the images (default: made, and deleted at the end)
# Needs Nix on Linux with user namespaces, newuidmap and newgidmap.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
[ $# -ge 3 ] || { sed -n '2,14s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2; }
packages=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); shift 2
. "$here/distro-pod.sh"
nfpm=$(nixpkgs nfpm nfpm); [ -n "$nfpm" ] || { echo "no nfpm from Nix" >&2; exit 2; }
mkdir "$work/rust"

# Something by the name of each Rust package with its program, to conflict with.
echo '#!/bin/sh' >"$work/rust/program"
for arch in arm64 amd64; do for kind in deb rpm archlinux; do
    printf '{"name":"scoot","arch":"%s","version":"0.9.0","release":"1","maintainer":"a <a@a>","description":"stand-in","contents":[{"src":"%s","dst":"/usr/bin/scoot"}]}' $arch "$work/rust/program" >"$work/rust/n.json"
    "$nfpm" package --config "$work/rust/n.json" --packager $kind --target "$work/rust/scoot-$arch.$kind" >/dev/null
done; done

bad=0
for system in "$@"; do
    name=${system%/*} arch=$native
    [[ $system != */* ]] || arch=${system#*/}
    case $name in
        debian12) image=docker.io/library/debian:12-slim kind=deb ;;
        debian13) image=docker.io/library/debian:13-slim kind=deb ;;
        ubuntu24) image=docker.io/library/ubuntu:24.04 kind=deb ;;
        fedora43) image=docker.io/library/fedora:43 kind=rpm ;;
        arch) image=docker.io/library/archlinux:base kind=archlinux ;;
        *) echo "no system $name" >&2; exit 2 ;;
    esac
    mkdir -p "$work/in" "$out/$name-$arch"; rm -rf "${work:?}/in/"* "$out/$name-$arch/"*
    case $kind in
        deb) cp "$packages"/*_"$arch".deb "$work/in" ;;
        rpm) cp "$packages"/*.rpm "$work/in" ;;
        archlinux) cp "$packages"/*.pkg.tar.zst "$work/in" ;;
    esac
    mkdir "$work/in/rust"; cp "$work/rust/scoot-$arch.$kind" "$work/in/rust/scoot.${kind/archlinux/pkg.tar.zst}"
    # Ubuntu's Xwayland (23.2) aborts where there is no such file, under the
    # scoot in Rust as well (blood/DISTRO.md). Nothing is drawn with it.
    device=(); [ $name != ubuntu24 ] || [ ! -e /dev/dri/renderD128 ] || device=(--device /dev/dri/renderD128)
    echo "== $name $arch"
    pod pull -q --arch "$arch" "$image" >/dev/null
    start "$arch" 3000 --shm-size 256m --stop-timeout 5 \
        -v "$work/in:/p:ro" -v "$root/packaging:/packaging:ro" -v "$root/resources:/resources:ro" -v "$root/crates/scootgreet/scripts:/crates/scootgreet/scripts:ro" \
        -v "$here/distro-inside.sh:/inside.sh:ro" -v "$out/$name-$arch:/out" "${device[@]}" "$image" bash /inside.sh "$kind" || bad=1
done
[ $bad = 0 ] || { echo "FAILED"; exit 1; }
