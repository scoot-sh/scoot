#!/usr/bin/env bash
# pretended.sh LOCKER...: ends with 0 only if each says of itself that a pretended
# checker takes its passwords. The scripts here send made-up passwords to a locker; the
# shipped ones, Rust's and Blood's, would hand them to this machine's PAM. Their names
# tell nothing, so each is asked: `LOCKER --pretended`, with no display that it could lock.
# pretended.sh --shipped LIST STAND_IN LOCKER...: the shipped ones, which say no such thing, with a
# stand-in for libpam. shipped.py holds their hashes against LIST and asks the loader; who starts them
# calls its mapped() as well, once they are ready.
[ $# -gt 0 ] || { echo "no locker to ask: not run" >&2; exit 9; }
if [ "$1" = --shipped ]; then shift; exec python3 "$(dirname "$0")/shipped.py" lockers "$@"; fi
for program in "$@"; do
    said=$(env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u SCOOT_SOCKET XDG_RUNTIME_DIR=/nonexistent timeout 5 "$program" --pretended 2>/dev/null </dev/null) &&
        [ "$said" = "pretended checker" ] || { echo "$program does not say that its checker is a pretended one (bench/probes/lock-check, lock-probe, lock-probe-rust do): not run, it could ask the real PAM" >&2; exit 9; }
done
