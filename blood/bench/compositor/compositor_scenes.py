"""The scenes for compositor-talk.py. Each gets a World and writes down what its
clients hear with w.look()."""
import json, os, time


def _pipe(): return os.pipe()


def _read(w, r, *clients):
    """What came through a pipe, letting its writers write first."""
    import select
    out = b''
    for _ in range(200):
        for c in clients: _serve(c)
        if select.select([r], [], [], 0.01)[0]:
            x = os.read(r, 65536)
            if not x: break
            out += x
    else: out += b' (never ended)'
    os.close(r)
    return out


def _serve(c):
    """Answers what a client's sources are asked for."""
    while c.hear(0): pass
    for thing, name, values in c.got:
        if name == 'send' and values[1] is not None:
            os.write(values[1], f'{c.name} gives {values[0]}'.encode()); os.close(values[1])
    c.got.clear()


def _paste(w, to, offer, mime, *sources):
    r, wr = _pipe()
    offer.receive(mime, wr); os.close(wr)
    to.sync()
    w.note(f'{to.name} pastes {mime}', _read(w, r, *sources))


def _two(w):
    a, b = w.client('a'), w.client('b')
    for c in (a, b):
        c.seat = c.bind('wl_seat'); c.kb = c.seat.get_keyboard(); c.ptr = c.seat.get_pointer()
        c.data = c.bind('wl_data_device_manager'); c.device = c.data.get_data_device(c.seat)
        c.primary = c.bind('zwp_primary_selection_device_manager_v1'); c.second = c.primary.get_device(c.seat)
    a.window('a'); b.window('b')
    w.fresh()
    return a, b


def _source(c, *types, actions=None):
    s = c.data.create_data_source()
    for t in types: s.offer(t)
    if actions is not None: s.set_actions(actions)
    return s


def clipboard(w):
    a, b = _two(w)
    w.known(r'a: wl_data_source2.cancelled', 'Rust also cancels a source that was just destroyed')
    w.look('two windows')
    s = _source(b, 'text/plain', 'text/html')
    b.device.set_selection(s, 1)
    w.look('b copied')
    a.device.set_selection(_source(a, 'x'), 1)
    w.look('a may not')
    w.act('focus-column', 'left')
    w.look('a has the keyboard')
    offer = a.value('wl_data_device', 'selection')
    _paste(w, a, offer, 'text/plain', b)
    _paste(w, a, offer, 'text/html', b)
    _paste(w, a, offer, 'image/png', b)
    w.look('pasted')
    b.device.set_selection(None, 1)
    s2 = _source(a, 'a/b'); a.device.set_selection(s2, 1)
    w.look('a copied')
    a.device.set_selection(s2, 1)
    w.look('again')
    s2.destroy()
    w.look('and is gone')
    _paste(w, a, offer, 'text/plain', b)
    a.device.set_selection(None, 1)
    w.look('nothing')


def primary(w):
    a, b = _two(w)
    s = b.primary.create_source(); s.offer('text/plain'); b.second.set_selection(s, 1)
    w.look('b selected')
    w.act('focus-column', 'left')
    w.look('a has the keyboard')
    _paste(w, a, a.value('zwp_primary_selection_device_v1', 'selection'), 'text/plain', b)
    b.sock.close(); b.gone = True
    w.look('b is gone')


def _manager(w, name, iface, version=None):
    m = w.client(name); m.seat = m.bind('wl_seat'); m.manager = m.bind(iface, version)
    m.control = m.manager.get_data_device(m.seat)
    return m


def managers(w):
    a, b = _two(w)
    s = _source(b, 'text/plain'); b.device.set_selection(s, 1)
    old, new, first = _manager(w, 'old', 'zwlr_data_control_manager_v1'), _manager(w, 'new', 'ext_data_control_manager_v1'), _manager(w, 'first', 'zwlr_data_control_manager_v1', 1)
    w.look('managers come')
    p = b.primary.create_source(); p.offer('t'); b.second.set_selection(p, 1)
    w.look('b selected')
    _paste(w, new, new.value('ext_data_control_device_v1', 'selection'), 'text/plain', b)
    m = new.manager.create_data_source(); m.offer('text/plain'); new.control.set_selection(m)
    w.look('the manager copies')
    _paste(w, b, b.value('wl_data_device', 'selection'), 'text/plain', new)
    m = old.manager.create_data_source(); m.offer('u'); old.control.set_primary_selection(m)
    w.look('and selects')
    new.sock.close(); new.gone = True
    w.look('one goes')
    old.control.set_selection(m)
    w.look('used twice')


def late_device(w):
    a = w.client('a'); a.seat = a.bind('wl_seat'); a.window('a'); w.fresh()
    a.data = a.bind('wl_data_device_manager'); d = a.data.get_data_device(a.seat)
    w.look('nothing to tell')


