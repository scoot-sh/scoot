#!/usr/bin/env python3
"""wire.py SCOOT: Wayland clients made by hand to cost the compositor much, each against
one of its own. `others` are clients that ask for nothing but an answer."""
import collections, mmap, os, re, select, socket, sys, time
from limits import NotRun, Slow
from storms import apart, batch, cases, pile, pour, reap, refused, run, storm, waited, waits

FAR = 2147483647


def flat(c, *color): return c.bind('wp_single_pixel_buffer_manager_v1').create_u32_rgba_buffer(*(color or (0, 0, 0, 0xffffffff)))


def open_files(w):
    """What the compositor has open, by name; numbers of sockets and pipes left out."""
    at = f'/proc/{w.proc.pid}/fd/'; out = collections.Counter()
    for n in os.listdir(at):
        try: out[re.sub(r'\d{2,}', '', os.readlink(at + n))] += 1
        except FileNotFoundError: pass  # Closed just now.
    return out


def at_rest(w):
    """The same, once it stays so: who asked it something hangs up a moment later."""
    w.still(); now = open_files(w)
    for _ in range(50):
        time.sleep(.1); then, now = now, open_files(w)
        if then == now: return now
    raise NotRun(f'what it has open never rests: {now}')


def as_before(w, had):
    """Soon it has open what it had, not one file more or less: helpers close some of them."""
    end = time.time() + 5
    while (now := open_files(w)) != had and time.time() < end: time.sleep(.05)
    more = {k: now[k] - had[k] for k in now | had if now[k] != had[k]}
    if more: w.faults.append(f'{had.total()} files were open before they came, {now.total()} after they left: ' + ', '.join(f'{n:+} {k}' for k, n in more.items()))


def fullscreen(w, c):
    s = c.window('h'); s.top.set_fullscreen(None); c.sync(); w.still(); c.sync()
    s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); s.attach(c.buffer(1280, 800, 0xff000000), 0, 0); s.commit(); c.sync()
    return s


# Numbers at their ends.

def far_damage_at_1(w):
    c, o = w.client('h'), w.client('o'); s = c.window('h')
    x = c.compositor.create_surface(); c.bind('wl_subcompositor').get_subsurface(x, s).set_desync()
    c.bind('wp_viewporter').get_viewport(x).set_destination(FAR, FAR); x.attach(flat(c, 0xffffffff, 0, 0, 0xffffffff), 0, 0)
    x.damage(0, 0, FAR, FAR); x.commit(); s.commit(); c.sync(); w.still(); x.damage(0, 0, FAR, FAR); x.commit(); c.sync(); time.sleep(.3)
    w.notes.append(refused(c)); waits(w, o, .5)
def far_damage_at_2(w): far_damage_at_1(w)
def far_damage_at_3(w): far_damage_at_1(w)
def far_damage_at_4(w): far_damage_at_1(w)
for scale, f in ((2, far_damage_at_2), (3, far_damage_at_3), (4, far_damage_at_4)): f.config = f'[output]\nscale = {scale}.0\n'


def crop_outlives_its_viewport(w):
    """A turned, held surface whose viewport goes before a smaller buffer comes."""
    o = w.client('o')
    for turn in range(8):
        for size in (None, (50, 70)):
            h = w.client('x'); s = h.window('x'); big, small = h.buffer(600, 600, 0x80ff0000), h.buffer(300, 300, 0x8000ff00)
            a = h.compositor.create_surface(); h.bind('wl_subcompositor').get_subsurface(a, s); v = h.bind('wp_viewporter').get_viewport(a); v.set_source(310, 400, 100, 90)
            if size: v.set_destination(*size)
            a.set_buffer_transform(turn); a.attach(big, 0, 0); a.commit(); s.commit(); h.sync(); w.still()
            h.sock.sendall(batch(h, lambda: (a.attach(small, 0, 0), a.damage(0, 0, 9999, 9999), a.commit(), v.destroy(), s.commit()))); h.sync(); time.sleep(.1)
            if w.proc.poll() is not None: return
            w.ask(type='screenshot', cursor=True); h.sock.close(); w.still()
    waits(w, o, .3)


