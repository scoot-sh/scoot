#!/usr/bin/env bash
# Whether bench/plants tells each end of a planted bug from the others: once it said
# "does not compile" where no test was found. A workspace of small packages, the
# real `blood`, which must be on PATH. Its parts run side by side, five at a
# time: 99 s at a load of 7, where one after the other took more than 200.
# shellcheck disable=SC2030,SC2031,SC2329 # Each part has an `out` of its own, and is called by `part`.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/t/src"/{maths,user,quiet,bare,tool} "$dir/t/bench" "$dir/room"
cp "${PLANTS:-$here/plants}" "$dir/t/bench/plants"
cp "$here/leaves.py" "$here/beside.txt" "$dir/t/bench/"
cd "$dir/t/src"
echo 'Workspace { members: ["src/maths", "src/user", "src/quiet", "src/bare", "src/tool"] }' >../workspace.blood
uses=', deps: [Dep { name: "maths", source: .Path { path: "../maths" } }]'
echo 'Package { name: "maths" }' >maths/package.blood
echo "Package { name: \"user\"$uses }" >user/package.blood
echo "Package { name: \"quiet\"$uses }" >quiet/package.blood
echo 'Package { name: "bare" }' >bare/package.blood
echo 'Package { name: "tool", entry: "tool.main" }' >tool/package.blood
cat >maths/maths.blood <<'END'
namespace maths

pub fn two() -> u64 { 2 }
pub fn three() -> u64 { 3 }
pub fn four() -> u64 { 4 }
pub fn five() -> u64 { 5 }
pub fn six() -> u64 { 6 }
pub fn steps(n: u64) -> u64 {
    let (i, s) = (0u64, 0u64)
    while i < n { i += 1; s += 2 }
    s
}
END
printf 'namespace maths\n\ntest "two is two" { assert two() == 2 }\ntest "steps end" { assert steps(3) == 6 }\ntest "five is some" { assert five() > 0 }\n' >maths/maths_tests.blood
# Storm 7 of its own is the one that sees `six`.
printf 'namespace maths\n\ntest "a storm" { provide { std.sys.Host } { if std.sys.Env.var("STORM") is .Some(n) && n == "7" { assert six() == 6 } } }\n' >maths/storm_tests.blood
# Without the looks in the copy, "far" is not run.
mkdir -p "$dir/t/looks/a" && echo x >"$dir/t/looks/a/look.toml"
printf 'namespace user\n\ntest "three from afar" { assert maths.three() == 3 }\ntest "a look" { provide { std.sys.Host } { assert std.sys.Fs.exists("../looks/a/look.toml")? } }\n' >user/user_tests.blood
printf 'namespace quiet\n\npub fn six() -> u64 { maths.two() + maths.four() }\n' >quiet/quiet.blood
printf 'namespace bare\n\npub fn one() -> u64 { 1 }\n' >bare/bare.blood
printf 'namespace tool\n\npub fn main() -> u8 { 0 }\n' >tool/main.blood
blood pkg lock --offline >"$dir/out" 2>&1 || { cat "$dir/out"; exit 1; }
plant() { printf '<<<< %s  # %s\n%s\n====\n%s\n>>>>\n' "$@"; }
{
    plant maths/maths.blood caught 'fn two() -> u64 { 2 }' 'fn two() -> u64 { 9 }'
    plant maths/maths.blood far 'fn three() -> u64 { 3 }' 'fn three() -> u64 { 9 }'
    plant maths/maths.blood unreached 'fn four() -> u64 { 4 }' 'fn four() -> u64 { 9 }'
    plant maths/maths.blood lives 'fn five() -> u64 { 5 }' 'fn five() -> u64 { 6 }'
    plant maths/maths.blood 'stormy @storm 7' 'fn six() -> u64 { 6 }' 'fn six() -> u64 { 9 }'
    plant maths/maths.blood 'calm @storm 8' 'fn six() -> u64 { 6 }' 'fn six() -> u64 { 9 }'
    plant maths/maths.blood wrong 'fn two() -> u64 { 2 }' 'fn two() -> u64 { "2" }'
    plant maths/maths.blood hangs 'i += 1; s += 2' 's += 0'
    plant maths/maths.blood nowhere 'fn seven()' 'fn eight()'
    plant maths/maths.blood often ' -> u64' ' -> u32'
    plant quiet/quiet.blood quiet 'maths.two() + maths.four()' 'maths.two()'
    plant bare/bare.blood bare 'fn one() -> u64 { 1 }' 'fn one() -> u64 { 2 }'
    plant bare/bare.blood barewrong 'fn one() -> u64 { 1 }' 'fn one() -> u64 { "1" }'
} >"$dir/all.txt"

