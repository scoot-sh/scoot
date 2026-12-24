#!/usr/bin/env bash
# distro-tests.sh PACKAGE...: the tests of these folders of blood/, compiled and
# run as x86-64 programs in a clean Debian 13 (amd64), by the x86-64 compiler of
# nix/blood.nix; on another machine under qemu-user, which is slow.
#   STORE     a folder for the images, as for distro.sh (needed)
#   PATIENCE  seconds for each folder (default: 1500)
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
[ $# -ge 1 ] && [ -n "${STORE:-}" ] || { sed -n '2,7s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2; }
version=$(sed -n 's/^  version = "\(.*\)";/\1/p' "$root/nix/blood.nix")
sum=$(sed -n '/x86_64-linux = {/,/}/s/.*sha256 = "\(.*\)";/\1/p' "$root/nix/blood.nix")
url=https://github.com/anomalyco/blood/releases/download/v$version/blood-$version-linux-x86_64.tar.gz
archive=$(nix store prefetch-file --json --hash-type sha256 --expected-hash "$(nix hash convert --hash-algo sha256 --to sri "$sum")" "$url" | sed 's/.*"storePath":"\([^"]*\)".*/\1/')
. "$here/distro-pod.sh"
cat >"$work/inside.sh" <<'E'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive HOME=/root BLOOD_JOBS=4 BLOOD_CC=clang
{ apt-get update; apt-get install -y --no-install-recommends clang lld libc6-dev libxkbcommon-dev libpam0g-dev git ca-certificates; } >/tmp/apt 2>&1 || { tail /tmp/apt; exit 1; }
mkdir /opt/blood /work; tar -xzf /blood.tar.gz -C /opt/blood; cp -r /src/. /work; cd /work
export PATH=/opt/blood:$PATH
echo "$(uname -m), $(blood --version | head -1)"; blood pkg fetch >/tmp/fetch 2>&1 || { tail /tmp/fetch; exit 1; }
bad=0
for p in "$@"; do
    s=$SECONDS; (cd "$p"; timeout "$PATIENCE" blood test . --timeout 300) >/tmp/out 2>&1 || bad=1
    grep -iE '^(fail|refused|error)' /tmp/out | head -5 || true
    echo "$p: $(tail -1 /tmp/out | cut -c1-300) ($((SECONDS - s)) s)"
done
exit $bad
E
tar -C "$root/blood" --exclude .blood -cf "$work/src.tar" .; mkdir "$work/src"; tar -C "$work/src" -xf "$work/src.tar"
image=docker.io/library/debian:13-slim
pod pull -q --arch amd64 "$image" >/dev/null
start amd64 $((${PATIENCE:-1500} * $# + 1200)) -e PATIENCE="${PATIENCE:-1500}" -v "$archive:/blood.tar.gz:ro" -v "$work/src:/src:ro" \
    -v "$work/inside.sh:/inside.sh:ro" "$image" bash /inside.sh "$@"
