#!/usr/bin/env bash
# Runs a command as this user on the kernel's pretended card (vkms) with a seat
# of its own. In the room there is no other card that shows anything, no input
# device and no terminal, and the system is read-only, so the machine's own
# screen and seat cannot be reached, by mistake either.
#   sudo modprobe vkms enable_cursor=1 enable_overlay=1 enable_writeback=1
#   vkms-room.sh COMMAND...
# With enable_cursor=0 it is as Apple's: the pointer has to go on an overlay.
# CARD names another card (such as card0), which nobody else may be using.
# SEATD names seatd, or vkms-seat.py's stand-in for it. ALSO names one more
# device to let in. BESIDE=1 lets the room see the processes outside, which Rust's
# scoot cannot do without once a program from outside asks for more than a window,
# and udev's notes, without which it does not hear of a plug. Needs sudo, for the room and the seat; COMMAND has no more
# rights than this user. One room at a time has a card: the next one waits for
# /tmp/blood-CARD.lock, unless whoever started it holds that already.
set -u
card=${CARD:-}
[ -n "$card" ] || for c in /sys/class/drm/card[0-9]; do [ "$(basename "$(readlink -f "$c/device/driver" 2> /dev/null)")" = vkms ] || [ -e /sys/devices/faux/vkms/drm/"$(basename "$c")" ] && card=$(basename "$c"); done
[ -n "$card" ] || { echo "vkms is not loaded" >&2; exit 1; }
seatd=${SEATD:-$(command -v seatd || ls /nix/store/*-seatd-*/bin/seatd 2> /dev/null | head -1)}
[ -x "$seatd" ] || { echo "there is no seatd" >&2; exit 1; }
bwrap=$(command -v bwrap || ls /nix/store/*bubblewrap*/bin/bwrap | head -1)
lock=/tmp/blood-$card.lock; touch "$lock"; ours=; p=$$
while [ "$p" -gt 1 ]; do
    for f in /proc/"$p"/fd/*; do [ "$(readlink "$f" 2> /dev/null)" = "$lock" ] && ours=1; done
    p=$(sed 's/.*) . //; s/ .*//' "/proc/$p/stat")
done
# Nothing that stays behind may keep it: the descriptor is not handed on.
[ -n "$ours" ] || { exec 9> "$lock"; flock 9 || exit 1; }
echo "the room has $card" >&2
# A scene that pulls the plug may be cut off before it plugs it in again.
plugged() {
    for s in /sys/class/drm/"$card"-Virtual-*/status; do
        [ "$(cat "$s" 2> /dev/null)" != disconnected ] || sudo -n sh -c "echo detect > $s; echo change > /sys/class/drm/$card/uevent"
    done
}
plugged
room=$(mktemp -d /tmp/blood-vkms.XXXXXX); chmod 755 "$room"
trap 'plugged; rm -rf "$room"' EXIT
seat=$(stat -c '%i %U' /run/seatd.sock 2> /dev/null)
export -p | grep -v ' SUDO' > "$room/env"
printf '%q ' "$@" > "$room/command"
cat > "$room/inside" << 'E'
room=$1 seatd=$2 uid=$3 gid=$4 where=$5
# seatd always listens at /run/seatd.sock, and first removes what is there. It
# must never see the machine's.
if [ -e /run/seatd.sock ] || [ -w /etc ]; then echo "the room is not closed" >&2; exit 1; fi
SEATD_VTBOUND=0 "$seatd" -u "$(id -nu "$uid")" > "$room/seatd.log" 2>&1 & s=$!
for _ in $(seq 60); do [ -S /run/seatd.sock ] && break; sleep .05; done
[ -S /run/seatd.sock ] || { echo "seatd did not start" >&2; cat "$room/seatd.log" >&2; exit 1; }
setpriv --reuid "$uid" --regid "$gid" --init-groups --inh-caps=-all bash -c '. "$1/env"; cd "$2"; unset SEATD_SOCK; export LIBSEAT_BACKEND=seatd; eval "$(cat "$1/command")"' inside "$room" "$where"
e=$?
kill $s; wait $s 2> /dev/null
exit $e
E
pids=--unshare-pid; [ -z "${BESIDE:-}" ] || pids=
sudo -n "$bwrap" --die-with-parent $pids --ro-bind / / --dev /dev --perms 0755 --dir /dev/dri --proc /proc \
    --tmpfs /run --ro-bind /run/current-system /run/current-system --ro-bind-try /run/opengl-driver /run/opengl-driver \
    ${BESIDE:+--ro-bind-try /run/udev /run/udev} \
    --bind /tmp /tmp --bind "$HOME" "$HOME" \
    --dev-bind "/dev/dri/$card" "/dev/dri/$card" --dev-bind-try /dev/udmabuf /dev/udmabuf --dev-bind-try /dev/dri/renderD128 /dev/dri/renderD128 ${ALSO:+--dev-bind "$ALSO" "$ALSO"} \
    -- bash "$room/inside" "$room" "$seatd" "$(id -u)" "$(id -g)" "$PWD" 9>&-
e=$?
# The machine's own seat must be as it was.
[ "$seat" = "$(stat -c '%i %U' /run/seatd.sock 2> /dev/null)" ] || { echo "/run/seatd.sock IS NOT WHAT IT WAS" >&2; exit 99; }
exit $e
