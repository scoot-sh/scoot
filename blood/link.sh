#!/usr/bin/env bash
# link.sh COMMAND...: links a program with COMMAND. With BLOOD_ORDER, a list that
# bench/order.sh wrote, lld lays those functions side by side, and FILE, named by
# BLOOD_ORDER_SAID, gets how many of the list's names are not in the program, of how many, and which.
# link.sh --told FOLDER: says so for every FILE there, and warns where more than 1 of 100 is
# gone. A list that grows old does no harm, but the program holds more memory again.
set -u
if [ "${1:-}" = --told ]; then
    for file in "$2"/*; do
        [ -f "$file" ] || continue
        read -r gone of <"$file"; name=order/${file##*/}.txt
        echo "$name: $gone of $of names are gone"
        [ $((gone * 100)) -le "$of" ] || { echo "warning: $name is old: run blood/bench/order.sh"; sed '1d; s/^/  gone: /' "$file"; }
    done
    exit 0
fi
[ -n "${BLOOD_ORDER:-}" ] || exec "$@"
{ said=$("$@" "-Wl,--symbol-ordering-file=$BLOOD_ORDER" 2>&1 >&3 3>&-); code=$?; } 3>&1
# What the compiler makes for a type, and has another name on x86, is not counted.
gone=0 of=0 names=
while IFS= read -r line; do
    case $line in
        *'no such symbol: blood$priv.'*) ;;
        *'no such symbol: blood$'*) gone=$((gone + 1)) names+=$'\n'${line##*no such symbol: } ;;
        *'symbol ordering file: '* | *'warning: unable to order '* | '') ;;
        *) printf '%s\n' "$line" >&2 ;;
    esac
done <<<"$said"
while IFS= read -r line; do case $line in 'blood$priv.'*) ;; 'blood$'*) of=$((of + 1)) ;; esac; done <"$BLOOD_ORDER"
[ -z "${BLOOD_ORDER_SAID:-}" ] || echo "$gone $of$names" >"$BLOOD_ORDER_SAID"
exit $code
