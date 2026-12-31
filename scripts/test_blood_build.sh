#!/usr/bin/env bash
# Whether scripts/blood-build builds what the package's table says, builds again what an
# edit changed and nothing else, and fails when it should. A workspace of two small programs, the real
# `blood`, which must be on PATH. About a minute. --plants instead puts a bug at a time into what
# tells whether anything changed during a build, and fails if this test does not notice it: 5 minutes, 12 on a busy machine.
set -euo pipefail
script=${SCRIPT:-$(cd "$(dirname "$0")" && pwd)/blood-build}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
if [ "${1-}" = --plants ]; then
    lived=0
    # plant WHAT TEST SED: the test whose name begins with TEST fails.
    plant() {
        sed "$3" "$script" >"$dir/blood-build" && chmod +x "$dir/blood-build"
        if cmp -s "$script" "$dir/blood-build"; then lived=1; echo "DOES NOT FIT: $1"; return; fi
        if SCRIPT=$dir/blood-build bash "$0" >"$dir/said" 2>&1; then lived=1; echo "LIVED: $1"; return; fi
        if grep -q "^FAILED: *$2" "$dir/said"; then echo "caught: $1"; else lived=1; echo "NOT BY ITS TEST: $1"; grep FAILED "$dir/said" || tail -3 "$dir/said"; fi
    }
    plant "no look at the times" "an edit that is taken back" '/^    changes .*cmp -s/d'
    plant "the date that programs can set" "an edit that is taken back, and the date too" 's/%i %C@ %p/%T@ %T@ %p/; s/%i %Fc %N/%Fm %Fm %N/; s/{ whole = 1 }/{ whole = 0 }/'
    plant "no folders" "a file that was there for a while" "s/find -L \\. ! -path/find -L . -type f ! -path/"
    plant "not the packages" "a package that was another for a while" '/|| find -L "\$packages"/d'
    plant "not the files of variables" "a file that a variable names" 's/\[\[ \$p == .* \]\] && \[ -e "\$p" \]/false/'
    plant "not the C libraries" "a C library that was another for a while" '/^    \[ .* named+=("${libs\[@\]}")$/d'
    plant "what a killed run left stays" "what a run that was killed left" 's/ "\$made"\.\[0-9\]\*; do/; do/'
    plant "what has no number goes too" "somebody's own folder is gone" 's/^    \[\[ \$pid =~ .* \]\] || continue$/    [ -e "$old" ] || continue/'
    plant "nor may it be there" "    and one with the same number" '/^rm -rf "\$new"$/d'
    plant "whole seconds will do" "a disk that keeps whole seconds, again" 's/{ whole = 1 }/{ whole = 0 }/'
    plant "built where another may write" "another's program, there before ours is" 's/^new=.*/new=$bin/; /^mkdir "\$new"$/d; /^rm -rf "\$new"$/d; s/ && mv -f "\$new[^;]*;/;/; s|\.new\.\$\$/\$name|$name|g'
    [ "$(uname)" = Darwin ] || plant "a Mac's level is everybody's" "how one of them is optimized on a Mac" 's/{ if (os .*) opt = /{ opt = /'
    [ "$(uname)" != Linux ] || plant "nothing is read ahead" "not read ahead" 's/^        cat "\$kept".*/        true \&/'
    [ "$(uname)" != Linux ] || plant "the largest is not" "not read ahead" 's| "\$kept"/memo\.\*||'
    [ "$(uname)" != Linux ] || plant "the reader goes on" "the reader is left" '/kill "\$ahead"/d'
    plant "one cache for all" "one cache for all" 's/ BLOOD_CACHE_DIR=[^ ]*//'
    plant "told to end, it leaves what it started" "told to end with TERM" '/^    trap .*\$run \$ahead/d'
    [ "$(uname)" != Linux ] || plant "told to end, it leaves the reader" "told to end with TERM" 's/kill \$run \$ahead/kill $run/'
    plant "told to end, it leaves Blood" "told to end with TERM" 's/kill \$run \$ahead/kill $ahead/'
    plant "it hears no INT" "told to end with INT" 's/^\(trap .*\) INT TERM$/\1 TERM/'
    plant "the first build is not told" "told to end in the very first" 's/^    pids=(\$!)$/    pids=()/'
    plant "hashed when all are built" "    and there after ours" 's/^        mv "\$bin.*is"$/        (cd "$bin" \&\& $sum "$name") >"$made\/$name.is"/'
    exit $lived
