#!/usr/bin/env bash
# link.sh COMMAND...: links a program with COMMAND. With BLOOD_ORDER, a list that
# bench/order.sh wrote, lld lays those functions side by side, and FILE, named by
# BLOOD_ORDER_SAID, gets how many of the list's names are not in the program, of how many, and which.
# Where some are not, it links again with those that took their place: a function of the same
# name that takes or gives something else, or of the same name in another type of its module.
# BLOOD_MAP names a file that gets lld's map: which function lies where in a program that has no names.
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
[ -z "${BLOOD_MAP:-}" ] || set -- "$@" "-Wl,-Map=$BLOOD_MAP"
[ -n "${BLOOD_ORDER:-}" ] || exec "$@"
# try LIST COMMAND...: links with LIST. What the compiler makes for a type, and has another name on x86, is not counted.
try() {
    local list=$1 line; shift; gone=0 names= else=
    { said=$("$@" "-Wl,--symbol-ordering-file=$list" 2>&1 >&3 3>&-); code=$?; } 3>&1
    while IFS= read -r line; do
        case $line in
            *'no such symbol: blood$priv.'*) ;;
            *'no such symbol: blood$'*) gone=$((gone + 1)) names+=$'\n'${line##*no such symbol: } ;;
            *'symbol ordering file: '* | *': unable to order '* | '') ;;
            *) else+=$line$'\n' ;;
        esac
    done <<<"$said"
}
# heirs FILE...: BLOOD_ORDER, each name of $names replaced by what took its place in these object files, or left.
heirs() {
    LC_ALL=C grep -aohE 'blood\$[A-Za-z0-9_.]+\$[0-9a-f]{32}' "$@" | LC_ALL=C sort -u | LC_ALL=C awk '
        # A name, without its hash and the one of its types.
        function plain(s) { sub(/\$[0-9a-f]+$/, "", s); sub(/_[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]+$/, "", s); return s }
        # Its module and its last part.
        function near(s,  p, n, i, m) { n = split(plain(s), p, "."); m = p[1]; for (i = 2; i < n && p[i] !~ /^[A-Z]/; i++) m = m "." p[i]; return m " " p[n] }
        FILENAME == ARGV[1] { listed[$0] = 1; line[++lines] = $0; next }
        FILENAME == ARGV[2] { gone[$0] = 1; next }
        !($0 in listed) { k = plain($0); same[k] = same[k] "\n" $0; k = near($0); beside[k] = beside[k] "\n" $0; many[k]++ }
        END { for (i = 1; i <= lines; i++) {
            s = line[i]
            if (s in gone) {
                k = near(s)
                if (plain(s) in same) s = same[plain(s)]
                else if (many[k] == 1) s = beside[k]
            }
            n = split(s, all, "\n")
            for (j = 1; j <= n; j++) if (all[j] != "" && !(all[j] in out)) { out[all[j]] = 1; print all[j] }
        } }' "$BLOOD_ORDER" <(printf '%s\n' "$names") -
}
try "$BLOOD_ORDER" "$@"
if [ $code = 0 ] && [ $gone -gt 0 ]; then
    files=()
    for word in "$@"; do case $word in
        @*) while IFS= read -r line; do case $line in *.o | *.a) files+=("$line") ;; esac; done <"${word#@}" ;;
        *.o | *.a) files+=("$word") ;;
    esac; done
    list=$(mktemp); trap 'rm -f "$list"' EXIT
    [ ${#files[@]} = 0 ] || ! heirs "${files[@]}" >"$list" || cmp -s "$list" "$BLOOD_ORDER" || try "$list" "$@"
fi
printf %s "$else" >&2
of=0
while IFS= read -r line; do case $line in 'blood$priv.'*) ;; 'blood$'*) of=$((of + 1)) ;; esac; done <"$BLOOD_ORDER"
[ -z "${BLOOD_ORDER_SAID:-}" ] || echo "$gone $of$names" >"$BLOOD_ORDER_SAID"
exit $code
