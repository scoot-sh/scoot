#!/usr/bin/env python3
"""wild.py SCOOT [--replay FILE]: requests of what a client can make for itself, well formed,
with extreme numbers, for SECONDS (100) from SEED. SAY_TAKEN=1 tells how often each was
taken: most of the rare ones never (../request-storm.py is for those). When the compositor dies, the client is made as
short as it can be and kept in KEEP, for --replay."""
import json, os, random, socket, struct, sys, time, traceback
import xml.etree.ElementTree as ET
import limits, storms
SCOOT = sys.argv[1]; SEED, SECS = limits.SEED, float(os.environ.get('SECONDS_EACH') or 100); REPLAY = sys.argv[3] if sys.argv[2:3] == ['--replay'] else None
talk = storms.load(SCOOT); WRAP = limits.held(SCOOT)
KEEP = os.environ.get('KEEP') or '/tmp/hostile-kept'; os.makedirs(KEEP, exist_ok=True)
SINCE = {}
for f in os.listdir(talk.XML):
    for i in ET.parse(os.path.join(talk.XML, f)).getroot().iter('interface'):
        for m in i.iter('request'): SINCE[i.get('name'), m.get('name')] = int(m.get('since', 1))
BIG = [2147483647, -2147483648, 2147483646, 1 << 30, -(1 << 30), 1 << 24, 65536, -65536, 32767]
SMALL = [0, 1, -1, 2, 3, 7, 8, 16, 100, 255, 256, 300, 1000, 1280, -100, 5]
TAKEN = {}  # How often each request was taken, by interface and name.
SKIP = {('wl_display', 'get_registry'), ('wl_registry', 'bind'), ('wl_display', 'sync')}
R = random.Random(SEED)
import resource; most = resource.getrlimit(resource.RLIMIT_NOFILE)[1]; resource.setrlimit(resource.RLIMIT_NOFILE, (min(4096, most), most))
def number(r, name):
    if name == 'version': return 1
    k = r.random()
    return r.choice(SMALL) if k < .6 else r.choice(BIG) if k < .9 else r.randrange(-5000, 5000)
class Player:
    """Plays steps against one client; objects go by the number of the step that made them."""
    def __init__(p, w): p.w, p.c, p.made, p.serial = w, w.client('wild'), {}, {}
    def play(p, i, s):
        c, p.did = p.c, None
        if s[0] == 'bind':
            if s[1] in c.globals: p.made[i] = c.bind(s[1])
            return
        if s[0] == 'sync': c.sync(); return
        if s[0] == 'ipc':
            try: p.w.ask(**s[1])
            except Exception: pass
            return
        _, on, name, given = s
        t = p.made.get(on)
        if t is None or c.things.get(t.id) is not t: return
        if SINCE.get((t.iface, name), 1) > t.version: return
        args = next(a for n, a in talk.IFACES[t.iface][0] if n == name); real = []; fds = []
        for (an, kind, iface, null), g in zip([a for a in args if a[1] != 'new_id'], given):
            if kind == 'object':
                x = p.made.get(g) if g is not None else None
                if x is not None and c.things.get(x.id) is not x: x = None
                if x is None and not null:
                    for fd in fds: os.close(fd)
                    return
                real.append(x)
            elif kind == 'fd':
                if g == 'pipe': a, b = os.pipe(); os.close(a); fd = b
                else:
                    fd = os.memfd_create('w'); os.ftruncate(fd, max(0, g))
                fds.append(fd); real.append(fd)
            elif g == 'serial':
                real.append(c.last.get((t.label, 'configure'), [0])[-1] if name == 'ack_configure' else p.serial.get('any', 0))
            elif kind == 'string': real.append(g)
            elif kind == 'array': real.append(bytes(g))
            else: real.append(g)
        p.did = t.iface, name
        try: made = getattr(t, name)(*real)
        except (struct.error, IndexError, AttributeError): made = None
        for fd in fds: os.close(fd)
        if made is not None: p.made[i] = made
        for (l, n), v in c.last.items():
            if n in ('enter', 'button', 'key', 'configure') and v and isinstance(v[0], int): p.serial['any'] = v[0] if n != 'configure' else p.serial.get('any', v[0])
