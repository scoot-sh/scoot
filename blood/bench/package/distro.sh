#!/usr/bin/env bash
# distro.sh: the packages for Debian, Fedora, openSUSE and Arch
# (nix/blood-distro.nix), in a clean system each: put over the Rust packages
# (nix/blood-rust-packages.nix), used, taken back to Rust, removed. Rootless containers with a store of their own; the machine's
# packages and services are not touched. Pictures and logs go to OUT.
# usage: distro.sh PACKAGES OUT SYSTEM...
#   PACKAGES  what `nix build .#legacyPackages.SYSTEM.scoot-blood-distro.arm64` made
#   SYSTEM    debian12, ubuntu24, debian13, fedora43, tumbleweed or arch, with /amd64 for a
#             foreign machine under qemu (Arch has no other image): arch/amd64
#   RUST      a folder with one of these for each architecture: arm64/{old,new}
#             (default: made by Nix)
#   STORE     a folder for the images (default: made, and deleted at the end)
# Needs Nix on Linux with user namespaces, newuidmap and newgidmap.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
[ $# -ge 3 ] || { sed -n '2,17s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2; }
packages=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); shift 2
. "$here/distro-pod.sh"
rust_of() { # ARCHITECTURE: the folder with the Rust packages for it
    if [ -n "${RUST:-}" ]; then realpath "$RUST/$1"; return; fi
    nix build --no-link --print-out-paths --option accept-flake-config false "path:$root#legacyPackages.$(uname -m)-linux.scoot-blood-distro.$1.rust"
}

bad=0
for system in "$@"; do
    name=${system%/*} arch=$native
    [[ $system != */* ]] || arch=${system#*/}
    case $name in
        debian12) image=docker.io/library/debian:12-slim kind=deb ;;
        debian13) image=docker.io/library/debian:13-slim kind=deb ;;
        ubuntu24) image=docker.io/library/ubuntu:24.04 kind=deb ;;
        fedora43) image=docker.io/library/fedora:43 kind=rpm ;;
        tumbleweed) image=docker.io/opensuse/tumbleweed:latest kind=suse ;;
        arch) image=docker.io/library/archlinux:base kind=archlinux ;;
        *) echo "no system $name" >&2; exit 2 ;;
    esac
    mkdir -p "$work/in" "$out/$name-$arch"; rm -rf "${work:?}/in/"* "$out/$name-$arch/"*
    rust=$(rust_of "$arch"); [ -d "$rust/old" ] || { echo "no Rust packages for $arch" >&2; exit 2; }
    mkdir -p "$work/in/rust"
    ours() { # FROM TO: this system's packages of a folder
        local p
        for p in "$1"/*; do case $kind:$p in
            deb:*_"$arch".deb | suse:*.suse.*.rpm | archlinux:*.pkg.tar.zst) cp "$p" "$2" ;;
            rpm:*.suse.*) ;;
            rpm:*.rpm) cp "$p" "$2" ;;
        esac; done
    }
    ours "$packages" "$work/in"
    for age in old new; do mkdir "$work/in/rust/$age"; ours "$rust/$age" "$work/in/rust/$age"; done
    # Ubuntu's Xwayland (23.2) aborts where there is no such file, under the
    # scoot in Rust as well (blood/DISTRO.md). Nothing is drawn with it.
    device=()
    if [ "$name" = ubuntu24 ]; then
        if [ -e /dev/dri/renderD128 ]; then device=(--device /dev/dri/renderD128)
        else device=(-e NO_X11=1); echo "ubuntu24: no X program is tried, there is no /dev/dri/renderD128 here"; fi
    fi
    echo "== $name $arch"
    pod pull -q --arch "$arch" "$image" >/dev/null
    start "$arch" 3000 --shm-size 256m --stop-timeout 5 \
        -v "$work/in:/p:ro" -v "$root/packaging:/packaging:ro" -v "$root/resources:/resources:ro" -v "$root/crates/scootgreet/scripts:/crates/scootgreet/scripts:ro" \
        -v "$here/distro-inside.sh:/inside.sh:ro" -v "$out/$name-$arch:/out" "${device[@]}" "$image" bash /inside.sh "$kind" || bad=1
done
[ $bad = 0 ] || { echo "FAILED"; exit 1; }
