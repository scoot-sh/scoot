#!/usr/bin/env bash
# Plants the bugs of seat-bugs.txt one at a time in a copy of blood/, and says
# whether scoot's tests and whether the scenes of seat.py notice. The stand-ins
# are proven by this too: many of these only they can see.
#   seat-plant.sh COPY PROGRAM [FIRST [LAST]]    PROGRAM is where to build it
# SCENES names the scenes to play; all otherwise, up to the first that notices.
set -u
copy=$1 program=$2 first=${3:-1} last=${4:-999}
bugs=$copy/bench/seat-bugs.txt
export BLOOD_DB=$copy/.blood
count=$(grep -c '^<<<< ' "$bugs") missed=0
for n in $(seq "$first" $((last < count ? last : count))); do
    file=$(sed -n 's/^<<<< //p' "$bugs" | sed -n "${n}p")
    cp "$copy/scoot/$file" "$program.kept"
    perl -e 'local $/; my ($n, $bugs, $at) = @ARGV;
        open F, $bugs; my @b = (<F> =~ /^<<<< \S+\n(.*?)\n====\n(.*?)\n>>>>$/msg);
        my ($old, $new) = @b[2 * $n - 2, 2 * $n - 1];
        open G, $at; my $t = <G>; my $i = index $t, $old; die "bug $n does not fit\n" if $i < 0;
        substr($t, $i, length $old) = $new; open H, ">$at"; print H $t' "$n" "$bugs" "$copy/scoot/$file" || exit 1
    tests=$(cd "$copy/scoot" && timeout 600 blood test . --timeout 60 2>&1 | grep '^\(ok \)\?listed=' | grep -o 'failed=[0-9]*')
    if built=$(cd "$copy/scoot" && timeout 600 blood build scoot.main --release -o "$program" 2>&1); then
        scene=$(STORMS=2 QUIET=1 FIRST_BAD=1 timeout 400 "${PYTHON:-python3}" "$copy/bench/seat.py" "$program" ${SCENES:-} 2>&1 | grep -A1 '^FAIL' | tr '\n' ' ' | cut -c1-150)
    else scene="DOES NOT BUILD: $(grep -m1 rejected <<< "$built" | cut -c1-150)"; fi
    cp "$program.kept" "$copy/scoot/$file"
    [ "$tests" = failed=0 ] && [ -z "$scene" ] && { missed=$((missed + 1)); scene="NOT NOTICED"; }
    echo "$n $file: tests ${tests:-none}; ${scene:-no scene notices}"
done
rm -f "$program.kept"
echo "not noticed: $missed"
