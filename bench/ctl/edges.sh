#!/usr/bin/env bash
# What a shell can do to a program: no output to write to, no environment, bad
# bytes, no socket. Prints how each ends; RUST and BLOOD side by side.
#
# usage: edges.sh RUST BLOOD
set -u
dir=$(mktemp -d /tmp/blood-edges.XXXXXX)
trap 'rm -rf "$dir"' EXIT
bad=$(printf 'a\377')
touch "$dir/file"
mkdir "$dir/$bad"

try() {
    # What Blood says when it does better than Rust, which then need not agree.
    local name=$1 script=$2 own=${3:-}
    for p in "$RUST" "$BLOOD"; do
        out=$(env -i P="$p" BAD="$bad" D="$dir" PATH="$PATH" timeout 15 bash -c "$script" 2>&1 | tr -d '\000' | cut -c1-200 | head -3)
        echo "$out" > "$dir/said.$([ "$p" = "$RUST" ] && echo rust || echo blood)"
    done
    cat "$dir/said.rust" >> "$dir/all"
    if [ -n "$own" ] && [ "$(head -1 "$dir/said.blood")" = "$own" ]; then echo "its own $name: $own"
    elif cmp -s "$dir/said.rust" "$dir/said.blood"; then echo "same    $name: $(head -1 "$dir/said.rust")"; else wrong=1; echo "differs $name"; sed 's/^/    rust:  /' "$dir/said.rust"; sed 's/^/    blood: /' "$dir/said.blood"; fi
}

RUST=$1 BLOOD=$2 wrong=0
. "$(dirname "$(realpath "$0")")/../verdict.sh"; there "$RUST" "$BLOOD"
try 'no variables' '$P msg version; echo "exit $?"'
try 'an empty SCOOT_SOCKET' 'SCOOT_SOCKET= XDG_RUNTIME_DIR=/none $P msg version; echo "exit $?"'
try 'a socket that is a file' 'SCOOT_SOCKET=$D/file $P msg version; echo "exit $?"'
try 'a socket path that is too long' 'SCOOT_SOCKET=/$(printf a%.0s {1..120}) $P msg version; echo "exit $?"'
try 'a socket path that is not UTF-8' 'SCOOT_SOCKET=$D/$BAD/s $P msg version; echo "exit $?"' "scoot: the socket's path is not UTF-8"
try 'a word that is not UTF-8' '$P msg type $BAD; echo "exit $?"' 'scoot: an argument is not UTF-8'
try 'a full disk' '$P msg help > /dev/full; echo "exit $?"'
try 'a closed output' '$P msg help >&-; echo "exit $?"'
try 'a reader that has gone' '{ sleep 0.3; $P msg help; echo "exit $?" >&2; } | true'
try 'a refusal with closed errors' '$P msg nonsense 2>&-; echo "exit $?"'
try 'no words' '$P msg; echo "exit $?"'
[ "$(grep "^scoot: " "$dir/all" | sort -u | wc -l)" -gt 3 ] || { echo "hardly any answer: proves nothing"; exit 75; }
[ $wrong = 0 ]
