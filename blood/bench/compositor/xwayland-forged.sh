#!/usr/bin/env bash
# X clients that lie to the window manager, or have it work on the screen's own
# window and on its own: with the real X server, windows still come after it.
#   TOOLS=PREFIX MSG=SCOOT xwayland-forged.sh SCOOT_BINARY OUT_DIR [CASE...]
# TOOLS as in xwayland-faults.sh. Rust fails "events" and "keys".
set -u
here=$(cd "$(dirname "$0")" && pwd)
scoot=$1 out=$2; shift 2; bad=0
. "$here/../verdict.sh"; there "$scoot"
mkdir -p "$out"
cat > "$out/play.py" << 'END'
import os, struct, sys, time
from Xlib import X, Xatom, display
from Xlib.protocol import event, request, rq
case = sys.argv[1]
d = display.Display(); s = d.screen(); root = s.root; A = d.intern_atom
errors = []; d.set_error_handler(lambda e, r=None: errors.append(type(e).__name__))


def show(title):
    w = root.create_window(0, 0, 200, 100, 0, s.root_depth, background_pixel=0x4080c0, event_mask=X.PropertyChangeMask)
    w.change_property(A('_NET_WM_NAME'), A('UTF8_STRING'), 8, title.encode()); w.map(); d.sync(); time.sleep(.6)
    return w


def forge(kind, *words, number=0):
    """As a client would write it: any event, to all who listen at the root."""
    class Raw(rq.Event):
        def __init__(self): self._binary = struct.pack('=BBH', kind, 0, number) + struct.pack('=%dI' % len(words), *words).ljust(28, b'\0')
    request.SendEvent(display=d.display, propagate=0, destination=root, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask, event=Raw())


def copy(window, name):
    """Reads the clipboard by way of any window: its length."""
    window.change_attributes(event_mask=X.PropertyChangeMask)
    place, got = A(name), 0
    window.delete_property(place); d.sync()
    window.convert_selection(A('CLIPBOARD'), A('UTF8_STRING'), place, X.CurrentTime); d.sync()
    first, end = True, time.time() + 5
    while time.time() < end:
        p = window.get_full_property(place, X.AnyPropertyType)
        if p is None: time.sleep(.02); continue
        window.delete_property(place); d.sync()
        if first and p.property_type != A('INCR'): return len(p.value)
        if not first and len(p.value) == 0: return got
        if not first: got += len(p.value)
        first = False
    return 'no end after %d' % got


one = show('one')
ours = d.create_resource_object('window', root.get_full_property(A('_NET_SUPPORTING_WM_CHECK'), Xatom.WINDOW).value[0])
frame = one.query_tree().parent
if case == 'root': print('copied', copy(root, 'PLACE'), flush=True)
elif case == 'half':
    # It begins and never goes on.
    root.convert_selection(A('CLIPBOARD'), A('UTF8_STRING'), A('PLACE'), X.CurrentTime); d.sync(); time.sleep(.5)
elif case == 'ours':
    for w in (ours, frame): forge(X.MapRequest, root.id, w.id)
    forge(X.MapRequest, root.id, root.id)
    # And with no lie at all.
    ours.map(); ours.configure(x=5, y=5, width=300, height=300); frame.convert_selection(A('CLIPBOARD'), A('UTF8_STRING'), A('PLACE'), X.CurrentTime); d.sync(); time.sleep(.5)
elif case == 'events':
    for w in (one, ours, frame, root):
        forge(X.DestroyNotify, root.id, w.id); forge(X.MapNotify, root.id, w.id, 1); forge(X.ConfigureRequest, root.id, w.id, 0, 7, 9 | 9 << 16, 15 << 16)
        forge(X.PropertyNotify, w.id, A('WM_NAME'), 9, 1); forge(X.ConfigureNotify, root.id, w.id, 0, 7, 9 | 9 << 16, 1 << 16)
elif case == 'keys':
    for n in (1, 30000, 60000): forge(X.KeymapNotify, 0xffffffff, number=n); d.sync(); time.sleep(.1)
d.sync(); time.sleep(.3)
two = show('two')
print('framed', two.query_tree().parent.id != root.id, 'and', one.query_tree().parent.id == frame.id, flush=True)
print('copied', copy(two, 'PLACE'), flush=True)
time.sleep(100)
END
cat > "$out/play.sh" << 'END'
PATH=$TOOLS-python/bin:$TOOLS-wlclip/bin:$PATH
yes 'a long line of Wayland' | head -c 200000 | wl-copy 2> /dev/null; sleep .4
python3 "$out/../play.py" "$CASE" > "$out/client" 2>&1 & mine+=($!)
for _ in $(seq 150); do [ "$(grep -c copied "$out/client")" -ge $([ $CASE = root ] && echo 2 || echo 1) ] && break; sleep .1; done
cat "$out/client"
echo "windows: $(say windows | jq -r '[.windows[].title] | sort | join(",")')"
END
[ $# = 0 ] && set -- plain root half ours events keys
for c in "$@"; do
    echo "--- $c"
    CASE=$c timeout 60 bash "$here/xwayland-try.sh" "$scoot" "$out/run" "$out/play.sh" > "$out/said" 2>&1; cat "$out/said"
    want=$([ "$c" = root ] && echo 'copied 200000'; echo 'framed True and True'; echo 'copied 200000'; echo 'windows: one,two')
    [ "$(cat "$out/said")" = "$want" ] || { echo "WRONG in $c"; bad=1; }
    grep -q "compositor lives" "$out/run/state" || { echo "WRONG in $c: the compositor is gone"; bad=1; }
done
exit $bad
