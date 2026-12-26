#!/usr/bin/env bash
# Whether scripts/blood-build builds what the package's table says, builds again what an
# edit changed and nothing else, and fails when it should. A workspace of two small programs, the real
# `blood`, which must be on PATH. About a minute.
set -euo pipefail
script=$(cd "$(dirname "$0")" && pwd)/blood-build
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/scripts" "$dir/nix" "$dir/blood"/{one,two,both}
cp "$script" "${script%/*}/blood-trim" "$dir/scripts/"
cd "$dir/blood"
export BLOOD_DB=$dir/stores TMPDIR=$dir
# In CI nothing is left alone; this tests the desk.
unset CI BLOOD_FRESH NIX_BUILD_TOP
cat >../nix/blood-apps.nix <<'E'
  programs = {
    one = {
      entry = "one.main";
      description = "One";
    };
    second = {
      entry = "two.main";
      opt = "s";
      binary = "the-second";
      also.the-checker = "one.main";
    };
  };
  binaryOf = name: name;
E
echo 'Workspace { members: ["one", "two", "both"] }' >workspace.blood
echo 'Package { name: "both" }' >both/package.blood
printf 'namespace both\n\npub fn word() -> str { "first" }\n' >both/word.blood
for p in one two; do
    echo "Package { name: \"$p\", deps: [Dep { name: \"both\", source: .Path { path: \"../both\" } }] }" >$p/package.blood
    printf 'namespace %s\n\npub fn main() -> u8 needs { std.sys.Stdio } { std.sys.Stdio.write_out("%s ")  ?? (); std.sys.Stdio.write_out(both.word()) ?? (); 0 }\n' $p $p >$p/main.blood
done