def dragging(w):
    a, b = _two(w)
    w.known(r'wl_data_source1.target', 'Rust never tells the source which type is wanted (wl_data_source.target)')
    s = _source(b, 'text/plain', actions=3)
    w.move(900, 300); w.button(True)
    w.look('pressed')
    surface = b.things[b.value('wl_pointer', 'enter', 1).id]
    b.device.start_drag(s, surface, b.compositor.create_surface(), b.value('wl_pointer', 'button'))
    w.look('picked up')
    w.move(910, 300)
    w.look('over itself')
    w.move(300, 300)
    w.look('over a')
    offer = a.value('wl_data_device', 'data_offer')
    offer.accept(1, 'text/plain'); offer.set_actions(3, 1)
    w.look('a would take it')
    offer.set_actions(3, 2); w.move(310, 310)
    w.look('or move it')
    s.set_actions(1); w.move(320, 310)
    w.look('b only copies')
    offer.set_actions(3, 2)
    w.look('then so')
    w.button(False)
    w.look('dropped')
    _paste(w, a, offer, 'text/plain', b)
    offer.finish(); offer.destroy()
    w.look('done')


def drag_refused(w):
    a, b = _two(w)
    w.move(900, 300); w.button(True)
    w.look('pressed')
    surface, serial = b.value('wl_pointer', 'enter', 1), b.value('wl_pointer', 'button')
    a.device.start_drag(_source(a, 'x'), surface and a.compositor.create_surface(), None, serial)
    b.device.start_drag(_source(b, 'x'), surface, None, serial + 1000)
    w.look('neither may')
    s = _source(b, 'text/plain', actions=1)
    b.device.start_drag(s, surface, None, serial)
    w.move(300, 300)
    w.look('over a')
    w.move(5, 5)
    w.look('over nothing')
    w.move(300, 300); w.button(False)
    w.look('dropped without a word')
    s.destroy()
    w.look('gone')


def drag_errors(w):
    a, b = _two(w)
    w.known(r'wl_data_source1.action.0', 'Rust says only with the next motion that nobody takes it')
    w.move(900, 300); w.button(True); b.sync()
    b.device.start_drag(_source(b, 'x', actions=1), b.value('wl_pointer', 'enter', 1), None, b.value('wl_pointer', 'button'))
    b.sync(); w.move(300, 300)
    w.look('over a')
    a.value('wl_data_device', 'data_offer').set_actions(3, 3)
    w.look('two wishes')
    w.move(310, 300); w.button(False)
    w.look('dropped on the gone')


def drag_from_a_dead_client(w):
    a, b = _two(w)
    w.known(r'wl_data_device1.(leave|selection)', 'Blood ends the drag before the clipboard, Rust after it')
    w.known(r'wl_pointer1.(enter|motion|frame)', 'the pointer is back when the button is up, in Rust when it moves next')
    w.move(900, 300); w.button(True); b.sync()
    b.device.start_drag(_source(b, 'x', actions=1), b.value('wl_pointer', 'enter', 1), None, b.value('wl_pointer', 'button'))
    b.sync(); w.move(300, 300)
    w.look('over a')
    b.sock.close(); b.gone = True
    w.still(); w.button(False); w.move(301, 300)
    w.look('b is gone')


SHAPES = 36


def _shapes(w, *sizes):
    a = w.client('a')
    a.window('a', 0xff808080)
    seat = a.bind('wl_seat'); ptr = seat.get_pointer()
    d = a.bind('wp_cursor_shape_manager_v1').get_pointer(ptr)
    a.sync()
    w.move(200.4, 300.6); a.sync()
    serial = a.value('wl_pointer', 'enter')
    w.shot('at first', True)
    for i in range(SHAPES + 2):
        d.set_shape(serial, i)
        a.sync()
        w.shot(f'shape {i}', True)
    return a, ptr, d, serial


def shapes(w):
    a, ptr, d, serial = _shapes(w)
    w.fresh()
    d.set_shape(serial + 1000, 5); a.sync()
    w.shot('with a wrong serial', True)
    d.set_shape(serial, 9); a.sync()
    w.move(3, 3); w.shot('off the window', True)
    w.move(200, 300); w.shot('and back', True)
    w.move(1279, 300); w.shot('at the edge', True)
    w.look('shapes')


def shapes_large(w): _shapes(w)
shapes_large.config = '[appearance]\ncursor_size = 40\ncursor_color = "#201008"\n[output]\nscale = 1.5\n'


def shapes_clear(w):
    w.known('^shape 6:', "the busy sign: where two parts of its mask meet exactly in a pixel's middle, by at most 4 in 255")
    _shapes(w)
shapes_clear.config = '[appearance]\ncursor_size = 7\ncursor_color = "#20f00880"\n[output]\nscale = 2\n'


