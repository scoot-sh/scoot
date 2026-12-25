#!/usr/bin/env bash
# order-test.sh: what ../link.sh asks of a linker, counts and lets through. The linker is made up.
set -u
cd "$(dirname "$0")/.."; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0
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
export GONE=3 ENDS=0 BLOOD_ORDER= BLOOD_ORDER_SAID=
is "without a list nothing is asked" "$(bash link.sh "$T/ld" a b 2>/dev/null)" "a b"
export BLOOD_ORDER=$T/list BLOOD_ORDER_SAID=$T/said/few
is "the list goes to the linker" "$(bash link.sh "$T/ld" a 'b c' 2>"$T/err")" "a b c -Wl,--symbol-ordering-file=$T/list"
is "what else it says stays" "$(cat "$T/err")" "ld.lld: error: something else"
is "functions are counted" "$(cat "$T/said/few")" "3 100"
is "three of a hundred are no reason" "$(bash link.sh --told "$T/said")" "order/few.txt: 3 of 100 names are gone"
export GONE=4 ENDS=7 BLOOD_ORDER_SAID=$T/said/few
bash link.sh "$T/ld" >/dev/null 2>&1; is "a link that fails, fails" $? 7
is "four are" "$(bash link.sh --told "$T/said" | tail -1)" "warning: order/few.txt is old: run blood/bench/order.sh"
[ $bad = 0 ] && echo "ok"; exit $bad
