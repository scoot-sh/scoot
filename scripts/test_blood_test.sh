#!/usr/bin/env bash
# Whether scripts/blood-test fails when it should: once it ended with 0 where the
# code did not compile and no test ran. A workspace of three small packages, the
# real `blood`, which must be on PATH. About ten seconds.
set -euo pipefail
[ "$(uname)" != Darwin ] || { echo "not run: on a Mac blood-test runs the client's tests alone"; exit 0; }
script=$(cd "$(dirname "$0")" && pwd)/blood-test
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
# Blood takes no store inside a workspace, so what is not of the checkout lies beside it.
t=$dir/t
mkdir -p "$t/scripts" "$t/src"/{scoot,scootbar,new,empty}
cp "$script" "${script%/*}/blood-trim" "$t/scripts/"
mkdir "$t/looks" && echo a >"$t/looks/a"
mkdir "$t/bench" && cp "${script%/*}/../bench/beside.txt" "$t/bench/"
cd "$t/src"
export BLOOD_DB=$dir/stores BLOOD_PROVED=$dir/proved TMPDIR=$dir
echo 'Workspace { members: ["src/scoot", "src/scootbar", "src/new", "src/empty"] }' >../workspace.blood
for p in scoot scootbar new empty; do echo "Package { name: \"$p\" }" >$p/package.blood; done
printf 'namespace scoot\n\npub fn two() -> u64 { 2 }\n' >scoot/number.blood
printf 'namespace scoot\n\ntest "in no tests file" { assert 3u64 == 3 }\n' >scoot/lone.blood
printf 'namespace scoot\n\ntest "early" { assert two() + 1 == 3 }\n' >scoot/a_tests.blood
printf 'namespace scoot\n\ntest "late" { assert two() + 2 == 4 }\n' >scoot/z_tests.blood
printf 'namespace bar\n\ntest "bar" { assert 1u64 + 1 == 2 }\n' >scootbar/bar_tests.blood
printf 'namespace new\n\ntest "a package no group names" { assert 2u64 + 2 == 4 }\n' >new/new_tests.blood
printf 'namespace empty\n\npub fn one() -> u64 { 1 }\n' >empty/empty.blood

bad=0
# try WHAT WANTED_STATUS WANTED_TESTS [OPTION...]
try() {
    local what=$1 status=$2 tests=$3 got=0 passed
    shift 3
    ../scripts/blood-test "$@" >"$dir/out" 2>&1 || got=$?
    [ $got -eq 0 ] || got=1
    passed=$(awk -F'passed=' '/^[a-z0-9-]+, [0-9]+ s: / && NF > 1 {s += $2} END {print s + 0}' "$dir/out")
    if [ "$got $passed" = "$status $tests" ]; then echo "ok: $what"; else
        bad=1
        echo "FAILED: $what: status $got with $passed passed, not $status with $tests"
        cat "$dir/out"
    fi
}
try "every test runs, wherever it stands" 0 5
# Started with descriptors that are not its own, it gives them to no test.
printf 'namespace scoot\n\ntest "open" { provide { std.sys.Host } { for n in [7u64, 142] { assert !(std.sys.Fs.exists("/proc/self/fd/${n}") ?? true) } } }\n' >scoot/open_tests.blood
try "what it was started with stays out" 0 6 7</dev/null 142</dev/null
rm scoot/open_tests.blood
try "with an option too" 0 5 --timeout 60
try "one half" 0 3 --half 1 --timeout 60
try "the other half has all the rest" 0 2 --half 2 --timeout 60
try "a half that is not there" 1 0 --half 3
# The packages that a file names stay out, and nothing else does.
without() { printf '%s\n' "${@:4}" >"$dir/without"; try "$1" "$2" "$3" --without "$dir/without"; }
without "without one package" 0 4 new
without "without scoot, which is two groups" 0 2 scoot
without "a name that only begins alike leaves nothing out" 0 5 scootb ne
echo new >"$dir/without"
try "a name that no test has, without one package" 1 0 --without "$dir/without" -k nobody
without "an empty list leaves nothing out" 0 5
without "without any it says so, and that is no failure" 0 0 scoot scootbar new
grep -q '^not run, as --without names them: scoot scootbar new$' "$dir/out" || { bad=1; echo "FAILED: it does not say what it left out"; }
try "a list that is not there" 1 0 --without "$dir/none"
try "one half without a package of it" 0 3 --half 1 --without <(echo scootbar)
sed -i 's/two() + 1 == 3/two() + 1 == 4/' scoot/a_tests.blood
without "what is left still fails" 1 3 new
sed -i 's/two() + 1 == 4/two() + 1 == 3/' scoot/a_tests.blood
# How many groups run at once is for the memory that there is, also when a cgroup has less
# than the machine. A `blood` that notes when it begins and ends stands before the real one.
mkdir "$dir/bin" "$dir/group" "$dir/group/inner"
printf '#!/usr/bin/env bash\n[ "${1-}" = test ] || exec "%s" "$@"\necho 1 >>"%s"; sleep 1; r=0; "%s" "$@" || r=$?; echo -1 >>"%s"; exit $r\n' \
    "$(command -v blood)" "$dir/turns" "$(command -v blood)" "$dir/turns" >"$dir/bin/blood"
