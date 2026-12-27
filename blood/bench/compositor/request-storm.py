#!/usr/bin/env python3
"""request-storm.py SCOOT [--seed N] [--seconds N] [--rounds N] [--steps N] [--renderer cpu|gpu]
[--only TEXT]: every request of every protocol that SCOOT offers, on objects that are
there, also on those that events bring (offers, handles, heads). The one that was tried
least comes next, so rare ones have their turn. Numbers are as large as they can be,
or fit; half of the time what a request needs before it is sent too.

SCOOT must outlive them all. At the end it says which requests were never taken, that
is sent without being cut off for it: what is on that list, this storm says nothing of.
Each round is a headless compositor with a seed of its own, which is printed; KEEP=FOLDER
keeps the last requests before one went. --only: only interfaces with TEXT in their name
are chosen, and whatever makes them. Ends with 1 if a compositor went or did not answer."""
import argparse, collections, fcntl, importlib.util, mmap, os, random, re, struct, sys, time
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
ap = argparse.ArgumentParser(); ap.add_argument('scoot')
for name, kind, usual in (('seed', int, None), ('seconds', float, 60), ('rounds', int, 0), ('steps', int, 700), ('renderer', str, 'cpu'), ('only', str, '')): ap.add_argument('--' + name, type=kind, default=usual)
opt = ap.parse_args(); sys.argv = ['request-storm', opt.scoot]
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)

Ask = collections.namedtuple('Ask', 'name since ends args')
Arg = collections.namedtuple('Arg', 'name kind iface null enum')
ASKS, ENUMS = {}, {}
for f in os.listdir(talk.XML):
    for i in ET.parse(os.path.join(talk.XML, f)).getroot().iter('interface'):
        own = i.get('name')
        for e in i.iter('enum'): ENUMS[own, e.get('name')] = [int(x.get('value'), 0) for x in e.iter('entry')], e.get('bitfield') == 'true'
        wide = lambda e: None if e is None else tuple(e.split('.')) if '.' in e else (own, e)
        ASKS[own] = [Ask(m.get('name'), int(m.get('since', 1)), m.get('type') == 'destructor', [Arg(a.get('name'), a.get('type'), a.get('interface'), a.get('allow-null') == 'true', wide(a.get('enum'))) for a in m.iter('arg')]) for m in i.iter('request')]
BIG = [2**31 - 1, -2**31, 2**31 - 2, 2**30, -2**30, 2**28, 2**28 + 1, 2**24, 65536, -65536, 32767, 32768]
SMALL = [0, 1, -1, 2, 3, 7, 8, 16, 100, 255, 256, 300, 1000, -100, 5]
WORDS = ['', 'a', 'text/plain', 'text/plain;charset=utf-8', 'UTF8_STRING', 'x' * 3000, 'é' * 200, '\n', '7', '99999999999999999999', 'firefox']
# What makes one of these is asked for a surface that has no role yet.
ROLES = {'get_xdg_surface', 'get_layer_surface', 'get_lock_surface', 'get_input_popup_surface', 'get_subsurface'}
tried, taken, refused, versions = (collections.Counter() for _ in range(4))


def memory(data):
    fd = os.memfd_create('storm'); os.write(fd, data); return fd


def image(r):
    """A dma-buf of 64 by 64, or what is none."""
    if r.random() < .15 or not os.access('/dev/udmabuf', os.R_OK | os.W_OK): return memory(b'\1' * 16384)
    mem = os.memfd_create('storm', os.MFD_ALLOW_SEALING); os.ftruncate(mem, 16384); fcntl.fcntl(mem, 1033, 2)
    dev = os.open('/dev/udmabuf', os.O_RDWR)
    try: return fcntl.ioctl(dev, 0x40187542, bytearray(struct.pack('=IIQQ', mem, 0, 0, 16384)))
    finally: os.close(dev); os.close(mem)


