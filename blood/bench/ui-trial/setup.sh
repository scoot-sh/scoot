#!/usr/bin/env bash
# setup.sh COMMIT: puts scootkit, scootui and scoot-look of that commit in kit/.
set -eu
cd "$(dirname "$0")"; rm -rf kit; mkdir kit
git archive "$1:blood" scootkit scootui scoot-look | tar x -C kit
