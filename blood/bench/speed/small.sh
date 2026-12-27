#!/usr/bin/env bash
# The desktop entries, curves and time zones of Blood against Rust's, and the
# build label against real repositories.
# usage: small.sh BLOOD_PROBE RUST_PROBE [FILES]
set -euo pipefail
blood=$(realpath "$1") rust=$(realpath "$2") files=${3:-200000}
here=$(cd "$(dirname "$0")" && pwd)
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$blood" "$rust"; bad=0 wrong=0
dir=$(mktemp -d /tmp/blood-small-XXXXXX)
trap 'rm -rf "$dir"' EXIT
cd "$dir"

# Real entries, then the same ones cut, spoiled and joined.
find /run/current-system/sw/share /nix/store -maxdepth 6 -name '*.desktop' 2>/dev/null | head -400 >list || true
FILES=$files perl - <<'END' >corpus
srand(7); my @s; open(L, "list"); while (<L>) { chomp; local $/; open(F, $_) or next; my $d = <F>; push @s, $d if defined $d && length($d) < 20000 }
push @s, "[Desktop Entry]\nName=A\nName[de_DE\@x]=B\\s\nName[de]=C\nName[sr\@latin]=D\\q\nIcon=a;b\\;c;\xc3\xa9;\nExec=foot -e\n[Desktop Action x]\nName=y\n";
my @odd = ("[", "]", "=", "\\", ";", "\n", "\r\n", " ", "\@", "\0", "\xc3", "\xa9", "\x7f", "\xc2\x85", "Name=", "\nIcon=", "\n[Desktop Entry]\n", "#", "\t", "x" x 4090, "[a]\n" x 31, "\\;", "\\\\", "de");
for my $i (0 .. $ENV{FILES} - 1) {
  my $d = $s[$i < @s ? $i : $i % 3 ? $#s : int rand @s];
  if ($i >= @s) { for (0 .. rand 5) { my $at = int rand(1 + length $d); substr($d, $at, int rand 3) = $odd[rand @odd] } $d = substr($d, 0, rand 6000) if $i % 11 == 0; }
  print pack("V", length $d), $d;
}
END
"$blood" entries corpus >e.blood; "$rust" entries corpus >e.rust
same "what $files desktop entries read as ($(grep -c ^entry e.rust) of them entries)" e.blood e.rust

"$blood" ease >c.blood; "$rust" ease >c.rust
paste -d' ' c.blood c.rust | awk '{ for (i = 1; i <= 7; i++) { d = $i - $(i + 7); if (d < 0) d = -d; if (d > most) most = d } } END { print "curves: " NR * 7 " points, at most " most " millionths apart"; exit most > 10 }' || wrong=1

[ $bad = 0 ] || exit 1  # What follows takes a minute.
n=0 odd=0
zones=${TZDIR:-/etc/zoneinfo}
check() { n=$((n + 1)); for w in blood rust; do TZ=$1 "${!w}" zone -2500000000 5000000000 86400 >z.$w; done; cmp -s z.blood z.rust || { odd=$((odd + 1)); echo "DIFFERENT: TZ=$1"; { diff z.blood z.rust || true; } | head -4 | cut -c1-200; }; }
for z in $(cd "$zones" && find -L . -type f ! -name '*.*' ! -path './right/*' | sed 's,^./,,' | sort); do check "$z"; done
for z in "" : UTC EST5EDT,M3.2.0,M11.1.0 'NOWHERE5' '<+0530>-5:30' 'AAA3BBB,J60/2,300/3:30' 'X0' 'nonsense!' /etc/passwd /etc 'IST-2IDT,M3.4.4/26,M10.5.0'; do check "$z"; done
echo "zones: $n, each day of 237 years and 160 times of day, $odd differ"

# The label, in repositories made for it.
g() { git -c user.name=x -c user.email=x@x -C repo "$@" >/dev/null 2>&1; }
says() { local got; got=$(LABEL_ROOT=$dir/${3:-repo} "$here/../../label.sh"); [[ $got =~ ^$2$ ]] && echo "label $1: $got" || { wrong=1; echo "WRONG label $1: $got, not $2"; }; }
mkdir -p repo/in; printf '[workspace.package]\nversion = "0.9.0"\n' | tee repo/Cargo.toml >repo/in/Cargo.toml
says "without git" 0\\.9\\.0
g init; g add .; g commit -m a; says "without a tag" '0\.9\.0\+1\.g[0-9a-f]{7}'
g tag v0.9.0; says "at its tag" 0\\.9\\.0
g commit --allow-empty -m b; g tag v0.9.1-rc1; g tag nightly; says "one later" '0\.9\.0\+1\.g[0-9a-f]{7}'
says "inside another repository" 0\\.9\\.0 repo/in
g tag v0.8.0; g tag -d v0.9.0; says "at an older tag" '0\.8\.0\+0\.g[0-9a-f]{7}'
[ $odd = 0 ] && [ $wrong = 0 ]
