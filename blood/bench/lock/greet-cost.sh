#!/usr/bin/env bash
# greet-cost.sh RUST BLOOD [ROUNDS [cost|start_cost]]: what each login screen costs, in
# turns: the medians, the least and the most, and in how many rounds Blood used less,
# with a sign test on the pairs. RAW, a file that keeps the rounds of several runs.
set -eu
R=$(realpath $1); B=$(realpath $2); N=${3:-9}; S=${4:-cost}; D=$(mktemp -d); trap 'rm -rf $D' EXIT; cd "$(dirname "$0")"; RAW=${RAW:-$D/all}
for ((i = 0; i < N; i++)); do turn="rust blood"; [ $((i % 2)) = 0 ] || turn="blood rust"; for w in $turn; do p=$R; [ $w = blood ] && p=$B; bash greet-scenes.sh $p $D/$i $S; [ -s $D/$i/$S.txt ] || { cat $D/$i/$S.err >&2; exit 1; }; sed "s/^/$w /" $D/$i/$S.txt >> $RAW; done; done
echo "load $(cut -d' ' -f1-3 /proc/loadavg)"
perl -lane 'my $w = shift @F; while (@F) { my $k = shift @F; push @{$v{$k}{$w}}, shift @F; $at{$k} //= $n++ }
  sub choose { my ($n, $k) = @_; my $c = 1; $c = $c * ($n - $_ + 1) / $_ for 1 .. $k; $c }
  END { for my $k (sort { $at{$a} <=> $at{$b} } keys %v) { my ($r, $o) = @{$v{$k}}{qw(rust blood)}; my ($n, $less) = (0, 0); for (0 .. $#$r) { next if $r->[$_] == $o->[$_]; $n++; $less++ if $o->[$_] < $r->[$_] }
    my ($p, $m) = (0, $less < $n - $less ? $less : $n - $less); $p += choose($n, $_) for 0 .. $m; $p = $n ? 2 * $p / 2 ** $n : 1;
    print join "  ", sprintf("%-14s", $k), (map { my @s = sort { $a <=> $b } @{$v{$k}{$_}}; sprintf "%s %s (%s to %s)", $_, $s[@s / 2], $s[0], $s[-1] } qw(rust blood)), ($p < .05 ? (2 * $less > $n ? "win" : "LOSS") : "not to be told apart,") . " $less of $n" } }' $RAW
