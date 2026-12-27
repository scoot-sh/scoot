"""What number-storm.py says beyond surfaces: plans for outputs, where a window's button is in a bar,
parts of pictures to copy, and X windows. Numbers that a protocol forbids are sent now and then:
they cost their client the connection, and nothing else."""
import os, resource, signal, time

MAX = 2**31 - 1
WANTS = ('zwlr_output_manager_v1', 'ext_output_image_capture_source_manager_v1', 'ext_image_copy_capture_manager_v1')


class More:
    """For a Hostile client."""
    def there(h, iface): return [t for t in h.c.things.values() if t.iface == iface]

    def plan(h):
        """All outputs, each once, in numbers that no screen has."""
        m, heads = h.g.get('zwlr_output_manager_v1'), h.there('zwlr_output_head_v1'); now = h.c.last.get(('zwlr_output_manager_v1', 'done'))
        if not m or not heads or not now: return
        c = h.do(m, 'create_configuration', now[0] if h.r.random() < .9 else h.r.getrandbits(32))
        for head in heads:
            if h.r.random() < .01: continue
            if h.r.random() < .1: h.do(c, 'disable_head', head); continue
            x = h.do(c, 'enable_head', head); modes = [t for t in h.there('zwlr_output_mode_v1')]
            if modes and h.r.random() < .3: h.do(x, 'set_mode', h.one(modes))
            else: h.do(x, 'set_custom_mode', *h.r.pair(), h.r.size(0))
            if h.r.random() < .8: h.do(x, 'set_position', h.r.place(), h.r.place())
            if h.r.random() < .5: h.do(x, 'set_transform', h.r.randint(0, 7))
            if h.r.random() < .7: h.do(x, 'set_scale', h.r.size() / 256 if h.r.random() < .99 else h.r.fixed())
        h.do(c, h.r.choice(('apply', 'test'))); h.settle(); h.do(c, 'destroy')

    def button_in_bar(h):
        t = h.one(h.there('zwlr_foreign_toplevel_handle_v1'))
        if not t: return
        k = h.r.random()
        if k < .7: h.do(t, 'set_rectangle', h.one(h.every()), h.r.place(), h.r.place(), *(h.r.pair(0) if h.r.random() < .99 else (h.r.place(), h.r.place())))
        elif k < .8: h.do(t, 'activate', h.g['wl_seat'])
        elif k < .85: h.do(t, 'set_fullscreen', None)
        else: h.do(t, h.r.choice(('set_maximized', 'unset_maximized', 'unset_fullscreen', 'set_minimized', 'unset_minimized')))

    def copy(h):
        """A frame into a buffer that fits, or does not, of which any part may be behind."""
        make, m = h.g.get(WANTS[1]), h.g.get(WANTS[2])
        if not make or not m: return
        views = h.__dict__.setdefault('cameras', [])
        if len(views) > 2: s = views.pop(0); h.do(s, 'destroy')
        if not views or h.r.random() < .2:
            source = h.do(make, 'create_source', h.g['wl_output'])
            if h.r.random() < .8: s = h.do(m, 'create_session', source, h.r.randint(0, 1))
            else: cursor = h.do(m, 'create_pointer_cursor_session', source, h.ptr); s = h.do(cursor, 'get_capture_session')
            h.do(source, 'destroy'); views.append(s); h.settle()
        s = h.one(views); size = h.c.last.get((s.label, 'buffer_size'))
        if h.r.random() < .8 and size and 0 < size[0] * size[1] < 2**22:
            b = next((b for b, wh in h.sizes.items() if wh == tuple(size)), None)
            if b is None: h.add_buffer(*size, 0, 1); b = h.buffers.pop()
        else: b = h.one(h.buffers)
        f = h.do(s, 'create_frame'); h.do(f, 'attach_buffer', b)
        for _ in range(h.r.choice((0, 1, 2, 9, 60))): h.do(f, 'damage_buffer', *((h.r.size(0), h.r.size(0), *h.r.pair()) if h.r.random() < .999 else h.r.rect()))
        h.do(f, 'capture'); h.settle(); h.do(f, 'destroy')

    MORE = ((plan, 2), (button_in_bar, 3), (copy, 3))


