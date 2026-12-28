#!/usr/bin/env bash
# no-pam.sh FOLDER: builds no-pam.c as FOLDER/libpam.so.0, with nothing beside it. LIKE, the machine's
# own libpam.so.0, is only read: the stand-in then needs the same other libraries, from the same
# places, so that the loader has as much to do. Needs a C compiler, and for LIKE readelf.
set -euo pipefail
[ $# = 1 ] || { sed -n '2,4s/^# //p' "$0" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd); mkdir -p "$1"
[ -z "$(ls -A "$1")" ] || { echo "$1 is not empty" >&2; exit 1; }
more=()
if [ -n "${LIKE:-}" ]; then
    told=$(readelf -d "$LIKE"); at=$(sed -n 's/.*(RUNPATH).*\[\(.*\)\]/\1/p' <<<"$told")
    more=("-Wl,-rpath,$at" -Wl,--no-as-needed)
    for name in $(sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' <<<"$told"); do
        case $name in libc.so.* | ld-linux*) continue ;; esac
        for folder in ${at//:/ }; do [ ! -e "$folder/$name" ] || { more+=("$folder/$name"); break; }; done
    done
fi
versions=$(mktemp); trap 'rm -f "$versions"' EXIT
echo 'LIBPAM_1.0 { global: pam_*; local: *; };' >"$versions"
"${CC:-cc}" -shared -fPIC -O2 -Wl,-soname,libpam.so.0 "-Wl,--version-script=$versions" "$here/no-pam.c" -o "$1/libpam.so.0" "${more[@]}"