class Player:
    def __init__(p, w, r):
        p.sent, p.w, p.r, p.c, p.done, p.serials, p.keymap, p.size = [], w, r, w.client('storm'), [], [1], None, 256
        c = p.c
        for iface in sorted(c.globals): setattr(p, iface, c.bind(iface))
        c.compositor, c.shm, c.shell = p.wl_compositor, p.wl_shm, p.xdg_wm_base
        c.sync(); c.window('storm', size=(300, 200))
        p.wl_seat.get_pointer(); p.wl_seat.get_keyboard(); c.sync(); p.hear()

    def hear(p):
        c = p.c
        while c.hear(): pass
        for t, name, values in c.got:
            if t.iface == 'wl_keyboard' and name == 'keymap' and values[1] is not None:
                if p.keymap is None: p.keymap = os.pread(values[1], values[2], 0)
            if t.iface == 'zwlr_gamma_control_v1' and name == 'gamma_size': p.size = values[0]
            if name in ('finished', 'closed', 'failed', 'cancelled') and p.r.random() < .8: c.things.pop(t.id, None)
            for (n, kind, *_), x in zip(next(a for q, a in talk.IFACES[t.iface][1] if q == name), values):
                if kind == 'fd' and x is not None: os.close(x)
                if 'serial' in n and x and t.iface != 'zwlr_output_manager_v1': p.serials.append(x); del p.serials[:-6]
        c.got.clear(); c.log.clear()

    def of(p, iface): return [t for t in p.c.things.values() if t.iface == iface]

    def number(p, name):
        k = p.r.random()
        return p.r.choice(SMALL) if k < .5 else p.r.choice(BIG) if k < .9 else p.r.randrange(-5000, 5000)

    def value(p, t, ask, a):
        r = p.r
        if a.kind == 'object':
            if a.iface == 'wl_surface' and ask.name in ROLES and (a.name != 'parent') and r.random() < .95: return p.send(p.wl_compositor, 'create_surface')
            have = [x for x in p.c.things.values() if a.iface is None or x.iface == a.iface]
            if a.null and (not have or r.random() < .15): return None
            return r.choice(have[-4:] if r.random() < .6 else have)
        if a.kind == 'string': return None if a.null and r.random() < .1 else r.choice(WORDS)
        if a.kind == 'array': return os.urandom(r.choice((0, 3, 4, 16, 4096))) if r.random() < .5 else struct.pack('=2I', 1, 2)
        if a.kind == 'fixed': return p.number(a.name) / 256
        if 'serial' in a.name:
            own = p.c.last.get((t.label, 'configure'))
            if ask.name == 'ack_configure' and own: return own[0] if r.random() < .97 else 7
            return r.choice(p.serials) if r.random() < .9 else p.number(a.name)
        if a.enum in ENUMS and r.random() < .93:
            values, many = ENUMS[a.enum]
            return sum({r.choice(values) for _ in range(r.randint(1, 3))}) if many else r.choice(values)
        return p.number(a.name)

    def fitting(p, t, name, given):
        """Half of the time, what would be refused at once is made to fit."""
        r, up = p.r, lambda x: min(abs(x), 2**31 - 1 if isinstance(x, int) else 2**23 - 1)
        if name == 'create_pool': return [given[0], r.choice((16384, 4096, 2**31 - 1))]
        if name == 'create_buffer': return [0, *r.choice(((64, 64, 256), (1, 1, 4), (16, 200, 80))), r.randint(0, 1)]
        if name == 'add' and t.iface == 'zwp_linux_buffer_params_v1': return [given[0], 0, 0, 256, 0, 0]
        if name in ('create', 'create_immed'): return [64, 64, r.choice((0x34325258, 0x34325241)), r.choice((0, 0, 1, 7))]
        if name == 'keymap': return [1, *given[1:]]
        if name == 'set_buffer_scale': return [r.choice((1, 2, 3, 2**31 - 1))]
        if name in ('set_size', 'set_min_size', 'set_max_size', 'set_destination', 'set_parent_size'): return [up(x) or 1 for x in given]
        if name in ('set_window_geometry', 'set_anchor_rect', 'set_source'): return [*(up(x) for x in given[:2]), *(up(x) or 1 for x in given[2:])]
        if name == 'attach': return [given[0], 0, 0]
        if name == 'get_popup' and t.iface == 'xdg_surface': return [p.r.choice(p.of('xdg_surface')), p.fresh('xdg_positioner')]
        if name == 'get_toplevel_decoration': return [p.fresh('xdg_toplevel')]
        if name == 'add_buffer' and t.iface == 'xdg_toplevel_icon_v1': return [p.c.buffer(48, 48, 0xffffffff), up(given[1]) or 1]
        if name == 'create_configuration': return p.c.last.get(('zwlr_output_manager_v1', 'done'), given)[:1]
        if name in ('set_scale', 'set_custom_mode'): return [up(x) if isinstance(x, (int, float)) else x for x in given]
        if name in ('motion_absolute',): return [given[0], 5, 6, 10, 10]
        return given

    def send(p, t, name, given=None):
        """One request; what it made, or None."""
        ask = next(a for a in ASKS[t.iface] if a.name == name); fds = []
        if given is None:
            given = []
            for a in ask.args:
                if a.kind == 'new_id': continue
                if a.kind != 'fd': given.append(p.value(t, ask, a)); continue
                if name == 'keymap' and p.keymap: x = memory(p.keymap if p.r.random() < .8 else p.r.randbytes(2000))
                elif name == 'set_gamma': x = memory(bytes(p.size * 6 if p.r.random() < .7 else p.r.choice((0, 5, 70000))))
                elif name == 'add': x = image(p.r)
                elif name == 'create_pool': x = os.memfd_create('storm'); os.ftruncate(x, 16384)
                else: b, x = os.pipe(); os.close(b)
                fds.append(x); given.append(x)
            if name == 'keymap' and p.keymap and p.r.random() < .8: given[2] = len(p.keymap)
            if p.r.random() < .85: given = p.fitting(t, name, given)
        q = t.iface, name; tried[q] += 1; p.sent.append(q)
        p.done.append(f'{t.label}.{name}({", ".join(x.label if isinstance(x, talk.Thing) else str(x)[:40] for x in given)})'); del p.done[:-400]
        had = p.c.gone
        made = getattr(t, name)(*given)
        for fd in fds: os.close(fd)
        if ask.ends and t.id >= 0xff000000: p.c.things.pop(t.id, None)
        elif ask.ends: t.over = True
        return made

    def fresh(p, iface):
        """A new one that nothing was asked of yet."""
        if iface == 'xdg_positioner':
            x = p.send(p.xdg_wm_base, 'create_positioner'); p.before(x); return x
        x = p.send(p.xdg_wm_base, 'get_xdg_surface', [p.send(p.wl_compositor, 'create_surface')])
        return x if iface == 'xdg_surface' else p.send(x, 'get_toplevel')

    def before(p, made):
        """What a new object needs before most of its requests count."""
        c, i = p.c, made.iface
        if i == 'zwp_virtual_keyboard_v1': p.send(made, 'keymap')
        elif i == 'zwp_linux_buffer_params_v1': p.send(made, 'add')
        elif i == 'xdg_positioner': p.send(made, 'set_size', [40, 30]); p.send(made, 'set_anchor_rect', [1, 1, 20, 20])
        elif i == 'xdg_surface' and p.r.random() < .5: p.send(made, 'get_toplevel')
        elif i == 'zwlr_output_configuration_v1':
            for h in p.of('zwlr_output_head_v1'): p.send(made, 'enable_head', [h])
        elif i in ('xdg_toplevel', 'xdg_popup', 'zwlr_layer_surface_v1'):
            s = p.of('wl_surface')[-1]
            if i == 'zwlr_layer_surface_v1': p.send(made, 'set_size', [50, 40])
            p.send(s, 'commit'); c.sync()
            x = p.of('xdg_surface')[-1:] if i != 'zwlr_layer_surface_v1' else [made]
            if x and (x[0].label, 'configure') in c.last: p.send(x[0], 'ack_configure', [c.last[x[0].label, 'configure'][0]]); p.send(s, 'attach', [c.buffer(50, 40, 0xff00ff00), 0, 0]); p.send(s, 'commit')
        elif i.endswith('_source_v1') and 'capture' not in i or i == 'wl_data_source':
            p.send(made, 'offer', ['text/plain'])
            for d in p.of(i.replace('source', 'device'))[-1:]:
                if not getattr(d, 'over', False): p.send(d, 'set_selection', [made, p.serials[-1]][:2 if 'control' not in i else 1])
        elif i == 'ext_session_lock_v1':
            c.sync(); s = p.send(p.wl_compositor, 'create_surface'); x = p.send(made, 'get_lock_surface', [s, p.wl_output]); c.sync()
            if (x.label, 'configure') in c.last:
                n, w, h = c.last[x.label, 'configure']
                p.send(x, 'ack_configure', [n]); p.send(s, 'attach', [c.buffer(w, h, 0xff101010), 0, 0]); p.send(s, 'commit')
        elif i == 'ext_image_copy_capture_session_v1':
            f = p.send(made, 'create_frame'); c.sync(); size = c.last.get((made.label, 'buffer_size'))
            if size and p.r.random() < .8: p.send(f, 'attach_buffer', [c.buffer(*size, 0)]); p.send(f, 'damage_buffer', [0, 0, 5, 5]); p.send(f, 'capture')

    def step(p):
        r, c = p.r, p.c; p.hear()
        can = {}
        for t in list(c.things.values()):
            versions[t.iface] = max(versions[t.iface], t.version)
            if getattr(t, 'over', False) or t.iface in ('wl_display', 'wl_registry', 'wl_callback'): continue
            for a in ASKS[t.iface]:
                if a.since <= t.version and all(x.kind != 'object' or x.null or x.iface in (None, 'xdg_popup') or p.of(x.iface) for x in a.args): can.setdefault((t.iface, a.name), (a, []))[1].append(t)
        if opt.only and r.random() < .7: can = {q: v for q, v in can.items() if opt.only in q[0] or any(x.kind == 'new_id' and opt.only in (x.iface or '') for x in v[0].args)} or can
        # Ends come less often than the rest, or nothing would live long.
        order = sorted(can, key=lambda q: (tried[q] * (6 if can[q][0].ends else 1) + r.random(), q))
        q = r.choice(order[:3]) if r.random() < .8 else r.choice(order)
        t = r.choice(can[q][1][-3:]); p.sent.clear()
        given = [p.send(p.fresh('xdg_surface'), 'get_popup', [None, p.fresh('xdg_positioner')])] if q == ('zwlr_layer_surface_v1', 'get_popup') else None
        if q[1] in ('get_popup', 'get_toplevel', 'destroy') and q[0] == 'xdg_surface' and r.random() < .9: t = p.fresh('xdg_surface')
        if q == ('wl_surface', 'destroy') and r.random() < .7: t = p.send(p.wl_compositor, 'create_surface')
        made = p.send(t, q[1], given)
        c.sync()
        if c.gone: refused[q] += 1; return
        if made is not None and r.random() < .85: p.before(made); c.sync()
        if r.random() < .3:
            for s in p.of('wl_surface')[-2:]:
                if not getattr(s, 'over', False): p.send(s, 'commit')
            c.sync()
        if not c.gone: taken.update(p.sent)


