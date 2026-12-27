#!/usr/bin/env bash
# as-other.sh COMMAND...: runs COMMAND as a user that nobody is (OTHER, 2042), in a folder of its
# own that is gone afterwards. For trials that use up what the system counts by user: descriptors on
# their way, processes. The variables of the scripts here go along. Only COMMAND sees an account of
# that number, as a locker locks for nobody without one. Asks sudo.
set -eu
U=${OTHER:-2042}; ! getent passwd $U > /dev/null || { echo "as-other.sh: $U is somebody: not run" >&2; exit 9; }
# One at a time: at its end each kills whatever runs as that user.
exec 9> "/tmp/as-other.$U.lock"; flock 9
D=$(mktemp -d /tmp/u$U.XXXX); mkdir -m 700 $D/run
{ cat /etc/passwd; echo "u$U:x:$U:$U:nobody:$D:/bin/sh"; } > $D/passwd; sudo chown -R $U:$U $D
trap 'sudo pkill -KILL -u $U || true; sudo rm -rf "$D"' EXIT
sudo unshare --mount bash -c 'mount --bind "$1/passwd" /etc/passwd; [ ! -d /run/nscd ] || mount -t tmpfs none /run/nscd; shift; exec "$@"' - $D \
  setpriv --reuid $U --regid $U --clear-groups env -i PATH="$PATH" LANG=C.UTF-8 HOME=$D TMPDIR=$D XDG_RUNTIME_DIR=$D/run \
  ${MSG:+MSG="$MSG"} ${FILES:+FILES="$FILES"} ${HELD:+HELD="$HELD"} ${LATE:+LATE="$LATE"} ${LOCKER:+LOCKER="$LOCKER"} "$@"