bad=0
# try WHAT WANTED_STATUS WANTED_WORDS [PROGRAM...]: what the three programs say together.
try() {
    local what=$1 status=$2 words=$3 got=0 said= p
    shift 3
    ../scripts/blood-build "$@" >"$dir/out" 2>&1 || got=$?
    for p in one the-second the-checker; do [ ! -x "$dir/stores/programs/bin/$p" ] || said="$said$("$dir/stores/programs/bin/$p") "; done
    if [ "$got $said" = "$status $words" ]; then echo "ok: $what"; else
        bad=1
        echo "FAILED: $what: status $got and '$said', not $status and '$words'"
        cat "$dir/out"
    fi
}
try "a name that is not there" 2 "" nobody
try "one of them" 0 "one first " one
try "all" 0 "one first two first one first "
sed -i.old 's/first/later/' both/word.blood
try "an edit, and one of them" 0 "one later two first one first " one
try "the edit in all" 0 "one later two later one later "
# How many of the three it leaves alone, which it says.
left() {
    local what=$1 wanted=$2 got=0 n
    shift 2
    ../scripts/blood-build --quick "$@" >"$dir/out" 2>&1 || got="status $?"
    n=$(sed -n 's/^\([0-9]\) of 3: nothing changed.*/\1/p' "$dir/out")
    if [ "$got ${n:-0}" = "0 $wanted" ]; then echo "ok: $what"; else
        bad=1
        echo "FAILED: $what: it left ${n:-0} alone, not $wanted ($got)"
        cat "$dir/out"
    fi
}
# changed WHAT LEFT: LEFT of them are left alone now, and all of them the next time.
changed() { left "$1" "$2"; left "    and then nothing is" 3; }
bin=$dir/stores/quick/bin made=$dir/stores/quick/made
left "the first time" 0
touch "$dir/before"
left "nothing changed" 3
[ -z "$(find "$bin" -type f -newer "$dir/before")" ] || { bad=1; echo "FAILED: a program was written"; }
# The sources.
echo '// A note.' >>two/main.blood
changed "a file of one program" 2
touch -r one/main.blood "$dir/date"
sed 's/one /eno /' one/main.blood >"$dir/new" && cat "$dir/new" >one/main.blood && touch -r "$dir/date" one/main.blood
changed "a file of the same size and date" 1
[ "$("$bin/one")" = "eno later" ] || { bad=1; echo "FAILED: it is the old one"; }
sed 's/eno /one /' one/main.blood >"$dir/new" && cat "$dir/new" >one/main.blood
changed "and back" 1
printf 'namespace both\n\npub fn more() -> u64 { 1 }\n' >both/more.blood
changed "a new file in what they share" 0
rm both/more.blood
changed "one that went away" 0
echo picture >one/icon.png
changed "a file that is no source, in a package" 1
chmod a-r one/icon.png
left "a file that cannot be read, so all are built" 0
left "    and again" 0
chmod a+r one/icon.png
changed "and can be read" 0
echo 'Lock { deps: [] }' >package.lock
changed "the lock file" 0
mkdir order && echo main >order/one.txt
changed "an order list" 0
sed -i.old 's/name: "both"/name:  "both"/' both/package.blood && rm both/package.blood.old
left "a package that is not understood, always" 0
left "    and again" 0
echo 'Package { name: "both", batches: [Batch { name: "all", include: ["both/*.blood"] }] }' >both/package.blood
left "one that names files, which could be anywhere" 0
left "    and again" 0
echo 'Package { name: "both" }' >both/package.blood
changed "and understood" 0
# How they are built.
BLOOD_CPU=generic left "a variable that Blood reads" 0
BLOOD_CPU=generic left "    and then nothing is" 3
changed "without it" 0
export BLOOD_ORDER=$dir/list
echo a >"$dir/list"
changed "a variable that names a file, as for link.sh" 0
echo b >"$dir/list"
changed "what is in that file" 0
unset BLOOD_ORDER
changed "without that one" 0
mkdir "$dir/libs" && LIBRARY_PATH=$dir/libs${LIBRARY_PATH:+:$LIBRARY_PATH}
export LIBRARY_PATH
changed "where the C libraries are" 0
echo a >"$dir/libs/libm.note"
changed "a C library" 0
mkdir "$dir/path" && PATH=$dir/path:$PATH
real=$(command -v blood)
printf '#!/bin/sh\n[ "$1" != --version ] || { cat "%s"; exit 0; }\nexec "%s" "$@"\n' "$dir/version" "$real" >"$dir/path/blood"
echo "blood 0.0.0" >"$dir/version"
chmod +x "$dir/path/blood"
changed "another Blood" 0
echo "blood 0.0.1" >"$dir/version"
changed "its version" 0
rm "$dir/path/blood"
changed "the first one again" 0
printf '#!/bin/sh\nexit 1\n' >"$dir/path/ld.mold" && chmod +x "$dir/path/ld.mold"
changed "another linker" 0
packages=${BLOOD_PKG_CACHE:-${BLOOD_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/blood}/v1/pkgs}
mkdir "$dir/packages" && if [ -d "$packages" ]; then cp -r "$packages/." "$dir/packages/"; fi
export BLOOD_PKG_CACHE=$dir/packages
mkdir "$dir/packages/abc" && echo a >"$dir/packages/abc/x.blood"
changed "where the packages are" 0
echo b >"$dir/packages/abc/x.blood"
changed "what is in a package, under the same name" 0
sed -i.old 's/opt = "s"/opt = "2"/' ../nix/blood-apps.nix
changed "how two of them are optimized" 1
echo '# A note.' >>../scripts/blood-build
changed "the script" 0
# The program.
rm "$bin/one"
changed "a program that is gone" 2
touch -r "$bin/one" "$dir/date"
tr 'a' 'b' <"$bin/one" >"$dir/new" && cat "$dir/new" >"$bin/one" && touch -r "$dir/date" "$bin/one"
changed "one of the same size and date with other bytes" 2
head -c 1000 "$bin/one" >"$dir/new" && cat "$dir/new" >"$bin/one"
changed "one half written" 2
chmod -x "$bin/one"
changed "one that cannot be run" 2
touch -t 203001010000 "$bin/one"
left "a date in the future does no harm" 3
# Stopped in the middle of an edit that is then taken back.
cp both/word.blood "$dir/word"
sed -i.old 's/later/never/' both/word.blood && rm both/word.blood.old
../scripts/blood-build --quick >/dev/null 2>&1 &
run=$!
for _ in $(seq 100); do [ -e "$made/one" ] || break; sleep 0.02; done
kill $run 2>/dev/null || true
wait $run 2>/dev/null || true
cp "$dir/word" both/word.blood
changed "after a build that was stopped" 0
# Two at once: whose program is there? Neither notes anything down.
mkdir "$made.lock" && sleep 100 &
other=$!
sleep 0.2
echo $other >"$made.lock/pid"
left "while another one builds there" 0
[ -e "$made.lock/other" ] || { bad=1; echo "FAILED: the other one is not told"; }
kill $other
changed "when that one is gone" 0
# Who always builds all.
CI=1 left "in CI" 0
changed "    and what it left behind is not trusted" 0
BLOOD_FRESH=1 left "from nothing" 0
IN_NIX_SHELL='' NIX_BUILD_TOP=/build left "in a build of Nix" 0
try "all of them after that" 0 "one later two later one later "
echo 'fn broken() -> u64 { nobody() }' >>two/main.blood
sed -i.old 's/later/third/' both/word.blood
# Blood checks the whole workspace, so none is built, and the old ones stay.
try "code that does not compile" 1 "one later two later one later "
grep -q nobody "$dir/out" || { bad=1; echo "FAILED: it does not say what is wrong"; }
sed -i.old '/broken/d' two/main.blood
try "mended" 0 "one third two third one third "
rm -rf "$dir/stores/quick"
../scripts/blood-build --quick one >"$dir/out" 2>&1 || { bad=1; cat "$dir/out"; }
[ "$("$dir/stores/quick/bin/one" 2>&1)" = "one third" ] && ! cmp -s "$dir/stores/quick/bin/one" "$dir/stores/programs/bin/one" && [ ! -e "$dir/stores/quick/bin/the-second" ] &&
    echo "ok: --quick, one of them, beside the shipped ones" || { bad=1; echo "FAILED: --quick"; }
# With the store of this checkout Blood builds these sources for another one too, and ends with 0.
mkdir "$dir/other"
cp -r "$dir/blood" "$dir/nix" "$dir/scripts" "$dir/other/"
cd "$dir/other/blood"
sed -i.old 's/third/other/' both/word.blood
try "a store made for another checkout, and what came of it is gone" 1 "two third one third " one
grep -q "made for another checkout" "$dir/out" || { bad=1; echo "FAILED: it does not say whose store it is"; }
try "the same for all of them" 1 ""
rm -rf "$dir/stores"
try "a store of its own" 0 "one other two other one other "
exit $bad
