#!/usr/bin/env bash
# link.sh COMMAND...: links a program with COMMAND. With BLOOD_ORDER, a list that
# bench/package/order.sh wrote, lld lays those functions side by side. The code has changed since the
# list was traced, so what the object files have is held against it first:
# - a listed function that is gone has its place taken by its heir: one of the same name that takes
#   or gives something else, or of the same name in another type of its module;
# - a new one lies beside the listed ones of its module, or of the nearest module above it. Those
#   that were there and did not run when it was traced are known by the numbers in the list's
#   comments ("# "), and stay where the linker puts them. Others were in the object files only, and
#   the linker left them out ("#- "): they are no news, but stand beside their module if they are used now.
# BLOOD_ORDER_SAID names a file that gets: how many names are gone, of how many, how many functions
# are new, how many of those found no place; then the names that are gone.
# BLOOD_MAP names a file that gets lld's map: which function lies where in a program that has no names.
# FILE.names then gets the functions that the object files have, also those that the linker leaves out.
# link.sh --told FOLDER [NAME...]: says so for every FILE there, and warns where more than 1 of 100 is
# gone or found no place, where more than 25 of 100 are gone or new (and more than 50) or on the way to
# that, and where a NAME was not counted. An old list breaks nothing, but the program holds more memory
# again. --held is the same for who has to refuse that: with more than 25, or no count, it ends with 1.
set -u
if [ "${1:-}" = --told ] || [ "${1:-}" = --held ]; then
    bad=() folder=$2 word=warning:; [ "$1" = --told ] || word=FAILED; shift 2; [ $# != 0 ] || set -- $(ls "$folder")
    for name in "$@"; do
        file=$folder/$name; name=order/$name.txt
        [ -s "$file" ] || { bad+=("$word $name: nobody counted what is gone and new. Was the program linked with blood/link.sh, and with a list?"); continue; }
        read -r gone of new far <"$file"
        echo "$name: $gone of $of names are gone, $new functions are new, $far of them without a place"
        [ $(((gone + far) * 100)) -le "$of" ] || { echo "warning: $name is old: run blood/bench/package/order.sh"; sed '1d; s/^/  gone: /' "$file"; }
        much=$((gone + new))
        if [ $much -gt 50 ] && [ $((much * 100)) -gt $((of * 25)) ]; then
            bad+=("$word $name is too old: $gone of its functions are gone and $new are new, of $of. The program would hold up to 1 MB more and start slower. Trace it anew on Linux, in \`nix develop .#blood-ci\`, and commit the list: blood/bench/package/order.sh \$(nix build --print-out-paths github:scoot-sh/scoot#scoot-blood-all)/bin ${file##*/} (blood/PACKAGE.md, \"The order of functions\")")
        elif [ $much -gt 50 ] && [ $((much * 200)) -gt $((of * 25)) ]; then
            echo "warning: of $name $((much * 100 / of)) in 100 are gone or new, and above 25 it is not merged: run blood/bench/package/order.sh soon"
        fi
    done
    # Last, as Nix shows only the end of what a build said.
    [ ${#bad[@]} = 0 ] || { printf '%s\n' "${bad[@]}"; [ $word = warning: ] || exit 1; }
    exit 0
fi
# Blood asks "-v --target=..." once, and cuts the code of each program after that by whether it ends well. With a
# word for the linker it does not, so a list or a map has it fail; a program without them must not turn it
# around for those that are built behind it: their lists are of the other functions.
case " $* " in *" -v "*) [ -n "${BLOOD_MAP:-}${BLOOD_ORDER:-}" ] || set -- "$@" -Wl,--as-needed ;; esac
[ -n "${BLOOD_MAP:-}${BLOOD_ORDER:-}" ] || exec "$@"
list=${BLOOD_ORDER:-} new=0 far=0 files=()
for word in "$@"; do case $word in
    @*) while IFS= read -r line; do case $line in *.o | *.a) files+=("$line") ;; esac; done <"${word#@}" ;;
    *.o | *.a) files+=("$word") ;;
