#!/usr/bin/env bash
# distro-tests.sh PACKAGE...: the tests of these folders of src/, compiled and
# run as x86-64 programs in a clean Debian 13 (amd64), by the x86-64 compiler of
# nix/blood.nix; on another machine under qemu-user, which is slow.
#   STORE     a folder for the images, as for distro.sh (needed)
#   ARCH      arm64 to compare with that (default: amd64)
#   PATIENCE  seconds for each folder (default: 1500), LIMIT for all of them:
#             what was done by then is not done again by the next run
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
[ $# -ge 1 ] && [ -n "${STORE:-}" ] || { sed -n '2,9s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2; }
case ${ARCH:=amd64} in amd64) host=x86_64 ;; arm64) host=aarch64 ;; *) echo "no architecture $ARCH" >&2; exit 2 ;; esac
version=$(sed -n 's/^  version = "\(.*\)";/\1/p' "$root/nix/blood.nix")
sum=$(sed -n "/$host-linux = {/,/}/"'s/.*sha256 = "\(.*\)";/\1/p' "$root/nix/blood.nix")
url=https://github.com/anomalyco/blood/releases/download/v$version/blood-$version-linux-${host/aarch64/arm64}.tar.gz
archive=$(nix store prefetch-file --json --hash-type sha256 --expected-hash "$(nix hash convert --hash-algo sha256 --to sri "$sum")" "$url" | sed 's/.*"storePath":"\([^"]*\)".*/\1/')
. "$here/distro-pod.sh"
image=docker.io/library/debian:13-slim
cat >"$work/prepare.sh" <<'E'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
{ apt-get update; apt-get install -y --no-install-recommends clang lld libc6-dev libxkbcommon-dev libx11-data libpam0g-dev git ca-certificates; apt-get clean; } >/tmp/apt 2>&1 || { tail /tmp/apt; exit 1; }
mkdir /opt/blood; tar -xzf /blood.tar.gz -C /opt/blood
E
# Made once: the system with the compiler in it.
ready=localhost/blood-tests-$ARCH:$version-$(sha256sum "$work/prepare.sh" | cut -c1-8)
if ! pod image exists "$ready"; then
    pod pull -q --arch "$ARCH" "$image" >/dev/null
    KEEP=blood-tests-$$ start "$ARCH" 1200 -v "$archive:/blood.tar.gz:ro" -v "$work/prepare.sh:/prepare.sh:ro" "$image" bash /prepare.sh
    pod commit -q "blood-tests-$$" "$ready" >/dev/null; pod rm "blood-tests-$$" >/dev/null
fi
cat >"$work/inside.sh" <<'E'
set -euo pipefail
# What was compiled stays in /kept, so that a run cut short goes on from there.
export HOME=/kept BLOOD_CC=clang BLOOD_DB=/kept/store PATH=/opt/blood:$PATH
mkdir /work; cp -r /src/. /work; cd /work/src
echo "$(uname -m), $(blood --version | head -1)"; blood pkg fetch >/tmp/fetch 2>&1 || { tail /tmp/fetch; exit 1; }
bad=0
for p in "$@"; do
    s=$SECONDS; timeout "$PATIENCE" blood test "$p" --timeout 300 >/tmp/out 2>&1 || bad=1
    cp /tmp/out "/kept/$p.log"
    # The names of those that failed; what they said is in STORE/kept-*/.
    grep "^  rerun: " /tmp/out | sed "s/^  rerun: blood test /  failed: /; s/ --engine.*//" || true
    echo "$p: $(tail -1 /tmp/out | cut -c1-300) ($((SECONDS - s)) s)"
done
exit $bad
E
# With what tests read beside src/.
tar -C "$root" --exclude .blood --exclude '*.md' -cf "$work/src.tar" -T "$root/bench/beside.txt" src bench workspace.blood package.lock; mkdir "$work/src"; tar -C "$work/src" -xf "$work/src.tar"
# Only for the very same sources: Blood 0.0.22 took old code for new after some edits (cache-edits.py).
same=$(cd "$work/src"; find . -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -c1-12)
kept=$store/kept-$ARCH-$same; mkdir -p "$kept"
fonts=${SCOOT_TEST_FONTS:-$(nix develop --option accept-flake-config false "path:$root#blood-ci" -c printenv SCOOT_TEST_FONTS 2>/dev/null)}
[ -f "$fonts/dejavu/DejaVuSans.ttf" ] || { echo "no fonts for the tests: set SCOOT_TEST_FONTS (bench/fonts.sh)" >&2; exit 2; }
start "$ARCH" "${LIMIT:-7200}" -e PATIENCE="${PATIENCE:-1500}" -e BLOOD_JOBS="${BLOOD_JOBS:-4}" -v "$work/src:/src:ro" -v "$kept:/kept" \
    -v "$work/inside.sh:/inside.sh:ro" -v "$fonts:/fonts:ro" -e SCOOT_TEST_FONTS=/fonts "$ready" bash /inside.sh "$@"
