#!/usr/bin/env python3
"""Clients with GPU buffers that mean harm, on a screen that vkms pretends: points
in time that never come, buffers and timelines that go while the screen reads
them, a lock at that moment, and a card that says no in the middle of it.
After each the compositor must live, answer others at once, show what a
screenshot shows, and in the end hold no more descriptors than before.
    [REFUSE_SO=refuse.so] vkms-hostile.py BLOOD_SCOOT [SEEDS]
See vkms-screens.py for what it needs."""
import fcntl, importlib.util, os, random, struct, sys, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
sys.argv, given = [sys.argv[0], '-', '-'], sys.argv[1:]
spec = importlib.util.spec_from_file_location('screens', HERE + '/vkms-screens.py'); v = importlib.util.module_from_spec(spec); spec.loader.exec_module(v)
d, W, H = v.d, v.W, v.H
NODE = os.open('/dev/dri/renderD128', os.O_RDWR)


class Line:
    """A timeline of the kernel's, and the client's object for it."""
    def __init__(self, c):
        b = bytearray(8); fcntl.ioctl(NODE, 0xC00864BF, b); self.handle = struct.unpack('=II', b)[0]
        b = bytearray(struct.pack('=IIiI', self.handle, 0, -1, 0)); fcntl.ioctl(NODE, 0xC01064C1, b); fd = struct.unpack('=IIiI', b)[2]
        self.it = c.points.import_timeline(fd); self.at = 0; c.sync(); os.close(fd)
    def reach(self, n):
        import ctypes
        h, p = ctypes.c_uint32(self.handle), ctypes.c_uint64(n)
        fcntl.ioctl(NODE, 0xC01864CD, bytearray(struct.pack('=QQII', ctypes.addressof(h), ctypes.addressof(p), 1, 0)))


def client(w, name='a'):
    c = d._client(w, name); c.points = c.bind('wp_linux_drm_syncobj_manager_v1'); c.sync(); return c


def wide(w, c):
    """A window over all of the screen, and what makes buffers for it."""
    s = d._window(c, 300, 200); s.attach(c.buffer(300, 200, 0xff808080), 0, 0); s.commit(); c.sync(); w.still(); c.sync()
    s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); return s


def flat(c, color, w=W, h=H):
    fd, m = d.dmabuf(struct.pack('=I', color) * (w * h)); b = d._params(c, (fd, 0, w * 4)).create_immed(w, h, d.XR, 0); os.close(fd); return b


def synced(s, b, line, wait, free):
    s.ex.set_acquire_point(line.it, wait >> 32, wait & 0xffffffff); s.ex.set_release_point(line.it, free >> 32, free & 0xffffffff); d._show(s, b)


def fds(w):
    got = []
    for n in os.listdir(f'/proc/{w.pid}/fd'):
        try: got.append(os.readlink(f'/proc/{w.pid}/fd/{n}').split('.')[0])
        except OSError: pass
    return sorted(got)


def since(before, w):
    """Those of now. Closer (scoot/closer.blood) opens an eventfd and a pipe with the first file that
    a helper has to close, and keeps them: when just those three are new, they do not count."""
    now = fds(w); new = list(now)
    for x in before:
        if x in new: new.remove(x)
    ends = [x for x in new if x.startswith(('anon_inode:[eventfd]', 'pipe:'))]
    if len(ends) == 3 and ends[1] == ends[2]:
        for x in ends: now.remove(x)
    return now


def well(w, why, bad, slow=0.5):
    """Somebody else is served, and the screen shows what the compositor means."""
    if w.proc.poll() is not None: raise SystemExit(f'{why}: IT IS GONE\n' + w.said()[-3000:])
    t = time.time(); o = w.client('other'); o.window('o', 0xff204060); o.sync(); t = time.time() - t; o.sock.close(); w.still(60)
    if t > slow: bad.append(f'{why}: another client waited {t:.2f} s')
    n, most = v.apart(w.screen()[0], w.pixels(cursor=True))
    if most > 3: time.sleep(1.2); n, most = v.apart(w.screen()[0], w.pixels(cursor=True))
    if most > 3: bad.append(f'{why}: the screen is not the screenshot: {n} by {most}')


