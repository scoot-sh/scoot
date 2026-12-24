#!/usr/bin/env bash
# Plants the bugs of compositor-bugs.txt one at a time in a copy of the
# sources and runs the tests on each. One that no test notices is a gap.
#   compositor-plant.sh WORK_DIR [FIRST [LAST]]
# BUGS names another list, and WITH a command to run the tests under, such as
# no-card.sh for those of the GPU.
set -u
here=$(cd "$(dirname "$0")" && pwd)
bugs=${BUGS:-$here/compositor-bugs.txt} with=${WITH:-}
work=$1 first=${2:-1} last=${3:-999}
mkdir -p "$work"
# Without the build caches: they are half a gigabyte.
tar -C "$here/.." --exclude=.blood -c workspace.blood package.lock scoot scoot-gl scoot-core scoot-ipc scootctl scoot-cursor scootkit | tar -C "$work" --warning=no-timestamp -x
sed -i 's/members: .*/members: ["scootkit", "scoot-core", "scoot-ipc", "scootctl", "scoot-cursor", "scoot-gl", "scoot"] }/' "$work/workspace.blood"
# One build cache for all of them.
export BLOOD_DB=$work/.blood
(cd "$work" && blood pkg lock > /dev/null)
run() {
    said=$(cd "$work/scoot" && timeout 900 $with blood test . --timeout 30 2>&1)
    sum=$(grep '^\(ok \)\?listed=' <<< "$said" | tail -1)
}
# Without a bug everything must pass, or nothing below means anything.
run
case "$sum" in
*failed=0*refused=0*) echo "as it is: $sum" ;;
*) echo "the tests fail with nothing planted: $sum"; grep "fail cases\|refused " <<< "$said"; exit 1 ;;
esac
count=$(grep -c '^<<<< ' "$bugs")
missed=0
for n in $(seq "$first" $((last < count ? last : count))); do
    file=$(perl -e 'local $/; my ($n, $bugs, $src, $dst) = @ARGV;
        open F, $bugs; my @b = (<F> =~ /^<<<< (\S+)\n(.*?)\n====\n(.*?)\n>>>>$/msg);
        my ($f, $old, $new) = @b[3 * $n - 3 .. 3 * $n - 1];
        open G, "$src/$f"; my $t = <G>; my $at = index $t, $old;
        die "bug $n does not fit $f\n" if $at < 0;
        substr($t, $at, length $old) = $new; open H, ">$dst/$f"; print H $t; print $f' "$n" "$bugs" "$here/../scoot" "$work/scoot") || exit 1
    [ "$(du -sm "$work" | cut -f1)" -lt 400 ] || rm -rf "$work"/.blood "$work"/*/.blood
    run
    case "$sum" in
    *failed=0*refused=0*) echo "$n $file: NOT NOTICED"; missed=$((missed + 1)) ;;
    *failed=0*|"") echo "$n $file: DOES NOT BUILD OR RUN: $(grep -m1 rejected <<< "$said" | cut -c1-160)" ;;
    *) echo "$n $file: noticed, $(grep -o 'failed=[0-9]*' <<< "$sum"), by $(grep -m2 "fail cases" <<< "$said" | sed "s/.*failure: //" | cut -c1-110 | paste -sd"|")" ;;
    esac
    cp "$here/../scoot/$file" "$work/scoot/$file"
done
echo "not noticed: $missed"