fi
# Blood takes no store inside a workspace, so what is not of the checkout lies beside it.
t=$dir/t
mkdir -p "$t/scripts" "$t/nix" "$t/src"/{one,two,both}
cp "$script" "$t/scripts/blood-build"
cp "$(dirname "$0")/blood-trim" "$t/scripts/"
cd "$t/src"
export BLOOD_DB=$dir/stores TMPDIR=$dir
# In CI nothing is left alone; this tests the desk.
unset CI BLOOD_FRESH NIX_BUILD_TOP
cat >../nix/blood-apps.nix <<'E'
  programs = {
    one = {
      entry = "one.main";
      optOnMac = "s";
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
echo 'Workspace { members: ["src/one", "src/two", "src/both"] }' >../workspace.blood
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
echo 'Lock { deps: [] }' >../package.lock
changed "the lock file" 0
mkdir order && echo main >order/one.txt
changed "an order list" 0
sed -i.old 's/name: "both"/name:  "both"/' both/package.blood && rm both/package.blood.old
left "a package that is not understood, always" 0
left "    and again" 0
echo 'Package { name: "both", batches: [Batch { name: "all", include: ["src/both/*.blood"] }] }' >both/package.blood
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
sed -i.old 's/optOnMac = "s"/optOnMac = "2"/' ../nix/blood-apps.nix
if [ "$(uname)" = Darwin ]; then left "how one of them is optimized on a Mac" 2; else left "how one of them is optimized on a Mac" 3; fi
echo '# A note.' >>../scripts/blood-build
changed "the script" 0
# The program.
rm "$bin/one"
changed "a program that is gone" 2
touch -r "$bin/one" "$dir/date"
# Bytes, not letters: the tr of macOS stops at what is no text.
LC_ALL=C tr 'a' 'b' <"$bin/one" >"$dir/new"
cat "$dir/new" >"$bin/one" && touch -r "$dir/date" "$bin/one"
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
# While Blood builds: what is in $dir/before is done as it begins, and $dir/after as it ends.
printf '#!/bin/sh\n[ "$1" != build ] || [ ! -e "%s/before" ] || . "%s/before"\n"%s" "$@"; r=$?\n[ "$1" != build ] || [ ! -e "%s/after" ] || . "%s/after"\nexit $r\n' "$dir" "$dir" "$real" "$dir" "$dir" >"$dir/path/blood"
chmod +x "$dir/path/blood"
changed "a Blood that is slow" 0
# Blood refuses an object when another blood puts its own under that name meanwhile, so no two programs share them.
echo "echo \"\$BLOOD_CACHE_DIR\" >>$dir/caches" >"$dir/before"
rm "$made"/*
left "each with a cache of its own" 0
rm "$dir/before"
if [ "$(sort -u "$dir/caches" | grep -c "^$dir/stores/quick/kept-")" = 3 ]; then echo "ok:     and no two share one"; else bad=1; echo "FAILED: one cache for all:"; cat "$dir/caches"; fi
# meanwhile WHAT BEFORE AFTER: done during a build of one program and taken back, so that all
# hashes are as before. Nobody knows what Blood read: the next run builds it again.
meanwhile() {
    echo "$2" >"$dir/before"
    echo "$3" >"$dir/after"
    rm "$made/one"
    ../scripts/blood-build --quick one >"$dir/out" 2>&1 || { bad=1; cat "$dir/out"; }
    rm "$dir/before" "$dir/after"
    ../scripts/blood-build --quick one >>"$dir/out" 2>&1 || bad=1
    if [ "$(grep -c '^one: built' "$dir/out")" = 2 ] && [ "$("$bin/one")" = "one later" ]; then echo "ok: $1"; else bad=1; echo "FAILED: $1: $("$bin/one")"; cat "$dir/out"; fi
    left "    and then nothing is" 3
}
word=$t/src/both/word.blood
meanwhile "an edit that is taken back" "sed 's/later/wrong/' $word >$dir/new; cp $word $dir/word; cat $dir/new >$word" "cat $dir/word >$word"
meanwhile "a file that comes back as it was, with its date" "mv $word $dir/word; sed 's/later/wrong/' $dir/word >$word" "mv $dir/word $word"
meanwhile "an edit that is taken back, and the date too" "sed 's/later/wrong/' $word >$dir/new; cp -p $word $dir/word; cat $dir/new >$word" "cat $dir/word >$word; touch -r $dir/word $word"
meanwhile "a file that was there for a while" "echo 'namespace both' >$t/src/both/more.blood" "rm $t/src/both/more.blood"
meanwhile "a package that was another for a while" "echo c >$dir/packages/abc/x.blood" "echo b >$dir/packages/abc/x.blood"
# With its date as before: these are listed by date and size too, to the minute, and a new minute would build all again.
note=$dir/libs/libm.note
meanwhile "a C library that was another for a while" "cp -p $note $dir/note; echo b >$note" "cat $dir/note >$note; touch -r $dir/note $note"
echo a >"$dir/list"
export BLOOD_ORDER=$dir/list
changed "a list again" 0
meanwhile "a file that a variable names" "echo b >$dir/list" "echo a >$dir/list"
unset BLOOD_ORDER
changed "and without it" 0
# others WHAT AFTER: another run, which keeps no notes, writes its old program in the place of ours.
others() {
    cp "$bin/one" "$dir/one.old"
    sed -i.old "s/$from/$to/" "$word" && rm "$word.old"
    echo "$2" >"$dir/after"
    ../scripts/blood-build --quick >"$dir/out" 2>&1 || { bad=1; cat "$dir/out"; }
    rm "$dir/after"
    ../scripts/blood-build --quick >"$dir/out" 2>&1 || { bad=1; cat "$dir/out"; }
    if [ "$("$bin/one")" = "one $to" ]; then echo "ok: $1"; else bad=1; echo "FAILED: $1: $("$bin/one")"; cat "$dir/out"; fi
}
from=later to=other
others "another's program, there before ours is" "case \"\$*\" in *' one.main '*'/one'*) cp $dir/one.old $bin/one ;; esac"
from=other to=later
others "    and there after ours" "case \"\$*\" in *' two.main '*) for i in \$(seq 100); do [ \"\$($bin/one)\" != 'one later' ] || break; sleep 0.1; done; cp $dir/one.old $bin/one ;; esac"
rm "$dir/path/blood"
changed "the real Blood again" 0
# What Blood looks things up in is read ahead, all of it by the names that this Blood gives it, and nobody waits for that.
if [ "$(uname)" = Linux ]; then
    printf '#!/bin/sh\ncase "$*" in */k2-cache/*) echo $$ >"%s/ahead.pid"; printf "%%s\\n" "$@" >"%s/ahead"; exec sleep 300 ;; esac\nexec "%s" "$@"\n' "$dir" "$dir" "$(command -v cat)" >"$dir/path/cat"
    chmod +x "$dir/path/cat"
    rm "$made/one"
    left "one that is built while its store is read ahead" 2
    rm "$dir/path/cat"
    some=
    for of in checkout.index checkout.pack cursor/ intern. memo.; do grep -q "kept-one/k2-cache/build/$of" "$dir/ahead" 2>/dev/null || some="$some $of"; done
    while IFS= read -r of; do [ -e "$of" ] || some="$some $of"; done < <(cat "$dir/ahead" 2>/dev/null)
    if [ -z "$some" ]; then echo "ok:     and what is read is there"; else bad=1; echo "FAILED: not read ahead:$some"; fi
    if ! kill "$(cat "$dir/ahead.pid" 2>/dev/null || echo 0x)" 2>/dev/null; then echo "ok:     and nobody reads on when it is built"; else bad=1; echo "FAILED: the reader is left"; fi
fi
# Told to end while Blood runs, and on Linux the reader beside it: both end with it, and before it. Whoever sends
# the signal may send it to this one process alone, and nothing else would tell them.
printf '#!/bin/sh\n[ "$1" = build ] || exec "%s" "$@"\necho $$ >"%s/blood.pid"\nexec sleep 300\n' "$real" "$dir" >"$dir/path/blood"
printf '#!/bin/sh\ncase "$*" in */k2-cache/*) echo $$ >"%s/cat.pid"; exec sleep 300 ;; esac\nexec "%s" "$@"\n' "$dir" "$(command -v cat)" >"$dir/path/cat"
chmod +x "$dir/path/blood" "$dir/path/cat"
# ended WHAT SIGNAL STORE WHO...
ended() {
    local what=$1 signal=$2 store=$3 run w pid left=
    shift 3
    rm -f "$dir"/*.pid
    # INT is kept from what a shell without a terminal starts beside itself, but for set -m; and from all of us, if
    # this test was started so. That only the env of GNU undoes.
    set -m
    BLOOD_DB=$store "${hears[@]}" ../scripts/blood-build --quick one >"$dir/out" 2>&1 &
    run=$!
    set +m
    for w in "$@"; do for _ in $(seq 200); do [ ! -s "$dir/$w.pid" ] || break; sleep 0.1; done; done
    kill "-$signal" $run
    for _ in $(seq 100); do kill -0 $run 2>/dev/null || break; sleep 0.1; done
    ! kill -KILL $run 2>/dev/null || left=" itself"
    wait $run 2>/dev/null || true
    for w in "$@"; do
        pid=$(sed -n 1p "$dir/$w.pid" 2>/dev/null)
        if [ -z "$pid" ]; then left="$left no-$w"; elif kill -KILL "$pid" 2>/dev/null; then left="$left $w"; fi
    done
    if [ -z "$left" ]; then echo "ok: $what"; else bad=1; echo "FAILED: $what: left are$left"; fi
}
both=(blood) hears=(env)
! env --default-signal=INT true 2>/dev/null || hears+=(--default-signal=INT)
[ "$(uname)" != Linux ] || both+=(cat)
rm "$made/one"
ended "told to end with TERM" TERM "$dir/stores" "${both[@]}"
ended "told to end with INT" INT "$dir/stores" "${both[@]}"
ended "told to end in the very first build" TERM "$dir/empty" blood
rm -r "$dir/path/blood" "$dir/path/cat" "$dir/empty"
left "    and the real Blood after that" 2
left "    and then nothing is" 3
# macOS asks its stat, not find.
if find . -maxdepth 0 -printf '' 2>/dev/null; then
    printf '#!/bin/sh\ncase "$*" in *%%C@*) "%s" "$@" | sed "s/\\.[0-9]* /.0000000000 /" ;; *) exec "%s" "$@" ;; esac\n' "$(command -v find)" "$(command -v find)" >"$dir/path/find"
    chmod +x "$dir/path/find"
    sed -i.old 's/later/later /' "$word" && rm "$word.old"
    left "a disk that keeps whole seconds" 0
    left "a disk that keeps whole seconds, again" 0
    rm "$dir/path/find"
    sed -i.old 's/later /later/' "$word" && rm "$word.old"
    changed "and one that does not" 0
fi
[ -z "$(ls -d "$bin"/.new.* 2>/dev/null)" ] || { bad=1; echo "FAILED: a folder of a run is left"; }
# What a killed run leaves, of a number that is free and of the next run's own.
gone=$(sh -c 'echo $$')
mkdir "$made.$gone" "$made.$gone.after" "$bin/.new.$gone"
# Names that are not ours stay.
mkdir "$bin/.new.config" "$bin/.new.a b" "$bin/.new.$gone.mine"
touch "$made.$gone.is" "$made.$gone.changes" "$made.$$.is"
rm "$made/one"
left "what a run that was killed left" 2
if [ -z "$(ls -d "$made.$gone"* "$bin/.new.$gone" 2>/dev/null)" ] && [ -e "$made.$$.is" ]; then rm "$made.$$.is"; else bad=1; echo "FAILED: what a run that was killed left is there, or that of one that runs is not"; fi
if [ -d "$bin/.new.config" ] && [ -d "$bin/.new.a b" ] && [ -d "$bin/.new.$gone.mine" ]; then echo "ok:     and what is not ours stays"; else bad=1; echo "FAILED: somebody's own folder is gone"; fi
rm -rf "$bin/.new.config" "$bin/.new.a b" "$bin/.new.$gone.mine"
rm "$made/one"
if bash -c 'mkdir "$1/.new.$$" && exec ../scripts/blood-build --quick' - "$bin" >"$dir/out" 2>&1; then echo "ok:     and one with the same number"; else bad=1; echo "FAILED:     and one with the same number"; cat "$dir/out"; fi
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
# The store of this checkout is no store for another one, and the programs beside it are not that one's.
mkdir "$dir/other"
cp -r "$t" "$dir/other/"
cd "$dir/other/t/src"
sed -i.old 's/third/other/' both/word.blood
try "a store made for another checkout, and what came of it is gone" 1 "two third one third " one
grep -q "made for another checkout" "$dir/out" || { bad=1; echo "FAILED: it does not say whose store it is"; }
try "the same for all of them" 1 ""
rm -rf "$dir/stores"
try "a store of its own" 0 "one other two other one other "
exit $bad