def _theme():
    """A theme of three shapes at 16 and 32, with parents and a broken file."""
    import struct, tempfile
    d = tempfile.mkdtemp(prefix='blood-session-theme.', dir='/tmp')
    def put(path, *sizes):
        toc, images, at = b'', b'', 16 + 12 * len(sizes)
        for n in sizes:
            toc += struct.pack('=III', 0xfffd0002, n, at + len(images))
            px = b''.join(struct.pack('=I', 0xff000000 | (x * 7 % 256) << 16 | (y * 9 % 256) << 8 | n) if x + y < n else struct.pack('=I', 0x40102030) for y in range(n) for x in range(n))
            images += struct.pack('=9I', 36, 0xfffd0002, n, 1, n, n, 3, 2, 0) + px
        os.makedirs(os.path.dirname(f'{d}/{path}'), exist_ok=True)
        open(f'{d}/{path}', 'wb').write(struct.pack('=4sIII', b'Xcur', 16, 0x10000, len(sizes)) + toc + images)
    put('one/cursors/left_ptr', 16, 32); put('two/cursors/xterm', 32, 16); put('two/cursors/hand1', 16)
    open(f'{d}/one/index.theme', 'w').write('[Icon Theme]\nInherits = two;three\n')
    open(f'{d}/one/cursors/watch', 'w').write('Xcur')
    return d


def themed(w):
    _shapes(w)
    w.ask(type='action', action={'action': 'spawn', 'command': ['sh', '-c', f'echo "$XCURSOR_THEME $XCURSOR_SIZE" > {w.dir}/told']})
    import time
    time.sleep(0.5)
    w.note('told', open(w.dir + '/told').read().strip() if os.path.exists(w.dir + '/told') else 'nothing')
themed.env = {'XCURSOR_PATH': _theme(), 'XCURSOR_THEME': 'one'}


def idle(w):
    import time
    a = w.client('a')
    s = a.window('a')
    seat = a.bind('wl_seat'); n = a.bind('ext_idle_notifier_v1'); keep = a.bind('zwp_idle_inhibit_manager_v1')
    w.move(5, 5); a.sync(); w.fresh()
    short = n.get_idle_notification(150, seat); raw = n.get_input_idle_notification(150, seat); long = n.get_idle_notification(60000, seat)
    a.sync(); w.look('at once')
    time.sleep(0.3); w.look('a while later')
    w.move(6, 6); w.look('it moved')
    time.sleep(0.3); w.look('again')
    i = keep.create_inhibitor(s); w.look('held back')
    w.key('a'); w.look('a key')
    time.sleep(0.3); w.look('only the one that wants input')
    i.destroy(); w.look('let go')
    time.sleep(0.3); w.look('then')
    w.ask(type='scroll', dx=0, dy=1); w.look('the wheel')
    i = keep.create_inhibitor(s); s2 = a.compositor.create_surface(); keep.create_inhibitor(s2); i.destroy()
    time.sleep(0.3); w.look('an unseen surface holds it back too')
    s2.destroy(); time.sleep(0.3); w.look('until it is gone')
    short.destroy(); raw.destroy(); w.button(True); w.button(False); w.look('nobody listens')


def hiding(w):
    import time
    a = w.client('a'); a.window('a')
    w.move(300, 300)
    w.act('toggle-fullscreen'); w.still()
    w.shot('shown', True)
    time.sleep(0.5); w.shot('hidden', True)
    w.key('a'); w.shot('still', True)
    w.move(301, 300); w.shot('back', True)
    time.sleep(0.5); w.shot('hidden again', True)
    w.act('toggle-fullscreen'); w.still(); w.shot('no longer covered', True)
hiding.config = '[appearance]\ncursor_hide_after_ms = 300\n'


def _sheet(c, w, h, format=1, stride=None):
    """An empty buffer, and the file it is in."""
    fd = os.memfd_create('sheet'); stride = stride or w * 4
    os.ftruncate(fd, stride * h)
    pool = c.shm.create_pool(fd, stride * h)
    b = pool.create_buffer(0, w, h, stride, format); pool.destroy()
    return b, fd


def _hash(fd):
    import hashlib
    data = os.pread(fd, os.fstat(fd).st_size, 0)
    return f'{len(data)} bytes {hashlib.sha256(data).hexdigest()[:16]}'


def _shoot(w, c, session, b, wait=True):
    import time
    f = session.create_frame()
    if b: f.attach_buffer(b); f.damage_buffer(0, 0, 9999, 9999)
    f.capture()
    end = time.time() + 1
    c.sync()
    while wait and time.time() < end and not any(t is f and n in ('ready', 'failed') for t, n, _ in c.got): c.hear(0.02)
    return f


def _capturer(w):
    a = w.client('a'); a.win = a.window('a', 0xff336699)
    c = w.client('c'); c.shm = c.bind('wl_shm')
    c.out = c.bind('wl_output'); c.album = c.bind('ext_output_image_capture_source_manager_v1')
    c.camera = c.bind('ext_image_copy_capture_manager_v1'); c.source = c.album.create_source(c.out)
    w.move(200, 300); w.fresh()
    return a, c