chmod +x "$dir/bin/blood"
# at_once WHAT WANTED OUTER_MAX OUTER_CURRENT INNER_MAX [IDLE], in MB: how many of the four groups.
at_once() {
    local most what=$1 mb=1048576
    rm -f "$dir/turns"
    echo $(($3 * mb)) >"$dir/group/memory.max"; echo $(($4 * mb)) >"$dir/group/memory.current"
    if [ "$5" = max ]; then echo max; else echo $(($5 * mb)); fi >"$dir/group/inner/memory.max"; echo 0 >"$dir/group/inner/memory.current"
    printf 'anon 5\ninactive_file %s\n' $((${6:-0} * mb)) >"$dir/group/memory.stat"
    PATH=$dir/bin:$PATH CGROUP=$dir/group/inner BLOOD_FRESH=1 try "$what" 0 5
    most=$(awk '{n += $1; if (n > most) most = n} END {print most + 0}' "$dir/turns")
    if [ "$most" = "$2" ]; then echo "ok: $2 at once"; else bad=1; echo "FAILED: $what: $most groups at once, not $2"; fi
}
at_once "the cgroup itself has room for one" 1 90000 0 1500
at_once "the one around it has room for two" 2 5000 2000 max
at_once "what it keeps of files is free" 2 5000 4500 max 2500
at_once "a cgroup that is full" 1 1000 1200 max
# Blood refuses an object when another blood puts its own under that name meanwhile, so no two groups share them.
printf '#!/usr/bin/env bash\n[ "${1-}" != test ] || echo "$BLOOD_CACHE_DIR" "$BLOOD_PKG_CACHE" >>"%s"\nexec "%s" "$@"\n' "$dir/caches" "$(PATH=${PATH#"$dir/bin:"} command -v blood)" >"$dir/bin/blood"
PATH=$dir/bin:$PATH BLOOD_FRESH=1 try "with a cache for each group" 0 5
apart="$(cut -d' ' -f1 "$dir/caches" | sort -u | wc -l) of $(wc -l <"$dir/caches"), $(cut -d' ' -f2 "$dir/caches" | sort -u | wc -l) of packages"
if [ "$(echo $apart)" = "4 of 4, 1 of packages" ]; then echo "ok: no two groups share one"; else bad=1; echo "FAILED: no two groups share one: $apart"; cat "$dir/caches"; fi
rm -rf "$dir/proved" "${dir:?}/bin"
# The store of this checkout is no store for another one.
mkdir "$dir/other"
cp -r "$t" "$dir/other/"
cd "$dir/other/t/src"
printf 'namespace new\n\ntest "only here" { assert 2u64 + 3 == 5 }\n' >new/more_tests.blood
try "a store made for another checkout" 1 0
grep -q "made for another checkout" "$dir/out" || { bad=1; echo "FAILED: it does not say whose store it is"; }
BLOOD_DB=$dir/other/stores try "a store of its own" 0 6
cd "$t/src"
rm -rf "$dir/other"
try "one name" 0 1 -k late
try "a name that no test has" 1 0 -k nobody
# Only a pass from nothing is noted, and only for what it was made of.
try "a pass that is not from nothing" 0 5
try "is not relied on" 0 5
if grep -q 'cached=[1-9]' "$dir/out"; then echo "ok: but Blood keeps its verdicts, though each run has a folder of its own"; else bad=1; echo "FAILED: Blood kept no verdict"; cat "$dir/out"; fi
BLOOD_FRESH=1 try "a pass from nothing" 0 5
try "is relied on" 0 0
try "but not for a name" 0 1 -k late
BLOOD_FRESH=1 try "nor by a run from nothing" 0 5
STORM=3 try "nor in another environment" 0 5
echo 'pub fn three() -> u64 { 3 }' >>new/new_tests.blood
try "one package was edited" 0 1
try "and again, as that pass was not from nothing" 0 1
echo 'Package { name: "new", deps: [Dep { name: "empty", source: .Path { path: "../empty" } }] }' >new/package.blood
BLOOD_FRESH=1 try "it uses another" 0 5
echo '// more' >>empty/empty.blood
try "and that one was edited" 0 1
echo '// more' >>scoot/number.blood
try "an edit of scoot" 0 4
BLOOD_FRESH=1 try "all from nothing" 0 5
echo b >"$t/looks/a"
try "a look was edited" 0 5
# What tests read beside src/ is listed in one place: whatever is added there counts.
BLOOD_FRESH=1 try "from nothing after that" 0 5
echo seventh/folder >>../bench/beside.txt
try "a folder was listed" 0 5
mkdir -p "$t/seventh/folder" && echo a >"$t/seventh/folder/a"
BLOOD_FRESH=1 try "from nothing with it" 0 5
try "is relied on with it" 0 0
echo b >"$t/seventh/folder/a"
try "what is in the new folder was edited" 0 5
mv ../bench/beside.txt "$dir/list"
try "without the list nothing is relied on" 1 0
mv "$dir/list" ../bench/beside.txt
echo 'test "wrong" { assert 1u64 == 3 }' >>scootbar/bar_tests.blood
BLOOD_FRESH=1 try "one fails from nothing" 1 5
try "and is not noted, but the others are" 1 1
printf 'namespace bar\n\ntest "bar" { assert 1u64 + 1 == 2 }\n' >scootbar/bar_tests.blood
rm -rf "$dir/proved"
cp scoot/a_tests.blood "$dir/keep"
echo 'test "wrong" { assert two() == 3 }' >>scoot/a_tests.blood
try "a test that fails" 1 5 --timeout 60
kept=$(sed -n 's/^scoot-1 failed with .* kept in //p' "$dir/out")
if [ -n "$kept" ] && grep -q "assert failed" "$kept"; then echo "ok: its output is kept"; else bad=1; echo "FAILED: its output is kept"; fi
try "a test that fails, by its name" 1 0 -k wrong
cp "$dir/keep" scoot/a_tests.blood
echo 'fn broken() -> u64 { nobody() }' >>scoot/number.blood
try "code that does not compile" 1 0
try "code that does not compile, with an option" 1 0 --timeout 60
try "code that does not compile, with a name" 1 0 -k late
printf 'namespace scoot\n\npub fn two() -> u64 { 2 }\n' >scoot/number.blood
cp "$dir/keep" scoot/a_tests.blood
echo 'fn broken() -> u64 { nobody() }' >>empty/empty.blood
try "a package without tests that does not compile" 1 0
BLOOD_FRESH=1 try "and from nothing" 1 0
printf 'namespace empty\n\npub fn one() -> u64 { 1 }\n' >empty/empty.blood
# A test that never ends, when the run is cut off: nothing of it runs on.
cp "$dir/keep" scoot/a_tests.blood
printf 'namespace scoot\n\npub fn two() -> u64 { 2 }\n' >scoot/number.blood
echo 'test "for ever" { let n = two(); while n > 1 { n = 2 + n % 2 } }' >>scoot/a_tests.blood
turning() { { grep -lszF "TMPDIR=$dir/" /proc/[0-9]*/environ || true; } | sed 's/environ$/exe/' | xargs -r readlink | grep -c '/[a-z]*\.bin' || true; }
if [ -r /proc/self/environ ]; then
    ../scripts/blood-test >"$dir/out" 2>&1 &
    run=$!
    for _ in $(seq 600); do [ "$(turning)" = 0 ] || break; sleep 0.1; done
    [ "$(turning)" != 0 ] || { bad=1; echo "FAILED: the test for ever never began"; }
    at=$(grep -hszoE "^TMPDIR=$dir/[^/]*/" /proc/[0-9]*/environ | tr '\0' '\n' | head -1 || true); at=${at#TMPDIR="$dir"/}
    # At seven letters, a test with a socket failed in one run of four: its path was too long.
    if [ ${#at} -le 4 ]; then echo "ok: the folder of the tests is short"; else bad=1; echo "FAILED: the folder of the tests is $at"; fi
    # Another's folder, whose name begins as this one's.
    env -i TMPDIR="$dir/${at%/}x" "$(command -v sleep)" 60 &
    other=$!
    kill $run
    wait $run || true
    left=$(turning)
    if kill $other 2>/dev/null; then echo "ok: another's program is left alone"; else bad=1; echo "FAILED: another's program was ended"; fi
    if [ "$left" = 0 ]; then echo "ok: a run that is cut off leaves nothing"; else bad=1; echo "FAILED: a run that is cut off leaves $left running"; fi
fi
rm scoot/*.blood scootbar/*_tests.blood new/*_tests.blood
echo 'Package { name: "scoot" }' >scoot/package.blood
try "no test at all" 1 0
exit $bad
