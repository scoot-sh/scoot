#!/usr/bin/env python3
"""An X11 client that does what it is told, a line at a time, and writes down
every event it gets: for xwayland-compare.sh. It needs python-xlib.

  open NAME KEY=VALUE...   makes a window: size=WxH at=X,Y color=N class=A,B
                           type=dialog above=NAME min=WxH max=WxH placed=1
                           input=0 take=1 delete=1 state=fullscreen,modal
                           loose=1 extents=L,R,T,B pid=N startup=TEXT inc=WxH
                           hidden=1 (made, but not mapped)
  map|unmap|destroy|iconify NAME    set NAME KEY=VALUE...
  place NAME X Y W H       asks for a place (a '-' is left out)
  state NAME add|remove|toggle WHAT[,WHAT]     activate NAME    haul NAME SIDE BUTTON
  props NAME | root        writes down properties   sync
"""
import select, sys
from Xlib import X, Xatom, Xutil, display, error
from Xlib.protocol import event, request

d = display.Display()
s = d.screen()
root = s.root
windows, names, said = {}, {}, open(sys.argv[1], 'a', buffering=1)
d.set_error_handler(lambda e, r=None: say('error', type(e).__name__, getattr(e, 'major_opcode', '')))
A = d.intern_atom


def say(*words):
    said.write(' '.join(str(w) for w in words) + '\n')


def name_of(w):
    i = getattr(w, 'id', w)
    return 'root' if i == root.id else names.get(i, 'other' if i else 'none')


def pair(v, by='x'):
    return [int(n) for n in v.split(by)]


def put(w, key, v):
    hints = w.hints
    if key == 'title':
        w.change_property(A('_NET_WM_NAME'), A('UTF8_STRING'), 8, v.encode())
    elif key == 'oldtitle':
        w.change_property(Xatom.WM_NAME, Xatom.STRING, 8, v.encode('latin-1'))
    elif key == 'class':
        w.set_wm_class(*v.split(','))
    elif key == 'type':
        w.change_property(A('_NET_WM_WINDOW_TYPE'), Xatom.ATOM, 32, [A('_NET_WM_WINDOW_TYPE_' + v.upper())])
    elif key == 'above':
        w.set_wm_transient_for(windows[v] if v in windows else root)
    elif key in ('min', 'max', 'inc', 'placed'):
        hints[key] = v
        flags, out = 0, {}
        if 'min' in hints: flags |= Xutil.PMinSize; out['min_width'], out['min_height'] = pair(hints['min'])
        if 'max' in hints: flags |= Xutil.PMaxSize; out['max_width'], out['max_height'] = pair(hints['max'])
        if 'inc' in hints: flags |= Xutil.PResizeInc; out['width_inc'], out['height_inc'] = pair(hints['inc'])
        if 'placed' in hints: flags |= Xutil.USPosition
        w.set_wm_normal_hints(flags=flags, **out)
    elif key == 'input':
        w.set_wm_hints(flags=Xutil.InputHint, input=int(v))
    elif key in ('take', 'delete'):
        w.protocols.add({'take': 'WM_TAKE_FOCUS', 'delete': 'WM_DELETE_WINDOW'}[key])
        w.set_wm_protocols([A(p) for p in sorted(w.protocols)])
    elif key == 'state':
        w.change_property(A('_NET_WM_STATE'), Xatom.ATOM, 32, states(v))
    elif key == 'extents':
        w.change_property(A('_GTK_FRAME_EXTENTS'), Xatom.CARDINAL, 32, [int(n) for n in v.split(',')])
    elif key == 'pid':
        w.change_property(A('_NET_WM_PID'), Xatom.CARDINAL, 32, [int(v)])
    elif key == 'startup':
        w.change_property(A('_NET_STARTUP_ID'), A('UTF8_STRING'), 8, v.encode())


def states(v):
    all = []
    for n in v.split(','):
        all += ['MAXIMIZED_HORZ', 'MAXIMIZED_VERT'] if n == 'maximized' else [n.upper()]
    return [A('_NET_WM_STATE_' + n) for n in all]


def tell_root(w, kind, data):
    root.send_event(event.ClientMessage(window=w, client_type=A(kind), data=(32, (data + [0] * 5)[:5])), event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)


