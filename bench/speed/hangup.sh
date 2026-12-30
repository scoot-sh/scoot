#!/usr/bin/env bash
# hangup.sh SCOOT...: SIGHUP must read the settings again and end nothing, and a
# child must still die of it. Ends with an error when that is not so.
set -u
[ $# -gt 0 ] || { echo "usage: $0 SCOOT..." >&2; exit 2; }
t=$(mktemp -d "${TMPDIR:-/tmp}/hangup.XXXXXX"); pid=; bad=0
trap 'if [ -n "$pid" ]; then kill -KILL $pid 2>/dev/null; fi; rm -rf "$t"' EXIT
mkdir -p "$t/run" "$t/cfg/scoot"; chmod 700 "$t/run"
unset WAYLAND_DISPLAY SCOOT_SOCKET
export XDG_RUNTIME_DIR=$t/run XDG_CONFIG_HOME=$t/cfg XDG_STATE_HOME=$t/state
check() { if [ "$2" = "$3" ]; then echo "  same: $1"; else echo "  WRONG: $1: $2, not $3"; bad=1; fi; }
lives() { kill -0 $pid 2>/dev/null; }
for scoot in "$@"; do
    echo "$scoot"
    printf '[toast]\nenable = true\n' > "$t/cfg/scoot/config.toml"
    "$scoot" --headless --socket "$t/ipc" -- sh -c "echo \$\$ > $t/child; exec sleep 60" > "$t/log" 2>&1 & pid=$!
    for _ in $(seq 100); do [ -s "$t/child" ] && [ -S "$t/ipc" ] && break; sleep 0.05; done
    printf '[appearance]\nbackground_color = "#ff0000"\n' > "$t/cfg/scoot/config.toml"
    kill -HUP $pid; sleep 0.4
    # The file is in use already, so a reload has nothing left to apply.
    said=$(timeout 5 env SCOOT_SOCKET="$t/ipc" "$scoot" msg reload 2>&1)
    lives || { check "it lives" no yes; pid=; rm -f "$t/child"; continue; }
    check "a hangup applied the file" "$(case "$said" in *background_color*) echo no;; *reloaded*) echo yes;; *) echo "$said";; esac)" yes
    printf '[appearance\n' > "$t/cfg/scoot/config.toml"
    for _ in $(seq 50); do kill -HUP $pid; done; sleep 0.4
    check "it lives after 50 with a broken file" "$(lives && echo yes)" yes
    child=$(cat "$t/child")
    check "a child holds nothing back" "$(awk '/^SigBlk/ { print $2 + 0 }' /proc/"$child"/status)" 0
    kill -HUP "$child"; sleep 0.2
    check "a child dies of it" "$(case "$(cat /proc/"$child"/stat 2>/dev/null)" in ''|*') Z'*) echo yes;; esac)" yes
    kill -TERM $pid; for _ in $(seq 40); do kill -0 $pid 2>/dev/null || break; sleep 0.05; done
    check "it ends when asked" "$(kill -0 $pid 2>/dev/null && echo no || echo yes)" yes
    wait $pid 2>/dev/null; pid=; rm -f "$t/child"
done
exit $bad
