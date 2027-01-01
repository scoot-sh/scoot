#!/usr/bin/env bash
# Shows whether Blood's machine-wide code cache tells g(A, B) from g(B, A), where
# A and B are constants. 0.0.22 does not: the second build prints the first's
# answer. 0.0.23, 0.0.24, 0.0.28 and 0.0.30 do. cache-edits.py tries many more kinds of edits. Everything is in folders of its own.
# usage: cache-order.sh   (exits 1 if an answer is wrong)
set -eu
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/swap"
cd "$work/swap"
printf 'Package {\n    name: "swap"\n    entry: "swap.main"\n}\n' > package.blood
bad=0
for mode in --release --dev; do
  export HOME=$work/home$mode BLOOD_DB=$work/home$mode/db
  mkdir -p "$HOME"
  for want in 'A, B:4' 'B, A:23'; do
    cat > main.blood <<END
namespace swap

const A: u32 = 10
const B: u32 = 3

fn g(a: u32, b: u32) -> u32 { if a > b { a - b - b } else { a + b + b } }

pub fn main() -> u8 needs { std.sys.Host } {
    std.sys.Stdio.eprintln("\${g(${want%:*})}")
    0
}
END
    timeout 120 blood build "$mode" -o="$work/out" . > "$work/log" 2>&1 || { cat "$work/log"; echo "it was not built: proves nothing"; exit 2; }
    got=$("$work/out" 2>&1)
    echo "$mode g(${want%:*}) = $got, should be ${want#*:}"
    [ "$got" = "${want#*:}" ] || bad=1
  done
done
exit $bad