def ending(w):
    said = open(w.dir + '/err').read()
    at = re.findall(r'(?:trap|panicked|failure)[^\n]*(?:\n[^\n]*){0,14}', said)
    return at[-1] if at else said[-600:]


# This one locks and types, and whoever has a scootlock on PATH shall not have it ask their PAM.
NO_LOCKER = '[lock]\ncommand = ["no-locker-in-a-storm"]\n'


def unlock(w):
    """Who locked and went leaves the screen locked: another takes its place."""
    c = w.client('key'); l = c.bind('ext_session_lock_manager_v1').lock(); c.sync(); c.hear(.3)
    if (l.label, 'locked') in c.last: l.unlock_and_destroy()
    c.sync(); c.sock.close(); w.clients.remove(c)


def play(seed, until):
    r = random.Random(seed); off = collections.Counter(); why, last = '', None
    w = talk.World(opt.scoot, '[output]\nscale = %s\n[virtual_input]\nenabled = true\n%s' % (r.choice((1, 1.25, 2, 4)), NO_LOCKER), ['--renderer', opt.renderer]); all = []
    try:
        for step in range(opt.steps):
            if time.time() > until: break
            while len(all) < 2: all.append(Player(w, r))
            p = last = r.choice(all)
            try: p.step()
            except (OSError, KeyError, struct.error):
                if not p.c.gone and w.proc.poll() is None: raise
                p.c.gone = True
            if w.proc.poll() is not None: break
            if 'no answer' in p.c.log: why = 'NO ANSWER for 5 s'; break
            if p.c.gone:
                e = p.c.last.get(('wl_display', 'error')); off[str(e[2])[:60] if e else 'cut off without a word'] += 1
                p.c.sock.close(); w.clients.remove(p.c); all.remove(p)
            k = r.random()
            if k < .3: w.ask(type='pointer_move', x=r.uniform(0, 1280), y=r.uniform(0, 800))
            elif k < .4: w.ask(type='pointer_button', button='left', pressed=r.random() < .6)
            elif k < .5: w.ask(type='key', keys=r.choice(('a', 'Tab', 'Return')))
            elif k < .53: w.ask(type='screenshot', cursor=True)
            if step % 40 == 39: unlock(w)
    except (OSError, ValueError, KeyError, TypeError) as e:
        time.sleep(.3)
        if w.proc.poll() is None: w.end(); raise
    time.sleep(.1)
    if w.proc.poll() is not None: why = f'THE COMPOSITOR IS GONE ({w.proc.returncode}): {ending(w)}'
    if why and last and os.environ.get('KEEP'): open(f"{os.environ['KEEP']}/requests-{seed}.txt", 'w').write('\n'.join(last.done) + '\n' + why)
    offered = set(last.c.globals) if last else set()
    w.end(); return why, off, offered


