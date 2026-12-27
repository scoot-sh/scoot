#!/usr/bin/env bash
# processor.sh arm64|amd64 FILE...: whether these programs run on every processor of
# the kind, as BLOOD_CPU=generic promises, and not only on newer ones. Nix's build asks
# it of what ships (nix/blood-distro.nix). Needs llvm-objdump, which reads both kinds.
#
# Newer instructions are in each program all the same: the libraries inside have a
# second way for processors that say they can. So it asks whether the compiler took
# them for granted.
#   amd64  It then writes every move of a vector as AVX does, and none as SSE2 does.
#   arm64  It then writes the atomic ones of ARMv8.1 wherever it needs one. Otherwise
#          they are only in libgcc's helpers, which ask first, and which always use the
#          same registers; nor is there a dot product of ARMv8.2.
set -euo pipefail
kind=${1:-}; shift || true
case $kind in arm64 | amd64) ;; *) sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2 ;; esac
[ $# -gt 0 ] || { echo "WRONG: no program to look at"; exit 1; }
bad=0
for file; do
    code=$(mktemp)
    llvm-objdump -d --no-show-raw-insn --no-leading-addr "$file" >"$code"
    read -r all old new < <(awk -v kind=$kind '
        kind == "amd64" && $1 ~ /^mov([au]p[sd]|dq[au])$/ { old++ }
        kind == "amd64" && $1 ~ /^vmov([au]p[sd]|dq[au])/ { new++ }
        kind == "arm64" && $1 ~ /^(ldaxr|ldxr)/ { old++ }
        kind == "arm64" && $1 ~ /^(cas|swp|ld(add|clr|set|eor|[su]max|[su]min))[abhlp]*$/ && $0 !~ /[wx]0, [wx]1, \[x2\]$|[wx]0, [wx]0, \[x1\]$/ { new++ }
        kind == "arm64" && $1 ~ /^[su]dot$/ { new++ }
        NF > 1 { all++ }
        END { print all + 0, old + 0, new + 0 }' "$code")
    rm "$code"
    # A file that could not be read has neither.
    if [ "$all" -lt 1000 ] || [ "$old" = 0 ]; then
        echo "WRONG: $(basename "$file"): $all instructions, $old of the old kind: is it a program for $kind that needs no newer one?"; bad=1
    elif { [ $kind = amd64 ] && [ "$new" -ge "$old" ]; } || { [ $kind = arm64 ] && [ "$new" -gt 0 ]; }; then
        echo "WRONG: $(basename "$file") needs a newer processor: $new instructions of the newer kind, $old of the old"; bad=1
    else
        echo "$(basename "$file"): any $kind processor ($old of the old kind, $new of the newer)"
    fi
done
exit $bad
