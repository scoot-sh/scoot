#!/usr/bin/env bash
# Plants the bugs of screens2-bugs.txt one at a time in a copy of the sources,
# each with a build cache of its own, and sees who notices: the tests, the seat
# and the plug at the points of a frame, refusals, colors, or a host that is
# written down.
#   screens2-plant.sh WORK_DIR [FIRST [LAST]]     or BUGS="3 7" screens2-plant.sh WORK_DIR
#   STAGES="tests colors" runs those stages only, out of tests pictures hosts
#   colors scenes refusals tips points storms: all of them take a few minutes.
# Needs what vkms-storm.py needs, and CARD_NODE for nested-host.py.
# 30 to 34 are for APPLE=33, with which vkms-refuse.c says no as Apple's driver
# does: 30 to 33 with "modprobe vkms enable_cursor=0 enable_overlay=1", and 34
# with a plane for the pointer.
set -u
here=$(cd "$(dirname "$0")" && pwd); bugs=$here/screens2-bugs.txt work=$1 first=${2:-1} last=${3:-999}
mkdir -p "$work"
tar -C "$here/.." --exclude='.blood/k2*' --exclude=.blood/test-runs -c . | tar -C "$work" --warning=no-timestamp -x
real=$HOME; export HOME=$work/home
export BLOOD_DB=$work/.blood
on() { [[ " ${STAGES:-$1} " = *" $1 "* ]]; }
# Only a test that ran and failed has noticed something.
fails() { grep -q 'failed=0 .*refused=0' <<< "$2" && return 1
    grep -q 'failed=[1-9]' <<< "$2" && echo "noticed by $1: $(grep -m1 '^blood failure\|fail cases\|^scoot' <<< "$2" | cut -c1-140)" || echo "DID NOT RUN: $(tail -2 <<< "$2" | cut -c1-200)"; }
first_wrong() { grep -m1 'WRONG\|DIFFERENT\|Error' <<< "$1" | cut -c1-150 | grep . || echo "NOBODY SAYS WHAT, look at it: $(tail -1 <<< "$1" | cut -c1-150)"; }
look() { # What the first that notices says.
    # Of the caches only the packages stay, and the key they are signed with.
    rm -rf "$HOME" "$BLOOD_DB"/k2* "$BLOOD_DB"/test-runs; mkdir -p "$HOME/.cache/blood"; cp -r "$real/.cache/blood/pkgs" "$real/.cache/blood/plan.key" "$HOME/.cache/blood/"; cd "$work/scoot" || exit 1
    said=$(blood build . --dev -o "$work/scoot.out" 2>&1) || { echo "DOES NOT BUILD: $( (grep -m1 rejected <<< "$said" || tail -2 <<< "$said") | cut -c1-250)"; return; }
    ! on tests || said=$(timeout 300 blood test . --timeout 60 2>&1)
    ! on tests || ! fails "a test" "$said" || return
    ! on pictures || said=$(unset CARD; timeout 100 bash "$here/no-card.sh" blood test . -k "scoot.world.the GPU" -k scoot.world.what -k "scoot.world.a frame in memory" --timeout 60 2>&1)
    ! on pictures || ! fails "a picture's test" "$said" || return
    if [ -n "${APPLE:-}" ]; then
        said=$(ONLY="blood gpu" timeout 100 python3 "$here/vkms-screens.py" - "$work/scoot.out" steps 2>&1) || { echo "noticed by a scene: $(first_wrong "$said")"; return; }
        [ "$(cat /sys/module/vkms/parameters/enable_cursor)" = N ] || said=$(CASE=none timeout 150 python3 "$here/vkms-screens.py" - "$work/scoot.out" refusals 2>&1) || { echo "noticed when refused: $(first_wrong "$said")"; return; }
        said=$(timeout 150 python3 "$here/vkms-storm.py" "$work/scoot.out" points "after the flip, away" 2>&1) || { echo "noticed at a point: $(first_wrong "$said")"; return; }
        echo "NOT NOTICED"; return
    fi
    ! on hosts || said=$(timeout 200 python3 "$here/nested-host.py" - "$work/scoot.out" 2>&1) || { echo "noticed by a host: $(first_wrong "$said")"; return; }
    ! on hosts || said=$(timeout 100 python3 "$here/gpu-absent.py" - "$work/scoot.out" "no libEGL" "as it is" 2>&1) || { echo "noticed without a GPU: $(first_wrong "$said")"; return; }
    ! on hosts || said=$(timeout 100 python3 "$here/vkms-steer.py" "${RS:--}" "$work/scoot.out" 2>&1) || { echo "noticed by what windows are told: $(first_wrong "$said")"; return; }
    ! on colors || said=$(timeout 200 python3 "$here/vkms-colors.py" "$work/scoot.out" 2>&1) || { echo "noticed by the colors: $(first_wrong "$said")"; return; }
    ! on scenes || said=$(ONLY="blood cpu,blood gpu" timeout 100 python3 "$here/vkms-screens.py" - "$work/scoot.out" full steps 2>&1) || { echo "noticed by a scene: $(first_wrong "$said")"; return; }
    ! on refusals || said=$(CASE=none timeout 200 python3 "$here/vkms-screens.py" - "$work/scoot.out" refusals 2>&1) || { echo "noticed when refused: $(first_wrong "$said")"; return; }
    ! on tips || said=$(CASE="the pointer" timeout 100 python3 "$here/vkms-screens.py" - "$work/scoot.out" refusals 2>&1) || { echo "noticed with the pointer drawn in: $(first_wrong "$said")"; return; }
    ! on points || said=$(timeout 190 python3 "$here/vkms-storm.py" "$work/scoot.out" points "after the flip, away" "the fence is open, away" "the fence is open, reset" "before the flip, unplugged" "drawn, after the flip, dark" "answer is not read, the client leaves" 2>&1) || { echo "noticed at a point: $(first_wrong "$said")"; return; }
    ! on storms || said=$(SEEDS=0:5 timeout 200 python3 "$here/vkms-storm.py" "$work/scoot.out" random 2>&1) || { echo "noticed in a storm: $(first_wrong "$said")"; return; }
    echo "NOT NOTICED"
}
if [ -z "${BUGS:-}" ]; then as=$(look); [ "$as" = "NOT NOTICED" ] || { echo "it is not well as it is: $as"; exit 1; }; echo "nothing planted, nothing noticed"; fi
count=$(grep -c '^<<<< ' "$bugs")
for n in ${BUGS:-$(seq "$first" $((last < count ? last : count)))}; do
    file=$(perl -e 'local $/; my ($n, $bugs, $src, $dst) = @ARGV;
        open F, $bugs; my @b = (<F> =~ /^<<<< (\S+)\n(.*?)\n====\n(.*?)\n?>>>>$/msg);
        my ($f, $old, $new) = @b[3 * $n - 3 .. 3 * $n - 1];
        open G, "$src/$f"; my $t = <G>; my $at = index $t, $old;
        die "bug $n does not fit $f\n" if $at < 0;
        substr($t, $at, length $old) = $new; open H, ">$dst/$f"; print H $t; print $f' "$n" "$bugs" "$here/../scoot" "$work/scoot") || exit 1
    echo "$n $file: $(look)"
    cp "$here/../scoot/$file" "$work/scoot/$file"
done
rm -rf "$work"
