#!/usr/bin/env bash
# Runs a package's tests with a limit on each and on all of them, and leaves
# no test running: one that hangs outlives a `blood test` that was stopped.
# usage: bounded-test.sh PACKAGE_DIR [ARGS..]
cd "$1" || exit 2
shift
timeout 120 blood test --timeout 10 "$@" &
run=$!
# The ids of the run itself: test binaries are named after their runner's.
ids=$run
for _ in 1 2 3 4 5 6 7 8 9 10; do ids="$ids $(pgrep -P "$run" | tr '\n' ' ')"; sleep 0.05; done
wait $run
code=$?
for id in $(printf '%s\n' $ids | sort -u); do
    for p in $(pgrep -f "blood-tmp-$id-"); do
        case "$(readlink "/proc/$p/exe")" in
        /tmp/.k2-*.blood-tmp-"$id"-*) echo "left running, ended: $p"; kill "$p" ;;
        esac
    done
done
exit $code
