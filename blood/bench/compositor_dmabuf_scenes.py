"""Scenes for compositor-talk.py: buffers that lie in dma-bufs, right, wrong
and hostile. They are made with /dev/udmabuf, which needs no GPU."""
import fcntl, mmap, os, socket, struct, time

XR, AR, AB, NV, R5 = (struct.unpack('=I', n)[0] for n in (b'XR24', b'AR24', b'AB24', b'NV12', b'RG16'))
QUIET = '[animation]\nenabled = false\n'


def dmabuf(data, size=None):
    """A real dma-buf that holds data, and the memory it lies in."""
    size = -(-(size or len(data)) // 4096) * 4096
    mem = os.memfd_create('udmabuf', os.MFD_ALLOW_SEALING)
    os.ftruncate(mem, size); fcntl.fcntl(mem, 1033, 2)
    m = mmap.mmap(mem, size); m[:len(data)] = data
    dev = os.open('/dev/udmabuf', os.O_RDWR)
    fd = fcntl.ioctl(dev, 0x40187542, bytearray(struct.pack('=IIQQ', mem, 0, 0, size))); os.close(dev); os.close(mem)
    return fd, m


def picture(w, h, stride, at=0, alpha=255):
    """Every pixel another, so that a wrong row or column shows."""
    rows = bytearray(at + stride * h)
    for y in range(h):
        for x in range(w):
            o = at + y * stride + x * 4
            if o + 4 <= len(rows): rows[o:o + 4] = bytes(((x * 5) * alpha // 255 & 255, (y * 3 & 255) * alpha // 255, (x + y) % 200 * alpha // 255, alpha))
    return bytes(rows)


def _client(w, name='a', version=None):
    c = w.client(name); c.dma = c.bind('zwp_linux_dmabuf_v1', version)
    return c


def _params(c, *planes, modifier=0):
    p = c.dma.create_params()
    for i, (fd, at, stride) in enumerate(planes): p.add(fd, i, at, stride, modifier >> 32, modifier & 0xffffffff)
    return p


def _window(c, w, h):
    """A window without content yet."""
    for need, attr in (('wl_compositor', 'compositor'), ('xdg_wm_base', 'shell')):
        if not hasattr(c, attr): setattr(c, attr, c.bind(need))
    s = c.compositor.create_surface(); x = c.shell.get_xdg_surface(s); t = x.get_toplevel(); s.xdg, s.top = x, t
    s.commit(); c.sync(); c.world.still(); c.sync()
    x.ack_configure(c.value(x.label, 'configure'))
    return s


def _show(s, b): s.attach(b, 0, 0); s.damage_buffer(0, 0, 9999, 9999); s.commit()


def offers(w):
    for v in range(1, 7):
        c = _client(w, f'v{v}', v); w.look(f'version {v}')
        if v < 4: continue
        f = c.dma.get_default_feedback(); s = c.bind('wl_compositor').create_surface(); g = c.dma.get_surface_feedback(s); c.sync()
        # The table itself: the same one for both, sealed, and what is in it.
        for label in (f.label, g.label):
            fd, size = c.last[label, 'format_table']
            w.note('table', mmap.mmap(fd, size, mmap.MAP_PRIVATE, mmap.PROT_READ)[:].hex()); w.note('size', os.fstat(fd).st_size)
            try: os.pwrite(fd, b'x', 0); w.note('written', 'yes')
            except OSError as e: w.note('written', e.errno)
        w.look(f'feedback {v}'); s.destroy(); f.destroy(); g.destroy(); w.look('without'); c.dma.destroy(); w.look('and gone')


def made(w):
    w.known('wl_shm1.format', 'Rust tells them in no order')
    c = _client(w); w.fresh()
    fd, _ = dmabuf(picture(300, 200, 1200))
    p = _params(c, (fd, 0, 1200)); p.create(300, 200, XR, 0); w.look('later')
    q = _params(c, (fd, 0, 1200)); b = q.create_immed(300, 200, AR, 0); w.look('at once'); q.destroy(); p.destroy(); w.look('params gone')
    s = _window(c, 300, 200); _show(s, b); w.fresh(); w.shot('shown')
    _show(s, c.buffer(300, 200, 0xff112233)); w.look('replaced'); w.shot('replaced')
    _show(s, b); b.destroy(); w.look('gone while it shows'); w.shot('gone')
    t = c.window('b'); _show(t, b := _params(c, (fd, 0, 1200)).create_immed(300, 200, XR, 0)); w.fresh(); s.top.destroy(); s.xdg.destroy(); s.destroy(); w.look('its window is gone')
made.config = QUIET


def shapes(w):
    """Strides, offsets, sizes, alpha, scales, turns and crops, as pictures."""
    c = _client(w); c.view = c.bind('wp_viewporter')
    for name, width, height, stride, at, code, alpha in (('tight', 300, 200, 1200, 0, XR, 255), ('padded', 301, 199, 1280, 0, XR, 255), ('later page', 200, 100, 1024, 4096, XR, 255), ('see-through', 300, 200, 1216, 0, AR, 128), ('one pixel', 1, 1, 4, 0, XR, 255), ('as wide as all', 1280, 800, 5120, 0, XR, 255), ('claims alpha', 300, 200, 1200, 0, XR, 128)):
        fd, m = dmabuf(picture(width, height, stride, at, alpha)); b = _params(c, (fd, at, stride)).create_immed(width, height, code, 0)
        s = _window(c, width, height); _show(s, b); w.fresh(); w.shot(name)
        if name == 'padded':
            for t in range(1, 8): s.set_buffer_transform(t); _show(s, b); w.fresh(); w.shot(f'turned {t}')
            s.set_buffer_transform(0)
        if name in ('tight', 'see-through'):
            s.set_buffer_scale(2); _show(s, b); w.fresh(); w.shot('half as large'); s.set_buffer_scale(1)
            v = c.view.get_viewport(s); v.set_source(10, 20, 100, 90); v.set_destination(417, 333); _show(s, b); w.fresh(); w.shot('a part, stretched')
            v.destroy(); _show(s, b); w.fresh(); w.shot('whole again')
            # Drawn in again, with only a part said to be new.
            for y in range(30, 70):
                for x in range(20, 70): o = at + y * stride + x * 4; m[o:o + 3] = bytes(max(0, alpha - z) for z in m[o:o + 3])
            s.attach(b, 0, 0); s.damage_buffer(20, 30, 50, 40); s.commit(); w.fresh(); w.shot('a part is new')
        s.top.destroy(); s.xdg.destroy(); s.destroy(); b.destroy(); w.fresh(); os.close(fd)
shapes.config = QUIET


def _refusals(w, cases):
    for name, make in cases:
        for later in (True, False):
            c = _client(w); w.fresh()
            try: make(c, (lambda p, *a: p.create(*a)) if later else (lambda p, *a: p.create_immed(*a)))
            except OSError as e: c.log.append(f'{e}')
            w.look(f'{name}{", later" if later else ""}'); c.sock.close(); w.clients.remove(c); time.sleep(.03)


def refused(w):
    big, _ = dmabuf(b'', 65536)
    def one(width, height, code, stride, at=0, flags=0, modifier=0): return lambda c, end: end(_params(c, (big, at, stride), modifier=modifier), width, height, code, flags)
    def spent(c, end): p = _params(c, (big, 0, 400)); p.create(10, 10, XR, 0); end(p, 10, 10, XR, 0)
    def late(c, end): p = _params(c, (big, 0, 400)); end(p, 10, 10, XR, 0); p.add(big, 1, 0, 400, 0, 0)
    def planes(*which): 
        def make(c, end):
            p = c.dma.create_params()
            for i, mod in which: p.add(big, i, 0, 400, 0, mod)
            end(p, 10, 10, XR, 0)
        return make
    def device(n): return lambda c, end: c.dma.create_params().set_sampling_device(b'x' * n)
    _refusals(w, [
        ('good', one(100, 100, XR, 400)), ('no such format', one(100, 100, 0x12345678, 400)), ('a format not offered', one(100, 100, AB, 400)), ('another', one(100, 100, NV, 400)),
        ('no width', one(0, 100, XR, 400)), ('no height', one(100, 0, XR, 400)), ('less than none', one(-5, 100, XR, 400)), ('and high', one(100, -5, XR, 400)),
        ('spent', spent), ('late', late), ('none', planes()), ('not the first', planes((1, 0))), ('a gap', planes((0, 0), (2, 0))), ('twice', planes((0, 0), (0, 0))), ('too many', planes((4, 0))), ('of two layouts', planes((0, 0), (1, 7))), ('one too many', planes((0, 0), (1, 0))),
        ('starts beyond', one(1, 1, XR, 4, 65540)), ('stride beyond', one(1, 1, XR, 65540)), ('too high', one(100, 200, XR, 400)), ('to the last byte', one(16, 1024, XR, 64)), ('and one row more', one(16, 1025, XR, 64)),
        ('goes round', one(100, 100, XR, 0xffffffff)), ('goes round by its start', one(1, 1, XR, 16, 0xfffffff8)), ('high as can be', one(1, 0x7fffffff, XR, 4)),
        ('another layout', one(100, 100, XR, 400, modifier=1)), ('the driver knows', one(100, 100, XR, 400, modifier=0x00ffffffffffffff)), ('a crooked stride', one(100, 100, XR, 402)),
        ('interlaced', one(100, 100, XR, 400, flags=2)), ('all flags', one(100, 100, XR, 400, flags=0xfffffffe)),
        ('no device', device(0)), ('half a device', device(4)), ('a device', device(8)), ('too much device', device(16)),
    ])


def _sorts():
    yield 'memory', os.memfd_create('x')
    fd = os.memfd_create('x'); os.ftruncate(fd, 65536); yield 'memory of some size', fd
    r, wr = os.pipe(); yield 'the end of a pipe', r
    yield 'its other end', wr
    a, b = socket.socketpair(); yield 'a socket', os.dup(a.fileno())
    yield 'null', os.open('/dev/null', os.O_RDWR)
    yield 'zero', os.open('/dev/zero', os.O_RDWR)
    yield 'a folder', os.open('/tmp', os.O_RDONLY)
    f = os.open('/tmp', os.O_TMPFILE | os.O_RDWR); os.ftruncate(f, 65536); yield 'a file', f
    yield 'the render node', os.open('/dev/dri/renderD128', os.O_RDWR)
    yield 'an event', os.eventfd(0)


def strange(w):
    """What is no dma-buf at all."""
    for name, fd in _sorts():
        # Rust measures these as empty files and calls that out of bounds, which
        # ends the client. Here it is a failure to import, as for a socket.
        if name in ('null', 'zero', 'the render node', 'an event') and not os.environ.get('ALL'): os.close(fd); continue
        _refusals(w, [(name, lambda c, end, fd=fd: end(_params(c, (fd, 0, 400)), 100, 100, XR, 0))])
        os.close(fd)


def hoards(w):
    fd, _ = dmabuf(b'', 4096)
    c = _client(w); w.fresh()
    ps = [_params(c, *[(fd, 0, 4)] * 4) for _ in range(8)]; w.look('32 planes'); ps[0].destroy(); _params(c, *[(fd, 0, 4)] * 4); w.look('still'); _params(c, (fd, 0, 4)); w.look('one more')
    c = _client(w, 'b'); w.fresh()
    for i in range(511):
        p = _params(c, (fd, 0, 16)); p.create_immed(4, 4, XR, 0); p.destroy()
        if i % 20 == 0: c.sync()
    w.look('many buffers')
    p = _params(c, (fd, 0, 16)); p.create_immed(4, 4, XR, 0); w.look('one more'); p = _params(c, (fd, 0, 16)); p.create(4, 4, XR, 0); w.look('and one, later')
    p = _params(c, (fd, 0, 16)); p.create_immed(4, 4, XR, 0); w.look('and at once')


def captured(w):
    """Nobody's picture goes into a dma-buf."""
    c = _client(w); fd, _ = dmabuf(b'', 1280 * 800 * 4); b = _params(c, (fd, 0, 5120)).create_immed(1280, 800, XR, 0)
    out = c.registry.bind(c.outputs[0], 'wl_output', 4); src = c.bind('ext_output_image_capture_source_manager_v1').create_source(out)
    s = c.bind('ext_image_copy_capture_manager_v1').create_session(src, 0); w.look('a session')
    f = s.create_frame(); f.attach_buffer(b); f.damage_buffer(0, 0, 1280, 800); f.capture(); w.look('into a dma-buf')


def icon(w):
    c = _client(w); fd, _ = dmabuf(b'', 65536); b = _params(c, (fd, 0, 256)).create_immed(64, 64, AR, 0); w.fresh()
    c.bind('xdg_toplevel_icon_manager_v1').create_icon().add_buffer(b, 1); w.look('an icon')


def pointer(w):
    c = _client(w); c.seat = c.bind('wl_seat'); c.ptr = c.seat.get_pointer(); s = c.window('a'); w.move(200, 200); w.fresh()
    fd, _ = dmabuf(picture(32, 32, 128, 0, 200)); b = _params(c, (fd, 0, 128)).create_immed(32, 32, AR, 0)
    k = c.compositor.create_surface(); _show(k, b); c.ptr.set_cursor(c.value('wl_pointer', 'enter'), k, 3, 4); w.look('a pointer'); w.shot('with it', cursor=True)
pointer.config = QUIET


def parts(w):
    """A dma-buf in a part of a window that waits for the rest."""
    c = _client(w); s = c.window('a'); t = c.compositor.create_surface(); sub = c.bind('wl_subcompositor').get_subsurface(t, s); sub.set_position(20, 30); w.fresh()
    fd, _ = dmabuf(picture(64, 48, 256)); b = _params(c, (fd, 0, 256)).create_immed(64, 48, XR, 0)
    _show(t, b); w.look('held back'); w.shot('not yet'); s.commit(); w.look('let go'); w.shot('there')
    sub.set_desync(); _show(t, c.buffer(64, 48, 0xff00ff00)); w.look('another'); w.shot('another')
parts.config = QUIET


def upside_down(w):
    w.known('^it is upside down: False', 'Rust shows it as if it were not')
    w.known('^it is upside down: True', 'here it is')
    c = _client(w); data = picture(300, 200, 1200); turned = b''.join(data[y * 1200:y * 1200 + 1200] for y in range(199, -1, -1))
    s = _window(c, 300, 200); _show(s, _params(c, (dmabuf(turned)[0], 0, 1200)).create_immed(300, 200, XR, 0)); w.fresh(); before = w.pixels()
    _show(s, _params(c, (dmabuf(data)[0], 0, 1200)).create_immed(300, 200, XR, 1)); w.look('upside down'); w.note('it is upside down', w.pixels() == before)
upside_down.config = QUIET


def kinds(w):
    """Every format that a GPU samples and Rust offers too, with the same bytes."""
    c = _client(w); f = c.dma.get_default_feedback(); c.sync()
    fd, size = c.last[f.label, 'format_table']; table = mmap.mmap(fd, size, mmap.MAP_PRIVATE, mmap.PROT_READ)[:]
    codes = {struct.unpack_from('=I', table, i)[0] for i in range(0, size, 16)} & {struct.unpack('=I', n)[0] for n in (
        b'XR24', b'AR24', b'XB24', b'AB24', b'RX24', b'RA24', b'BX24', b'BA24', b'XR30', b'AR30', b'XB30', b'AB30', b'RG16', b'AR15', b'XR15', b'AR12', b'R8  ', b'GR88', b'RG88', b'NV12', b'NV21', b'YU12', b'YV12', b'YUYV', b'UYVY', b'P010')}
    # Smooth, for where colors lie between samples is each driver's own; the
    # planes far enough apart that one taken for another shows.
    data = bytes((60, 90, 170, 200)[y // 100] + (x // 16 + y // 8) % 24 for y in range(400) for x in range(1024)); fd, _ = dmabuf(data)
    for code in sorted(codes):
        name = struct.pack('=I', code).decode(); p = c.dma.create_params(); p.add(fd, 0, 0, 1024, 0, 0)
        if name in ('NV12', 'NV21', 'P010'): p.add(fd, 1, 102400, 1024, 0, 0)
        if name in ('YU12', 'YV12'): p.add(fd, 1, 102400, 512, 0, 0); p.add(fd, 2, 204800, 512, 0, 0)
        p.create(100, 80, code, 0); c.sync()
        if (p.label, 'created') not in c.last: w.note(name, 'refused'); continue
        s = _window(c, 100, 80); _show(s, c.last[p.label, 'created'][0]); w.fresh(); w.shot(name); s.top.destroy(); s.xdg.destroy(); s.destroy(); w.fresh()
kinds.config = QUIET
