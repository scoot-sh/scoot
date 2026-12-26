#!/usr/bin/env python3
"""number-storm.py SCOOT [--seed N] [--seconds N] [--renderer cpu|gpu] [--rounds N]
[--scales 1,1.25,...]: clients that send numbers as large and as small as the protocol
has, and random ones, in every request that takes a size, a place or a region, in any
order and over every scale; with --x also by way of X (it needs python-xlib). SCOOT must outlive them all; one that breaks a rule of the
protocol is cut off, and another takes its place.

Each round is a headless compositor of its own with a seed of its own, which is printed;
`--seed N --rounds 1` plays that one again (the clients' part is the same, the times are
not). Ends with 1 if a compositor went or did not answer, after telling where it trapped.
KEEP=FOLDER keeps the last requests before it went, and those of clients cut off."""
import argparse, collections, importlib.util, json, os, random, re, select, socket, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
ap = argparse.ArgumentParser(); ap.add_argument('scoot'); ap.add_argument('--x', action='store_true')
for name, kind, usual in (('seed', int, None), ('seconds', float, 60), ('renderer', str, 'cpu'), ('rounds', int, 0), ('scales', str, '1,1.25,1.5,2,3,4'), ('steps', int, 400)): ap.add_argument('--' + name, type=kind, default=usual)
opt = ap.parse_args()
sys.path.insert(0, HERE); sys.argv = ['number-storm', opt.scoot]
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
from storm_more import WANTS as MORE, More, Rowdy
SCALES = [float(s) for s in opt.scales.split(',')]
MIN, MAX = -2**31, 2**31 - 1
ENDS = [0, 1, 2, 3, 7, 100, 255, 256, 257, 4096, 32767, 32768, 65535, 65536, 65537, 2**23 - 1, 2**24, 2**28 - 1, 2**28, 2**28 + 1, 2**29, 2**30, 2**30 + 1, MAX - 256, MAX - 1, MAX]


class Numbers(random.Random):
    def size(r, least=1):
        """0 or more, or 1 or more."""
        k = r.random()
        return max(least, r.randint(1, 900) if k < .45 else r.choice(ENDS) if k < .85 else r.getrandbits(r.randint(1, 31)))
    def place(r):
        k = r.random()
        return r.randint(-200, 900) if k < .4 else r.choice(ENDS + [-n for n in ENDS] + [MIN]) if k < .85 else r.choice((-1, 1)) * r.getrandbits(r.randint(1, 31))
    def fixed(r): return r.place() / 256
    def rect(r):
        if r.random() < .3: return 0, 0, MAX, MAX
        return r.place(), r.place(), *r.pair(0)
    def pair(r, least=1):
        """Width and height: often alike, and often as large as can be."""
        k = r.random()
        if k < .15: return MAX, MAX
        w = r.size(least); return (w, w) if k < .4 else (w, r.size(least))
    def scale(r): return r.choice((1, 1, 1, 2, 3, 4, 7, 300, 65536, 2**28, MAX)) if r.random() < .6 else r.size()


class Buf:
    """Takes many requests to send them at once, with their descriptors."""
    def __init__(b, sock): b.sock, b.data, b.fds = sock, b'', []
    def sendmsg(b, data, anc=()):
        if anc: b.flush(); b.sock.sendmsg(data, anc); return
        b.data += b''.join(data)
    def flush(b):
        if b.data: b.sock.sendall(b.data); b.data = b''
    def __getattr__(b, name): return getattr(b.sock, name)
    def fileno(b): b.flush(); return b.sock.fileno()  # Who listens has said all.


WANTS = ('wl_compositor', 'wl_subcompositor', 'wl_shm', 'xdg_wm_base', 'zwlr_layer_shell_v1', 'wp_viewporter', 'wl_seat', 'wp_alpha_modifier_v1', 'zwp_pointer_constraints_v1', 'wp_single_pixel_buffer_manager_v1', 'zwp_text_input_manager_v3', 'zwlr_virtual_pointer_manager_v1', 'zwlr_foreign_toplevel_manager_v1', 'wp_fractional_scale_manager_v1', 'wl_output', 'zwlr_screencopy_manager_v1', 'zwp_relative_pointer_manager_v1', 'zxdg_output_manager_v1', 'zwp_input_method_manager_v2', *MORE)