first = opt.seed if opt.seed is not None else random.SystemRandom().randrange(10**9)
end = time.time() + opt.seconds; n = 0; ends, off, offered = {}, collections.Counter(), set()
while time.time() < end and (not opt.rounds or n < opt.rounds):
    why, gone, there = play(first + n, end); off += gone; offered |= there
    if why: print(f'seed {first + n}: {why}', flush=True); ends[first + n] = why
    n += 1
# What can be had: what is offered, and what that makes, by a request or an event.
have, more = set(), set(offered) - {'wl_display', 'wl_registry'}
while more:
    have |= more; more = {a[2] for i in have for m in talk.IFACES[i][0] + talk.IFACES[i][1] for a in m[1] if a[1] == 'new_id' and a[2]} - have
every = [(i, a.name) for i in sorted(have) for a in ASKS[i] if a.since <= (versions[i] or 99)]
never = collections.defaultdict(list)
for i, name in every:
    if not taken[i, name]: never[i].append(name + (f' (refused {refused[i, name]} times)' if refused[i, name] else ''))
print(f'seeds {first} to {first + n - 1}: {sum(tried.values())} requests, {len(every) - sum(map(len, never.values()))} of {len(every)} kinds taken, {sum(off.values())} clients cut off, {len(ends)} compositors gone')
for why, k in off.most_common(12): print(f'  {k} x {why}')
for i in never: print(f'  never taken: {i}: {", ".join(never[i])}')
gone = sorted(k for k in ('xwayland_shell_v1', 'zwp_xwayland_keyboard_grab_manager_v1', 'wp_linux_drm_syncobj_manager_v1', 'zwp_linux_dmabuf_v1') if k not in offered)
if gone: print(f'  not offered here: {", ".join(gone)}')
sys.exit(1 if ends else 0)