def capture(w):
    a, c = _capturer(w)
    w.known(r'c: ext_image_copy_capture_frame_v111.failed', 'Rust also answers a frame that was just destroyed')
    w.known(r'c: ext_image_copy_capture_session_v13.stopped', 'and tells a session that was just destroyed that it is over')
    w.known(r'c: ext_image_copy_capture_frame_v1\d+.damage\(', 'Rust always says that all of it is new, Blood where it is')
    for paint in (0, 1):
        s = c.camera.create_session(c.source, paint)
        c.sync()
        size = c.value('ext_image_copy_capture_session_v1', 'buffer_size', slice(None))
        for format in (1, 0):
            for stride in (None, size[0] * 4 + 64):
                b, fd = _sheet(c, *size, format, stride)
                w.move(300 + format * 10, 300 if stride else 310); w.still()
                a.win.attach(a.buffer(400, 300, 0xff000000 + 7000 * format + (stride or 0)), 0, 0); a.win.damage(0, 0, 999, 999); a.win.commit(); a.sync(); w.still()
                f = _shoot(w, c, s, b)
                w.note(f'{paint} {format} {bool(stride)}', _hash(fd))
                f.destroy()
        w.look('session')
    b, fd = _sheet(c, 100, 100); _shoot(w, c, s, b)
    w.look('too small')
    _shoot(w, c, s, None)
    w.look('none at all')
    b, fd = _sheet(c, *size)
    f1 = _shoot(w, c, s, b, False); f2 = _shoot(w, c, s, b)
    w.look('two at once')
    f1.destroy(); f2.destroy()
    w.move(500, 500); s2 = c.camera.create_session(c.source, 0); f = _shoot(w, c, s2, b); f3 = _shoot(w, c, s2, b, False)
    import time
    time.sleep(0.1); w.look('nothing new')
    a.win.attach(a.buffer(400, 300, 0xff00ff00), 0, 0); a.win.damage(0, 0, 9, 9); a.win.commit(); a.sync(); time.sleep(0.1)
    w.look('something new')
    f4 = _shoot(w, c, s2, b, False); s2.destroy(); w.look('the session goes')
    s.create_frame().capture()
    for i in range(16): s.create_frame()
    w.look('too many frames')
capture.config = '[appearance]\nbackground_color = "#10203080"\n[output]\nscale = 1.25\n'


def capture_pointer(w):
    import time
    a, c = _capturer(w)
    seat = c.bind('wl_seat'); ptr = seat.get_pointer()
    own = c.camera.create_pointer_cursor_session(c.source, ptr)
    c.sync(); w.look('made')
    s = own.get_capture_session(); c.sync(); time.sleep(0.05); w.look('its session')
    def one(what):
        size = c.value('ext_image_copy_capture_session_v1', 'buffer_size', slice(None))
        b, fd = _sheet(c, *size, 0)
        f = _shoot(w, c, s, b)
        w.note(what, _hash(fd)); w.look(what)
        return f
    one('first')
    w.move(210, 300); time.sleep(0.05); w.look('moved')
    ap = a.bind('wl_seat').get_pointer(); d = a.bind('wp_cursor_shape_manager_v1').get_pointer(ap); a.sync()
    w.move(220, 300); a.sync(); time.sleep(0.05); w.look('over the window'); serial = a.value('wl_pointer', 'enter')
    for shape in (9, 13, 25):
        d.set_shape(serial, shape); a.sync(); one(f'shape {shape}')
    own_picture = a.compositor.create_surface()
    own_picture.attach(a.buffer(31, 20, 0x80402010), 0, 0); own_picture.commit()
    ap.set_cursor(serial, own_picture, 5, 6); a.sync()
    one('a new size'); one('drawn by a client')
    own_picture.attach(a.buffer(31, 20, 0x00ffffff, 1), 0, 0); own_picture.damage(0, 0, 31, 20); own_picture.commit(); a.sync(); one('and again')
    ap.set_cursor(serial, None, 0, 0); a.sync(); time.sleep(0.05); w.look('hidden'); one('nothing')
    b, fd = _sheet(c, 1, 1, 0); _shoot(w, c, s, b, False); time.sleep(0.1); w.look('too small')
    d.set_shape(serial, 9); a.sync(); time.sleep(0.05); one('back')
    own.destroy(); _shoot(w, c, s, b); w.look('over')
    own = c.camera.create_pointer_cursor_session(c.source, ptr); own.get_capture_session(); c.sync(); w.look('another'); own.get_capture_session(); w.look('twice')
capture_pointer.config = '[output]\nscale = 1.5\n'


def capture_many(w):
    a, c = _capturer(w)
    for i in range(33): c.camera.create_session(c.source, 0)
    w.look('33')
    ptr = c.bind('wl_seat').get_pointer()
    for i in range(31): c.camera.create_pointer_cursor_session(c.source, ptr)
    w.look('64')
    c.camera.create_session(c.source, 0)
    w.look('65')


def _typist(w):
    a = w.client('a'); a.seat = a.bind('wl_seat'); a.kb = a.seat.get_keyboard()
    a.input = a.bind('zwp_text_input_manager_v3').get_text_input(a.seat); a.win = a.window('a')
    m = w.client('m'); m.seat = m.bind('wl_seat'); m.manager = m.bind('zwp_input_method_manager_v2')
    w.fresh()
    m.method = m.manager.get_input_method(m.seat); m.sync()
    w.look('there is an input method')
    return a, m


