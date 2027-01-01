#!/usr/bin/env bash
# order-test.sh: what ../link.sh asks of a linker, counts and lets through. The linker is made up.
# usage: order-test.sh [LINK_SH]
set -u
type -P python3 >/dev/null || { echo "no python3 on PATH: nothing was tested"; exit 2; }
cd "$(dirname "$0")/../.."; T=$(mktemp -d); link=$(realpath "${1:-src/link.sh}"); trap 'rm -rf "$T"' EXIT; bad=0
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
asked() { bash "$link" "$T/ld" -v --target=x '-###' 2>/dev/null; echo "$?"; }
is "the question by which the code is cut is never answered" "$(asked)" 1
is "what a link would do is another question" "$(bash "$link" "$T/ld" '-###' -v --target=x -o /dev/null /dev/null 2>/dev/null)" "-### -v --target=x -o /dev/null /dev/null"
is "a map is asked for" "$(BLOOD_MAP=$T/map bash "$link" "$T/ld" a b 2>/dev/null)" "a b -Wl,-Map=$T/map"
is "nor with a map" "$(BLOOD_MAP=$T/map asked)" 1
export BLOOD_ORDER=$T/list BLOOD_ORDER_SAID=$T/said/few
is "nor with a list" "$(asked)" 1
is "the list goes to the linker" "$(bash "$link" "$T/ld" a 'b c' 2>"$T/err")" "a b c -Wl,--symbol-ordering-file=$T/list"
is "what else it says stays" "$(cat "$T/err")" "ld.lld: error: something else"
: >"$T/x.o"; bash "$link" "$T/ld" "$T/x.o" >/dev/null 2>&1
is "functions are counted" "$(head -1 "$T/said/few")" "1 100 0 0"
is "one of a hundred is no reason" "$(bash "$link" --told "$T/said")" "order/few.txt: 1 of 100 names are gone, 0 functions are new, 0 of them without a place"
export GONE=2 ENDS=7 BLOOD_ORDER_SAID=$T/said/few
bash "$link" "$T/ld" "$T/x.o" >/dev/null 2>&1; is "a link that fails, fails" $? 7
is "two are" "$(bash "$link" --told "$T/said" | sed -n 2p)" "warning: order/few.txt is old: run bench/package/order.sh"
is "and it says which" "$(bash "$link" --told "$T/said" | sed 1,2d)" $'  gone: blood$one.f1\n  gone: blood$one.f2'
# Who has to refuse old lists asks --held; the package, which others build with patches of their own, only warns.
told() { echo "$1" >"$T/few/few"; shift; bash "$link" --held "$T/few" "$@" | cut -d: -f1 | sort -u; echo "${PIPESTATUS[0]}"; }; mkdir "$T/few"
is "a list with some that it does not know will do" "$(told '10 1000 240 0' few | grep -v warning)" $'order/few.txt\n0'
is "and a small one with few" "$(told '0 100 50 0' few)" $'order/few.txt\n0'
is "one half way there is told" "$(told '10 1000 116 0' few)" $'order/few.txt\nwarning\n0'
is "and not before" "$(told '10 1000 115 0' few)" $'order/few.txt\n0'
is "one with many is refused, with what to do" "$(told '10 1000 241 0' few | tail -1) $(bash "$link" --told "$T/few" | grep -c 'too old.*bench/package/order.sh .*/bin few ')" "1 1"
is "one that nobody counted is refused too" "$(told '0 100 0 0' few other)" $'FAILED order/other.txt\norder/few.txt\n1'
echo '10 1000 241 0' >"$T/few/few"
is "the package says the same, and is built" "$(bash "$link" --told "$T/few" few other | sed 's/^\(warning: [^ :]*\).*/\1/' | tail -2; echo "${PIPESTATUS[0]}")" $'warning: order/few.txt\nwarning: order/other.txt\n0'
# So it is package.sh, in the merge queue, that refuses them. Its Nix is made up, and has built no programs: 1 wrong.
mkdir "$T/bin" "$T/all"; cat >"$T/bin/nix" <<'X'
#!/usr/bin/env bash
case "$*" in *^told*) echo "$OUT/counted" ;; *tests.fonts*) ;; *build*) echo "$OUT/all" ;; *) exit 1 ;; esac
X
printf '#!/bin/sh\nshift; exec "$@"\n' >"$T/bin/timeout"; chmod +x "$T/bin"/*
queue() {
    rm -rf "$T/counted"; mkdir "$T/counted"; for list in src/order/*.txt; do echo "0 1000 0 0" >"$T/counted/$(basename -s .txt "$list")"; done
    [ -z "$1" ] || echo "$1" >"$T/counted/scootbg"; rm "$T/counted/scootctl"; [ "$1" != none ] || rm "$T/counted/scootbg"
    OUT=$T FROM=made-up ORDER_TEST=1 GITHUB_ACTIONS= PATH=$T/bin:$PATH bash bench/package/package.sh "$2" 2>&1 | grep -oE '^(FAILED|warning:) (of )?order/scootbg.txt|^[0-9]+ wrong'; echo "${PIPESTATUS[0]}"
}
is "the queue is content with new lists" "$(queue '' --once)" $'1 wrong\n1'
is "and refuses one that is too old" "$(queue '10 1000 241 0' --once)" $'FAILED order/scootbg.txt\n2 wrong\n1'
is "and one that nobody counted" "$(queue none --once)" $'FAILED order/scootbg.txt\n2 wrong\n1'
is "half way there it warns" "$(queue '10 1000 116 0' --once)" $'warning: of order/scootbg.txt\n1 wrong\n1'
is "and the night, which builds twice, fails" "$(queue '10 1000 116 0' '')" $'FAILED of order/scootbg.txt\n2 wrong\n1'
is "the packages for other systems, which a release takes, are not built with one" "$(grep -c 'apps.compile "--held"' nix/blood-distro.nix)" 1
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
for ask in "-v --target=x -###" "-### -v --target=x -o /dev/null /dev/null" "-v --target=x"; do bash "$link" "$T/ld" $ask >/dev/null 2>&1; done
is "to be asked what it is with nothing to link takes no count away" "$(head -1 "$T/said/few")" "2 5 0 0"
is "only what nobody took over is gone" "$(head -1 "$T/said/few")" "2 5 0 0"
is "of that the linker's words are not shown" "$(cat "$T/err")" ""
sed -i.old '/lost/d; /Twin/d; /Same/d; /Moved/d' "$T/list"; rm "$T/used"
is "with a list that fits it links once" "$(bash "$link" "$T/ld" "@$T/words" 2>&1 | grep -c .)" 1
# Functions that no list names: known ones that never ran, by their numbers, and new ones.
new() { printf 'blood$%s$%s\n' "$1" $h; }
{ new m_m.start; new m_m.sub.far; new m_m.Type.last; new k_k.other; echo __blood_rt_init; echo __blood_drop_t_One_$h; echo _start; } >"$T/plainly"
{ python3 -B -c 'import sys; sys.path.insert(0, "bench/package"); import order_list; print("#", *map(order_list.number, sys.argv[1:]))' "$(new m_m.cold)" "$(new k_k.cold)"; python3 -B -c 'import sys; sys.path.insert(0, "bench/package"); import order_list; print("#-", order_list.number(sys.argv[1]))' "$(new m_m.sub.asleep)"; cat "$T/plainly"; } >"$T/list"
{ cat "$T/plainly"; for n in m_m.cold k_k.cold m_m.sub.fresh m_m.sub.deep.fresh m_m.Type.fresh m_m.fresh z_z.fresh m_m.sub.asleep; do new $n; done; echo __blood_drop_t_Two_$h; } >"$T/a.o"
bash "$link" "$T/ld" "@$T/words" >/dev/null 2>&1
is "a new one stands beside its module" "$(sed 's/^blood.//; s/.0123.*//' "$T/used" | tr '\n' ' ')" "m_m.start m_m.sub.far m_m.sub.asleep m_m.sub.deep.fresh m_m.sub.fresh m_m.Type.last m_m.Type.fresh m_m.fresh k_k.other __blood_rt_init __blood_drop_t_One __blood_drop_t_Two _start "
is "new ones are counted, and those without a place" "$(cat "$T/said/few")" "0 4 6 1"
is "many without a place are told" "$(bash "$link" --told "$T/said" | sed -n 2p)" "warning: order/few.txt is old: run bench/package/order.sh"
for i in {1..20}; do new m_m.more$i; done >>"$T/a.o"
bash "$link" "$T/ld" "@$T/words" >/dev/null 2>&1; sed -i.old '/^#/d' "$T/used"
is "a program cut anew gets the list as it was" "$(cat "$T/used")" "$(cat "$T/plainly")"
is "and all of its new ones are told" "$(cat "$T/said/few")" "0 4 26 26"
# A new list keeps what the former one had, where it stood, and learns what a log of another machine says.
{ echo ' VMA LMA Size Align Out In Symbol'; printf '1000 1000 a0000 16 .text\n'; at=4096; for n in a b c d e f g; do printf '%x %x 5000 4 x.o:(.text.%s)\n%x %x 5000 1 %s\n' $at $at $n $at $at $n; at=$((at + 20480)); done; } >"$T/m"; : >"$T/m.names"
printf '%s\n' '# 1' a b d e >"$T/few.txt"; printf '%s\n' 'also few a __aarch64_cas4_acq' 'also other d f' '2026-12-27T00:00:00Z also few b c' 'also few nobody g' 'also few d gone' >"$T/log"
python3 -B - >"$T/joined" <<E
import sys; sys.path.insert(0, "bench/package"); import order_list as o
parts = o.read("$T/m")[2]
print(*o.join(["d", "a", "e"], o.lacks(["d", "a", "e"], ["g", "a", "b", "c", "gone", "f", "e"]), parts), *o.lacks(["a"], ["b", "a", "c"]))
E
is "what only the former list has stands where it stood" "$(cat "$T/joined")" "g d a b c f e ('-', 'b') ('a', 'c')"
python3 -B bench/package/order_list.py --also "$T/m" few "$T/log" "$T/few.txt" >"$T/said/also"
is "what another machine ran is put in behind the same one" "$(grep -v '^#' "$T/few.txt" | tr '\n' ' ')" "g a __aarch64_cas4_acq b c d e "
is "and counted" "$(cut -d: -f2 "$T/said/also")" " 3 of 4 functions are new in it, 0 of 0 that ran in cold windows lie at the start"
# Of 40 functions of 4 KB some are cut, and then none.
is "a list is cut to where a window ends, once" "$(python3 -B -c '
import sys; sys.path.insert(0, "bench/package"); import order_list as o
parts = {"f%d" % i: (i, 4096, 4) for i in range(40)}; once = o.cut(list(parts), 4096, parts); print(len(once), once[0], len(o.cut(once, 4096, parts)))')" "30 f10 30"
# A function that a list has in its cold part, and that yet runs: order_rest.py names it, with what holds its window.
python3 -B - >"$T/rest" <<'E'
import sys; sys.path.insert(0, "bench/package"); import order_rest as r
hot = ["hot%d" % i for i in range(4)]; size = 16000
def build(lines, ran):
    names = {i * 16384: [n] for i, n in enumerate(lines)}; at = {n: a for a, [n] in names.items()}
    ran = {at[n] for n in ran}; pages = {w * 65536 + p * 4096 for w in {a // 65536 for a in ran} for p in range(16)}
    return {"the program, r-x": len(pages) * 4, "[heap]": 100}, {"r-x": pages, "rw-": {0x90000}}, ran, names, {n: (a, size, 4) for a, [n] in names.items()}
old = ["planted", "c1", "c2", "c3", *hot, "unlisted"]; new = ["c1", "c2", "c3", "c4", "hot0", "planted", *hot[1:]]
ran = [*hot, "planted"]
print("\n".join(r.tell("few", build(old, [*ran, "unlisted"]), build(new, ran), (old[:-1], new))))
E
is "a cold function that runs is named, with its window and its neighbor" "$(grep -A9 'with its list, windows' "$T/rest" | sed '/a new one/,$d')" "with its list, windows of code of which less than a quarter ran:
  window 0: 16 pages in memory, 1 functions ran, 16000 bytes
    0 planted, listed; in the other list behind hot0
  window 2: 16 pages in memory, 1 functions ran, 16000 bytes
    2 unlisted, in no list; in the other list it is not"
is "and the memory is told by what it is for" "$(sed -n 2,3p "$T/rest" | tr -s ' ')" " the program, r-x 192 128 +64
 all 292 228 +64"
is "and data too" "$(grep -c '^with .*, rw-, window:pages in memory: 9:1$' "$T/rest")" 2
# That account in a log puts the function to the start, and it stays there when another machine's trace has it late.
python3 -B - "$T" <<'E'
import sys; T = sys.argv[1]; sys.path.insert(0, "bench/package"); import order_list as o
h = "0123456789abcdef" * 2; names = ["blood$m.f%d$%s" % (i, h) for i in range(40)]
with open(T + "/m", "w") as f:
    print("1000 1000 a0000 16 .text", file=f)
    for i, n in enumerate(names): a = 4096 + i * 4096; print("%x %x 1000 4 x.o:(.text.%s)\n%x %x 1000 1 %s" % (a, a, n, a, a, n), file=f)
open(T + "/early.txt", "w").write("\n".join(names) + "\n")
one = "few at rest, KB with its list and with a new one, where they differ:\nwith its list, windows of code of which less than a quarter ran:\n"
open(T + "/log", "w").write(("2026-12-27T00:00:00Z other" + one[3:] + "    1 %s, listed; in the other list behind x\n" + "2026-12-27T00:00:00Z " + one + "2026-12-27T00:00:00Z     1 %s, listed; in the other list behind x\nwith a new one, r-x, window:pages in memory: 1:1\n    1 %s, listed; in the other list behind x\n") % (names[11], names[12], names[13]))
E
python3 -B bench/package/order_list.py --also "$T/m" few "$T/log" "$T/early.txt" >"$T/said/also"
is "what ran in a cold window is found for this program and this list only" "$(sed 's/.*new in it, //' "$T/said/also")" "1 of 1 that ran in cold windows lie at the start"
python3 -B - "$T" >"$T/kept" <<'E'
import sys; T = sys.argv[1]; sys.path.insert(0, "bench/package"); import order_list as o
start, names, parts = o.read(T + "/m"); short = lambda n: n.split("$")[1][2:]
lines, marks = o.listed(T + "/early.txt"), o.marked(T + "/early.txt"); at = lambda lines, n: (o.end_of(lines[:lines.index(n) + 1], start, parts) - 1) // o.WINDOW
last = (o.end_of(lines, start, parts) - 1) // o.WINDOW
print(*map(short, marks), len(lines), last - at(lines, marks[0]))
# A trace of a machine where it ran last of all, and so stands first.
every = [n for [n] in names.values()]; late = marks + [n for n in every if n not in marks]
again = o.lay(late[::-1], [], start, parts, 0, lines, marks); print((o.end_of(again, start, parts) - 1) // o.WINDOW - at(again, marks[0]))
# Another Blood, with other hashes.
new = {n.replace("0123", "4567"): p for n, p in parts.items()}
print(*(short(n) for some in o.heirs(marks, new).values() for n in some), len(o.join(["_start"], o.lacks([], lines), new)) - 1)
E
is "it lies in the last window, also after a trace that has it late, and with another hash" "$(cat "$T/kept")" "f12 30 0
0
f12 30"
is "only programs that have a list" "$(bash bench/package/order-age.sh . scootbat 2>&1 | cut -d, -f1)" "order-age.sh: no list of scootbat"
# A trace on Rust's desktop, or in a folder on another disk, has not what a start runs (order_list.py).
mkdir -p "$T/rust" "$T/pack/real" "$T/none"; echo /rustc/ >"$T/rust/scoot"; echo wrapper >"$T/pack/real/scoot"; echo BLOOD_RT_LOCKDEP= >"$T/pack/real/.scoot-wrapped"; ln -s real/scoot "$T/pack/scoot"
fits() { python3 -B -c 'import sys; sys.path.insert(0, "bench/package"); import order_list as o; print(o.misfit(*sys.argv[1:4])[len(sys.argv[4]):].split(":")[0])' "$@"; }
is "a package in Blood is a desktop to trace on" "$(fits "$T/pack" "$T" "$T" "")" ""
is "Rust's is not" "$(fits "$T/rust" "$T" "$T" "$T/")" "rust/scoot is not in Blood"
is "nor a folder with none" "$(fits "$T/none" "$T" "$T" "")" "no desktop to trace on"
is "nor one on another disk" "$(fits "$T/pack" "$T" /dev "$T")" " is on another disk than /dev"
is "order.sh asks that before it builds" "$(BUILT=$T/built bash bench/package/order.sh "$T/rust" scootbar 2>&1 | grep -o 'is not in Blood'; ls "$T/built" 2>&1 | wc -l | tr -d ' ')" $'is not in Blood\n1'
# The lists are traced from programs built with the very words of the package: with others, such as
# --symbols or --dev, Blood makes other functions. Then every name is found, and many are missing.
words() { grep -oE 'blood build .*-o ' "$1" | grep -v bench/ | grep -oE -- '--[a-z]+' | sort -u | tr '\n' ' '; }
is "order.sh builds as the package does" "$(words bench/package/order.sh)" "$(words nix/blood-apps.nix)"
is "and for the same processor" "$(grep -oE 'BLOOD_CPU=[a-z0-9]+' bench/package/order.sh)" "BLOOD_CPU=$(sed -n 's/^  cpu ? "\(.*\)",$/\1/p' nix/blood-apps.nix)"
# What every start runs and no list can name lies behind the last function (order.py).
for list in src/order/*.txt; do is "$list has the start at its end" "$(tail -1 "$list")" _start; done
[ $bad = 0 ] && echo "ok"; exit $bad