def base(r):
    """A client with something of everything on the screen."""
    s = []; add = lambda *x: s.append(x) or len(s) - 1
    g = {i: add('bind', i) for i in GLOBALS}
    def req(on, name, *given): return add('do', on, name, list(given))
    pool = req(g['wl_shm'], 'create_pool', 4 << 20, 4 << 20)
    bufs = [req(pool, 'create_buffer', 0, a, b, a * 4, f) for a, b, f in ((100, 100, 0), (300, 200, 1), (64, 64, 0), (1, 1, 0), (1000, 700, 0))]
    bufs.append(req(g['wp_single_pixel_buffer_manager_v1'], 'create_u32_rgba_buffer', 0x7fffffff, 0, 0, 0x7fffffff))
    seat = g['wl_seat']; ptr = req(seat, 'get_pointer'); kb = req(seat, 'get_keyboard')
    surfs = []
    for k in range(2):
        a = req(g['wl_compositor'], 'create_surface'); x = req(g['xdg_wm_base'], 'get_xdg_surface', a); t = req(x, 'get_toplevel'); req(a, 'commit'); add('sync'); add('sync')
        req(x, 'ack_configure', 'serial'); req(a, 'attach', bufs[1], 0, 0); req(a, 'commit'); surfs.append(a)
        for q in range(2):
            c = req(g['wl_compositor'], 'create_surface'); sub = req(g['wl_subcompositor'], 'get_subsurface', c, a)
            if q: req(sub, 'set_desync')
            req(c, 'attach', bufs[r.randrange(6)], 0, 0); req(c, 'commit'); surfs.append(c)
            if r.random() < .8: req(g['wp_viewporter'], 'get_viewport', c)
        req(a, 'commit')
    add('ipc', dict(type='pointer_move', x=640, y=400)); add('sync')
    return s