def _type(a, on=True, text='hello', at=5, caret=(10, 20, 2, 16)):
    if on is not None: getattr(a.input, 'enable' if on else 'disable')()
    if text: a.input.set_surrounding_text(text, at, at)
    if caret: a.input.set_cursor_rectangle(*caret)
    a.input.commit(); a.sync()


def typing(w):
    a, m = _typist(w)
    a.input.set_content_type(0x201, 4); a.input.set_text_change_cause(1)
    _type(a); w.look('on')
    m.method.set_preedit_string('wor', 0, 3); m.method.commit(1); m.sync(); w.look('composing'); w.note('of commit', a.value('zwp_text_input_v3', 'done'))
    m.method.delete_surrounding_text(2, 1); m.method.commit_string('world'); m.method.commit(1); m.sync(); w.look('written')
    _type(a, None, 'hello world', 11, None); m.method.commit_string('!'); m.method.commit(1); m.sync(); w.look('an answer to what is no longer so'); w.note('of commit', a.value('zwp_text_input_v3', 'done'))
    _type(a, False); w.look('off')
    m.method.commit_string('late'); m.method.commit(3); m.sync(); w.look('nobody listens')
    _type(a, None); w.look('nothing without being on')
    second = a.bind('zwp_text_input_manager_v3').get_text_input(a.seat); a.sync(); a.log.clear()
    _type(a); second.enable(); second.commit(); a.sync(); w.look('one at a time')
    _type(a, False); second.enable(); second.commit(); a.sync(); w.look('the other')


def typing_keys(w):
    a, m = _typist(w)
    w.known(r'grab_v21.keymap', 'the keymap is a byte longer')
    w.known(r'a: wl_keyboard1.modifiers', 'the window hears of the modifiers when the grab ends')
    w.known(r'unavailable|a: zwp_text_input_v31.enter', 'Rust tells the first input method that it is not one, and the text input that it enters again')
    grab = m.method.grab_keyboard(); m.sync(); w.look('a grab')
    w.key('a'); w.key('shift+b'); w.look('keys')
    grab.release(); m.sync(); w.key('c'); w.look('let go')
    other = m.manager.get_input_method(m.seat); m.sync(); w.look('a second one')


def typing_popup(w):
    a, m = _typist(w)
    w.known(r'wl_shm1', 'formats come in any order')
    w.known(r'text_input_rectangle|^(on|moved): ', 'Rust puts the popup over the line it is for, and tells it a place that is not in its own coordinates')
    w.known(r'^off: ', 'Rust shows the popup while nobody types')
    m.compositor = m.bind('wl_compositor'); m.shm = m.bind('wl_shm')
    s = m.compositor.create_surface(); p = m.method.get_input_popup_surface(s)
    s.attach(m.buffer(120, 40, 0xffff0000), 0, 0); s.commit(); m.sync(); w.still(); w.shot('off')
    _type(a); w.look('on'); w.shot('on')
    _type(a, None, caret=(900, 300, 2, 16)); w.look('moved'); w.shot('moved')
    _type(a, False); w.look('off again'); w.shot('off again')
    t = a.bind('wl_compositor').create_surface()
    p.destroy(); m.method.get_input_popup_surface(s); m.sync(); w.look('a role again')


def _where(w):
    w.tell('outputs', type='outputs')
    w.tell('windows', 'id', 'title', 'output', 'workspace', 'rect', 'focused', 'visible', 'origin', type='windows')


def _bar(w):
    b = w.client('bar'); b.outs = [b.registry.bind(n, 'wl_output', 4) for n in b.outputs]
    b.list = b.bind('ext_workspace_manager_v1'); b.tops = b.bind('zwlr_foreign_toplevel_manager_v1')
    return b


def _known_many(w):
    w.known(r'xdg_(surface|toplevel)\d+.configure\(|zwlr_foreign_toplevel_handle_v1\d+.(state|done)', 'Rust tells some states twice, or tells one that another follows at once')
    w.known(r'wl_surface\d+.(enter|leave)', 'Rust says that surfaces without a picture are on an output')
    w.known(r'wl_shm1', 'formats come in any order')


def outputs(w):
    """Two outputs from the start, and windows that go from one to the other."""
    _known_many(w)
    a = w.client('a'); a.outs = [a.registry.bind(n, 'wl_output', 4) for n in a.outputs]
    a.xdg = a.bind('zxdg_output_manager_v1'); a.about = [a.xdg.get_xdg_output(o) for o in a.outs]
    w.look('two outputs')
    s = a.window('one'); t = a.window('two')
    w.look('two windows'); _where(w)
    b = _bar(w); w.look('a bar'); w.shot('at first')
    w.act('move-window-to-output-right'); w.look('moved right'); _where(w); w.shot('after')
    w.act('focus-output-left'); w.look('focus left'); _where(w)
    w.act('move-column-to-workspace', 'down'); w.look('down'); _where(w)
    w.act('focus-output', '2'); w.look('focus 2'); _where(w)
    w.act('focus-output-right'); w.act('move-window-to-output-index', '1'); w.act('move-window-to-output', '7'); w.look('others'); _where(w)
    t.top.set_fullscreen(a.outs[0]); w.look('fullscreen there'); _where(w)
    t.top.unset_fullscreen(); w.look('and back'); _where(w)
    w.move(1500, 300); w.look('the pointer on 2'); _where(w)
    for x in (1274, 1281):
        w.move(x, 5)
        for i in (1, 2): w.note(f'the pointer at the edge, {x}, {i}', _pixels(w.ask(type='screenshot', output=i)))
    w.move(1500, 300)
    w.button(True); w.button(False); w.look('click')
    w.known(r'toplevel_handle_v13', 'Rust tells of a window before it has a name')
    c = a.window('three'); w.look('a third'); _where(w)
