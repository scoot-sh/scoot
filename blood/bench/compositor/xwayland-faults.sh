#!/usr/bin/env bash
# What the compositor does when the X server, or an X client, does not behave.
# A Wayland terminal is there all the time and must not notice.
#   TOOLS=PREFIX xwayland-faults.sh SCOOT_BINARY OUT_DIR [CASE...]
set -u
here=$(cd "$(dirname "$0")" && pwd)
scoot=$1 out=$2; shift 2; bad=0
. "$here/../verdict.sh"; there "$scoot"
wrong() { echo "WRONG in $c: $1"; bad=1; }
mkdir -p "$out"
real=$(command -v Xwayland)
cat > "$out/play.sh" << 'END'
PATH=$TOOLS-python/bin:$TOOLS-xclip/bin:$TOOLS-wlclip/bin:$PATH
titles() { say windows | jq -r '[.windows[].title] | sort | join(" ")'; }
server() { pgrep -P $pid -f "Xwayland :"; }
# The longest of ten answers, in ms: a compositor that waits for X is slow.
slowest() { local m=0; for _ in 1 2 3 4 5 6 7 8 9 10; do local a=$(date +%s%N); say locked > /dev/null || echo "NO ANSWER"; local d=$((($(date +%s%N) - a) / 1000000)); [ $d -gt $m ] && m=$d; done; echo "slowest answer $m ms"; }
ticks() { awk '{print $14+$15}' /proc/$pid/stat; }
foot -a way -T way sh -c 'exec cat' > /dev/null 2>&1 & way=$!; mine+=($way); sleep .5
echo "DISPLAY='$DISPLAY'"
case $CASE in
missing) ;;
kill) xeyes & mine+=($!); sleep .8; echo "before: $(titles)"; kill -9 $(server); sleep .5; echo "after: $(titles)"; xeyes & mine+=($!); sleep 1; echo "again: $(titles)" ;;
kill-in-drag) say pointer move 300 300; xeyes & mine+=($!); sleep .8; say pointer button left press > /dev/null; kill -9 $(server); sleep .2; say pointer move 600 300 > /dev/null; say pointer button left release > /dev/null; echo "after: $(titles)" ;;
leaves) xeyes & x=$!; sleep .8; echo "with: $(titles), server $(server | wc -l)"; kill $x; sleep 1.5; echo "without: $(titles), server $(server | wc -l)"; xeyes & mine+=($!); sleep .8; echo "next: $(titles)" ;;
frozen) xeyes & mine+=($!); sleep .8; kill -STOP $(server); for i in $(seq 40); do say action focus-column left > /dev/null; say action focus-column right > /dev/null; done; say type hello > /dev/null; slowest; echo "$(titles)"; a=$(ticks); sleep 2; echo "ticks in 2 s: $(($(ticks) - a))"; kill -CONT $(server); sleep .5; echo "$(titles)" ;;
crowd) xeyes & mine+=($!); sleep .5; python3 - << 'P' & mine+=($!)
from Xlib import X, display
import time
d = display.Display(); s = d.screen()
for i in range(400):
    w = s.root.create_window(0, 0, 50, 50, 0, s.root_depth, override_redirect=i % 2); w.map()
d.flush(); time.sleep(100)
P
sleep 3; echo "windows $(say windows | jq '.windows | length'), xeyes $(titles | grep -c xeyes)"; slowest ;;
many) for k in 1 2 3 4 5 6; do python3 - << 'P' & mine+=($!)
from Xlib import X, display
import time
d = display.Display(); s = d.screen()
for i in range(100):
    w = s.root.create_window(i, i, 50, 50, 0, s.root_depth, override_redirect=1, background_pixel=i * 999); w.map()
d.flush(); time.sleep(100)
P
done; xeyes & mine+=($!); sleep 4; echo "$(titles)"; slowest ;;
flood) python3 - << 'P' & mine+=($!)
from Xlib import X, Xatom, display
d = display.Display(); s = d.screen()
w = s.root.create_window(0, 0, 50, 50, 0, s.root_depth); w.map()
a = d.intern_atom('_NET_WM_NAME'); u = d.intern_atom('UTF8_STRING'); i = 0
while True:
    i += 1
    w.change_property(a, u, 8, (b'%d ' % i) * 4000); w.set_wm_class('c%d' % i, 'C%d' % i); w.configure(width=50 + i % 100); d.sync()
