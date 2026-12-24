#!/usr/bin/env bash
# lock-plant.sh [JOBS], with ONLY=PATTERN for some: plants each bug of lock-plant.txt in a copy of its own
# and runs the tests of the package that should notice. A bug that lives is
# printed as MISSED; one that does not even compile as REFUSED.
cd "$(dirname "$0")"/..
J=${1:-2}; W=$(mktemp -d /tmp/blood-ui-plant.XXXX); L=$PWD/bench/lock-plant.txt; N=$(wc -l < $L)
work() {
  mkdir $W/$1; rsync -a --exclude .blood . $W/$1/t; cd $W/$1/t || exit
  for ((i = $1 + 1; i <= N; i += J)); do
    IFS=$'\t' read -r pkg f old new what < <(sed -n ${i}p $L)
    [ "$new" = - ] && new=; [[ "$what" == ${ONLY:-*} ]] || continue
    cp $f $W/$1/keep
    OLD=$old NEW=$new perl -0pi -e 'BEGIN { ($o, $n) = @ENV{qw(OLD NEW)}; s/\\n/\n/g for $o, $n } $c = s/\Q$o\E/$n/; END { exit !$c }' $f || echo "NOT PLANTED $what"
    out=$(cd $pkg && timeout 300 blood test . --timeout 60 2>&1)
    if ! last=$(grep 'passed=' <<< "$out" | tail -1); then last=none; fi
    case "$last" in *failed=0*refused=0*) r=MISSED;; *failed=0*) r=REFUSED;; *failed=*) r=caught;; *) r="NO RESULT";; esac
    echo "$r: $what"; cp $W/$1/keep $f
  done
}
for ((k = 0; k < J; k++)); do (work $k) & done; wait; rm -rf $W