outputs.flags = ('--outputs', '2')


def outputs_layers(w):
    """Bars and backgrounds on each of three outputs of different scales."""
    _known_many(w)
    w.known(r'wl_output\d.(mode|geometry\((0|1280|2134),|scale\((1|2)\)|done)', 'Rust tells all of every output again when the scale of one changes')
    a = w.client('a'); a.outs = [a.registry.bind(n, 'wl_output', 4) for n in a.outputs]
    a.layers = a.bind('zwlr_layer_shell_v1'); a.compositor = a.bind('wl_compositor'); a.sizes = a.bind('wp_fractional_scale_manager_v1')
    w.look('three'); w.tell('outputs', type='outputs')
    for i, o in enumerate([*a.outs, None]):
        s = a.compositor.create_surface(); a.sizes.get_fractional_scale(s); l = a.layers.get_layer_surface(s, o, 1, 'x'); l.set_anchor(13); l.set_size(0, 20 + i); l.set_exclusive_zone(20 + i); s.commit()
        w.look(f'layer {i}')
        l.ack_configure(a.value(l.label, 'configure')); s.attach(a.buffer(*a.last[l.label, 'configure'][1:3], 0xff000080 + i * 0x4000), 0, 0); s.commit()
        w.look(f'layer {i} shown')
    s = a.window('w'); w.look('window'); _where(w)
    w.act('move-window-to-output-index', '2'); w.look('on 2'); _where(w)
    for i in (1, 2, 3):
        r = w.ask(type='screenshot', output=i, cursor=False); w.note(f'picture {i}', _pixels(r))
    w.note('scale', w.ask(type='output_scale', output=2, scale=1.75)); w.look('scale'); _where(w)
    w.note('off', w.ask(type='output_power', output=2, powered=False)); w.look('off'); w.tell('outputs', type='outputs')
    w.note('on', w.ask(type='output_power', output=2, powered=True)); w.look('on'); w.tell('outputs', type='outputs')
outputs_layers.flags = ('--outputs', '3')
outputs_layers.config = '[[outputs]]\nname = "headless-2"\nscale = 1.5\n[[outputs]]\nname = "headless-3"\nscale = 2\n'


def _pixels(r):
    import base64, hashlib, subprocess
    if r.get('type') == 'error': return r['message']
    p = subprocess.run(['magick', 'png:-', '-alpha', 'off', '-depth', '8', 'rgb:-'], input=base64.b64decode(r.get('png') or r.get('data')), capture_output=True).stdout
    return f'{len(p)} bytes {hashlib.sha256(p).hexdigest()[:16]}'


def hotplug(w):
    """An output comes, takes windows, goes and comes back."""
    _known_many(w)
    w.known(r'workspace_leave', 'the workspaces of an output that goes leave last to first')
    a = w.client('a'); s = a.window('one'); t = a.window('two'); b = _bar(w)
    w.look('one output'); _where(w)
    w.replug('+'); w.look('plugged')
    names = [n for n in a.outputs if n not in a.bound]; a.second = a.registry.bind(names[-1], 'wl_output', 4) if names else None
    w.look('bound'); _where(w)
    w.act('move-window-to-output-right'); w.look('moved'); _where(w)
    l = a.bind('zwlr_layer_shell_v1').get_layer_surface(a.compositor.create_surface(), a.second, 2, 'x'); w.look('a bar there')
    w.move(1500, 300); w.replug('-'); w.look('gone'); _where(w); w.shot('one again')
    w.replug('+'); w.look('back'); _where(w)
    w.replug('-'); w.replug('-'); w.look('the last stays'); _where(w)
hotplug.env = {'SCOOT_TEST_HOTPLUG': '1'}


def _locker(w, name):
    c = w.client(name); c.compositor = c.bind('wl_compositor'); c.shm = c.bind('wl_shm'); c.view = c.bind('wp_viewporter')
    c.outs = [c.registry.bind(n, 'wl_output', 4) for n in c.outputs]; c.locks = c.bind('ext_session_lock_manager_v1')
    c.seat = c.bind('wl_seat'); c.keys = c.seat.get_keyboard(); c.hand = c.seat.get_pointer()
    c.sync(); c.log.clear()
    return c


def _panes(w, c, lock, color=0xff2040a0, size=None):
    """A surface of the lock on each output, drawn."""
    both = []
    for o in c.outs: s = c.compositor.create_surface(); s.pane = lock.get_lock_surface(s, o); both.append(s)
    c.sync()
    for i, s in enumerate(both):
        p = s.pane; n, width, height = c.last.get((p.label, 'configure'), (0, 100, 100))
        if n: p.ack_configure(n)
        s.attach(c.buffer(*(size or (width, height)), color + i * 0x3000), 0, 0); s.commit(); c.last_pane = s
    c.sync()