bad=0
out=$dir/out
parts=()
# part NAME COMMAND...: runs beside the others, with its own $out; `meet` waits for all
# and says what they said. They only read the packages: what changes these comes after.
part() {
    local name=$1
    shift
    while [ "$(jobs -rp | wc -l)" -ge 5 ]; do sleep 0.1; done
    (out=$dir/out-$name; "$@") >"$dir/said-$name" 2>&1 &
    parts+=("$name $!")
}
meet() {
    local p
    for p in "${parts[@]}"; do
        wait "${p#* }" || { bad=1; echo "FAILED: ${p% *} ended early"; }
        cat "$dir/said-${p% *}"
        if grep -q '^FAILED' "$dir/said-${p% *}"; then bad=1; fi
    done
    parts=()
}
# A test program that never ends must not outlive the runner.
left() {
    sleep 1
    local p
    # Blood clears their environment: they are known by the session and by the test in them.
    for p in $(pgrep -s 0 -f '[.]blood-tmp-'); do
        grep -qaF "steps end" "/proc/$p/exe" 2>/dev/null || continue
        bad=1; echo "FAILED: $1: test program $p still runs"; kill -9 "$p"
    done
}
# says TITLE WANTED: that the bug of this title ended so.
says() {
    if grep -qF "($1): $2" "$out"; then echo "ok: $1: $2"; else
        bad=1
        echo "FAILED: $1: not $2, but: $(grep -F "($1)" "$out" | head -1)"
    fi
}
all() {
    local how=$1 status=0
    echo "== plants $how"
    # shellcheck disable=SC2086 # No word, or one.
    ROOM=$dir/room ../bench/plants $how --memory "" --jobs 1 --seconds 3 "$dir/all.txt" >"$out" 2>&1 || status=$?
    [ "$status" -eq 1 ] || { echo "FAILED: exit $status"; cat "$out"; }
    says caught "caught by maths.two is two"
    if [ "$how" = --own ]; then says far LIVED; else says far "caught by user.three from afar"; fi
    says unreached "LIVED"
    says lives "LIVED"
    if [ "$how" = --alone ]; then says stormy LIVED; else says stormy "left to storm 7"; fi
    says wrong "does not compile"
    says hangs "caught by time: maths.steps end"
    says nowhere "does not fit: its text is there 0 times"
    says often "does not fit: its text is there 6 times"
    says quiet "LIVED: no test reaches it"
    says bare "LIVED: no test reaches it"
}
part each all ""
# One that is killed, as for the memory it takes, was seen by no test. Only a program in this
# part's own room is killed, and only one that hangs: the others end within a second.
killed() {
    local status=0 room=$dir/room-killed-$1
    echo "== a test that is killed $1"
    mkdir "$room"; rm -f "$out.shot"
    (while sleep 0.2; do
        [ "$1" = always ] || [ ! -s "$out.shot" ] || break
        for p in $(pgrep -s 0 -f '[.]blood-tmp-.*[.]bin'); do
            # It stands in a folder of Blood's own; the blood that started it stands in the room.
            [[ $(readlink "/proc/$(ps -o ppid= -p "$p" | tr -d ' ')/cwd") == "$room"/* ]] && [ "$(ps -o etimes= -p "$p")" -ge 2 ] && kill -9 "$p" && echo "$p" >>"$out.shot"
        done
    done) 2>/dev/null &
    local killer=$!
    ROOM=$room ../bench/plants --own --quick --memory "" --jobs 1 --seconds 20 --only "s += 2" "$dir/all.txt" >"$out" 2>&1 || status=$?
    kill "$killer" 2>/dev/null || true
    [ -s "$out.shot" ] || echo "FAILED: nothing was killed"
    [ "$status" -eq 0 ] || { echo "FAILED: exit $status, not 0"; cat "$out"; }
    # Killed again with nothing beside it, and not without the bug: it is the bug.
    if [ "$1" = always ]; then says hangs "caught by memory: maths.steps end"; else says hangs "caught by time: maths.steps end"; fi
}
part killed-always killed always
part killed-once killed once
# QUICK=1: only these two, for red-test.sh.
[ -z "${QUICK:-}" ] || { meet; exit $bad; }
# What tries nothing has seen nothing: it does not end well.
nothing() {
    local wanted=$1 status=0
    shift
    ROOM=$dir/room ../bench/plants --own --quick --memory "" "$@" >"$out" 2>&1 || status=$?
    if [ "$status" -eq 1 ] && grep -qF -- "$wanted" "$out"; then echo "ok: $wanted"; else echo "FAILED: plants $*: exit $status, not 1 and '$wanted'"; cat "$out"; fi
}
echo "# none" >"$dir/none.txt"
part filter nothing "no bug has 'nobody'" --only nobody "$dir/all.txt"
part filter-check nothing "no bug has 'nobody'" --check --only nobody "$dir/all.txt"
part empty nothing "none.txt: no bugs" --check "$dir/none.txt"
part beyond nothing "there is no such part" --part 3/2 "$dir/all.txt"
part share nothing "nothing was tried" --only caught --part 1/8 "$dir/all.txt"
part alone all --alone
part own all --own
# Turns that end before the tests without a bug do. The next goes on where they were, as
# long as each adds something; after 3 that add nothing a bug is not run, and the next goes on.
cat >"$dir/short" <<END
#!/usr/bin/env bash
turn=\$(cat "\$TURNS" 2>/dev/null | wc -l)
if [ "\$turn" -ge "\$CUT" ]; then exec "\$@"; fi
echo ready
read -r line
echo "\$line" | grep -o '"BLOOD_DB": "[^"]*"' >>"\$TURNS"
if [ "\$ADDS" = 1 ]; then db=\$(tail -1 "\$TURNS" | cut -d'"' -f4); mkdir -p "\$db"; echo >"\$db/turn\$turn"; fi
END
chmod +x "$dir/short"
short() {
    echo "== turns cut short: $1, that add something: $2"
    local turns=$out.turns
    CUT=$1 ADDS=$2 TURNS=$turns TURN=$dir/short ROOM=$dir/room ../bench/plants --own --quick --only "maths.blood $3" --memory "" --jobs 1 --seconds 3 "$dir/all.txt" >"$out" 2>&1 || true
    [ "$(wc -l <"$turns") $(sort -u "$turns" | wc -l)" = "$1 1" ] || { echo "FAILED: $1 turns should have one store:"; cat "$turns"; }
}
adding() {
    short 7 1 caught
    says caught "caught by maths.two is two"
}
stuck() {
    short 4 0 ""
    says caught "NOT RUN: the tests take longer than 3 turns"
    says far "LIVED"
}
part adding adding
part stuck stuck
# What was called caught because it took long, before that was tried, is forgotten.
kept() {
    local status=0
    echo "== what is kept"
    ROOM=$dir/room ../bench/plants --own --quick --only hangs --memory "$dir/kept" --jobs 1 --seconds 3 "$dir/all.txt" >"$out" 2>&1 || status=$?
    grep -q '"caught by time"' "$dir/kept" || { echo "FAILED: it is not kept"; }
    sed -i.old 's/"caught by time"/"timed out"/' "$dir/kept"
    ROOM=$dir/room ../bench/plants --own --quick --only hangs --memory "$dir/kept" --jobs 1 --seconds 3 "$dir/all.txt" >"$out" 2>&1 || status=$?
    says hangs "caught by time: maths.steps end"
    [ "$status" -eq 0 ] || { echo "FAILED: exit $status, not 0"; cat "$out"; }
}
part kept kept
# A turn that ends in the middle of one.
cut_off() {
    echo "== plants, cut off"
    ROOM=$dir/room TURN="timeout 10" ../bench/plants --own --memory "" --jobs 1 --seconds 100 --only "s += 2" "$dir/all.txt" >"$out" 2>&1 || true
    says hangs "NOT RUN: the tests take longer than 3 turns"
}
part cut_off cut_off
# What a run that was killed left goes at the next start; what a live one works in stays.
rooms() {
    echo "== the folders of other runs"
    local room=$dir/room-rooms dead
    true & dead=$!
    wait "$dead"
    mkdir -p "$room/blood-plants-$dead-old/sources" "$room/blood-plants-$$-now/sources"
    ROOM=$room ../bench/plants --own --quick --only unreached --memory "" --jobs 1 --seconds 3 "$dir/all.txt" >"$out" 2>&1 || true
    says unreached "LIVED"
    if [ -e "$room/blood-plants-$dead-old" ]; then echo "FAILED: a dead run's folder is still there"; else echo "ok: a dead run's folder is gone"; fi
    if [ -e "$room/blood-plants-$$-now/sources" ]; then echo "ok: a live run's folder is still there"; else echo "FAILED: a live run's folder is gone"; fi
}
part rooms rooms
# A `blood test` that never ends on code that does not compile: `blood check` is asked,
# whether a turn cuts it off or, with none, the runner itself.
mkdir "$dir/spins"
cat >"$dir/spins/blood" <<END
#!/usr/bin/env bash
if [ "\$1" = test ] && grep -q '{ "2" }' maths/maths.blood; then while :; do :; done; fi
exec "$(command -v blood)" "\$@"
END
chmod +x "$dir/spins/blood"
spins() {
    echo "== a blood that spins, $1"
    ROOM=$dir/room PATH=$dir/spins:$PATH TURN=$2 MOST=$3 ../bench/plants --own --quick --memory "" --jobs 1 --seconds 3 "$dir/spins.txt" >"$out" 2>&1 || true
    says wrong "does not compile: type_mismatch"
}
plant maths/maths.blood wrong 'fn two() -> u64 { 2 }' 'fn two() -> u64 { "2" }' >"$dir/spins.txt"
part spins_cut spins "in a turn" "timeout 10" ""
part spins_free spins "without one" "" 8
# A scene plays the program; one that fails without a bug too says nothing.
fails() {
    { printf 'by: %s\n' "$2"; plant tool/main.blood "$1" 'fn main() -> u8 { 0 }' "fn main() -> u8 { $3 }"; } >"$dir/$1.txt"
}
# shellcheck disable=SC2016 # The runner's shell fills it in.
fails seen '"$PROGRAM"' 7
# shellcheck disable=SC2016
fails unseen '"$PROGRAM"' '1 - 1'
fails always 'false' 7
fails lacking 'exit 75' 7
scenes() {
    local status=0
    echo "== plants --scenes"
    ROOM=$dir/room ../bench/plants --scenes --own --memory "" --jobs 1 --seconds 3 "$dir"/{seen,unseen,always,lacking}.txt >"$out" 2>&1 || status=$?
    [ "$status" -eq 75 ] || { echo "FAILED: exit $status, not 75"; cat "$out"; }
    says seen "caught by \"\$PROGRAM\""
    says unseen "LIVED"
    says always "NOT RUN: without a bug: caught false"
    says lacking "NOT RUN: exit 75"
}
part scenes scenes
storms() {
    echo "== plants --storms"
    ROOM=$dir/room ../bench/plants --own --storms --only "fn six" --memory "" --jobs 1 "$dir/all.txt" >"$out" 2>&1 || true
    says stormy "caught by maths.a storm"
    says calm LIVED
}
part storms storms
# A hint orders and decides nothing: each bug ends the same with a good one, a wrong one and none.
mkdir "$dir/t/bench/planted"
{
    plant maths/maths.blood caught 'fn two() -> u64 { 2 }' 'fn two() -> u64 { 9 }'
    plant maths/maths.blood lives 'fn five() -> u64 { 5 }' 'fn five() -> u64 { 6 }'
    plant maths/maths.blood wrong 'fn two() -> u64 { 2 }' 'fn two() -> u64 { "2" }'
    plant maths/maths.blood hangs 'i += 1; s += 2' 's += 0'
} >"$dir/t/bench/planted/few.txt"
hinted() {
    local how hints=$dir/hints
    ends() { sed -n 's/ \[[0-9]* s\]$//; /^few:[0-9]* /p' "$out" | sort -u; }
    try() {
        echo "== hints: $1"
        ROOM=$dir/room ../bench/plants --own --quick --hints "$2" --memory "" --jobs 1 --seconds 3 few >"$out" 2>&1 || true
        if ends | cmp -s "$out.none" - && grep -q "^$3 caught by the file of tests that was tried first" "$out"; then echo "ok: hints: $1: the same ends, $3 by them"; else
            echo "FAILED: hints: $1: not the same ends, or not $3 by them:"; ends | diff "$out.none" - || true; tail -2 "$out"
        fi
    }
    ROOM=$dir/room ../bench/plants --own --quick --hints "" --memory "" --jobs 1 --seconds 3 few >"$out" 2>&1 || true
    ends >"$out.none"
    says caught "caught by maths.two is two"
    ! grep -q "tried first" "$out" || echo "FAILED: without hints one was tried first"
    # The file with the bug's name is guessed.
    try "none are known" "$dir/no-such-file" 1
    ../bench/plants --learn --hints "$hints" "$out" >"$out.learnt" || echo "FAILED: --learn"
    grep -q '^maths/maths_tests.blood: [0-9a-f]\{10\}$' "$hints" || { echo "FAILED: --learn wrote:"; cat "$hints"; }
    grep -q '^-: [0-9a-f]\{10\}$' "$hints" || echo "FAILED: --learn did not write that a bug hangs"
    try "from a log" "$hints" 1
    # Only the bugs that some test notices have one.
    for how in maths/storm_tests.blood maths/gone_tests.blood user/user_tests.blood; do
        sed "s,^maths/maths_tests.blood: ,$how: ," "$hints" >"$hints.wrong"
        try "$how, which is wrong" "$hints.wrong" 0
    done
    if ../bench/plants --learn --hints "$hints.new" /dev/null >"$out" 2>&1 || [ -e "$hints.new" ]; then echo "FAILED: --learn of nothing"; fi
}
part hinted hinted
meet
left "plants, whole or cut off"
# A machine that became too slow is no bug that is caught: this one's makes it so.
mkdir slow
echo 'Workspace { members: ["src/maths", "src/user", "src/quiet", "src/bare", "src/tool", "src/slow"] }' >../workspace.blood
echo 'Package { name: "slow" }' >slow/package.blood
printf 'namespace slow\n\npub fn weight() -> u64 { 0 }\n' >slow/slow.blood
cat >slow/slow_tests.blood <<END
namespace slow

test "in time" {
    provide { std.sys.Host } {
        if weight() > 0 { std.sys.Fs.write("$dir/busy", b"")? }
        if std.sys.Fs.exists("$dir/busy")? { std.sys.Clock.sleep(std.time.millis(20_000)) }
    }
}
END
plant slow/slow.blood busy 'u64 { 0 }' 'u64 { 1 }' >"$dir/slow.txt"
# Both make the machine slow by the same file, so one after the other.
for how in "" --alone; do
    echo "== a slow machine $how"
    rm -f "$dir/busy"
    status=0
    # shellcheck disable=SC2086 # No word, or one.
    ROOM=$dir/room ../bench/plants $how --memory "" --jobs 1 --seconds 3 "$dir/slow.txt" >"$dir/out" 2>&1 || status=$?
    [ "$status" -eq 75 ] || { bad=1; echo "FAILED: exit $status, not 75"; cat "$dir/out"; }
    says busy "NOT RUN: slow.in time ran out of time, and without the bug: timed out"
done
# One that prints without end takes the word from the tests beside it, and is seen all the same.
mkdir talks
echo 'Workspace { members: ["src/maths", "src/user", "src/quiet", "src/bare", "src/tool", "src/slow", "src/talks"] }' >../workspace.blood
echo 'Package { name: "talks" }' >talks/package.blood
printf 'namespace talks\n\npub fn more() -> bool { false }\n' >talks/talks.blood
printf 'namespace talks\n\ntest "it ends" { provide { std.sys.Host } { while more() { std.sys.Stdio.eprintln("%%s") } } }\ntest "beside it" { assert "a".len() == 1 }\n' "$(printf 'word %.0s' {1..200})" >talks/talks_tests.blood
plant talks/talks.blood chatter 'bool { false }' 'bool { true }' >"$dir/talks.txt"
echo "== a test that prints without end"
status=0
ROOM=$dir/room ../bench/plants --own --quick --memory "" --jobs 1 --seconds 100 "$dir/talks.txt" >"$dir/out" 2>&1 || status=$?
[ "$status" -eq 0 ] || { bad=1; echo "FAILED: exit $status, not 0"; cat "$dir/out"; }
says chatter "caught by time: a test prints without end"
# An assert is an assert, whatever its line and the name of its test look like.
mkdir words
echo 'Workspace { members: ["src/maths", "src/user", "src/quiet", "src/bare", "src/tool", "src/slow", "src/talks", "src/words"] }' >../workspace.blood
echo 'Package { name: "words" }' >words/package.blood
printf 'namespace words\n\npub fn one() -> u64 { 1 }\n' >words/words.blood
{ printf 'namespace words\n'; printf '\n%.0s' {1..134}; printf 'test "what timed out is killed with signal 9" {\n    assert one() == 1\n}\n'; } >words/words_tests.blood
plant words/words.blood named '{ 1 }' '{ 2 }' >"$dir/words.txt"
echo "== an assert on line 137"
[[ $(sed -n 137p words/words_tests.blood) == *assert* ]] || { bad=1; echo "FAILED: it is not on line 137"; }
status=0
ROOM=$dir/room ../bench/plants --own --quick --memory "" --jobs 1 --seconds 100 "$dir/words.txt" >"$dir/out" 2>&1 || status=$?
[ "$status" -eq 0 ] || { bad=1; echo "FAILED: exit $status, not 0"; cat "$dir/out"; }
says named "caught by words.what timed out is killed with signal 9"
# A file of tests that fails alone without the bug too is not believed: this one needs the other beside it.
mkdir odd
echo 'Workspace { members: ["src/maths", "src/user", "src/quiet", "src/bare", "src/tool", "src/slow", "src/talks", "src/words", "src/odd"] }' >../workspace.blood
echo 'Package { name: "odd" }' >odd/package.blood
printf 'namespace odd\n\npub fn one() -> u64 { 1 }\n' >odd/odd.blood
printf 'namespace odd\n\ntest "one is one" { provide { std.sys.Host } { std.sys.Fs.write("%s", b"")?; assert one() == 1 } }\n' "$dir/beside" >odd/one_tests.blood
cat >odd/odd_tests.blood <<END
namespace odd

test "never alone" {
    provide { std.sys.Host } {
        let tries = one() * 100
        while tries > 0 && !std.sys.Fs.exists("$dir/beside")? { std.sys.Clock.sleep(std.time.millis(100)); tries -= 1 }
        assert std.sys.Fs.exists("$dir/beside")?
        std.sys.Fs.remove("$dir/beside")?
    }
}
END
plant odd/odd.blood odd '{ 1 }' '{ 2 }' >"$dir/odd.txt"
echo "== a hint that fails without the bug"
status=0
ROOM=$dir/room ../bench/plants --own --quick --memory "" --jobs 1 --seconds 100 "$dir/odd.txt" >"$dir/out" 2>&1 || status=$?
[ "$status" -eq 0 ] || { bad=1; echo "FAILED: exit $status, not 0"; cat "$dir/out"; }
says odd "caught by odd.one is one"
grep -q "^0 caught by the file of tests that was tried first, 1 not" "$dir/out" || { bad=1; echo "FAILED: the hint was believed:"; cat "$dir/out"; }
# A store of the sources that do not pass says nothing of a bug.
sed -i.old 's/fn five() -> u64 { 5 }/fn five() -> u64 { "5" }/' maths/maths.blood
status=0
ROOM=$dir/room ../bench/plants --only caught --memory "" --seconds 3 "$dir/all.txt" >"$dir/out" 2>&1 || status=$?
[ "$status" -eq 75 ] || { bad=1; echo "FAILED: exit $status, not 75"; cat "$dir/out"; }
says caught "NOT RUN: without a bug"
exit $bad
