#!/usr/bin/env bash
# greet-cost.sh RUST BLOOD [ROUNDS]: what each login screen costs, in turns: the
# medians, then the least and the most.
R=$(realpath $1); B=$(realpath $2); N=${3:-9}; D=$(mktemp -d); cd "$(dirname "$0")"
for ((i = 0; i < N; i++)); do for w in rust blood; do p=$R; [ $w = blood ] && p=$B; bash greet-scenes.sh $p $D/$i cost; sed "s/^/$w /" $D/$i/cost.txt >> $D/all; done; done
echo "load $(cut -d' ' -f1-3 /proc/loadavg), $N rounds"
perl -lane 'my $w = shift @F; while (@F) { my $k = shift @F; push @{$v{$k}{$w}}, shift @F; $at{$k} //= $n++ } END { for my $k (sort { $at{$a} <=> $at{$b} } keys %v) { print join "  ", sprintf("%-14s", $k), map { my @s = sort { $a <=> $b } @{$v{$k}{$_}}; sprintf "%s %s (%s to %s)", $_, $s[@s / 2], $s[0], $s[-1] } qw(rust blood) } }' $D/all; rm -rf $D
