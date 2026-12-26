#!/usr/bin/env bash
# leaves-test.sh: whether bench/leaves.py ends what a command leaves behind, however it hides
# (a session of its own, no environment, no parent), passes the rest through, and ends no other.
set -u
leaves=${LEAVES:-$(cd "$(dirname "$0")" && pwd)/leaves.py}
dir=$(mktemp -d); bad=0
sleep 60 & other=$!
trap 'rm -rf "$dir"; kill $other 2>/dev/null' EXIT
ok() { if [ "$2" = "$3" ]; then echo "ok: $1"; else bad=1; echo "FAILED: $1: $2, not $3"; fi; }
# It has no parent, no environment and no ear for TERM.
hide='(setsid env -i "$(command -v bash)" -c "trap \"\" TERM; echo \$\$ > $0; while :; do :; done" > /dev/null 2>&1 &); while [ ! -s "$0" ]; do sleep 0.05; done'
gone() { [ -s "$1" ] || { echo "it never began"; return; }; if kill -0 "$(cat "$1")" 2>/dev/null; then echo "it lives"; else echo gone; fi; }
ok "words and exit code" "$(echo in | "$leaves" bash -c 'cat; echo out; echo "$0"; exit 7' 'two words'; echo $?)" $'in\nout\ntwo words\n7'
"$leaves" bash -c "$hide; exit 3" "$dir/a"; ok "it ends as the command does" $? 3
ok "what is left then" "$(gone "$dir/a")" gone
for sig in TERM INT HUP; do
    "$leaves" bash -c "$hide; sleep 60" "$dir/$sig" & p=$!
    for _ in $(seq 100); do [ -s "$dir/$sig" ] && break; sleep 0.05; done
    kill -$sig $p; wait $p; ok "told to stop with $sig" $? $((128 + $(kill -l $sig)))
    ok "what is left after $sig" "$(gone "$dir/$sig")" gone
done
# An orphan that ended is gone at once, not when the command ends.
ok "an orphan that ended" "$("$leaves" bash -c '(sleep .2 & echo $! > "$0"); p=$(cat "$0"); sleep 1; [ -e /proc/$p ] && echo there || echo gone' "$dir/orphan")" gone
"$leaves" bash -c 'kill -9 $$'; ok "a command that was killed" $? 137
"$leaves" "$dir/none" 2>/dev/null; ok "no such program" $? 127
much='import mmap; mmap.mmap(-1, 1 << 30, mmap.MAP_PRIVATE)'
LEAVES_MB=500 "$leaves" python3 -c "$much" 2>/dev/null; ok "a program that asks for more memory than it may" $? 1
LEAVES_MB=2000 "$leaves" python3 -c "$much"; ok "and one that may" $? 0
# One of root's cannot be ended. Here only leaves.py's own kill is refused, for whoever sleeps 61 s.
cat > "$dir/refused.py" <<'END'
import importlib.util, os, sys
at = importlib.util.spec_from_file_location("leaves", sys.argv.pop(1)); leaves = importlib.util.module_from_spec(at)
sys.path.insert(0, ""); at.loader.exec_module(leaves); kill = os.kill
def refusing(p, s):
    if b"sleep\x0061" in open(f"/proc/{p}/cmdline", "rb").read(): raise PermissionError(1, "not permitted")
    kill(p, s)
os.kill = refusing; sys.exit(leaves.main())
END
python3 "$dir/refused.py" "$leaves" bash -c "sleep 61 & echo \$! > \"$dir/root\"; $hide; exit 3" "$dir/beside" 2> "$dir/said"; ok "the exit code beside one that may not be ended" $? 3
ok "what else is left then" "$(gone "$dir/beside")" gone
ok "it is named" "$(cat "$dir/said")" "leaves.py: $(cat "$dir/root") (sleep 61) is another user's and runs on"
kill -9 "$(cat "$dir/root")" "$(cat "$dir/beside")" 2>/dev/null
ok "another's program" "$(kill -0 $other && echo there)" there
exit $bad