class Hostile(More):
    def __init__(h, world, r, name):
        h.w, h.r, h.c, h.done = world, r, world.client(name), collections.deque(maxlen=600)
        c = h.c; h.g = {n: c.bind(n) for n in WANTS if n in c.globals}
        for a, n in (('compositor', 'wl_compositor'), ('shm', 'wl_shm'), ('shell', 'xdg_wm_base')): setattr(c, a, h.g[n])
        h.ptr = h.g['wl_seat'].get_pointer()
        h.sizes = {}
        h.buffers = []
        for w, t in ((64, 64), (300, 200), (900, 700), (1, 1), (5, 1200), (16, 16)): h.add_buffer(w, t, r.choice((0xff336699, 0x80336600)), r.choice((0, 1)))
        one = h.g['wp_single_pixel_buffer_manager_v1'].create_u32_rgba_buffer(MAX, 0, 0, MAX); h.sizes[one] = (1, 1); h.buffers.append(one)
        h.tops, h.subs, h.layers, h.popups, h.views, h.locks = [], [], [], [], {}, []
        h.kids, h.crops, h.alpha, h.regions = {}, {}, {}, []
        h.virtual = h.g['zwlr_virtual_pointer_manager_v1'].create_virtual_pointer(h.g['wl_seat']) if 'zwlr_virtual_pointer_manager_v1' in h.g else None
        h.text = h.g['zwp_text_input_manager_v3'].get_text_input(h.g['wl_seat'])
        h.open_window()
        c.sock = Buf(c.sock)

    def add_buffer(h, w, t, color, format):
        b = h.c.buffer(w, t, color, format); h.sizes[b] = (w, t); h.buffers.append(b)

    def do(h, thing, request, *given):
        if thing is None: return None
        h.done.append(f'{thing.label}.{request}{given if len(given) != 1 else "(%s)" % (getattr(given[0], "label", given[0]),)}')
        return getattr(thing, request)(*given)

    def every(h): return h.tops + h.subs + h.layers + h.popups
    def one(h, of): return h.r.choice(of) if of else None

    def open_window(h):
        s = h.c.window('n%d' % len(h.tops)); s.acked = h.c.last[s.xdg.label, 'configure'][0]; h.tops.append(s); h.kids[s] = s.xdg

    # What a surface can be told. Each gets one that is there.

    def attach(h, s):
        b = h.one(h.buffers) if h.r.random() < .97 or s in h.tops else None
        h.whole(s); h.do(s, 'attach', b, 0, 0); s.shows = b
    def whole(h, s):
        """A source must fit in the buffer, or its client is cut off: mostly it does."""
        if getattr(s, 'cut', False) and h.r.random() < .97 and s in h.views: h.do(h.views[s], 'set_source', -1.0, -1.0, -1.0, -1.0); s.cut = False
    def damage(h, s):
        for _ in range(h.r.choice((1, 1, 2, 9))): h.do(s, h.r.choice(('damage', 'damage_buffer')), *h.r.rect())
        h.commit(s)
    def commit(h, s):
        h.do(s, 'commit')
        # What a child is told counts from its parent's commit.
        while hasattr(s, 'parent') and h.r.random() < .8: s = s.parent; h.do(s, 'commit')
    def stale(h, s):
        """Its viewport goes while a newer buffer waits for the parent's commit."""
        if s not in h.subs: return
        h.do(s.sub, 'set_sync')
        if s not in h.views or h.r.random() < .7:
            h.crop(s); h.do(s, 'commit'); up = s
            while hasattr(up, 'parent'): up = up.parent; h.do(up, 'commit')
        b = h.one(h.buffers); h.do(s, 'attach', b, 0, 0); s.shows = b; h.do(s, 'damage', *h.r.rect()); h.do(s, 'commit')
        h.do(h.views.pop(s), 'destroy'); s.cut = False
        while hasattr(s, 'parent'): s = s.parent; h.do(s, 'commit')
    def buffer_scale(h, s): h.whole(s); h.do(s, 'set_buffer_scale', h.r.scale())
    def transform(h, s): h.whole(s); h.do(s, 'set_buffer_transform', h.r.randint(0, 7))
    def region(h, s):
        x = h.do(h.c.compositor, 'create_region')
        for _ in range(h.r.choice((0, 1, 2, 5, 40))): h.do(x, h.r.choice(('add', 'add', 'subtract')), *h.r.rect())
        k = h.r.random()
        if k < .4: h.do(s, 'set_opaque_region', x)
        elif k < .8: h.do(s, 'set_input_region', x)
        elif 'zwp_pointer_constraints_v1' in h.g and not getattr(s, 'held', None):
            s.held = h.do(h.g['zwp_pointer_constraints_v1'], h.r.choice(('lock_pointer', 'confine_pointer')), s, h.ptr, x, 2)
        h.do(x, 'destroy')
    def hint(h, s):
        k = getattr(s, 'held', None)
        if not k: return
        if h.r.random() < .3: h.do(k, 'destroy'); s.held = None
        elif k.iface == 'zwp_locked_pointer_v1': h.do(k, 'set_cursor_position_hint', h.r.fixed(), h.r.fixed())
    def viewport(h, s):
        if s not in h.views: h.views[s] = h.do(h.g['wp_viewporter'], 'get_viewport', s)
        return h.views[s]
    def crop(h, s):
        """A source inside what it shows, down to one 256th."""
        v = h.viewport(s); b = h.one(h.buffers); w, t = h.sizes[b]; turn, scale = h.r.randint(0, 7), h.r.choice([n for n in (1, 2, 4) if w % n == 0 == t % n])
        w, t = (t // scale, w // scale) if turn % 2 else (w // scale, t // scale)
        h.do(s, 'attach', b, 0, 0); s.shows = b; h.do(s, 'set_buffer_transform', turn); h.do(s, 'set_buffer_scale', scale); s.cut = True
        x, y = h.r.randrange(w * 256), h.r.randrange(t * 256); h.do(v, 'set_source', x / 256, y / 256, h.r.randint(1, w * 256 - x) / 256, h.r.randint(1, t * 256 - y) / 256); h.do(v, 'set_destination', *h.r.pair())
    def view(h, s):
        v = h.viewport(s)
        k = h.r.random()
        if k < .55: h.do(v, 'set_destination', *h.r.pair())
        elif k < .62: h.do(v, 'set_destination', -1, -1)
        elif k < .75: h.do(v, 'set_source', -1.0, -1.0, -1.0, -1.0); s.cut = False
        elif k < .88: h.crop(s)
        elif k < .882: h.do(v, 'set_source', h.r.size(0) / 256, h.r.size(0) / 256, h.r.size() / 256, h.r.size() / 256); s.cut = True
        else: h.do(v, 'destroy'); del h.views[s]
    def fade(h, s):
        a = h.alpha.get(s) or h.do(h.g.get('wp_alpha_modifier_v1'), 'get_surface', s)
        if a: h.alpha[s] = a; h.do(a, 'set_multiplier', h.r.choice((0, 1, MAX, 0xffffffff, 0xfeffffff)))

    # Things of their own.

    def child(h):
        if len(h.subs) > 40: return
        p = h.one(h.every())
        s = h.do(h.c.compositor, 'create_surface'); s.sub = h.do(h.g['wl_subcompositor'], 'get_subsurface', s, p); s.parent = p; s.deep = getattr(p, 'deep', 0) + 1
        if s.deep > 6: h.do(s.sub, 'destroy'); h.do(s, 'destroy'); return
        h.subs.append(s); h.attach(s); h.commit(s); h.do(p, 'commit')
    def place_child(h):
        s = h.one(h.subs)
        if not s: return
        k = h.r.random()
        if k < .7: h.do(s.sub, 'set_position', h.r.place(), h.r.place())
        else: h.do(s.sub, h.r.choice(('set_sync', 'set_desync')))
        if h.r.random() < .5: h.do(s.parent, 'commit')
    def wishes(h):
        s = h.one(h.tops); k = h.r.random()
        if k < .3: h.do(s.xdg, 'set_window_geometry', h.r.place(), h.r.place(), *h.r.pair())
        elif k < .6: h.do(s.top, 'set_min_size', *h.r.pair(0)); h.do(s.top, 'set_max_size', 0, 0)
        elif k < .8: a, b = h.r.size(0), h.r.size(0); h.do(s.top, 'set_min_size', 0, 0); h.do(s.top, 'set_max_size', a, b)
        elif k < .85: h.do(s.top, 'set_fullscreen', None)
        else: h.do(s.top, h.r.choice(('set_maximized', 'unset_maximized', 'unset_fullscreen')))
        if h.r.random() < .5: h.ack(s)
    def ack(h, s):
        e = h.c.last.get((s.xdg.label, 'configure'))
        if e and e[0] != getattr(s, 'acked', None): s.acked = e[0]; h.do(s.xdg, 'ack_configure', e[0])
        h.do(s, 'commit')
    def positioner(h):
        p = h.do(h.c.shell, 'create_positioner')
        h.do(p, 'set_size', *h.r.pair()); h.do(p, 'set_anchor_rect', h.r.place(), h.r.place(), *h.r.pair())
        h.do(p, 'set_anchor', h.r.randint(0, 8)); h.do(p, 'set_gravity', h.r.randint(0, 8)); h.do(p, 'set_constraint_adjustment', h.r.randint(0, 63))
        if h.r.random() < .7: h.do(p, 'set_offset', h.r.place(), h.r.place())
        if h.r.random() < .5: h.do(p, 'set_reactive')
        if h.r.random() < .3: h.do(p, 'set_parent_size', *h.r.pair())
        return p
    def popup(h):
        if len(h.popups) > 5: return h.end_popup()
        at = h.one([None] + h.popups[-1:]) or h.one(h.tops + [l for l in h.layers if l.up]); p = h.positioner()
        s = h.do(h.c.compositor, 'create_surface'); s.xdg = h.do(h.c.shell, 'get_xdg_surface', s); s.on = at
        s.pop = h.do(s.xdg, 'get_popup', None if at in h.layers else at.xdg, p); h.do(p, 'destroy')
        if at in h.layers: h.do(at.layer, 'get_popup', s.pop)
        h.popups.append(s); h.do(s, 'commit'); h.settle(); s.acked = None; h.ack(s); h.attach(s); h.commit(s)
    def end_popup(h):
        s = h.popups[-1]; h.forget(s); h.popups.remove(s); h.do(s.pop, 'destroy'); h.do(s.xdg, 'destroy'); h.do(s, 'destroy')
    def move_popup(h):
        s = h.one(h.popups)
        if s: p = h.positioner(); h.do(s.pop, 'reposition', p, 7); h.do(p, 'destroy'); h.do(s.xdg, 'set_window_geometry', h.r.place(), h.r.place(), *h.r.pair()) if h.r.random() < .5 else None; h.settle(); h.ack(s)
    def layer(h):
        if len(h.layers) > 3: return h.end_layer()
        s = h.do(h.c.compositor, 'create_surface'); s.layer = h.do(h.g['zwlr_layer_shell_v1'], 'get_layer_surface', s, None, h.r.randint(0, 3), 'n'); s.up = False
        h.layers.append(s); h.tell_layer(s); h.settle(); h.ack_layer(s); h.attach(s); h.commit(s); s.up = True
    def tell_layer(h, s):
        # Its size may only be left open between two edges.
        anchor = h.r.randint(0, 15)
        h.do(s.layer, 'set_anchor', anchor); h.do(s.layer, 'set_size', h.r.size(0 if anchor & 12 == 12 else 1), h.r.size(0 if anchor & 3 == 3 else 1))
        h.do(s.layer, 'set_margin', *(h.r.place() for _ in range(4))); h.do(s.layer, 'set_exclusive_zone', h.r.place())
        if h.r.random() < .3 and s.layer.version >= 5: h.do(s.layer, 'set_exclusive_edge', h.r.choice([e for e in (1, 2, 4, 8) if e & anchor] or [0]))
        else: h.do(s.layer, 'set_exclusive_edge', 0) if s.layer.version >= 5 else None
        h.do(s, 'commit')
    def ack_layer(h, s):
        e = h.c.last.get((s.layer.label, 'configure'))
        if e and e[0] != getattr(s, 'acked', None): s.acked = e[0]; h.do(s.layer, 'ack_configure', e[0])
    def change_layer(h):
        s = h.one(h.layers)
        if s: h.tell_layer(s); h.settle(); h.ack_layer(s); h.commit(s)
    def end_layer(h):
        s = h.one([l for l in h.layers if not any(p.on is l for p in h.popups)])
        if s: h.forget(s); h.layers.remove(s); h.do(s.layer, 'destroy'); h.do(s, 'destroy')
    def forget(h, s):
        for k in [k for k in h.subs if k.parent is s]: h.forget(k); h.subs.remove(k); h.do(k.sub, 'destroy'); h.do(k, 'destroy')
        if s in h.views: h.do(h.views.pop(s), 'destroy')
        if s in h.alpha: h.do(h.alpha.pop(s), 'destroy')
        if getattr(s, 'held', None): h.do(s.held, 'destroy'); s.held = None
    def cursor(h):
        e = h.c.last.get((h.ptr.label, 'enter'))
        if not e: return
        if not hasattr(h, 'face'): h.face = h.do(h.c.compositor, 'create_surface'); h.do(h.ptr, 'set_cursor', e[0], h.face, 0, 0); h.kids[h.face] = None
        h.do(h.ptr, 'set_cursor', e[0], h.face, h.r.place(), h.r.place())
        k = h.r.random()
        if k < .4: h.attach(h.face)
        elif k < .7: h.view(h.face)
        else: h.buffer_scale(h.face)
        h.commit(h.face)
    def typing(h): h.do(h.text, 'enable'); h.do(h.text, 'set_cursor_rectangle', *h.r.rect()); h.do(h.text, 'commit')
    def point(h):
        if not h.virtual: return
        if h.r.random() < .5: h.do(h.virtual, 'motion', 1, h.r.fixed(), h.r.fixed())
        else: h.do(h.virtual, 'motion_absolute', 1, h.r.size(0), h.r.size(0), *h.r.pair())
        if h.r.random() < .3: h.do(h.virtual, 'axis', 1, h.r.randint(0, 1), h.r.fixed())
        if h.r.random() < .1: h.do(h.virtual, 'axis_discrete', 1, 0, h.r.fixed(), h.r.place())
        h.do(h.virtual, 'frame')

    def settle(h):
        """Sends all, and hears what came of it."""
        h.c.sync()

    OF_SURFACE = ((attach, 8), (damage, 6), (commit, 14), (buffer_scale, 3), (transform, 3), (region, 4), (hint, 2), (view, 10), (fade, 2), (stale, 5))
    ALONE = ((child, 4), (place_child, 7), (wishes, 5), (popup, 3), (move_popup, 3), (layer, 2), (change_layer, 4), (cursor, 3), (typing, 1), (point, 3)) + More.MORE
    def step(h):
        for _ in range(h.r.randint(1, 12)):
            if h.r.random() < .55:
                f = h.r.choices(*zip(*h.OF_SURFACE))[0]; s = h.one(h.every()); f(h, s)
                if h.r.random() < .5: h.commit(s)
            else: h.r.choices(*zip(*h.ALONE))[0](h)
        h.settle()


def late(w, h):
    """Whether it was only slow, and whose fault that was."""
    busy = lambda: sum(map(int, open(f'/proc/{w.proc.pid}/stat').read().rsplit(')', 1)[1].split()[11:13])) / os.sysconf('SC_CLK_TCK')
    before, start = busy(), time.time()
    while h.c.syncs and not h.c.gone and time.time() < start + 25: h.c.hear(.5)
    return f', then {"none" if h.c.syncs else "one"} after {time.time() - start:.1f} s more, in which it was busy for {busy() - before:.1f} s'


def ending(world):
    said = open(world.dir + '/err').read()
    at = re.findall(r'(?:trap|panicked|failure)[^\n]*(?:\n[^\n]*){0,14}', said)
    return at[-1] if at else said[-600:]


def play(seed, until):
    """One compositor: how it ended ('' for well), requests, clients cut off."""
    r = Numbers(seed)
    w = talk.World(opt.scoot, '[output]\nscale = %s\n' % r.choice(SCALES), ['--renderer', opt.renderer] + (['--xwayland', '--', 'sh', '-c', 'echo "$DISPLAY" > "$XDG_RUNTIME_DIR/display"'] if opt.x else []))
    global slowest
    sent, off, why, all, last, x = 0, collections.Counter(), '', [], None, None
    try:
        if opt.x: x = Rowdy(w, r)
        for step in range(opt.steps):
            if time.time() > until: break
            if len(all) < 3:
                try: all.append(Hostile(w, r, 'h'))
                except KeyError:  # Nobody told it of anything.
                    time.sleep(.3)
                    if w.proc.poll() is None: raise
                    break
            h = r.choice(all); began = time.time()
            try: h.step()
            except (OSError, KeyError, AttributeError, TypeError, IndexError) as e:
                if not h.c.gone and w.proc.poll() is None and not isinstance(e, OSError): raise
                # Cut off while it wrote: what it was told is still to be read.
                if isinstance(h.c.sock, Buf): h.c.sock = h.c.sock.sock
                while h.c.hear(.2): pass
                h.c.gone = True
            sent += 1; last = h; slowest = max(slowest, (time.time() - began, seed, step))
            if h.c.gone or 'no answer' in h.c.log:
                e = h.c.last.get(('wl_display', 'error'))
                if w.proc.poll() is None and 'no answer' in h.c.log: why = 'NO ANSWER for 5 s' + late(w, h); break
                reason = re.sub(r'[-\d.]+', 'N', str(e[2]))[:60] if e else 'cut off without a word'; off[reason] += 1
                if os.environ.get('KEEP') and off[reason] == 1: open(f"{os.environ['KEEP']}/cut-{seed}-{re.sub('[^a-z]+', '-', reason.lower())[:30]}.txt", 'w').write('\n'.join(h.done) + f'\n{e}')
                h.c.sock.close(); w.clients.remove(h.c); all.remove(h)
            if w.proc.poll() is not None: break
            if x and r.random() < .5:
                try: x.step()
                except TimeoutError as e: why = f'NO ANSWER: {e}'; break
                except Exception as e:  # Xlib's own, when its server is gone.
                    if 'Connection' not in type(e).__name__: raise
                    # Whose fault: a rule that the compositor broke is one, a picture too large is none.
                    time.sleep(.1); said = [l for l in open(w.dir + '/err').read().splitlines() if re.search('(?i)xwayland|wire|X11|X error|protocol|X server', l)]; off['X is gone: ' + (said[-1][:140] if said else 'not a word')] += 1
                    if os.environ.get('KEEP'): open(f"{os.environ['KEEP']}/x-{seed}.txt", 'w').write('\n'.join(x.done) + '\n' + open(w.dir + '/err').read()[-3000:])
                    x = None
            if step % 9 == 0: w.ask(type='pointer_move', x=r.uniform(0, 1280), y=r.uniform(0, 800))
            if step % 25 == 24: rescale(w, r.choice(SCALES))
            if step % 40 == 39: w.ask(type='screenshot', cursor=True)
    except (OSError, ValueError, json.JSONDecodeError) as e:
        time.sleep(.3)
        if w.proc.poll() is None: why = f'IT DID NOT ANSWER: {e!r}'
    except BaseException: w.end(); raise
    time.sleep(.1)
    if w.proc.poll() is not None:
        why = f'THE COMPOSITOR IS GONE ({w.proc.returncode}): {ending(w)}'
    if why and os.environ.get('KEEP') and last: open(f"{os.environ['KEEP']}/storm-{seed}.txt", 'w').write('\n'.join([*last.done, *(x.done if x else [])]) + '\n' + why)
    w.end(); return why, sent, off


def rescale(w, scale):
    import subprocess
    subprocess.run([os.environ.get('MSG', opt.scoot), 'msg', 'output-scale', 'headless', str(scale)], env=dict(os.environ, SCOOT_SOCKET=w.dir + '/s'), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=10)


first = opt.seed if opt.seed is not None else random.SystemRandom().randrange(10**9)
end = time.time() + opt.seconds; n = steps = 0; slowest = (0, 0, 0); off, ends = collections.Counter(), {}
while time.time() < end and (not opt.rounds or n < opt.rounds):
    why, sent, gone = play(first + n, end); steps += sent; off += gone
    if why:
        where = next(iter(re.findall(r'\S+\.(?:blood|rs):\d+', why)), why[:80])
        if where not in ends: print(f'seed {first + n} ({opt.renderer}): {why}', flush=True)
        ends.setdefault(where, []).append(first + n)
    n += 1
print(f'{opt.renderer}: seeds {first} to {first + n - 1}, {steps} steps, {sum(off.values())} clients cut off, {sum(map(len, ends.values()))} compositors gone')
print('  the slowest step took %.2f s: seed %d, step %d' % slowest)
for why, k in off.most_common(12): print(f'  {k} x {why}')
for where, seeds in ends.items(): print(f'  GONE at {where}: seeds {seeds[:8]}')
sys.exit(1 if ends else 0)
