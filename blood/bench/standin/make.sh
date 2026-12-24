#!/usr/bin/env bash
# Builds standin.so into FILE. Needs cc and the headers of libinput, libseat and
# libudev, whose folders it finds in the Nix store when INCLUDES names none.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ -z "${INCLUDES:-}" ]; then
    for p in libinput-1 seatd-0 systemd-minimal-libs; do
        d=$(for x in /nix/store/*-$p*-dev; do [ -d "$x/include" ] && echo "$x"; done | head -1)
        INCLUDES="${INCLUDES:-} -I$d/include"
    done
fi
# Its name is that of all three libraries it stands for.
cc -std=gnu11 -O1 -g -Wall -Wextra -Wno-sign-compare -Wno-missing-field-initializers -shared -fPIC $INCLUDES "$here/standin.c" -o "$1" -lpthread