P
sleep 2; slowest; a=$(ticks); sleep 2; echo "ticks in 2 s: $(($(ticks) - a))" ;;
mute-owner) python3 - << 'P' & mine+=($!)
from Xlib import X, Xatom, display
import time
d = display.Display(); s = d.screen(); w = s.root.create_window(0, 0, 50, 50, 0, s.root_depth); w.map(); d.sync(); time.sleep(.5)
c = d.intern_atom('CLIPBOARD'); t = d.intern_atom('TARGETS'); w.set_selection_owner(c, X.CurrentTime); d.flush()
while True:
    e = d.next_event()
    if e.type == X.SelectionRequest and e.target == t:
        from Xlib.protocol import event
        e.requestor.change_property(e.property, Xatom.ATOM, 32, [d.intern_atom('UTF8_STRING')])
        e.requestor.send_event(event.SelectionNotify(time=e.time, requestor=e.requestor, selection=e.selection, target=e.target, property=e.property)); d.flush()
P
sleep .3; say action focus-column right; sleep 1; wl-paste -l; a=$(date +%s); timeout 20 wl-paste | wc -c; echo "gave up after about $(($(date +%s) - a)) s"; slowest ;;
deaf|stops) timeout 13 xeyes; slowest ;;
*) # A server of our own that misbehaves: X programs try it.
    for i in 1 2 3 4 5; do timeout 1 xeyes 2> /dev/null; done; slowest; a=$(ticks); sleep 2; echo "ticks in 2 s: $(($(ticks) - a))"; echo "$(titles)" ;;
esac
kill -0 $way && echo "the terminal lives"
awk '/^Pss:/ {s+=$2} END {print "Pss " s " kB"}' /proc/$pid/smaps
END
[ $# = 0 ] && set -- missing kill kill-in-drag leaves frozen crowd many flood mute-owner exits silent deaf refuses stops noise "nonsense 1" "nonsense 2" "liar 1" "liar 2" "liar 3" "liar 4" "liar 5" "liar 6"
for c in "$@"; do
    echo "--- $c"
    bin=$out/bin; rm -rf "$bin"; mkdir -p "$bin"
    case $c in
    missing) for p in sh foot xeyes jq sleep date awk kill timeout pgrep wc cat seq; do ln -s "$(command -v $p)" "$bin/$p" 2> /dev/null; done
        # Only the compositor lacks it.
        printf '#!/bin/sh\nPATH=%s exec %s "$@"\n' "$bin" "$scoot" > "$bin/run"; chmod +x "$bin/run"; use=$bin/run ;;
    kill|kill-in-drag|leaves|frozen|crowd|many|flood|mute-owner) use=$scoot ;;
    *) cp "$here/xwayland-fake.py" "$bin/Xwayland"; echo "$c" > "$bin/mode"; printf '#!/bin/sh\nPATH=%s:%s exec %s "$@"\n' "$bin" "$TOOLS-python/bin:$PATH" "$scoot" > "$bin/run"; chmod +x "$bin/run" "$bin/Xwayland"; use=$bin/run ;;
    esac
    CASE=${c%% *} timeout 90 bash "$here/xwayland-try.sh" "$use" "$out/run" "$out/play.sh" > "$out/said" 2>&1; cat "$out/said"
    # The terminal is there all the time, and nobody waits for X.
    grep -q "compositor lives" "$out/run/state" || wrong "the compositor is gone"
    grep -q "the terminal lives" "$out/said" || wrong "the terminal is gone"
    ! grep -q "NO ANSWER" "$out/said" || wrong "it did not answer"
    slow=$(sed -nE "s/^slowest answer ([0-9]+) ms/\1/p" "$out/said" | sort -n | tail -1); [ "${slow:-0}" -lt 1000 ] || wrong "an answer took $slow ms"
    awk -F": " '/^(before|after|again|with|next)/ && !/way/ { n++ } END { exit n > 0 }' "$out/said" || wrong "a window was lost"
    cat "$out/run/state"; grep -v 'INFO\|WAYLAND_DISPLAY=' "$out/run/log" | cut -c1-220 | sort | uniq -c | sort -rn | head -6
done
exit $bad
