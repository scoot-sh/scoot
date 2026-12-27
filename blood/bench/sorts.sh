#!/usr/bin/env bash
# sorts.sh PROGRAM [PROGRAM...]: what a step and the arrangement after it cost
# while floating windows, half of them dialogs of others, are raised and moved,
# in nanoseconds, best of 40 runs. That sorts the drawing order each time.
# A PROGRAM is `blood build scoot_core.main --release` of a version, or the
# Rust one of bench/rust-now.sh. They take turns, and have to end alike.
set -euo pipefail
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export LC_ALL=C
for n in 2 3 4 6 8 12 16 17 24 32 48 64; do
    perl -e '
        my $n = shift; srand 7;
        print "0 0 10 0 2 4602678819172646912 4607182418800017408\n1 1 0 0 1920 1080\n";
        for (1..$n) { my $p = $_ > 1 && $_ % 2 ? 1 + int rand($_ - 1) : 0; print "5 $_ 0 0 1 1 0 0 0 0 ", $p ? 1 : 0, " $p\n45 $_ 1\n" }
        for (1..3000) { my $w = 1 + int rand $n; print "23 $w\n47 $w ", int rand 900, " ", int rand 500, "\n" }
    ' $n >"$dir/$n"
    line="$n windows:"
    sums=
    for round in 1 2 3; do
        for p in "$@"; do
            read -r _ _ _ ns _ sum < <("$p" time 40 <"$dir/$n")
            line="$line $ns"
            sums="$sums$sum\n"
        done
        line="$line |"
    done
    [ "$(printf "$sums" | sort -u | wc -l)" = 1 ] || { echo "$n windows: they do not end alike: $line"; exit 1; }
    echo "$line"
done