# See-through layers. Rust: 0.3 ms in the median for the plain ones, 93 at worst.

def layers(w, turn, own):
    c, o = w.client('h'), w.client('o'); s = fullscreen(w, c)
    b = c.buffer(own[1], own[0], 0x01010101) if turn % 2 else c.buffer(*own, 0x01010101); vp = c.bind('wp_viewporter')
    def make(x, i): x.set_buffer_transform(turn); vp.get_viewport(x).set_destination(1280, 800); x.attach(b, 0, 0)
    x = pile(c, s, 60, make)[-1]; s.commit(); c.sync(); w.still(); w.notes.append(refused(c))
    p = storm(c, batch(c, lambda: (x.damage(0, 0, 1280, 800), x.commit())), 6); waits(w, o, 5, worst=150); reap(p)
def layers_plain(w): layers(w, 0, (1280, 800))
def layers_stretched(w): layers(w, 0, (1000, 700))
def layers_turned(w): layers(w, 1, (1280, 800))


# Made much smaller. All of each buffer was read, and others waited for 3.8 and 4.7 s. They are not
# cut off: what is too much for one client is left out.

def shrunk(w, n, turn, own, to):
    c, o = w.client('h'), w.client('o'); s = fullscreen(w, c); b = c.buffer(*own, 0x01010101); vp = c.bind('wp_viewporter')
    def make(x, i): x.set_buffer_transform(turn); vp.get_viewport(x).set_destination(*to); x.attach(b, 0, 0)
    x = pile(c, s, n, make)[-1]; s.commit(); pour(c, batch(c, c.display.sync)); waits(w, o, 1); w.notes.append(refused(c))
    p = storm(c, batch(c, lambda: (x.damage(0, 0, *to), x.commit())), 4); waits(w, o, 3, 200); reap(p); c.sync()
    if c.gone: w.faults.append(f'it was cut off: {refused(c)}')
def parts_shrunk(w): shrunk(w, 1500, 0, (16000, 1800), (2, 900))
def layers_shrunk_and_turned(w): shrunk(w, 60, 1, (8000, 8000), (900, 800))

def strips(w, n, place, own, to, bars=0):
    """Buffers on their side of which few rows are seen at a time: at the edge of the screen, or between bars."""
    c, o = w.client('h'), w.client('o'); s = fullscreen(w, c); vp, c.subs = c.bind('wp_viewporter'), c.bind('wl_subcompositor')
    b, bar, all = c.buffer(*own, 0x01010101), c.buffer(1280, 6, 0xff102030, 1), []
    def put(y, b, turn=0):
        x = c.compositor.create_surface(); q = c.subs.get_subsurface(x, s); q.set_desync(); q.set_position(0, y); x.set_buffer_transform(turn)
        if turn: vp.get_viewport(x).set_destination(*to)
        x.attach(b, 0, 0); x.commit(); return x
    pour(c, batch(c, lambda: (all.extend(put(place, b, 1) for _ in range(n)), [put(i * 13 + 4, bar) for i in range(bars)])))
    x = all[-1]; s.commit(); pour(c, batch(c, c.display.sync)); waits(w, o, 1); w.notes.append(refused(c))
    p = storm(c, batch(c, lambda: (x.damage(0, 0, *to), x.commit())), 4); waits(w, o, 3, 200); reap(p); c.sync()
    if c.gone: w.faults.append(f'it was cut off: {refused(c)}')
def strips_turned(w): strips(w, 1000, 799, (128, 39680), (1280, 128))
def strips_turned_narrow(w): strips(w, 4000, 799, (128, 1984), (64, 128))
def turned_behind_bars(w): strips(w, 1, 0, (800, 39680), (1280, 800), 60)