class Rowdy:
    """An X client whose windows want to be anywhere and of any size."""
    def __init__(x, world, r):
        from Xlib import display
        x.w, x.r, x.all, x.done = world, r, [], []; end = time.time() + 10
        while not (os.path.exists(world.dir + '/display') and (name := open(world.dir + '/display').read().strip())):
            if time.time() > end: raise RuntimeError('no DISPLAY')
            time.sleep(.02)
        x.quick(lambda: x.__dict__.update(d=display.Display(name)), 20); x.d.set_error_handler(lambda *_: None); x.root = x.d.screen().root
        # A window of 65535 by 65535 is 17 GB. It is to be refused, not to end what else runs here.
        for p in x.servers(): resource.prlimit(p, resource.RLIMIT_AS, (3 << 30, 3 << 30))
    def servers(x):
        for p in filter(str.isdigit, os.listdir('/proc')):
            try:
                if open(f'/proc/{p}/comm').read().strip() == 'Xwayland' and x.w.dir.encode() in open(f'/proc/{p}/environ', 'rb').read(): yield int(p)
            except OSError: pass
    def quick(x, what, seconds=10):
        old = signal.signal(signal.SIGALRM, lambda *_: (_ for _ in ()).throw(TimeoutError('X does not answer'))); signal.alarm(seconds)
        try: return what()
        finally: signal.alarm(0); signal.signal(signal.SIGALRM, old)

    def at(x): return max(-32768, min(32767, x.r.place()))
    def size(x):
        """Large one way at most, so that pictures stay small."""
        w = min(65535, x.r.size()); h = min(65535, x.r.size(), max(1, 2**21 // w)); return (w, h) if x.r.random() < .5 else (h, w)
    def wide(x): return x.r.place() & 0xffffffff
    def set(x, w, name, kind, words): x.done.append(f'{w.id:x} {name} {words}'); w.change_property(x.d.intern_atom(name), x.d.intern_atom(kind), 32, words)
    def tell(x, w, name, words):
        from Xlib.protocol import event
        x.done.append(f'{w.id:x} ! {name} {words}'); x.root.send_event(event.ClientMessage(window=w, client_type=x.d.intern_atom(name), data=(32, words)), event_mask=0x180000)

    def open(x):
        (w, h), k = x.size(), x.r.random(); s = x.root.create_window(x.at(), x.at(), w, h, 0, x.d.screen().root_depth, override_redirect=k < .4)
        if k < .4 and x.all: s.set_wm_transient_for(x.r.choice(x.all))
        if .4 <= k < .6: x.set(s, '_NET_WM_WINDOW_TYPE', 'ATOM', [x.d.intern_atom('_NET_WM_WINDOW_TYPE_' + x.r.choice(('DIALOG', 'UTILITY', 'DOCK', 'MENU', 'SPLASH')))])
        if x.r.random() < .5: x.hints(s)
        x.all.append(s); x.done.append(f'{s.id:x} opens {w}x{h}'); s.map()
    def hints(x, s):
        # Flags, x, y, w, h, least, most, steps, two ratios, base, gravity.
        x.set(s, 'WM_NORMAL_HINTS', 'WM_SIZE_HINTS', [x.r.getrandbits(10)] + [x.wide() for _ in range(16)] + [x.r.randint(0, 11)])
    def place(x, s):
        (w, h) = x.size(); given = {k: v for k, v in (('x', x.at()), ('y', x.at()), ('width', w), ('height', h), ('border_width', x.r.choice((0, 1, 32767)))) if x.r.random() < .7}
        x.done.append(f'{s.id:x} {given}'); s.configure(**given) if given else None
    def asks(x, s): x.tell(s, '_NET_MOVERESIZE_WINDOW', [x.r.getrandbits(14)] + [x.wide() for _ in range(4)])
    def edges(x, s): x.set(s, x.r.choice(('_GTK_FRAME_EXTENTS', '_NET_WM_OPAQUE_REGION', '_NET_WM_STRUT_PARTIAL', '_NET_WM_ICON_GEOMETRY')), 'CARDINAL', [x.wide() for _ in range(x.r.choice((4, 4, 3, 12, 400)))])
    def haul(x, s): x.tell(s, '_NET_WM_MOVERESIZE', [x.wide(), x.wide(), x.r.randint(0, 12), x.r.randint(0, 3), 1])
    def state(x, s): x.tell(s, '_NET_WM_STATE', [x.r.randint(0, 3), x.d.intern_atom('_NET_WM_STATE_' + x.r.choice(('FULLSCREEN', 'MAXIMIZED_HORZ', 'MODAL', 'HIDDEN'))), 0, 1, 0])
    def turn(x, s): x.r.choice((s.map, s.map, s.unmap))()
    def draw(x, s): s.fill_rectangle(s.create_gc(foreground=x.r.getrandbits(24)), x.at(), x.at(), *x.size())
    def grab(x, s): x.r.choice((lambda: s.grab_keyboard(x.r.random() < .5, 1, 1, 0), lambda: x.d.ungrab_keyboard(0)))()
    def end(x, s): x.all.remove(s); s.destroy()

    def step(x):
        """Whether X is still there. It may refuse anything; the compositor may refuse X nothing."""
        def go():
            for _ in range(x.r.randint(1, 8)):
                if len(x.all) < 2 or x.r.random() < .1 and len(x.all) < 9: x.open(); continue
                f = x.r.choices((x.hints, x.place, x.asks, x.edges, x.haul, x.state, x.turn, x.draw, x.end, x.grab), (4, 9, 5, 5, 2, 2, 3, 4, 1, 1))[0]; f(x.r.choice(x.all))
            del x.done[:-300]; x.d.sync()
            while x.d.pending_events(): x.d.next_event()
        x.quick(go)
