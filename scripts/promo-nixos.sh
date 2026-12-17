#!/usr/bin/env bash
# The host's half of `nix run .#promo`: scripts/promo-shots.sh, run inside a
# NixOS VM built from this flake (nix/promo.nix), so fastfetch shows NixOS
# because it is NixOS. How to run it: dev/promo-shots.md.
#
#   nix run .#promo -- [--only NAME[,NAME...]] stills|clips|all LOOK OUT
#
# Run it from a scoot checkout with no uncommitted changes: the VM gets a
# copy of HEAD's files and its last commits. The new set lands in OUT/LOOK
# beside the ones promo-shots.sh made there. SIZES, CLIP_SIZE, SETTLE and
# PROMO_COMMIT mean what they do to promo-shots.sh.
#
# Set by nix/promo.nix: PROMO_VM, the VM's test driver.
# For tests: PROMO_KVM, the KVM device (default /dev/kvm).
set -euo pipefail

die() { echo "promo-nixos: $*" >&2; exit 1; }
usage="usage: nix run .#promo -- [--only NAME[,NAME...]] stills|clips|all LOOK OUT"
MARKER=.promo-shots

args=() ONLY=""
while [ $# -gt 0 ]; do
  case "$1" in
    --only) ONLY=${2:?$usage}; shift 2 ;;
    --only=*) ONLY=${1#--only=}; shift ;;
    --*) die "the VM run takes no '$1' (scripts/promo-shots.sh may); $usage" ;;
    *) break ;;
  esac
done
[ $# -eq 3 ] || die "$usage"
MODE=$1 LOOK=$2 OUT=$3
case "$MODE" in stills|clips|all) ;; *) die "$usage" ;; esac
[ -z "$ONLY" ] || args+=("--only=$ONLY")
args+=("$MODE" "$LOOK")

REPO=$(git rev-parse --show-toplevel 2>/dev/null) && [ -f "$REPO/scripts/promo-shots.sh" ] ||
  die "run it from a scoot checkout"
bash "$REPO/scripts/promo-shots.sh" --check-request "$MODE" "$ONLY" || exit 1
case "$LOOK" in */* | . | ..) die "the VM run takes a shipped look's name, not a path" ;; esac
[ -f "$REPO/looks/$LOOK/look.toml" ] || die "no shipped look named '$LOOK' in $REPO/looks"
[ -z "$(git -C "$REPO" status --porcelain --untracked-files=no)" ] ||
  die "$REPO has uncommitted changes, and the VM shoots HEAD; commit or stash them first"
COMMIT=""
if [ -n "${PROMO_COMMIT:-}" ]; then
  COMMIT=$(git -C "$REPO" rev-parse --verify --quiet "$PROMO_COMMIT^{commit}") ||
    die "PROMO_COMMIT '$PROMO_COMMIT' is not a commit in $REPO"
fi

# promo-shots.sh's own rule, checked before the VM boots: it never writes
# into a look directory that holds something it did not make.
LOOKDIR=$OUT/$LOOK
entries=()
if [ -d "$LOOKDIR" ]; then shopt -s nullglob dotglob; entries=("$LOOKDIR"/*); shopt -u nullglob dotglob; fi
if { [ -e "$LOOKDIR" ] && [ ! -d "$LOOKDIR" ]; } || { [ ! -f "$LOOKDIR/$MARKER" ] && [ ${#entries[@]} -gt 0 ]; }; then
  die "$LOOKDIR holds files promo-shots did not make (no $MARKER); pick another OUT"
fi
[ ! -L "$LOOKDIR/runs" ] || die "$LOOKDIR/runs is a symlink; not using it"

# Without KVM qemu emulates the CPU: stills only come out slowly, but a
# clip's motion would stutter from start to end.
if [ ! -w "${PROMO_KVM:-/dev/kvm}" ]; then
  [ "$MODE" = stills ] || die "clips need KVM, and ${PROMO_KVM:-/dev/kvm} is missing or not writable"
  echo "promo-nixos: no KVM, so the VM is emulated and slow" >&2
fi

SCRATCH=$(mktemp -d "${TMPDIR:-/tmp}/scoot-promo-vm-XXXXXX")
trap 'rm -rf "$SCRATCH"' EXIT

# What goes in: the checkout, as a clone holding only the commits the apps
# show, and the arguments, as a file the guest sources.
IN=$SCRATCH/input
mkdir -p "$IN" "$SCRATCH/result"
git init -q "$IN/repo"
# Or a fetch repacks it in the background while tar reads it.
git -C "$IN/repo" config maintenance.auto false
git -C "$IN/repo" fetch -q --depth=9 "$REPO" HEAD
git -C "$IN/repo" checkout -q --detach FETCH_HEAD
[ -z "$COMMIT" ] || git -C "$IN/repo" fetch -q --depth=9 "$REPO" "$COMMIT"
rm -f "$IN/repo/.git/FETCH_HEAD" # it names this machine's path
{
  printf 'args=('; printf '%q ' "${args[@]}"; printf ')\n'
  for name in SIZES CLIP_SIZE SETTLE; do
    [ -z "${!name:-}" ] || printf 'export %s=%q\n' "$name" "${!name}"
  done
  [ -z "$COMMIT" ] || printf 'export PROMO_COMMIT=%q\n' "$COMMIT"
} >"$IN/arguments"
tar -C "$IN" -cf "$SCRATCH/input.tar" .

# The driver keeps the VM's disk and sockets in XDG_RUNTIME_DIR, else TMPDIR.
rc=0
XDG_RUNTIME_DIR=$SCRATCH TMPDIR=$SCRATCH PROMO_INPUT=$SCRATCH/input.tar \
  "${PROMO_VM:?set by nix/promo.nix}" --output_directory "$SCRATCH/result" || rc=$?

# What comes out: the guest's OUT. A failed run's partial set comes too, for
# its logs; latest then stays where it was.
[ -f "$SCRATCH/result/promo.tar" ] || die "the VM returned nothing (rc=$rc); $LOOKDIR is unchanged"
mkdir "$SCRATCH/made"
tar -C "$SCRATCH/made" -xf "$SCRATCH/result/promo.tar" --strip-components=1
made=$SCRATCH/made/$LOOK set=""
if [ -d "$made/runs" ]; then
  mkdir -p "$LOOKDIR/runs"
  cp "$made/$MARKER" "$LOOKDIR/$MARKER"
  shopt -s nullglob dotglob
  for dir in "$made"/runs/*; do
    [ ! -e "$LOOKDIR/runs/${dir##*/}" ] || die "$LOOKDIR/runs/${dir##*/} exists; not overwriting it"
    mv "$dir" "$LOOKDIR/runs/"
    set=${dir##*/}
  done
fi
[ $rc -eq 0 ] || die "the run in the VM failed (rc=$rc); latest is unchanged${set:+; logs in $LOOKDIR/runs/$set}"
[ -n "$set" ] || die "the VM made no set for $LOOK"
ln -sfn "runs/$set" "$LOOKDIR/.latest.new"
mv -T "$LOOKDIR/.latest.new" "$LOOKDIR/latest"
echo "promo-nixos: done: $LOOKDIR/runs/$set (and $LOOKDIR/latest)"
