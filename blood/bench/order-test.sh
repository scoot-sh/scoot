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
export BLOOD_ORDER=$T/list BLOOD_ORDER_SAID=$T/said/few
is "the list goes to the linker" "$(bash "$link" "$T/ld" a 'b c' 2>"$T/err")" "a b c -Wl,--symbol-ordering-file=$T/list"
is "what else it says stays" "$(cat "$T/err")" "ld.lld: error: something else"
is "functions are counted" "$(head -1 "$T/said/few")" "1 100"
is "one of a hundred is no reason" "$(bash "$link" --told "$T/said")" "order/few.txt: 1 of 100 names are gone"
export GONE=2 ENDS=7 BLOOD_ORDER_SAID=$T/said/few
bash "$link" "$T/ld" >/dev/null 2>&1; is "a link that fails, fails" $? 7
is "two are" "$(bash "$link" --told "$T/said" | sed -n 2p)" "warning: order/few.txt is old: run blood/bench/order.sh"
is "and it says which" "$(bash "$link" --told "$T/said" | sed 1,2d)" $'  gone: blood$one.f1\n  gone: blood$one.f2'
[ $bad = 0 ] && echo "ok"; exit $bad