def _known_lock(w):
    w.known(r'xdg_(surface|toplevel)\d+.configure\(', 'Rust tells some states twice, or tells one that another follows at once')
    w.known(r'^(locker|next|second|a scaled|destroy|without|nothing|ack)[ \w]*: (wl_surface\d+.(enter|leave)|wl_pointer1.frame)', 'Rust does not tell lock surfaces that they are on an output')
    w.known(r'wl_pointer\d+.motion\(t, (200, 200|300, 300|640, 400)', 'Rust tells the pointer\'s place again after commits')
    w.known(r'preferred_buffer_scale', 'the scale comes a little earlier')
    w.known(r'^(app|bar): wl_(keyboard|pointer)\d+.(modifiers|frame)', 'modifiers and frames come in another number')
    w.known(r'wl_shm1', 'formats come in any order')


def _state(w, what):
    w.look(what); w.note('locked', w.ask(type='locked')); w.shot('picture'); 


def lock(w):
    """Locks, is refused, types, and unlocks."""
    _known_lock(w)
    a = w.client('app'); a.seat = a.bind('wl_seat'); a.keys = a.seat.get_keyboard(); a.hand = a.seat.get_pointer()
    s = a.window('one'); w.move(200, 200); _state(w, 'open')
    c = _locker(w, 'locker'); l = c.locks.lock(); w.look('asked'); w.note('locked', w.ask(type='locked')); w.shot('blank')
    _panes(w, c, l); _state(w, 'drawn')
    w.key('a'); w.move(300, 300); w.button(True); w.button(False); w.look('typed')
    for words in (('focus-column', 'left'), ('toggle-fullscreen',), ('lock',)): w.act(*words)
    w.note('windows', w.ask(type='windows')); _state(w, 'refused')
    t = a.compositor.create_surface(); x = a.shell.get_xdg_surface(t); top = x.get_toplevel(); t.commit(); w.look('a window behind it')
    x.ack_configure(a.value(x.label, 'configure')); t.attach(a.buffer(300, 200, 0xffff0000), 0, 0); t.commit(); _state(w, 'it draws')
    d = _locker(w, 'second'); k = d.locks.lock(); w.look('a second'); w.known('^second: (cut off|wl_display)', 'Rust sends off a refused locker that draws'); _panes(w, d, k); _state(w, 'it draws in vain')
    k.destroy(); _state(w, 'and goes')
    l.unlock_and_destroy(); _state(w, 'open again')
    w.act('focus-column', 'left'); _state(w, 'at work')


def lock_abandoned(w):
    """A locker that dies, at each stage; others that take its place."""
    _known_lock(w)
    a = w.client('app'); a.window('one'); w.move(200, 200); w.look('up')
    for stage in ('asked', 'drawn'):
        c = _locker(w, 'locker ' + stage); l = c.locks.lock(); c.sync()
        if stage == 'drawn': _panes(w, c, l)
        w.look(stage); c.sock.close(); w.clients.remove(c); time.sleep(.1); _state(w, 'dead')
        w.act('focus-column', 'left'); w.key('a'); w.look('nobody there')
        d = _locker(w, 'next ' + stage); k = d.locks.lock(); w.look('next'); _panes(w, d, k, 0xff108030); _state(w, 'next drawn')
        if stage == 'asked': k.unlock_and_destroy(); _state(w, 'open')
        else: d.last_pane.pane.destroy(); w.known('next drawn: wl_(buffer1.release|keyboard1.leave|pointer1.leave)', 'Rust leaves the keyboard on a lock surface that was destroyed'); _state(w, 'without its surface'); k.unlock_and_destroy(); _state(w, 'open')


def lock_two(w):
    """Two outputs, of which one goes dark, and one changes its scale."""
    _known_lock(w); _known_many(w)
    w.known(r'wl_output\d.(mode|geometry|scale|done)', 'Rust tells all of every output again when the scale of one changes')
    a = w.client('app'); a.window('one'); c = _locker(w, 'locker'); l = c.locks.lock(); w.look('asked')
    _panes(w, c, l); w.look('drawn'); w.note('locked', w.ask(type='locked'))
    pictures = lambda: [w.note(f'picture {i}', _pixels(w.ask(type='screenshot', output=i, cursor=False))) for i in (1, 2)]
    pictures(); w.key('a'); w.look('typed'); w.move(1500, 300); w.look('there'); w.key('b'); w.look('typed there')
    w.note('off', w.ask(type='output_power', output=1, powered=False)); w.look('off'); w.key('c'); w.look('typed in the light')
    w.note('on', w.ask(type='output_power', output=1, powered=True)); w.look('on'); pictures()
    w.note('scale', w.ask(type='output_scale', output=2, scale=1.5)); w.look('scale')
    w.known(r'wl_keyboard1.((enter|leave)\(#, wl_surface3|modifiers)', 'Rust tries the first surface before the one under the pointer')
    w.known('wl_surface4, (220, 300|146.664, 200)', 'a rescale leaves the pointer on its pixel')
    l.unlock_and_destroy(); w.look('open'); w.note('locked', w.ask(type='locked')); pictures()
    l = c.locks.lock(); _panes(w, c, l); w.look('again, with another scale'); pictures()
