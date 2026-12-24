#!/usr/bin/env bash
# Plants the bugs of lane-bugs.txt one at a time in a copy of the sources, and
# sees who notices: the tests, the scenes on vkms, or those with refusals.
#   lane-plant.sh WORK_DIR [FIRST [LAST]]     or BUGS="3 7" lane-plant.sh WORK_DIR
# Needs what vkms-screens.py needs, REFUSE_SO, SCOOT_TEST_CARD and SCOOT_TEST_VGEM.
set -u
here=$(cd "$(dirname "$0")" && pwd); bugs=$here/lane-bugs.txt work=$1 first=${2:-1} last=${3:-999}
mkdir -p "$work"
tar -C "$here/.." --exclude=.blood -c . | tar -C "$work" --warning=no-timestamp -x
export BLOOD_DB=$work/.blood
look() { # What the first that notices says.
    cd "$work/scoot" || exit 1
    said=$(blood build . --dev -o "$work/scoot.out" 2>&1) || { echo "DOES NOT BUILD: $(grep -m1 rejected <<< "$said" | cut -c1-150)"; return; }
    said=$(timeout 300 bash "$here/vkms-room.sh" blood test . -k scoot.route -k scoot.planes -k scoot.monitor -k scoot.tty -k "loan" --timeout 30 2>&1; blood test . -k "a point is not" --timeout 30 2>&1)
    [ "$(grep -c 'failed=0.*refused=0' <<< "$said")" = 2 ] || { echo "noticed by a test: $(grep -m1 'fail cases\|^scoot' <<< "$said" | cut -c1-110)"; return; }
    said=$(ONLY="blood cpu,blood gpu" timeout 100 python3 "$here/vkms-screens.py" - "$work/scoot.out" full steps 2>&1) || { echo "noticed by a scene: $(grep -m1 'WRONG\|Error' <<< "$said" | cut -c1-110)"; return; }
    said=$(timeout 100 python3 "$here/vkms-screens.py" - "$work/scoot.out" leaks 2>&1) || { echo "noticed by the count: $(grep -m1 'WRONG\|Error' <<< "$said" | cut -c1-140)"; return; }
    said=$(SHORT=1 CASE="the pointer|to show the client's|any change, later|the GPU breaks|busy for a while" timeout 400 python3 "$here/vkms-screens.py" - "$work/scoot.out" refusals 2>&1) || { echo "noticed when refused: $(grep -m1 'WRONG\|Error' <<< "$said" | cut -c1-110)"; return; }
    echo "NOT NOTICED"
}
# With nothing planted nobody may notice anything.
as=$(look); [ "$as" = "NOT NOTICED" ] || { echo "it is not well as it is: $as"; exit 1; }
count=$(grep -c '^<<<< ' "$bugs")
for n in ${BUGS:-$(seq "$first" $((last < count ? last : count)))}; do
    file=$(perl -e 'local $/; my ($n, $bugs, $src, $dst) = @ARGV;
        open F, $bugs; my @b = (<F> =~ /^<<<< (\S+)\n(.*?)\n====\n(.*?)\n>>>>$/msg);
        my ($f, $old, $new) = @b[3 * $n - 3 .. 3 * $n - 1];
        open G, "$src/$f"; my $t = <G>; my $at = index $t, $old;
        die "bug $n does not fit $f\n" if $at < 0;
        substr($t, $at, length $old) = $new; open H, ">$dst/$f"; print H $t; print $f' "$n" "$bugs" "$here/../scoot" "$work/scoot") || exit 1
    echo "$n $file: $(look)"
    cp "$here/../scoot/$file" "$work/scoot/$file"
done