def steps(r, s, n):
    # Every other client is about pictures alone.
    scene = r.random() < .5
    kinds = {}  # step number -> interface it makes
    def note(i, x):
        if x[0] == 'bind': kinds[i] = x[1]
        elif x[0] == 'do':
            m = [a for a in next(a for q, a in talk.IFACES[kinds[x[1]]][0] if q == x[2]) if a[1] == 'new_id']
            if m and m[0][2]: kinds[i] = m[0][2]
    for i, x in enumerate(s): note(i, x)
    used = set()
    for _ in range(n):
        k = r.random()
        if k < .12: s.append(('sync',)); continue
        if k < .2: s.append(('ipc', r.choice([dict(type='screenshot', cursor=True), dict(type='pointer_move', x=r.randrange(1280), y=r.randrange(800)), dict(type='pointer_button', button='left', pressed=r.random() < .5), dict(type='key', keys=r.choice(['a', 'super+f', 'Tab'])), dict(type='action', action=r.choice(['toggle_floating', 'fullscreen', 'close_window', 'focus_left', 'move_right', 'toggle_overview'])), dict(type='windows'), dict(type='scroll', dx=r.choice([0, 1e9, -3]), dy=r.choice([1e300, -5, 1]))]))); continue
        # An interface first, so that rare ones have their turn; surfaces and what hangs on them more often.
        ifs = sorted(set(kinds.values())); want = r.choice(['wl_surface', 'wl_surface', 'wp_viewport', 'wl_subsurface', 'wl_region', 'wl_shm_pool']) if scene and r.random() < .9 else r.choice(['wl_surface', 'wp_viewport', 'wl_subsurface', 'xdg_popup', 'xdg_positioner', 'wl_region']) if r.random() < .4 else r.choice(ifs)
        on = [i for i, f in kinds.items() if f == want]
        if not on: continue
        on = r.choice(on[:9] if r.random() < .7 else on[-6:]); reqs = [q for q in talk.IFACES[want][0] if (want, q[0]) not in SKIP]
        if not reqs: continue
        name, args = r.choice(reqs)
        if (name in ('destroy', 'release') or name.startswith('unlock')) and r.random() < .75: continue
        if name in ('place_above', 'place_below') and r.random() < .95: continue
        given = []
        for an, kind, iface, null in args:
            if kind == 'new_id': continue
            if kind == 'object' and an == 'surface' and want not in ('wl_pointer', 'wp_presentation') and r.random() < .98:
                m = [i for i, f in kinds.items() if f == 'wl_compositor'][0]; s.append(('do', m, 'create_surface', [])); note(len(s) - 1, s[-1]); given.append(len(s) - 1)
            elif kind == 'object':
                c = [i for i, f in kinds.items() if iface is None or f == iface]
                given.append(r.choice(c[-8:]) if c and (not null or r.random() < .85) else None)
            elif kind == 'fd': given.append(r.choice(['pipe', 0, 4096, 1 << 20]))
            elif kind == 'uint' and 'serial' in an: given.append('serial' if r.random() < .9 else 7)
            elif kind == 'uint': given.append(number(r, an) & 0xffffffff if r.random() < .4 else r.choice([0, 1, 2, 3, 4, 5, 8, 16]))
            elif kind == 'int' and an == 'scale': given.append(r.choice([1, 2, 3, 2147483647]))
            elif kind == 'int' and an == 'transform': given.append(r.randrange(8))
            elif kind == 'int': given.append(number(r, an))
            elif kind == 'fixed': given.append(number(r, an) / 256 if r.random() < .5 else max(-8388608, min(8388607, number(r, an))))
            elif kind == 'string': given.append(r.choice(['', 'a', 'text/plain', 'x' * 3000, 'é' * 200, '\n']))
            else: given.append([r.randrange(256) for _ in range(r.choice([0, 3, 4, 16]))])
        soft = r.random() < .9
        if name == 'attach' and soft: given[1:] = [0, 0]
        if name == 'create_buffer' and soft: a, b = r.choice([(1, 1), (7, 900), (300, 40), (1000, 1000)]); given[:5] = [r.choice([0, 4, 4000]), a, b, a * 4 + r.choice([0, 0, 64]), r.choice([0, 1])]
        if name == 'create_pool' and soft: given[:2] = [1 << 22, 1 << 22] if r.random() < .8 else [1 << 12, 1 << 22]
        if name == 'set_source' and soft: given[:4] = [r.choice([0, .5, 3, 40.25]), r.choice([0, .5, 3]), r.choice([1, .00390625, 20, 60.5]), r.choice([1, .00390625, 20, 60.5])] if r.random() < .8 else [-1] * 4
        if name == 'set_destination' and soft: given[:2] = [r.choice([2, 100, 1280, 1 << 28, 2147483647, 2147483647]) for _ in 'ab'] if r.random() < .85 else [-1, -1]
        if name in ('set_buffer_scale',) and soft: given[0] = r.choice([1, 1, 2])
        if name == 'get_layer_surface' and soft: given[2] = r.randrange(4)
        if name == 'set_anchor' and want == 'zwlr_layer_surface_v1' and soft: given[0] = r.randrange(16)
        if name in ('set_size', 'set_anchor_rect') and want == 'xdg_positioner' and soft: given = [abs(v) or 1 for v in given] if name == 'set_size' else [given[0], given[1], abs(given[2]) & 0x7fffffff, abs(given[3]) & 0x7fffffff]
        if name in ('set_min_size', 'set_max_size') and soft: given = [abs(v) & 0x7fffffff for v in given]
        if name == 'set_window_geometry' and soft: given[2:] = [(abs(v) & 0x7fffffff) or 1 for v in given[2:]]
        if name in ('damage', 'damage_buffer', 'add', 'subtract') and r.random() < .5: given[:4] = r.choice([[0, 0, 2147483647, 2147483647], [-2147483648, -2147483648, 2147483647, 2147483647], [2147483647, 0, 2147483647, 1], [0, 0, 1 << 30, 3], [5, 5, 10, 10]])
        if name in ('get_touch',) or name in ('get_viewport', 'get_fractional_scale', 'get_surface') and on in used and r.random() < .95: continue
        if name == 'set_position' and r.random() < .5: given = [r.choice([0, 50, 2147483647, -2147483648, 1 << 24, -40]) for _ in 'ab']
        if name == 'attach' and soft and given[0] is None and r.random() < .9: continue
        x = ('do', on, name, given); s.append(x); note(len(s) - 1, x)
        if want == 'wl_surface' and name != 'commit' and r.random() < .5: s.append(('do', on, 'commit', []))
        if want in ('wp_viewport', 'wl_subsurface') and r.random() < .6:
            for i, f in kinds.items():
                if f == 'wl_surface':
                    if r.random() < .4: s.append(('do', i, r.choice(['damage', 'damage_buffer']), r.choice([[0, 0, 2147483647, 2147483647], [-2147483648, -2147483648, 2147483647, 2147483647], [2147483647, 0, 2147483647, 1], [0, 0, 1 << 30, 3], [5, 5, 10, 10]])))
                    s.append(('do', i, 'commit', []))
    return s
def run(config, s):
    """Plays it on a compositor of its own; what it said when that died."""
    w = talk.World(WRAP, config, [], {})
    try:
        p = Player(w)
        for i, x in enumerate(s):
            p.play(i, tuple(x))
            if x[0] == 'sync' or i > len(s) - 8: p.c.sync(); time.sleep(.02)
            if p.c.gone: break
        p.c.sync()
        try: w.still(5)
        except Exception: pass
        time.sleep(.05); return dead(w)
    except Exception as e: time.sleep(.1); return dead(w)
    finally: over(w)
def over(w):
    w.end(); w.err.close(); w.file.close(); w.ipc.close()
    for c in w.clients:
        c.sock.close()
        for f in c.fds + [f for *_, v in c.got for f in ()]:
            try: os.close(f)
            except OSError: pass
    os.system('rm -rf ' + w.dir)