def whole(bad, *all):
    """A client that was cut off proves nothing."""
    for c in all:
        if c.gone: bad.append(f'{c.name} was cut off: {c.last.get(("wl_display", "error"))}')


def inside(w): p = w.screen()[0]; at = (H // 4 * W + W // 4) * 3; return tuple(p[at:at + 3])


def never(w, bad):
    c = client(w); s = wide(w, c); s.ex = c.points.get_surface(s); line = Line(c); line.reach(1)
    synced(s, flat(c, 0xffc02020), line, 1, 2); c.sync(); w.still(); time.sleep(0.2)
    if inside(w) != (0xc0, 0x20, 0x20): bad.append(f'a picture that is ready is not shown: {inside(w)}')
    whole(bad, c)
    synced(s, flat(c, 0xff20c020), line, 10, 11)
    for i in range(20): synced(s, flat(c, 0xff2020c0 + i), line, 100 + i * 2, 101 + i * 2)
    c.sync(); well(w, 'points that never come', bad)
    if inside(w) != (0xc0, 0x20, 0x20): bad.append(f'a picture that is not ready is shown: {inside(w)}')
    # The timeline and all buffers go while they are waited for, then the first point comes.
    line.it.destroy(); c.sync(); line.reach(10); time.sleep(0.2); w.still()
    if inside(w) != (0x20, 0xc0, 0x20): bad.append(f'the first of them did not come: {inside(w)}')
    well(w, 'a timeline that went', bad); c.sock.close(); w.still(); well(w, 'its client went', bad)


def locked(w, bad):
    c = client(w); s = wide(w, c); s.ex = c.points.get_surface(s); line = Line(c); line.reach(1)
    synced(s, flat(c, 0xffc02020), line, 1, 2); c.sync(); w.still(); time.sleep(0.2)
    synced(s, flat(c, 0xffd03030), line, 50, 51); c.sync()
    l = client(w, 'l'); lock = l.bind('ext_session_lock_manager_v1').lock(); out = l.bind('wl_output'); f = l.bind('wl_compositor').create_surface(); g = lock.get_lock_surface(f, out); l.sync()
    g.ack_configure(l.value(g.label, 'configure')); f.ex = l.points.get_surface(f); other = Line(l); synced(f, flat(l, 0xff101050), other, 5, 6); l.sync(); time.sleep(1.5)
    whole(bad, c, l)
    if inside(w)[0] > 0x20: bad.append(f'locked, and the screen still shows the window: {inside(w)}')
    line.reach(50); time.sleep(0.3); w.still(60)
    if inside(w)[0] > 0x20: bad.append(f'locked, and a window that got ready is shown: {inside(w)}')
    other.reach(5); time.sleep(0.3); w.still(60)
    if inside(w) != (0x10, 0x10, 0x50): bad.append(f'the lock is not shown once it is ready: {inside(w)}')
    lock.unlock_and_destroy(); l.sync(); time.sleep(0.3); w.still(60)
    if inside(w) != (0xd0, 0x30, 0x30): bad.append(f'unlocked, and the window is not back: {inside(w)}')
    c.sock.close(); l.sock.close(); w.still(); well(w, 'after the lock', bad)


def storm(w, bad, seed, no=None):
    dice = random.Random(seed); all = []
    for turn in range(60):
        if len(all) < 3 and dice.random() < .4:
            c = client(w, f's{turn}'); s = wide(w, c); s.ex = c.points.get_surface(s); c.lines = [Line(c)]; c.s = s; c.all = []; all.append(c)
        if not all: continue
        c = dice.choice(all); what = dice.randrange(9); line = dice.choice(c.lines)
        try:
            if what < 3:
                size = dice.choice([(W, H), (W, H), (W, H), (W // 2, H), (W + 64, H + 8), (16, 16)]); b = flat(c, 0xff000000 | dice.getrandbits(24), *size); c.all.append(b)
                line.at += 2; synced(c.s, b, line, line.at, line.at + 1)
                if dice.random() < .6: line.reach(line.at)
            elif what == 3 and c.all: d._show(c.s, dice.choice(c.all))
            elif what == 4 and c.all: c.all.pop(dice.randrange(len(c.all))).destroy()
            elif what == 5: c.lines.append(Line(c)); line.it.destroy(); c.lines.remove(line)
            elif what == 6: all.remove(c); c.sock.close(); continue
            elif what == 7: c.s.attach(None, 0, 0); c.s.commit()
            elif what == 8: line.reach(line.at + 5); line.at += 5
            c.sync()
        except (OSError, KeyError, IndexError): pass
        if c.gone and c in all: all.remove(c); c.sock.close()
        if no and dice.random() < .3: no.add(v.CHANGE, dice.choice([v.EBUSY, 22, 12]), dice.randrange(1, 4)) if hasattr(no, 'add') else None
        if turn % 20 == 19:
            if no: no.stop()
            well(w, f'storm {seed}, turn {turn}', bad, 1.0)
    for c in all: c.sock.close()
    if no: no.stop()


def stays(w, bad):
    """Whatever stays behind must not grow from storm to storm."""
    seen, before = [], fds(w)
    for n in range(int(os.environ.get('ROUNDS', 8))): storm(w, bad, 100 + n); w.still(); time.sleep(0.5); seen.append(len(since(before, w)))
    print('      descriptors after each storm:', seen)
    if max(seen[-3:]) > max(seen[:3]) + 1: bad.append(f'they grow: {seen}')


if __name__ == '__main__':
    scoot, seeds = given[0], int(given[1]) if given[1:] else 6; so = os.environ.get('REFUSE_SO'); wrong = 0
    for name, scene in [('never', never), ('locked', locked), ('stays', stays)] + [(f'storm {n}', lambda w, bad, n=n: storm(w, bad, n)) for n in range(seeds)] + ([(f'refusing storm {n}', n) for n in range(seeds)] if so else []):
        no, env = None, {}
        if isinstance(scene, int): no = v.Refusals([]); env = {'LD_PRELOAD': so, 'REFUSE': no.path}
        w = v.Screen(scoot, '--renderer', 'gpu', env=env); bad = []; warm = client(w, 'warm'); x = wide(w, warm); d._show(x, flat(warm, 0xff404040)); warm.sync(); w.still(); warm.sock.close(); w.still(); time.sleep(0.3); before = fds(w)
        try:
            if no: storm(w, bad, scene, no)
            else: scene(w, bad)
            # What the screen read last is let go of with the next frame.
            w.still(); o = w.client('last'); o.window('last', 0xff101010); o.sock.close(); w.still(); after = since(before, w); end = time.time() + 5
            while len(after) > len(before) and time.time() < end: time.sleep(0.2); after = since(before, w)
            if len(after) > len(before): bad.append(f'{len(after)} descriptors, {len(before)} before; new: {[x for x in set(after) if after.count(x) > before.count(x)]}')
        finally: code, said = w.end()
        if code: bad.append(f'it ended with {code}')
        if 'explicit sync offered' not in said: bad.append('it does not offer points in time')
        if no: os.unlink(no.path)
        wrong += bool(bad); print(f"{'WRONG' if bad else 'ok   '} {name}, {len(before)} descriptors", *bad, sep='\n      ', flush=True)
        if bad: print('\n'.join('     | ' + l[:200] for l in said.splitlines()[-12:]))
    print(f'{wrong} wrong'); sys.exit(wrong > 0)