esac; done
functions() { [ ${#files[@]} = 0 ] || LC_ALL=C grep -aohE '(blood\$[A-Za-z0-9_.]+\$|__blood_[a-z]+_t_[A-Za-z0-9_]+_)[0-9a-f]{32}' "${files[@]}" | LC_ALL=C sort -u; }
if [ -n "${BLOOD_MAP:-}" ]; then functions >"$BLOOD_MAP.names"; set -- "$@" "-Wl,-Map=$BLOOD_MAP"; fi
[ -n "$list" ] || exec "$@"
if [ ${#files[@]} != 0 ]; then
    list=$(mktemp); trap 'rm -f "$list"' EXIT
    # The first line that comes out is the two counts, the others are the list.
    { read -r new far; cat >"$list"; } < <(functions | LC_ALL=C awk '
        # A name, without its hash and the one of its types.
        function plain(s) { sub(/[$_][0-9a-f]+$/, "", s); sub(/_[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]+$/, "", s); return s }
        # Its module and its last part.
        function near(s,  p, n, i, m) { n = split(plain(s), p, "."); m = p[1]; for (i = 2; i < n && p[i] !~ /^[A-Z]/; i++) m = m "." p[i]; return m " " p[n] }
        # The module above. What the compiler makes for a type has none, and lies beside its like.
        function above(s) { if (s ~ /^__blood_/) { return sub(/_t_.*/, "_t", s) ? s : "" } return sub(/\.[^.]*$/, "", s) ? s : "" }
        # As number() in bench/package/order_list.py.
        function number(s,  n) { n = length(s); return substr(s, n - 34, 2) substr(s, n - 31, 3) n }
        function put(s) { if (!(s in out)) { out[s] = 1; print s } }
        FILENAME == ARGV[1] && /^#/ { for (i = 2; i <= NF; i++) if ($1 == "#") cold[$i] = 1; else dropped[$i] = 1; traced = 1; next }
        FILENAME == ARGV[1] { listed[$0] = 1; line[++lines] = $0; next }
        { here[$0] = 1 }
        !($0 in listed) { fresh[++many] = $0; if (number($0) in cold) next; k = plain($0); same[k] = same[k] "\n" $0; k = near($0); beside[k] = beside[k] "\n" $0; of[k]++ }
        END {
            for (i = 1; i <= lines; i++) {
                s = line[i]
                if (!(s in here) && s ~ /^blood\$|^__blood_[a-z]+_t_/) {
                    k = near(s)
                    if (plain(s) in same) line[i] = same[plain(s)]
                    else if (of[k] == 1) line[i] = beside[k]
                    n = split(line[i], all, "\n"); for (j = 1; j <= n; j++) heir[all[j]] = 1
                }
                # The last place of each module: the start is at the end of the list.
                for (k = above(plain(s)); k != ""; k = above(k)) last[k] = i
            }
            # Not of a list that knows no cold ones, nor of a program that another compiler cut anew.
            if (traced) for (i = 1; i <= many; i++) if (!(fresh[i] in heir) && !((n = number(fresh[i])) in cold)) { added[++adds] = fresh[i]; if (!(n in dropped)) { unknown[adds] = 1; new++ } }
            if (new * 2 > many + lines) { far = new; adds = 0 }
            for (i = 1; i <= adds; i++) {
                for (k = above(plain(added[i])); k != "" && !(k in last); k = above(k)) { }
                if (k != "") after[last[k]] = after[last[k]] "\n" added[i]; else if (i in unknown) far++
            }
            print new + 0, far + 0
            for (i = 1; i <= lines; i++) { n = split(line[i] after[i], all, "\n"); for (j = 1; j <= n; j++) if (all[j] != "") put(all[j]) }
        }' "$BLOOD_ORDER" -)
    [ -s "$list" ] || list=$BLOOD_ORDER
fi
gone=0 names= else= of=0
{ said=$("$@" "-Wl,--symbol-ordering-file=$list" 2>&1 >&3 3>&-); code=$?; } 3>&1
# What the compiler makes for a type, and has another name on x86, is not counted.
while IFS= read -r line; do
    case $line in
        *'no such symbol: blood$priv.'*) ;;
        *'no such symbol: blood$'*) gone=$((gone + 1)) names+=$'\n'${line##*no such symbol: } ;;
        *'symbol ordering file: '* | *': unable to order '* | '') ;;
        *) else+=$line$'\n' ;;
    esac
done <<<"$said"
printf %s "$else" >&2
while IFS= read -r line; do case $line in 'blood$priv.'*) ;; 'blood$'*) of=$((of + 1)) ;; esac; done <"$BLOOD_ORDER"
# Blood also calls with nothing to link, to ask what the C compiler is, and that may come last: only a link counts.
said=${BLOOD_ORDER_SAID:-}
if [ -n "$said" ] && [ ${#files[@]} != 0 ]; then echo "$gone $of ${new:-0} ${far:-0}$names" >"$said"; fi
exit $code