lock_two.flags = ('--outputs', '2')


def lock_errors(w):
    """Every rule a locker can break; the session stays shut each time."""
    _known_lock(w)
    def attempt(name, f):
        c = _locker(w, name); l = c.locks.lock(); s = c.compositor.create_surface(); p = l.get_lock_surface(s, c.outs[0]); c.sync()
        serial, width, height = c.last.get((p.label, 'configure'), (0, 1, 1))
        try: f(c, l, s, p, serial, width, height)
        except Exception as e: c.log.append(str(type(e)))
        _state(w, name); c.sock.close(); w.clients.remove(c); time.sleep(.05)
    fill = lambda c, s, w, h: (s.attach(c.buffer(w, h, 0xff00ff00), 0, 0), s.commit())
    attempt('destroy while locked', lambda c, l, s, p, n, w_, h: (p.ack_configure(n), fill(c, s, w_, h), c.sync(), w.still(), l.destroy()))
    attempt('commit before ack', lambda c, l, s, p, n, w_, h: s.commit())
    attempt('buffer before ack', lambda c, l, s, p, n, w_, h: fill(c, s, w_, h))
    attempt('another size', lambda c, l, s, p, n, w_, h: (p.ack_configure(n), fill(c, s, 10, 10)))
    attempt('nothing', lambda c, l, s, p, n, w_, h: (p.ack_configure(n), fill(c, s, w_, h), c.sync(), w.still(), s.attach(None, 0, 0), s.commit()))
    attempt('no such serial', lambda c, l, s, p, n, w_, h: p.ack_configure(n + 1000))
    attempt('two on an output', lambda c, l, s, p, n, w_, h: l.get_lock_surface(c.compositor.create_surface(), c.outs[0]))
    attempt('a role twice', lambda c, l, s, p, n, w_, h: l.get_lock_surface(s, c.outs[0]))
    attempt('with a buffer', lambda c, l, s, p, n, w_, h: (lambda t: (fill(c, t, 9, 9), l.get_lock_surface(t, c.outs[0])))(c.compositor.create_surface()))
    attempt('a scaled buffer', lambda c, l, s, p, n, w_, h: (p.ack_configure(n), s.set_buffer_scale(2), fill(c, s, w_ * 2, h * 2)))
    attempt('ack twice', lambda c, l, s, p, n, w_, h: (p.ack_configure(n), p.ack_configure(n)))
    attempt('a role of a window', lambda c, l, s, p, n, w_, h: c.bind('xdg_wm_base').get_xdg_surface(s).get_toplevel())
    c = _locker(w, 'too early'); l = c.locks.lock(); l.unlock_and_destroy(); _state(w, 'unlock at once')


def lock_events(w):
    """What the control socket says, and captures of a locked session."""
    import socket as so
    _known_lock(w)
    x = so.socket(so.AF_UNIX); x.connect(w.dir + '/s'); f = x.makefile('rw'); f.write(json.dumps({'type': 'subscribe', 'events': ['lock']}) + '\n'); f.flush()
    a = w.client('app'); a.window('one'); c = _locker(w, 'locker'); l = c.locks.lock(); w.still(); _panes(w, c, l); w.still()
    w.note('window', w.ask(type='focused_window') if False else ''); l.unlock_and_destroy(); w.still()
    m = c.locks.lock(); w.still(); c.sock.close(); w.clients.remove(c); time.sleep(.1)
    d = _locker(w, 'next'); k = d.locks.lock(); w.still(); d.sync(); k.unlock_and_destroy(); d.sync(); w.still(); w.look('end')
    x.settimeout(.5)
    try:
        while True: w.note('event', f.readline().strip())
    except Exception: pass


def power(w):
    """Two programs that switch outputs off and on, and one that does it wrong."""
    a = w.client('a'); b = w.client('b')
    for c in (a, b): c.outs = [c.registry.bind(n, 'wl_output', 4) for n in c.outputs]; c.lights = c.bind('zwlr_output_power_manager_v1'); c.sync(); c.log.clear()
    x = [a.lights.get_output_power(o) for o in a.outs]; y = b.lights.get_output_power(b.outs[1]); w.look('bound')
    x[0].set_mode(1); w.look('on, as it is'); x[1].set_mode(0); w.look('off'); w.tell('outputs', type='outputs')
    y.set_mode(1); w.look('on again'); w.note('off', w.ask(type='output_power', output=2, powered=False)); w.look('off over the socket')
    y.destroy(); a.lights.destroy(); x[1].set_mode(1); w.look('on'); z = b.lights.get_output_power(b.outs[0]); z.set_mode(7); w.look('nonsense')
power.flags = ('--outputs', '2')
