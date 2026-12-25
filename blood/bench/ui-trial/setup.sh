#!/usr/bin/env bash
# setup.sh COMMIT: puts the packages the panels use, as of that commit in kit/.
set -eu
cd "$(dirname "$0")"; rm -rf kit; mkdir kit
git archive "$1:blood" scootkit scootui scoot-look scoot-secret scoot-common scoot-prove | tar x -C kit
