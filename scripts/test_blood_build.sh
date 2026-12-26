#!/usr/bin/env bash
# Whether scripts/blood-build builds what the package's table says, builds again what an
# edit changed, and fails when it should. A workspace of two small programs, the real
# `blood`, which must be on PATH. About ten seconds.
set -euo pipefail
script=$(cd "$(dirname "$0")" && pwd)/blood-build
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/scripts" "$dir/nix" "$dir/blood"/{one,two,both}
cp "$script" "${script%/*}/blood-trim" "$dir/scripts/"
cd "$dir/blood"
export BLOOD_DB=$dir/stores TMPDIR=$dir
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
echo 'fn broken() -> u64 { nobody() }' >>two/main.blood
sed -i.old 's/later/third/' both/word.blood
# Blood checks the whole workspace, so none is built, and the old ones stay.
try "code that does not compile" 1 "one later two later one later "
grep -q nobody "$dir/out" || { bad=1; echo "FAILED: it does not say what is wrong"; }
sed -i.old '/broken/d' two/main.blood
try "mended" 0 "one third two third one third "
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
