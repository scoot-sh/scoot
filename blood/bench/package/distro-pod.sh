# shellcheck shell=bash
# distro-pod.sh: rootless containers for distro.sh and distro-tests.sh, which
# source it with `root` (the repository) set. Gives `work` (deleted at the end),
# `pod` (podman) and `start ARCH SECONDS ARGUMENTS...` (podman run, under qemu-user
# if the machine is of another architecture; KEEP names a container that stays).
work=$(mktemp -d); store=${STORE:-$work/store}
mkdir -p "$store/images" "$store/run" "$work/config/containers"
# PACKAGE PROGRAM: the program from the flake's own nixpkgs.
nixpkgs() { local at; for at in $(nix build --no-link --print-out-paths --option accept-flake-config false --impure --expr "(builtins.getFlake \"path:$root\").inputs.nixpkgs.legacyPackages.\${builtins.currentSystem}.$1" 2>/dev/null); do [ ! -x "$at/bin/$2" ] || echo "$at/bin/$2"; done; }
podman=$(nixpkgs podman podman)
[ -n "$podman" ] || { echo "no podman from Nix" >&2; exit 2; }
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
native=arm64; [ "$(uname -m)" != x86_64 ] || native=amd64
start() { # ARCH SECONDS ARGUMENTS...
    local arch=$1 patience=$2 run=(run --rm); shift 2
    [ -z "${KEEP:-}" ] || run=(run --name "$KEEP")
    local own=("$podman" --root "$store/images" --runroot "$store/run" --cgroup-manager cgroupfs --events-backend none)
    if [ "$arch" = "$native" ]; then timeout "$patience" "${own[@]}" "${run[@]}" --timeout "$patience" --arch "$arch" --init "$@"; return; fi
    # The kernel keeps such a rule for a user namespace alone, so the machine
    # itself learns nothing of it.
    [ "$arch" = amd64 ] || { echo "only amd64 is emulated" >&2; exit 2; }
    # Debian 13's own, one file without libraries: Nix would build its for hours.
    qemu=$store/qemu-x86_64
    # One fetches it, also when two systems start at once.
    exec 9>"$store/qemu.lock"; flock 9
    [ -x "$qemu" ] || pod run --rm -v "$store:/to" docker.io/library/debian:13-slim bash -ec '
        cd /tmp; apt-get update; apt-get download qemu-user; dpkg-deb -x qemu-user_*.deb q; cp q/usr/bin/qemu-x86_64 /to/' >"$work/qemu.log" 2>&1 ||
        { cat "$work/qemu.log"; echo "no qemu-user from Debian" >&2; exit 2; }
    exec 9>&-
    # shellcheck disable=SC2016
    timeout "$patience" "$podman" --root "$store/images" --runroot "$store/run" unshare bash -c '
        set -e; qemu=$1; shift
        mount -t binfmt_misc none /proc/sys/fs/binfmt_misc
        [ -e /proc/sys/fs/binfmt_misc/x86 ] || printf "%s" ":x86:M::\\x7fELF\\x02\\x01\\x01\\x00\\x00\\x00\\x00\\x00\\x00\\x00\\x00\\x00\\x02\\x00\\x3e\\x00:\\xff\\xff\\xff\\xff\\xff\\xfe\\xfe\\x00\\xff\\xff\\xff\\xff\\xff\\xff\\xff\\xff\\xfe\\xff\\xff\\xff:$qemu:FOCP" >/proc/sys/fs/binfmt_misc/register
        exec "$@"' x "$qemu" "${own[@]}" "${run[@]}" --timeout "$patience" --arch "$arch" --init "$@"
}
