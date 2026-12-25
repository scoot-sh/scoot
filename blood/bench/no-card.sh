#!/usr/bin/env bash
# Runs a command that sees no DRM device but the render node. Mesa, finding no
# real GPU, opens /dev/dri/card0 by itself, and that one belongs to whoever
# drives the screen.
#   no-card.sh COMMAND...      NODE= leaves out the render node too
# CARD=/dev/dri/cardN lets one card in, as /tmp/blood-fence-card.
set -eu
node=${NODE-/dev/dri/renderD128}
bwrap=$(command -v bwrap || ls /nix/store/*bubblewrap*/bin/bwrap | head -1)
export LD_LIBRARY_PATH=${GL_LIBS:-$(ls -d /nix/store/*libglvnd-1.7.0/lib | head -1)}
# GPU tests run only in here.
export SCOOT_TEST_GPU=1
# Without the folder there is nothing to hide, and no right to make it.
[ -e /dev/dri ] && hide=(--tmpfs /dev/dri) || hide=()
exec "$bwrap" --dev-bind / / "${hide[@]}" ${node:+--dev-bind "$node" "$node"} ${CARD:+--dev-bind "$CARD" /tmp/blood-fence-card} -- "$@"