# Several programs that pile up at once. Each had the time of one, and others waited for 0.5 s and more.

def crowd(w, clients, n, turn, own):
    o = w.client('o'); cs = []
    for k in range(clients):
        c = w.client(f'h{k}'); c.compositor, c.shm = c.bind('wl_compositor'), c.bind('wl_shm'); s = c.compositor.create_surface()
        l = c.bind('zwlr_layer_shell_v1').get_layer_surface(s, None, 3, 'x'); l.set_size(1280, 800); l.set_exclusive_zone(-1); s.commit(); c.sync(); w.still(); c.sync()
        v = c.value(l.label, 'configure'); l.ack_configure(v[0] if isinstance(v, (list, tuple)) else v)
        vp = c.bind('wp_viewporter'); s.attach(c.buffer(1280, 800, 0x01000000), 0, 0); b = c.buffer(*own, 0x01010101)
        def make(x, i): x.set_buffer_transform(turn); vp.get_viewport(x).set_destination(1280, 800); x.attach(b, 0, 0)
        x = pile(c, s, n, make)[-1]; s.commit(); pour(c, batch(c, c.display.sync)); cs.append(c)
    waits(w, o, 1)
    p = storm(c, batch(c, lambda: (x.damage(0, 0, 1280, 800), x.commit())), 4); waits(w, o, 3, 150); reap(p)
    for c in cs:
        c.sync()
        if c.gone: w.faults.append(f'one was cut off: {refused(c)}')
def crowd_plain(w): crowd(w, 8, 200, 0, (1280, 800))
def crowd_shrunk_and_turned(w): crowd(w, 8, 60, 1, (3000, 3000))

def pointer_of_parts(w):
    """A pointer's picture is drawn beside the frame. A screenshot took 1.8 s, and 0.4 later."""
    c = w.client('h'); s = fullscreen(w, c); p = c.bind('wl_seat').get_pointer(); c.sync(); w.ask(type='pointer_move', x=640, y=400); c.sync()
    b, vp, k = c.buffer(8000, 8000, 0x01010101), c.bind('wp_viewporter'), c.compositor.create_surface()
    def make(x, i): x.set_buffer_transform(1); vp.get_viewport(x).set_destination(900, 800); x.attach(b, 0, 0)
    vp.get_viewport(k).set_destination(900, 800); k.attach(b, 0, 0); p.set_cursor(c.last[('wl_pointer', 'enter')][0], k, 0, 0); pile(c, k, 60, make); k.commit(); c.sync()
    t = time.time(); w.ask(type='screenshot', cursor=True); ms = (time.time() - t) * 1000; w.notes.append(f'a screenshot takes {ms:.0f} ms')
    if ms > 250: w.faults.append('the screenshot takes too long')


# Many of a thing.

def subsurfaces_4000(w):
    """Each request of the storm asks for all of them to be placed again."""
    c, o = w.client('h'), w.client('o'); s = c.window('h'); b = flat(c)
    pile(c, s, 4000, lambda x, i: x.attach(b, 0, 0)); s.commit(); c.sync(); w.still(); r = c.compositor.create_region(); c.sync(); w.notes.append(refused(c))
    p = storm(c, batch(c, lambda: (s.set_input_region(r), s.commit(), c.display.sync())) * 2000, 6); waits(w, o, 5, 300); reap(p)


def commits_of_4000(w):
    c, o = w.client('h'), w.client('o'); s = c.window('h'); b = flat(c)
    pile(c, s, 4000, lambda x, i: x.attach(b, 0, 0)); s.commit(); c.sync(); w.still(); w.notes.append(refused(c))
    p = storm(c, batch(c, s.commit) * 8000, 6); waits(w, o, 5, 300); reap(p)


