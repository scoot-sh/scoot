#!/usr/bin/env python3
"""blend.py RUST_SCOOT BLOOD_SCOOT [ROUNDS [SCENE...]]: what a frame costs the
compositor that draws with the processor, when windows let through what is under
them, are stretched or turned: processor time a frame, in turns, with a sign test
on the pairs, and how far the two pictures are apart. SAVE is a file that keeps
the rounds of several runs. A new picture comes with each frame, all of it changed,
as a terminal that scrolls has it."""
import importlib.util, json, math, os, random, statistics, struct, subprocess, sys, time
if len(sys.argv) < 3: sys.exit(__doc__)
HERE = os.path.dirname(os.path.abspath(__file__)); RUST, BLOOD = map(os.path.realpath, sys.argv[1:3]); ROUNDS = int((sys.argv + ['5'])[3]) if len(sys.argv) > 3 else 5; WANT = sys.argv[4:]
sys.path[:0] = [HERE, HERE + '/..']; import shipped; shipped.start({'rust': RUST, 'blood': BLOOD}); sys.argv = ['blend', RUST]
spec = importlib.util.spec_from_file_location('talk', HERE + '/../compositor/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)

def spent(pid): return sum(int(open('/proc/%d/task/%s/schedstat' % (pid, t)).read().split()[0]) for t in os.listdir('/proc/%d/task' % pid)) / 1e6
def premultiplied(a, r, g, b): return a << 24 | r * a // 255 << 16 | g * a // 255 << 8 | b * a // 255
PAPER = premultiplied(204, 26, 27, 38)
def text(w, h, seed, paper=PAPER):
    """Letters of 8 by 16 on a paper that lets a fifth through, with soft edges."""
    r = random.Random(seed); empty = struct.pack('=I', paper) * 8
    kinds = [[b''.join(struct.pack('=I', r.choice([paper, paper, 0xffc0caf5, premultiplied(230, 120, 130, 160)])) for _ in range(8)) if 3 <= y < 13 else empty for y in range(16)] for _ in range(24)]
    out = []
    while len(out) < h:
        line = [r.choice(kinds) if r.random() < .5 and c < w // 8 * .7 else None for c in range(w // 8 + 1)]
        for y in range(16): out.append(b''.join(k[y] if k else empty for k in line)[:w * 4])
    return b''.join(out[:h])
def video(w, h, seed):
    r = random.Random(seed); row = bytes(r.randrange(256) for _ in range(w * 4 + 4096)); return b''.join(row[(y * 52) % 4096:][:w * 4] for y in range(h))
def put(c, data, w, h, format=0):
    c.shm = getattr(c, 'shm', None) or c.bind('wl_shm'); fd = os.memfd_create('b'); os.write(fd, data); p = c.shm.create_pool(fd, len(data)); b = p.create_buffer(0, w, h, w * 4, format); p.destroy(); os.close(fd); return b
# Which configure a client agreed to last: to say so twice is an error.
AGREED = {}; send = talk.Client.send
def noted(c, thing, op, args, given):
    if thing.iface == 'xdg_surface' and [a[0] for a in args] == ['serial']: AGREED[id(c), thing.id] = given[0]
    return send(c, thing, op, args, given)
talk.Client.send = noted
def agree(c, s):
    n = c.value(s.xdg.label, 'configure')
    if AGREED.get((id(c), s.xdg.id)) != n: s.xdg.ack_configure(n)
def size(c, s): return c.last[s.top.label, 'configure'][:2]
def shown(c, s, b, w, h, frames, more=None):
    """Milliseconds of the compositor's time for each of so many pictures."""
    pid = c.world.proc.pid; c.world.still(); at = 0
    for i in range(frames + 4):
        if i == 4: at = spent(pid)
        call = s.frame(); s.attach(b[i % len(b)], 0, 0); s.damage(0, 0, 1 << 20, 1 << 20)
        if more: more(i)
        s.commit(); end = time.time() + 5
        while not any(t is call for t, _, _ in c.got) and time.time() < end and not c.gone: c.hear(.2)
        c.got.clear()
    c.world.still(); return (spent(pid) - at) / frames

def windows(w, n, make=None, dress=None):
    """n of them beside each other; the last is drawn anew with each frame."""
    c = w.client('t')
    for k in range(n): s = c.window('t%d' % k, PAPER, (300, 200))
    c.sync(); w.still(); c.sync(); a, b = size(c, s); agree(c, s); return c, s, a, b
def terminals(w, n):
    c, s, a, b = windows(w, n); return shown(c, s, [put(c, text(a, b, k), a, b) for k in range(2)], a, b, 40)
def one(w): return terminals(w, 1)
def three(w): return terminals(w, 3)
def paper(w):
    """A solid picture behind all, as scootbg has it."""
    c = w.client('paper'); s = c.bind('wl_compositor').create_surface(); l = c.bind('zwlr_layer_shell_v1').get_layer_surface(s, None, 0, 'wallpaper'); l.set_anchor(15); l.set_exclusive_zone(-1); s.commit(); c.sync()
    n, a, b = c.last[l.label, 'configure']; l.ack_configure(n); s.attach(put(c, video(a, b, 7), a, b, 1), 0, 0); s.damage(0, 0, 1 << 20, 1 << 20); s.commit(); c.sync(); w.still()
def one_on_paper(w): paper(w); return terminals(w, 1)
def three_on_paper(w): paper(w); return terminals(w, 3)
def turned(w, t):
    c, s, a, b = windows(w, 1); x, y = (b, a) if t % 2 else (a, b); s.set_buffer_transform(t); return shown(c, s, [put(c, text(x, y, k), x, y) for k in range(2)], a, b, 30)
def quarter(w): return turned(w, 1)
def half(w): return turned(w, 2)
def three_quarters(w): return turned(w, 3)
def stretched(w):
    c, s, a, b = windows(w, 1); c.bind('wp_viewporter').get_viewport(s).set_destination(a, b); x, y = a * 4 // 5, b * 4 // 5; return shown(c, s, [put(c, text(x, y, k), x, y) for k in range(2)], a, b, 30)
def scaled(at):
    def f(w): return terminals(w, 1)
    f.config = '[output]\nscale = %s\n' % at; return f
def rounded(w): return terminals(w, 3)
rounded.config = '[appearance]\ncorner_radius = 12\nshadow = true\n'
def faded(w): return terminals(w, 3)
faded.config = '[appearance]\ncorner_radius = 0\n[[window_rules]]\napp_id = "t.*"\nopacity = 0.9\n'
def layers(w, kind, n=60, color=0x01010101):
    c, s, a, b = windows(w, 1); s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); agree(c, s); s.attach(c.buffer(1280, 800, 0xff000000), 0, 0); s.commit(); c.sync()
    x, y = {'plain': (1280, 800), 'stretched': (1000, 700), 'turned': (800, 1280)}[kind]; b = c.buffer(x, y, color); vp, subs = c.bind('wp_viewporter'), c.bind('wl_subcompositor'); all = []
    for i in range(n):
        q = c.compositor.create_surface(); subs.get_subsurface(q, s).set_desync(); q.set_buffer_transform(1 if kind == 'turned' else 0)
        vp.get_viewport(q).set_destination(1280, 800); q.attach(b, 0, 0); q.commit(); all.append(q)
        if i % 20 == 0: c.sync()
    s.commit(); c.sync(); return shown(c, all[0], [b], 0, 0, 6)
def layers_plain(w): return layers(w, 'plain')
def layers_stretched(w): return layers(w, 'stretched')
def layers_turned(w): return layers(w, 'turned')
def film(w):
    c, s, a, b = windows(w, 1); return shown(c, s, [put(c, video(a, b, k), a, b, 1) for k in range(2)], a, b, 40)
def film_stretched(w):
    c, s, a, b = windows(w, 1); c.bind('wp_viewporter').get_viewport(s).set_destination(a, b); return shown(c, s, [put(c, video(960, 540, k), 960, 540, 1) for k in range(2)], a, b, 30)
def many(w):
    c, s, a, b = windows(w, 12); return shown(c, s, [put(c, text(a, b, k), a, b) for k in range(2)], a, b, 40)
def dragged(w):
    """A big window that floats goes from side to side, held by the pointer."""
    c, s, a, b = windows(w, 1); w.ask(type='action', action='toggle_floating'); w.still(); c.sync(); a, b = size(c, s); agree(c, s); s.attach(put(c, text(a or 900, b or 600, 1), a or 900, b or 600), 0, 0); s.commit(); c.sync(); w.still()
    w.move(640, 400); w.ask(type='key_down', key='super') if False else None; seat = c.bind('wl_seat'); p = seat.get_pointer(); c.sync(); w.move(641, 401); w.still(); w.button(True); c.sync(); s.top.move(seat, c.value('wl_pointer', 'button')); c.sync(); w.still(); at = spent(w.proc.pid)
    for i in range(60): w.move(641 + (i * 7 if i < 30 else (60 - i) * 7), 401); time.sleep(.02)
    w.still(); ms = (spent(w.proc.pid) - at) / 60; w.button(False); return ms

SCENES = dict(one=one, three=three, one_on_paper=one_on_paper, three_on_paper=three_on_paper, rounded=rounded, faded=faded, at_125=scaled(1.25), at_150=scaled(1.5), at_200=scaled(2.0), stretched=stretched, turned_90=quarter, turned_180=half, turned_270=three_quarters, layers_plain=layers_plain, layers_stretched=layers_stretched, layers_turned=layers_turned, film=film, film_stretched=film_stretched, many=many, dragged=dragged)
QUIET = '[wallpaper]\nenabled = false\n[animations]\nenabled = false\n'
def play(scoot, f):
    w = talk.World(scoot, getattr(f, 'config', '') + os.environ.get('CONFIG', '')); w.scoot = RUST
    try:
        ms = f(w); w.still(); picture = w.pixels()
        for c in w.clients:
            if c.gone: raise RuntimeError('a client was cut off: %s' % c.last.get(('wl_display', 'error')))
        return ms, picture
    finally:
        for c in w.clients: c.sock.close()
        if w.end()[-1] != 'the compositor is up': raise RuntimeError(w.said[-300:])
def furthest(a, b):
    if a == b: return 0
    if len(a) != len(b): return 256
    return max(max(map(abs, map(int.__sub__, a[i:i + 4096], b[i:i + 4096]))) for i in range(0, len(a), 4096) if a[i:i + 4096] != b[i:i + 4096])
SAVE = os.environ.get('SAVE'); got = json.load(open(SAVE)) if SAVE and os.path.exists(SAVE) else {}
print('load', open('/proc/loadavg').read().split()[0], flush=True)
for n in WANT or SCENES:
    v = got.setdefault(n, dict(rust=[], blood=[], apart=[]))
    for k in range(ROUNDS):
        both = {}
        for who, p in (('rust', RUST), ('blood', BLOOD))[::1 if len(v['rust']) % 2 == 0 else -1]: both[who] = play(p, SCENES[n])
        for who in both: v[who].append(both[who][0])
        if k == 0: v['apart'].append(furthest(both['rust'][1], both['blood'][1]))
        if SAVE: json.dump(got, open(SAVE + '.new', 'w')); os.replace(SAVE + '.new', SAVE)
    r, b = v['rust'], v['blood']; less, more = sum(y < x for x, y in zip(r, b)), sum(y > x for x, y in zip(r, b)); m = less + more; p = min(1, 2 * sum(math.comb(m, i) for i in range(max(less, more), m + 1)) / 2 ** m) if m else 1
    print('%-17s rust %8.3f  blood %8.3f ms a frame  less in %d of %d  %-5s pictures at most %d apart' % (n, statistics.median(r), statistics.median(b), less, len(r), 'level' if p >= .05 else 'win' if less > more else 'LOSS', max(v['apart'])), flush=True)
