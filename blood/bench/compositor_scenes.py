"""The scenes for compositor-talk.py. Each gets a World and writes down what its
clients hear with w.look()."""
import os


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