def dead(w):
    if w.proc.poll() is None: return None
    t = open(w.dir + '/err', errors='replace').read(); return next((l for l in t.splitlines() if 'blood trap' in l), 'exit %s %s' % (w.proc.returncode, t[-200:]))
def shrink(config, s, why, until):
    s = list(s); n = len(s) // 2 or 1
    while n and time.time() < until:
        i = 0; cut = False
        while i < len(s) and time.time() < until:
            t = s[:i] + [('none',)] * len(s[i:i + n]) + s[i + n:]
            if all(x[0] == 'none' for x in s[i:i + n]): i += n; continue
            if (run(config, [x if x[0] != 'none' else ('sync0',) for x in t]) or '')[:60] == why[:60]: s = t; cut = True
            i += n
        n = n // 2 if n > 1 else (1 if cut else 0)
    return s
real_play = Player.play
Player.play = lambda p, i, s: None if s[0] in ('sync0', 'none') else real_play(p, i, s)
if REPLAY:
    d = json.load(open(REPLAY)); why = run(d['config'], d['steps']); limits.case('replay ' + REPLAY, lambda: ([why] if why else [], '')); limits.finish()
real_event = talk.Client.event
def event(c, *a):
    n = len(c.got); real_event(c, *a)
    for t, name, v in c.got[n:]:
        for (q, args) in talk.IFACES[t.iface][1]:
            if q == name:
                for a, x in zip(args, v):
                    if a[1] == 'fd' and x is not None: os.close(x)
    del c.got[:]
talk.Client.event = event
w = talk.World(WRAP, '', [], {}); GLOBALS = sorted(k for k in w.client('g').globals); over(w)
end = time.time() + SECS; seen = {}; clients = 0; early = 0; asked = {}; lost = 0; steps_done = 0
while time.time() < end:
    config = '[output]\nscale = %s\n[virtual_input]\nenabled = true\n' % R.choice(['1.0', '0.5', '1.25', '2.0', '3.0', '4.0', '4.0'])
    w = talk.World(WRAP, config, [], {})
    for k in range(25):
        r = random.Random(R.random()); s = steps(r, base(r), 60); at = 0
        try:
            # What is refused is left out, and the client plays the rest of it.
            p = Player(w); at = 0
            while at < len(s):
                p.play(at, s[at])
                if s[at][0] == 'do':
                    p.c.sync()
                    if p.did and not p.c.gone: TAKEN[p.did] = TAKEN.get(p.did, 0) + 1
                if s[at][0] == 'sync' or s[at][0] == 'do' and s[at][2] == 'commit' and r.random() < .15: time.sleep(.02)
                if w.proc.poll() is not None: break
                if p.c.gone:
                    e = p.c.last.get(('wl_display', 'error'))
                    if e: asked[str(e[2])[:50]] = asked.get(str(e[2])[:50], 0) + 1
                    early += 1; p.c.sock.close(); s[at] = ('none',); p = Player(w)
                    for i in range(at): p.play(i, s[i])
                    p.c.sync()
                    if p.c.gone: lost += 1; break
                at += 1
            # All of it at once, as a storm has it.
            q = Player(w)
            for i, x in enumerate(s): q.play(i, x if x[0] != 'sync' or r.random() < .3 else ('none',))
            q.c.sync(); time.sleep(.04); q.c.sock.close()
            clients += 1; steps_done += sum(x[0] == 'do' for x in s)
            p.c.sync(); p.c.sock.close()
        except Exception as e:
            if w.proc.poll() is None: traceback.print_exc(limit=2)
        time.sleep(.01)
        if w.proc.poll() is not None or time.time() > end: break
    why = dead(w); over(w)
    if why and why[:90] not in seen:
        again = run(config, s)
        small = shrink(config, s, again, time.time() + 60) if again else s
        name = '%s/wild-%d-%d.json' % (KEEP, SEED, len(seen)); json.dump(dict(config=config, steps=small), open(name, 'w')); seen[why[:90]] = f'{why} (alone: {again}); {name}'
# A run in which nearly nothing was taken shows nothing.
faults = list(seen.values()) + ([f'only {steps_done} requests of {clients} clients were taken'] if steps_done < 1000 and not seen else [])
if os.environ.get('SAY_TAKEN'):
    for q in sorted((f, n) for f, (asks, _) in talk.IFACES.items() for n, _ in asks): print('taken %6d %s.%s' % (TAKEN.get(q, 0), *q))
limits.case(f'seed {SEED}', lambda: (faults, f'{clients} clients, {steps_done} requests that were taken, {early} refusals, {lost} lost'))
limits.finish()