def do(line):
    words = line.split()
    if not words: return
    verb, name, rest = words[0], words[1] if len(words) > 1 else '', words[2:]
    if verb == 'open':
        o = dict(r.split('=', 1) for r in rest)
        (wide, high), (x, y) = pair(o.pop('size', '300x200')), pair(o.pop('at', '0,0'), ',')
        w = root.create_window(x, y, wide, high, 0, s.root_depth, background_pixel=int(o.pop('color', '0x4080c0'), 16), override_redirect=int(o.pop('loose', 0)),
                               event_mask=X.StructureNotifyMask | X.FocusChangeMask | X.PropertyChangeMask | X.ButtonPressMask | X.ButtonReleaseMask | X.KeyPressMask | X.EnterWindowMask | X.LeaveWindowMask)
        w.hints, w.protocols = {}, set()
        windows[name], names[w.id] = w, name
        hidden = o.pop('hidden', None)
        for k, v in o.items(): put(w, k, v)
        if not hidden: w.map()
    elif verb == 'sync': d.sync(); say('synced')
    elif verb == 'root':
        for p in ('_NET_ACTIVE_WINDOW', '_NET_SUPPORTING_WM_CHECK', '_NET_CLIENT_LIST', '_NET_SUPPORTED', '_NET_CLIENT_LIST_STACKING'): show(root, p)
    else:
        w = windows[name]
        if verb == 'map': w.map()
        elif verb == 'unmap': w.unmap()
        elif verb == 'destroy': w.destroy()
        elif verb == 'iconify': tell_root(w, 'WM_CHANGE_STATE', [3])
        elif verb == 'set':
            for r in rest: put(w, *r.split('=', 1))
        elif verb == 'place':
            w.configure(**{k: int(v) for k, v in zip(('x', 'y', 'width', 'height'), rest) if v != '-'})
        elif verb == 'state':
            tell_root(w, '_NET_WM_STATE', [['remove', 'add', 'toggle'].index(rest[0])] + (states(rest[1]) + [0])[:2] + [1])
        elif verb == 'activate': tell_root(w, '_NET_ACTIVE_WINDOW', [1, X.CurrentTime, 0])
        elif verb == 'haul':
            d.ungrab_pointer(X.CurrentTime)
            tell_root(w, '_NET_WM_MOVERESIZE', [0, 0, int(rest[0]), int(rest[1]), 1])
        elif verb == 'props':
            for p in ('WM_STATE', '_NET_WM_STATE', '_NET_FRAME_EXTENTS', '_NET_WM_DESKTOP'): show(w, p)
            g = w.get_geometry(); t = root.translate_coords(w, 0, 0)
            say(name, 'geometry', g.width, g.height, 'at', t.x, t.y)


def show(w, prop):
    p = w.get_full_property(A(prop), X.AnyPropertyType)
    if p is None: say(name_of(w), prop, 'none'); return
    if p.property_type == Xatom.ATOM: v = sorted(d.get_atom_name(a) for a in p.value)
    elif p.property_type == Xatom.WINDOW: v = [name_of(a) for a in p.value]
    else: v = list(p.value)
    say(name_of(w), prop, v)


def hear(e):
    k = type(e).__name__
    w = name_of(getattr(e, 'window', None) or getattr(e, 'event', None))
    if k == 'ConfigureNotify': say(w, k, 'told' if e.send_event else 'real', e.x, e.y, e.width, e.height)
    elif k == 'ClientMessage':
        say(w, k, d.get_atom_name(e.client_type), d.get_atom_name(e.data[1][0]) if e.client_type == A('WM_PROTOCOLS') else list(e.data[1]))
        if e.client_type == A('WM_PROTOCOLS') and e.data[1][0] == A('WM_TAKE_FOCUS'): windows[w].set_input_focus(X.RevertToParent, e.data[1][1])
    elif k in ('FocusIn', 'FocusOut'): say(w, k, e.mode, e.detail)
    elif k in ('ButtonPress', 'ButtonRelease', 'KeyPress'): say(w, k, e.detail, e.event_x, e.event_y, e.root_x, e.root_y, e.state)
    elif k in ('EnterNotify', 'LeaveNotify'): say(w, k, e.event_x, e.event_y, e.detail)
    elif k == 'PropertyNotify': say(w, k, d.get_atom_name(e.atom), e.state)
    elif k == 'ReparentNotify': say(w, k)
    else: say(w, k)


say('ready')
buffer = b''
while True:
    d.flush()
    while d.pending_events(): hear(d.next_event())
    ready, _, _ = select.select([sys.stdin.buffer.raw, d.display.socket], [], [])
    if sys.stdin.buffer.raw in ready:
        got = sys.stdin.buffer.raw.read(4096)
        if not got: break
        buffer += got
        while b'\n' in buffer:
            line, buffer = buffer.split(b'\n', 1)
            try: do(line.decode())
            except error.XError as e: say('error', type(e).__name__)
            except KeyError as e: say('no', e)
