#!/usr/bin/env bash
# order-test.sh: what ../link.sh asks of a linker, counts and lets through. The linker is made up.
# usage: order-test.sh [LINK_SH]
set -u
cd "$(dirname "$0")/.."; T=$(mktemp -d); link=$(realpath "${1:-link.sh}"); trap 'rm -rf "$T"' EXIT; bad=0
is() { [ "$2" = "$3" ] || { echo "FAILED $1: '$2', not '$3'"; bad=1; }; }
{ echo __blood_rt_init; echo 'blood$priv._own.1'; for i in {1..100}; do echo "blood\$one.f$i"; done; } >"$T/list"
cat >"$T/ld" <<'X'
#!/usr/bin/env bash
echo "$*"; w='ld.lld: warning: symbol ordering file: no such symbol:'
for i in $(seq 1 "$GONE"); do echo "$w blood\$one.f$i" >&2; done
echo "$w __blood_rt_init" >&2; echo "$w blood\$priv._own.1" >&2
echo 'ld.lld: warning: unable to order discarded symbol: blood$one.f99' >&2
echo 'ld.lld: error: something else' >&2; exit "$ENDS"
X
chmod +x "$T/ld"; mkdir "$T/said"
export GONE=1 ENDS=0 BLOOD_ORDER= BLOOD_ORDER_SAID=
is "without a list nothing is asked" "$(bash "$link" "$T/ld" a b 2>/dev/null)" "a b"
is "a map is asked for" "$(BLOOD_MAP=$T/map bash "$link" "$T/ld" a b 2>/dev/null)" "a b -Wl,-Map=$T/map"
export BLOOD_ORDER=$T/list BLOOD_ORDER_SAID=$T/said/few
is "the list goes to the linker" "$(bash "$link" "$T/ld" a 'b c' 2>"$T/err")" "a b c -Wl,--symbol-ordering-file=$T/list"
is "what else it says stays" "$(cat "$T/err")" "ld.lld: error: something else"
is "functions are counted" "$(head -1 "$T/said/few")" "1 100"
is "one of a hundred is no reason" "$(bash "$link" --told "$T/said")" "order/few.txt: 1 of 100 names are gone"
export GONE=2 ENDS=7 BLOOD_ORDER_SAID=$T/said/few
bash "$link" "$T/ld" >/dev/null 2>&1; is "a link that fails, fails" $? 7
is "two are" "$(bash "$link" --told "$T/said" | sed -n 2p)" "warning: order/few.txt is old: run blood/bench/order.sh"
is "and it says which" "$(bash "$link" --told "$T/said" | sed 1,2d)" $'  gone: blood$one.f1\n  gone: blood$one.f2'
# Names that others took over: a linker that knows its symbols, and an object file that names them.
h=0123456789abcdef0123456789abcdef
{ printf 'blood$%s\n' m_m.Same.one_aaaaaaaa1\$$h m_m.Moved.two\$$h m_m.lost\$$h m_m.Twin.three\$$h m_m.kept\$$h; } >"$T/list"
{ printf '\0blood$%s\0' m_m.Same.one_bbbbbbbb22\$$h m_m.Moved.Live.two\$$h m_m.A.three\$$h m_m.B.three\$$h m_m.kept\$$h n_n.Moved.two\$$h; } >"$T/a.o"
echo "$T/a.o" >"$T/words"
cat >"$T/ld" <<'X'
#!/usr/bin/env bash
list=${!#}; list=${list#*file=}; cp "$list" "$OUT/used"; echo linked
while read -r s; do tr '\0' '\n' <"$OUT/a.o" | grep -qxF -- "$s" || echo "ld: warning: symbol ordering file: no such symbol: $s" >&2; done <"$list"
X
export OUT=$T BLOOD_ORDER_SAID=$T/said/few
bash "$link" "$T/ld" "@$T/words" >/dev/null 2>"$T/err"
is "who took a name over stands in its place" "$(sed 's/^blood.m_m.//; s/.0123.*//' "$T/used" | tr '\n' ' ')" "Same.one_bbbbbbbb22 Moved.Live.two lost Twin.three kept "
is "only what nobody took over is gone" "$(head -1 "$T/said/few")" "2 5"
is "of that the linker's words are not shown" "$(cat "$T/err")" ""
sed -i 's/kept/kept/; /lost/d; /Twin/d; /Same/d; /Moved/d' "$T/list"; rm "$T/used"
is "with a list that fits it links once" "$(bash "$link" "$T/ld" "@$T/words" 2>&1 | wc -l)" 1
# The lists are traced from programs built with the very words of the package: with others, such as
# --symbols or --dev, Blood makes other functions. Then every name is found, and many are missing.
words() { grep -oE 'blood build .*-o ' "$1" | grep -v bench/ | grep -oE -- '--[a-z]+' | sort -u | tr '\n' ' '; }
is "order.sh builds as the package does" "$(words bench/order.sh)" "$(words ../nix/blood-apps.nix)"
is "and for the same processor" "$(grep -oE 'BLOOD_CPU=[a-z0-9]+' bench/order.sh)" "BLOOD_CPU=$(sed -n 's/^  cpu ? "\(.*\)",$/\1/p' ../nix/blood-apps.nix)"
# What every start runs and no list can name lies behind the last function (order.py).
for list in order/*.txt; do is "$list has the start at its end" "$(tail -1 "$list")" _start; done
[ $bad = 0 ] && echo "ok"; exit $bad