def pointer_locks_4000(w):
    """Rust: 0.6 ms in the median."""
    c, o = w.client('h'), w.client('o'); s = c.window('h'); ptr = c.bind('wl_seat').get_pointer(); hold = c.bind('zwp_pointer_constraints_v1')
    def f():
        for i in range(4000): hold.lock_pointer(c.compositor.create_surface(), ptr, None, 2)
        hold.lock_pointer(s, ptr, None, 2)
    pour(c, batch(c, f)); c.sync(); w.notes.append(refused(c))
    p = storm(c, batch(c, s.commit) * 8000, 6); waits(w, o, 5, 5); reap(p)


def region_of_20000(w):
    c, o = w.client('h'), w.client('o'); s = c.window('h'); r = c.compositor.create_region()
    pour(c, batch(c, lambda: [r.add(i * 2, i * 2, 1, 1) for i in range(20000)])); c.sync(); w.notes.append(refused(c))
    if c.gone: waits(w, o, 1); return
    p = storm(c, batch(c, lambda: s.set_input_region(r)) * 8000, 6); waits(w, o, 5); reap(p)


def cut_finely(w):
    """A window whose region has 8000 steps, as many as a client may have it have."""
    c, o = w.client('h'), w.client('o'); s = c.window('h'); r = c.compositor.create_region()
    pour(c, batch(c, lambda: [r.add(i % 640 * 2, i // 640 * 2, 1, 1) for i in range(8000)])); c.sync(); w.notes.append(refused(c))
    return c, o, s, r


def regions_set(w):
    """Each time all its steps were copied: others waited 368 ms at worst, and with commits 473."""
    c, o, s, r = cut_finely(w); p = storm(c, batch(c, lambda: s.set_input_region(r)) * 20000, 6); waits(w, o, 5, 10, 50); reap(p)


def regions_set_with_commits(w):
    c, o, s, r = cut_finely(w); p = storm(c, batch(c, lambda: (s.set_input_region(r), s.commit())) * 10000, 6); waits(w, o, 5, 10, 50); reap(p)


def regions_said_to_be_solid(w):
    c, o, s, r = cut_finely(w); p = storm(c, batch(c, lambda: (s.set_opaque_region(r), s.commit())) * 10000, 6); waits(w, o, 5, 10, 50); reap(p)


def regions_changed_and_set(w):
    c, o, s, r = cut_finely(w); p = storm(c, batch(c, lambda: (r.add(5000, 5000, 1, 1), s.set_input_region(r), s.commit())) * 8000, 6); waits(w, o, 5, 10, 50); reap(p)


def pointer_over_a_fine_region(w):
    """Beside the same over a plain window, by turns: a busy machine makes others wait for either."""
    c, o, s, r = cut_finely(w)
    h = w.client('hand'); v = h.bind('zwlr_virtual_pointer_manager_v1').create_virtual_pointer(h.bind('wl_seat')); h.sync(); n = [0]
    def move(): n[0] += 1; v.motion_absolute(n[0], 200 + n[0] % 700, 300 + n[0] % 300, 1280, 800); v.frame()
    p = storm(h, b''.join(batch(h, move) for _ in range(6000)), 9); plain, fine = [], []
    for region, all in ((None, plain), (r, fine)) * 4: s.set_input_region(region); s.commit(); c.sync(); all += waited(w, o, 1)
    reap(p); plain.sort(); fine.sort()
    if not plain or not fine: return
    at = lambda all, part: all[int(len(all) * part)]
    for name, part in ('the median', .5), ('nine of ten', .9):
        if at(fine, part) > at(plain, part) * 3 + 4: w.faults.append(Slow(f'others wait {at(fine, part):.1f} ms in {name}, and {at(plain, part):.1f} over a plain window'))
    w.notes.append(f'others wait {at(fine, .5):.1f} ms, {fine[-1]:.0f} at worst, and {at(plain, .5):.1f} and {plain[-1]:.0f} over a plain window')
pointer_over_a_fine_region.config = '[virtual_input]\nenabled = true\n'


def titles(w):
    """120 windows change their titles without end; a bar that always reads must stay."""
    c, o = w.client('h'), w.client('o'); wins = []; c.window('first')
    def f():
        for i in range(120):
            t = c.shell.get_xdg_surface(c.compositor.create_surface()).get_toplevel(); t.set_app_id('a' * 512); wins.append(t)
    pour(c, batch(c, f)); c.sync(); w.still()
    bar = w.client('bar'); bar.bind('zwlr_foreign_toplevel_manager_v1'); bar.bind('ext_foreign_toplevel_list_v1'); bar.sync()
    p = storm(c, batch(c, lambda: [t.set_title('b' * 511 + z) for z in 'xy' for t in wins]), 5); start = time.time(); got = 0
    while time.time() < start + 4.5:
        if not select.select([bar.sock], [], [], .2)[0]: continue
        try: d = bar.sock.recv(1 << 20)
        except OSError: d = b''
        if not d: w.faults.append(f'a bar that reads all the time was cut off after {time.time() - start:.2f} s'); break
        got += len(d)
    w.notes.append(f'the bar read {got >> 10} KB'); waits(w, o, .3); reap(p)


# Files and pools.

def on_huge_pages(size):
    """A file on them that is as long as `size`. The kernel gives up only a whole one of them, never a part."""
    fd = -1
    try:
        fd = os.memfd_create('h', 4); os.ftruncate(fd, size)
        # They are set aside when the file is mapped, not before.
        mmap.mmap(fd, size).close(); return fd
    except OSError as e:
        if fd >= 0: os.close(fd)
        raise NotRun(f'no huge pages here ({e}); sudo sysctl vm.nr_hugepages=8 gives some')


def huge_page_pool(w):
    """Its file is shorter than the pool from the start."""
    fd = on_huge_pages(2 << 20); c, o = w.client('h'), w.client('o'); s = c.window('h')
    b = c.shm.create_pool(fd, 4 << 20).create_buffer(0, 1000, 1000, 4000, 1); c.sync(); x = c.compositor.create_surface(); c.bind('wl_subcompositor').get_subsurface(x, s).set_desync()
    x.attach(b, 0, 0); x.damage(0, 0, 1000, 1000); x.commit(); s.commit(); c.sync(); w.still(); w.notes.append(refused(c)); waits(w, o, .3)


def huge_page_pool_cut(w):
    """Its file is cut after the first picture, and the next pool gets its place."""
    o = w.client('o')
    for k in range(4):
        fd = on_huge_pages(4 << 20); c = w.client('h'); s = c.window('h'); b = c.shm.create_pool(fd, (4 << 20) - 70000).create_buffer(0, 1000, 1000, 4000, 1)
        s.attach(b, 0, 0); s.damage(0, 0, 1000, 1000); s.commit(); c.sync(); w.still()
        if c.gone: w.faults.append(f'a whole pool is not taken: {refused(c)}')
        w.ask(type='screenshot', cursor=True)
        os.ftruncate(fd, (0, 2 << 20)[k % 2]); os.close(fd); s.attach(b, 0, 0); s.damage(0, 0, 1000, 1000); s.commit(); c.sync(); w.still()
        if w.proc.poll() is not None: return
        w.notes.append(refused(c)); c.sock.close(); w.still()
    waits(w, o, .3)


def pool_shrinks_while_read(w):
    o = w.client('o'); cut = 0; size = 1280 * 800 * 4
    for k in range(20):
        h = w.client('x'); s = h.window('x'); fd = os.memfd_create('h'); os.ftruncate(fd, size); b = h.shm.create_pool(fd, size).create_buffer(0, 1280, 800, 5120, k % 2); h.sync()
        def cutting():
            end = time.time() + .3
            while time.time() < end: os.ftruncate(fd, 0 if k % 3 else 100000); os.ftruncate(fd, size)
        p = apart(cutting); blob = batch(h, lambda: (s.attach(b, 0, 0), s.damage(0, 0, 1280, 800), s.commit()))
        try:
            for i in range(60): h.sock.sendall(blob); time.sleep(.005)
        except OSError: pass
        reap(p); h.sync(); cut += h.gone; os.close(fd); h.sock.close()
        if w.proc.poll() is not None: return
    w.notes.append(f'cut off {cut} of 20'); waits(w, o, .3)


def descriptors_nobody_takes(w):
    o = w.client('o'); o.sync(); had = at_rest(w); c = w.client('h'); fd = os.open('/dev/null', os.O_RDONLY); n = 0; c.sock.settimeout(1); msg = batch(c, lambda: c.display.sync()); end = time.time() + 5
    try:
        while time.time() < end:
            socket.send_fds(c.sock, [msg], [fd] * 250); n += 250
            while select.select([c.sock], [], [], 0)[0]:
                if not c.sock.recv(1 << 16): break
    except OSError: pass
    os.close(fd); most = open_files(w).total(); w.notes.append(f'{n} sent, {most} files at most')
    # As many as one client may leave lying there, and one message more.
    if most > had.total() + 1024 + 253: w.faults.append(f'it holds {most} files')
    waits(w, o, .5); c.sock.close(); as_before(w, had)


# Comings and goings.

def selections(w):
    """The clipboard is set again and again, with as many types as may be named."""
    c, o = w.client('h'), w.client('o'); name = next(n for n in ('ext_data_control_manager_v1', 'zwlr_data_control_manager_v1') if n in c.globals)
    v = w.client('v'); v.bind('wl_data_device_manager').get_data_device(v.bind('wl_seat')); v.window('v'); v.sync(); w.still(); v.sync()
    for types, size in ((1000, 60), (120, 500), (60, 60)):
        c = w.client('h'); m = c.bind(name); d = m.get_data_device(c.bind('wl_seat')); c.sync()
        def one(): x = m.create_data_source(); [x.offer('t/%04d' % i + 'x' * (size - 6)) for i in range(types)]; d.set_selection(x)
        end = time.time() + 2; k = 0
        while time.time() < end and not c.gone and k < 200: pour(c, batch(c, one)); k += 1
        c.sync()
        while v.hear(.05): pass
        if v.gone: w.faults.append(f'the program with the keyboard was cut off by {types} types'); break
    waits(w, o, 1)


def connections_6000(w):
    """Held open without a word; fewer where this script may not have as many."""
    import resource
    resource.setrlimit(resource.RLIMIT_NOFILE, (resource.getrlimit(resource.RLIMIT_NOFILE)[1],) * 2)
    o = w.client('o'); early = w.client('early'); early.window('early'); early.sync(); w.ask(type='version'); held = []
    # All that a client has it open is open now, so one file more at the end is one that stays.
    had = at_rest(w)
    for i in range(min(6000, resource.getrlimit(resource.RLIMIT_NOFILE)[0] - 100)):
        s = socket.socket(socket.AF_UNIX); s.setblocking(False)
        try: s.connect(w.dir + '/wayland-1'); held.append(s)
        except OSError: s.close(); time.sleep(.001)
    w.notes.append(f'{len(held)} came'); waits(w, o, 1); w.ask(type='version')
    for s in held: s.close()
    as_before(w, had)
    late = w.client('late'); late.window('late'); late.sync()
    if late.gone: w.faults.append('a program that comes after they left is refused')


def programs_come_and_go(w):
    o = w.client('o')
    def coming():
        end = time.time() + 5; n = 0
        while time.time() < end: x = w.client('f%d' % n); x.window('f'); x.sock.close(); n += 1
    p = apart(coming); waits(w, o, 5); reap(p); time.sleep(.5); w.still()
    left = len(w.ask(type='windows')['windows'])
    if left: w.faults.append(f'{left} windows of theirs are left')


if __name__ == '__main__': run(cases(globals()), sys.argv[1])
