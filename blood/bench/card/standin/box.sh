#!/usr/bin/env bash
# Runs a program with the stand-ins of standin.c in the places of libseat,
# libinput, libudev and the card. It sees no real device: /dev is a new one
# with null, zero and the like, /run and /sys/class are empty, and there is no
# terminal. Whatever goes wrong in there, no session of this machine is touched.
#   box.sh DIR COMMAND...       DIR has machine.sock and is /tmp's only part
#                               that can be written, beside the folder ALSO if named
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dir=$1; shift
bwrap=$(command -v bwrap || ls /nix/store/*bubblewrap*/bin/bwrap | head -1)
mkdir -p "$dir/lib" "$dir/run" "$dir/sys/class/tty/tty0" "$dir/sys/class/drm/card0/device" "$dir/dri"
[ -e "$dir/sys/class/tty/tty0/active" ] || echo tty2 > "$dir/sys/class/tty/tty0/active"
echo 1 > "$dir/sys/class/drm/card0/device/boot_vga"
: > "$dir/dri/card0"
for l in libseat.so.1 libinput.so.10 libudev.so.1; do ln -sf ../standin.so "$dir/lib/$l"; done
[ -e "$dir/standin.so" ] || cp "$STANDIN_SO" "$dir/standin.so"
# The card's node is a harmless one with a device number of its own, by which
# Rust knows its card again. It is never opened: the seat gives a stand-in.
# Whoever runs this may not have a way back to a terminal through it.
exec setsid -w "$bwrap" --die-with-parent --ro-bind / / --dev /dev --tmpfs /run --bind "$dir" "$dir" ${ALSO:+--bind "$ALSO" "$ALSO"} \
    --bind "$dir/dri" /dev/dri --dev-bind /dev/ptmx /dev/dri/card0 --bind "$dir/sys/class" /sys/class ${GPU_NODE:+--dev-bind "$GPU_NODE" "$GPU_NODE" --ro-bind "$(readlink -f /run/opengl-driver)" /run/opengl-driver} \
    --setenv STANDIN_SOCKET "$dir/machine.sock" --setenv XDG_RUNTIME_DIR "$dir/run" --unsetenv WAYLAND_DISPLAY --unsetenv SCOOT_SOCKET \
    --unsetenv DBUS_SESSION_BUS_ADDRESS --unsetenv SEATD_SOCK --setenv LD_PRELOAD "$dir/standin.so" --setenv LD_LIBRARY_PATH "$dir/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" -- "$@"
