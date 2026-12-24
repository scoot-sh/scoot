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
root=$(cd "$here/../.." && pwd)
[ $# -ge 3 ] || { sed -n '2,14s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2; }
packages=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); shift 2
work=$(mktemp -d); store=${STORE:-$work/store}
mkdir -p "$store/images" "$store/run" "$work/config/containers" "$work/rust"
# PACKAGE PROGRAM: the program from the flake's own nixpkgs.
nixpkgs() { local at; for at in $(nix build --no-link --print-out-paths --option accept-flake-config false --impure --expr "(builtins.getFlake \"path:$root\").inputs.nixpkgs.legacyPackages.\${builtins.currentSystem}.$1" 2>/dev/null); do [ ! -x "$at/bin/$2" ] || echo "$at/bin/$2"; done; }
podman=$(nixpkgs podman podman) nfpm=$(nixpkgs nfpm nfpm)
[ -n "$podman" ] && [ -n "$nfpm" ] || { echo "no podman or nfpm from Nix" >&2; exit 2; }
# Images come from the projects' own names on Docker Hub, over TLS.
echo '{"default":[{"type":"insecureAcceptAnything"}]}' >"$work/config/containers/policy.json"
export XDG_CONFIG_HOME=$work/config
pod() { "$podman" --root "$store/images" --runroot "$store/run" --cgroup-manager cgroupfs --events-backend none "$@"; }
finish() {
    # Files of other users in there can only be deleted from inside.
    if [ -z "${STORE:-}" ]; then pod system reset --force >/dev/null 2>&1 || "$podman" unshare rm -rf "$store" || true; fi
    "$podman" unshare rm -rf "$work" 2>/dev/null || rm -rf "$work"
}
trap finish EXIT

# Something by the name of each Rust package with its program, to conflict with.
echo '#!/bin/sh' >"$work/rust/program"
for arch in arm64 amd64; do for kind in deb rpm archlinux; do
    printf '{"name":"scoot","arch":"%s","version":"0.9.0","release":"1","maintainer":"a <a@a>","description":"stand-in","contents":[{"src":"%s","dst":"/usr/bin/scoot"}]}' $arch "$work/rust/program" >"$work/rust/n.json"
    "$nfpm" package --config "$work/rust/n.json" --packager $kind --target "$work/rust/scoot-$arch.$kind" >/dev/null
done; done

bad=0
for system in "$@"; do
    name=${system%/*} arch=arm64 emulate=()
    [ "$(uname -m)" != x86_64 ] || arch=amd64
    native=$arch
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
    run=(run --rm --arch "$arch" --init --shm-size 256m --stop-timeout 5
        -v "$work/in:/p:ro" -v "$root/packaging:/packaging:ro" -v "$root/crates/scootgreet/scripts:/crates/scootgreet/scripts:ro"
        -v "$here/distro-inside.sh:/inside.sh:ro" -v "$out/$name-$arch:/out" "$image" bash /inside.sh "$kind")
    echo "== $name $arch"
    pod pull -q --arch "$arch" "$image" >/dev/null
    if [ "$arch" = "$native" ]; then
        timeout 1500 "$podman" --root "$store/images" --runroot "$store/run" --cgroup-manager cgroupfs --events-backend none "${run[@]}" || bad=1
    else
        # The kernel keeps such a rule for a user namespace alone, so the machine
        # itself learns nothing of it.
        [ "$arch" = amd64 ] || { echo "only amd64 is emulated" >&2; exit 2; }
        qemu=$(nixpkgs pkgsStatic.qemu-user qemu-x86_64)
        [ -n "$qemu" ] || { echo "no qemu-user from Nix" >&2; exit 2; }
        # shellcheck disable=SC2016
        timeout 3000 "$podman" --root "$store/images" --runroot "$store/run" unshare bash -c '
            set -e; qemu=$1; shift
            mount -t binfmt_misc none /proc/sys/fs/binfmt_misc
            printf "%s" ":x86:M::\\x7fELF\\x02\\x01\\x01\\x00\\x00\\x00\\x00\\x00\\x00\\x00\\x00\\x00\\x02\\x00\\x3e\\x00:\\xff\\xff\\xff\\xff\\xff\\xfe\\xfe\\x00\\xff\\xff\\xff\\xff\\xff\\xff\\xff\\xff\\xfe\\xff\\xff\\xff:$qemu:FOCP" >/proc/sys/fs/binfmt_misc/register
            exec "$@"' x "$qemu" "$podman" --root "$store/images" --runroot "$store/run" --cgroup-manager cgroupfs --events-backend none "${run[@]}" || bad=1
    fi
done
[ $bad = 0 ] || { echo "FAILED"; exit 1; }
