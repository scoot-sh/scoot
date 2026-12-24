#!/usr/bin/env bash
# setup.sh COMMIT: puts scootkit and scootui of that commit in kit/.
set -eu
cd "$(dirname "$0")"; rm -rf kit; mkdir kit
git archive "$1:blood" scootkit scootui | tar x -C kit
