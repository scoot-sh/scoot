#!/usr/bin/env bash
# numbers-test.sh: what outside-numbers.py tells and what it lets through, on made-up code. NUMBERS: another one.
set -u
cd "$(dirname "$0")"; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0
mkdir -p "$T/bench" "$T/src/scoot-xwm"; cp "${NUMBERS:-outside-numbers.py}" "$T/bench/outside-numbers.py"; git -C "$T" init -q
for p in scoot scoot-dbus scoot-gl scoot-cursor scoot-core scoot-ipc scoot-look scoot-common scootkit; do mkdir "$T/src/$p"; done
# told NAME WANT CODE: WANT is what is said of it, rule by rule.
told() {
    printf 'namespace xwm\n\npub struct Box4 { pub x: i32, pub w: u32, pub y0: i64, pub y1: i64 }\nenum Request { Put { at: u32 } }\nconst MOST: u32 = 4\n\n%s\n' "$3" >"$T/src/scoot-xwm/wire.blood"
    local got; got=$(cd "$T" && python3 bench/outside-numbers.py | sed -n 's/^[^:]*:[0-9]*: \([a-z]*\): .*/\1/p' | tr '\n' ' ')
    [ "${got% }" = "$2" ] || { echo "FAILED $1: '${got% }', not '$2'"; bad=1; }
}
told "a sum in 32 bits" narrow 'fn f(b: Box4) -> i64 { (b.x + b.x).to_i64() }'
told "a sum made wide first" "" 'fn f(b: Box4) -> i64 { b.x.to_i64() + b.x.to_i64() }'
told "a sum of a name" narrow 'fn f(b: Box4) -> u32 {
    let n = b.w
    n * 2
}'
told "a sum that wraps on purpose" "" '@overflow(wrap)
fn f(a: u32) -> u32 { a + a }'
told "less of two lengths" less 'fn f(d: [u8], at: u64) -> u64 { d.len() - at }'
told "less, but asked before" "" 'fn f(d: [u8], at: u64) -> u64 { if at < d.len() { d.len() - at } else { 0 } }'
told "a shift by a name" shift 'fn f(a: u32) -> u32 { 1u32 << a }'
told "a shift inside a written loop" "" 'fn f(a: u32) -> u32 {
    for i in 0u32..4 { let _ = a >> i }
    a >> MOST
}'
told "a division" divide 'fn f(a: i64, b: i64) -> i64 { a / b }'
told "a division by one at least" "" 'fn f(a: i64, b: i64) -> i64 { a / std.num.max(b, 1) }'
told "rows" rows 'fn f(r: Box4) { for y in r.y0..r.y1 { g(y) } }'
told "rows of what is not empty" "" 'fn f(r: Box4) {
    if r.is_empty() { return }
    for y in r.y0..r.y1 { g(y) }
}'
told "a place as it came" place 'fn f(r: Request, d: [u8]) -> u8 { match r { .Put { at } => d[at] } }'
told "a place that was asked for" "" 'fn f(r: Request, d: [u8]) -> u8 { match r { .Put { at } => if at < 4 { d[at] } else { 0 } } }'
told "memory for a number as it came" place 'fn f(b: [u8]) -> Vec<u8> {
    let n = b.load_u32_le(0)
    Vec.with_capacity(n)
}'
told "a mark on the line" "" 'fn f(a: i64, b: i64) -> i64 { a / b } // Bounded: never.'
told "a mark above" "" '/// Says.
/// Bounded: never.
@inline
fn f(a: i64, b: i64) -> i64 { a / b }'
told "a mark of the function before" divide '// Bounded: never.
fn e(a: i64, b: i64) -> i64 { a / b }

fn f(a: i64, b: i64) -> i64 { a / b }'
told "a mark for nothing" idle '// Bounded: never.
fn f(a: i64) -> i64 { a }'
[ $bad = 0 ] && echo "ok"; exit $bad
