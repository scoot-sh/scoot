"""More scenes for compositor-talk.py: a client that is a pointer or a keyboard,
as a VNC server is."""
import os, struct, subprocess, tempfile, time

ON = '[virtual_input]\nenabled = true\n'
BINDS = ON + 'binds = true\n'
LEFT, RIGHT, MIDDLE, BACK, FORWARD = 0x110, 0x111, 0x112, 0x115, 0x116
CTRL, SHIFT, ALT, SUPER = 29, 42, 56, 125


def _map(layout='us'):
    return ('xkb_keymap { xkb_keycodes { include "evdev+aliases(qwerty)" }; xkb_types { include "complete" }; '
            'xkb_compat { include "complete" }; xkb_symbols { include "pc+%s+inet(evdev)" }; };' % layout).encode()


def _own(*names):
    """A keymap like wtype's: key 1 is the first name, and so on."""
    codes = ' '.join(f'<K{i + 1}> = {i + 9};' for i in range(len(names)))
    keys = ' '.join(f'key <K{i + 1}> {{[{n}]}};' for i, n in enumerate(names))
    return ('xkb_keymap { xkb_keycodes "(unnamed)" { minimum = 8; maximum = %d; %s }; xkb_types "(unnamed)" { include "complete" }; '
            'xkb_compatibility "(unnamed)" { include "complete" }; xkb_symbols "(unnamed)" { %s }; };' % (len(names) + 9, codes, keys)).encode()


def _give(k, text, size=None, format=1, file=False):
    if file: f = tempfile.TemporaryFile(dir='/tmp'); fd = os.dup(f.fileno())
    else: fd = os.memfd_create('keys')
    os.write(fd, text + b'\0'); k.keymap(format, fd, len(text) + 1 if size is None else size); os.close(fd)


def _app(w, name='a'):
    c = w.client(name); c.seat = c.bind('wl_seat'); c.kb = c.seat.get_keyboard(); c.ptr = c.seat.get_pointer()
    c.win = c.window(name)
    return c


def _hands(w, name='far', keys=None):
    c = w.client(name); c.seat = c.bind('wl_seat')
    c.pointers = c.bind('zwlr_virtual_pointer_manager_v1'); c.keyboards = c.bind('zwp_virtual_keyboard_manager_v1')
    c.p = c.pointers.create_virtual_pointer(c.seat); c.k = c.keyboards.create_virtual_keyboard(c.seat)
    if keys is not None: _give(c.k, keys)
    c.sync(); w.fresh()
    return c


def _tap(c, *keys):
    for k in keys: c.k.key(1, k, 1)
    for k in reversed(keys): c.k.key(2, k, 0)
    c.sync()


def far_offered(w):
    c = w.client('c')
    w.note('there', sorted((n, v[1]) for n, v in c.globals.items() if 'virtual' in n))
far_offered.config = ON


def far_not_offered(w):
    c = w.client('c')
    w.note('there', [n for n in c.globals if 'virtual' in n])
far_not_offered.config = '[virtual_input]\nenabled = false\nbinds = true\n'


def far_motion(w):
    a = _app(w); f = _hands(w)
    for name, x, y, xe, ye in (('middle', 1, 1, 2, 2), ('corner', 0, 0, 100, 100), ('end', 100, 100, 100, 100), ('beyond', 500, 7, 100, 10), ('no extent', 5, 5, 0, 0), ('one', 5, 5, 10, 0), ('odd', 1, 2, 3, 7), ('most', 0xffffffff, 0x7fffffff, 0xffffffff, 0xffffffff)):
        f.p.motion_absolute(1, x, y, xe, ye); f.p.frame(); f.sync(); w.look(name)
    f.p.motion_absolute(1, 1, 1, 2, 2); f.sync(); w.look('middle')
    for name, dx, dy in (('a bit', 1.5, -2.25), ('back', -1.5, 2.25), ('far', 5000, 0), ('up', 0, -90000), ('home', -1000, 300)):
        f.p.motion(1, dx, dy); f.p.frame(); f.sync(); w.look(name)
    d = a.bind('zwp_relative_pointer_manager_v1').get_relative_pointer(a.ptr); a.sync()
    f.p.motion(1, 3, 4); f.p.motion_absolute(1, 1, 1, 2, 2); f.sync(); w.look('told as moves')
    f.p.destroy(); f.sync(); w.look('gone')
far_motion.config = ON


def far_buttons(w):
    a = _app(w); f = _hands(w); f.p.motion_absolute(1, 1, 1, 2, 2); f.sync(); w.fresh()
    for b in (LEFT, RIGHT, MIDDLE, BACK, FORWARD, 0x113, 0x114, 0, 0xffffffff):
        f.p.button(1, b, 1); f.p.button(2, b, 0); f.p.frame(); f.sync(); w.look(f'button {b:x}')
    f.p.button(1, LEFT, 0); f.sync(); w.look('up before down')
    f.p.button(1, LEFT, 1); f.p.button(1, LEFT, 2); f.sync(); w.look('no such state is up')
    f.p.button(1, LEFT, 1); f.p.button(1, RIGHT, 1); f.sync(); w.look('two down')
    f.p.destroy(); f.sync(); w.look('up, for it is gone')
    f.p = f.pointers.create_virtual_pointer(None); f.p.button(1, MIDDLE, 1); f.sync(); w.look('down again')
    f.sock.close(); w.clients.remove(f); time.sleep(.1); w.look('the whole client is gone')
far_buttons.config = ON


def far_scroll(w):
    a = _app(w); f = _hands(w); f.p.motion_absolute(1, 1, 1, 2, 2); f.sync(); w.fresh(); p = f.p
    def frame(name): p.frame(); f.sync(); w.look(name)
    p.axis(1, 0, 15); frame('a pixel way')
    p.axis_source(0); p.axis_discrete(1, 0, 15, 1); frame('a click')
    p.axis_source(0); p.axis_discrete(1, 1, -15, -1); p.axis_discrete(1, 0, 15, 2); frame('both ways')
    p.axis(1, 0, 5); p.axis(1, 0, 6.5); frame('added up')
    p.axis_discrete(1, 0, 15, 1); p.axis_discrete(1, 0, 15, 5); frame('the first count')
    p.axis_source(1); p.axis(1, 0, 3); p.axis_stop(1, 1); frame('a finger, and one way stops')
    p.axis_source(1); p.axis_stop(1, 0); p.axis_stop(1, 1); frame('lifted')
    p.axis_source(1); p.axis(1, 0, 0); frame('a finger that is still')
    p.axis(1, 0, 0); frame('nothing')
    p.axis_source(2); frame('only a source')
    p.axis_source(2); p.axis(1, 1, -40); frame('smooth')
    p.axis_source(3); p.axis_discrete(1, 1, 15, 1); frame('tilt')
    p.axis_discrete(1, 0, 15, 0x7fffffff); frame('more than there is')
    p.axis_discrete(1, 0, 0, 0); frame('no click')
    p.axis(1, 0, 15); f.sync(); w.look('waits for its frame'); p.destroy(); f.sync(); w.look('and is forgotten')
    frame_less = f.pointers.create_virtual_pointer(f.seat); frame_less.frame(); f.sync(); w.look('an empty frame')
far_scroll.config = ON


def far_wrong(w):
    def one(name, g):
        f = _hands(w, 'far', _map()); g(f); f.sync(); w.look(name)
        if f in w.clients: f.sock.close(); w.clients.remove(f)
        time.sleep(.05)
    one('axis 2', lambda f: f.p.axis(1, 2, 5)); one('stop 7', lambda f: f.p.axis_stop(1, 7)); one('discrete', lambda f: f.p.axis_discrete(1, 9, 1, 1)); one('source 4', lambda f: f.p.axis_source(4))
    def fresh(f): f.k = f.keyboards.create_virtual_keyboard(f.seat)
    one('a key first', lambda f: (fresh(f), f.k.key(1, 30, 1))); one('up first', lambda f: (fresh(f), f.k.key(1, 30, 0))); one('modifiers first', lambda f: (fresh(f), f.k.modifiers(1, 0, 0, 0)))
    one('no such format', lambda f: (fresh(f), _give(f.k, _map(), format=0), f.k.key(1, 30, 1)))
    one('format 2 after a good one', lambda f: (_give(f.k, _map(), format=2), f.k.key(1, 30, 1), f.k.key(1, 30, 0)))
    one('two of each', lambda f: (fresh(f), f.pointers.create_virtual_pointer(f.seat).frame()))
    one('managers go, devices stay', lambda f: (f.pointers.destroy(), f.p.motion(1, 1, 1), f.p.frame(), f.k.key(1, 30, 1)))
far_wrong.config = ON


def far_keys(w):
    _spare(w); a = _app(w); f = _hands(w, keys=_map())
    _tap(f, 30); w.look('a'); _tap(f, SHIFT, 30); w.look('shift and a')
    f.k.key(1, SHIFT, 1); f.k.modifiers(1, 0, 0, 0); f.k.key(1, 2, 1); f.k.key(1, 2, 0); f.k.key(1, SHIFT, 0); f.k.modifiers(0, 0, 0, 0); f.sync(); w.look('shift and 1')
    f.k.modifiers(1, 0, 0, 0); _tap(f, 30); f.k.modifiers(0, 0, 0, 0); f.sync(); w.look('modifiers without a key are its own')
    _tap(f, CTRL, ALT, 46); w.look('three'); _tap(f, 58); w.look('caps lock'); _tap(f, 30); _tap(f, 58); w.look('caps off')
    f.k.key(1, 30, 1); f.k.key(1, 30, 1); f.sync(); w.look('down twice'); f.k.key(1, 30, 0); f.k.key(1, 30, 0); f.sync(); w.look('up twice')
    f.k.key(1, 30, 1); f.k.key(1, 30, 7); f.sync(); w.look('no such state is up')
    for k in (0, 240, 247, 248, 700, 0xfffffff7, 0xfffffff8, 0xffffffff): _tap(f, k)
    w.look('keys that are none'); _tap(f, 1, 14, 15, 28, 57, 103, 111, 113, 172); w.look('keys that are no letters')
    f.k.key(1, 30, 1); f.k.key(1, SHIFT, 1); f.sync(); w.look('held'); f.k.destroy(); f.sync(); w.look('and gone')
    f.k = f.keyboards.create_virtual_keyboard(f.seat); _give(f.k, _map()); f.k.key(1, 48, 1); f.sync(); w.look('b'); f.sock.close(); w.clients.remove(f); time.sleep(.1); w.look('b is up')
far_keys.config = ON


def far_keymaps(w):
    a = _app(w); f = _hands(w, keys=_map('de'))
    for k in (21, 44, 12, 26, 39, 40, 53, 3): _tap(f, k)
    w.look('German: z y ss ue oe ae - 2')
    f.k.key(1, 100, 1); f.k.modifiers(128, 0, 0, 0); _tap(f, 16); f.k.modifiers(0, 0, 0, 0); f.k.key(1, 100, 0); f.sync(); w.look('altgr q')
    f.k.modifiers(1, 0, 0, 0); _tap(f, 3); f.k.modifiers(0, 0, 0, 0); f.sync(); w.look('a quote by its symbol')
    _give(f.k, _own('h', 'H', 'exclam', 'Return', 'EuroSign', 'U1F600', 'Shift_L', 'F12', 'XF86AudioMute')); _tap(f, 1); w.look('another keymap: h')
    for k in range(1, 12): _tap(f, k)
    w.look('all of it')
    _give(f.k, _map('us+ru:2')); f.k.modifiers(0, 0, 0, 1); _tap(f, 30); w.look('in Russian, a key we have not'); f.k.modifiers(0, 0, 0, 0); _tap(f, 30); w.look('and in English')
    _give(f.k, _map('de'), file=True); _tap(f, 21); w.look('from a file')
    for name, text, size in (('empty', b'', 1), ('nothing', _map(), 0), ('nonsense', b'xkb_keymap { no };', None), ('zeros', b'\0' * 5000, None), ('half', _map(), 100), ('one short', _own('q', 'w'), len(_own('q', 'w')) - 1)):
        _give(f.k, text, size); _tap(f, 21); w.look(f'{name}: the old one stays')
    _give(f.k, _own('q', 'w'), len(_own('q', 'w'))); _tap(f, 1, 2); w.look('without its zero')
far_keymaps.config = ON


def _spare(w): w.known(r'modifiers\(#, 0, 0, 0, 0\)', 'Rust says once more that no modifier is down when a device goes')


def far_shared(w):
    _spare(w)
    a = _app(w); f = _hands(w, 'f', _map()); g = _hands(w, 'g', _map())
    f.k.key(1, 30, 1); f.sync(); g.k.key(1, 30, 1); g.sync(); w.look('two hold a')
    f.k.key(1, 30, 0); f.sync(); w.look('one lets go'); g.k.destroy(); g.sync(); w.look('the other is gone')
    f.k.key(1, SHIFT, 1); f.sync(); w.key('b'); w.look('shift from afar, b from here'); f.k.key(1, SHIFT, 0); f.sync(); w.look('up')
    b = _app(w, 'b'); w.fresh(); f.k.key(1, 30, 1); f.sync(); w.look('a in b')
    w.act('focus-column', 'left'); w.look('the keyboard goes to a'); f.k.key(1, 30, 0); f.sync(); w.look('up in a')
far_shared.config = ON


def _told(w, *kinds):
    """The events the control socket has so far."""
    import json, socket
    s = socket.socket(socket.AF_UNIX); s.connect(w.dir + '/s'); f = s.makefile('rw')
    f.write(json.dumps({'type': 'subscribe', 'events': list(kinds)}) + '\n'); f.flush(); f.readline()
    return s


def _acts(w, f):
    _spare(w)
    def windows(name): w.look(name); w.tell('windows', 'title', 'rect', 'focused', 'floating', type='windows')
    windows('at first')
    _tap(f, SUPER, 45); windows('super+x'); _tap(f, SUPER, 45); windows('super+x again')
    _tap(f, 16); w.look('q'); _tap(f, SUPER, 44); windows('super+z')
    f.k.key(1, SUPER, 1); f.k.key(1, 45, 1); f.k.key(1, SUPER, 0); f.k.key(1, 45, 0); f.sync(); windows('super up first')
    f.k.key(1, SUPER, 1); f.k.key(1, 19, 1); f.sync(); time.sleep(.6); windows('one that repeats, held')
    f.sock.close(); w.clients.remove(f); time.sleep(.1); windows('and gone')
_TABLE = '\n[binds]\n"super+x" = "toggle-floating"\n"super+z" = "toggle-fullscreen"\n"super+r" = { action = "cycle-column-width", repeat = true }\n'


def far_binds(w): _app(w); _acts(w, _hands(w, keys=_map()))
far_binds.config = BINDS + _TABLE


def far_binds_german(w): _app(w); _acts(w, _hands(w, keys=_map('de')))
far_binds_german.config = BINDS + _TABLE


def far_no_binds(w): _app(w); _acts(w, _hands(w, keys=_map()))
far_no_binds.config = ON + _TABLE


def _wheel(w):
    a = _app(w); f = _hands(w); f.p.motion_absolute(1, 1, 1, 2, 2); f.sync(); w.fresh()
    for name, axis, n in (('down', 0, 1), ('up', 0, -1), ('right', 1, 1), ('three', 0, 3)):
        f.p.axis_source(0); f.p.axis_discrete(1, axis, 15 * n, n); f.p.frame(); f.sync(); w.look(name)
        w.tell('windows', 'rect', 'floating', type='windows')


def far_wheel_binds(w): _wheel(w)
far_wheel_binds.config = BINDS + '[binds]\nscroll-down = "toggle-fullscreen"\n'


def far_wheel_no_binds(w): _wheel(w)
far_wheel_no_binds.config = ON + '[binds]\nscroll-down = "toggle-fullscreen"\n'


def _switch(w):
    _spare(w)
    a, b, c = (_app(w, n) for n in 'abc'); f = _hands(w, keys=_map())
    def now(name): w.look(name); r = w.ask(type='switcher'); w.note('open', bool(r.get('cycle'))); w.tell('windows', 'title', 'focused', type='windows')
    f.k.key(1, ALT, 1); f.k.key(1, 15, 1); f.k.key(1, 15, 0); f.sync(); now('alt tab')
    f.k.key(1, ALT, 0); f.sync(); now('let go')
    f.k.key(1, ALT, 1); f.k.key(1, 15, 1); f.k.key(1, 15, 0); f.k.key(1, 1, 1); f.k.key(1, 1, 0); f.k.key(1, ALT, 0); f.sync(); now('escape')
    w.act('switcher', 'next'); now('opened from here'); _tap(f, 30); now('a key from afar')
    w.act('switcher', 'cancel'); now('and closed')
    f.k.key(1, ALT, 1); f.k.key(1, 15, 1); f.sync(); f.k.destroy(); f.sync(); now('gone while it is open')


def far_switcher(w): _switch(w)
far_switcher.config = BINDS + '[switcher]\ncommand = []\n'


def far_switcher_no_binds(w):
    w.known(r'c: wl_keyboard1.key\(#, t, (56|15), 0\)', 'which of the keys of a device that is gone goes up first is by chance in Rust')
    _switch(w)
far_switcher_no_binds.config = ON + '[switcher]\ncommand = []\n'


def far_lock(w):
    from compositor_scenes import _panes
    w.known(r'xdg_(surface|toplevel)\d+.configure\(', 'Rust tells some states twice, or tells one that another follows at once')
    w.known(r'^locker: (wl_surface\d+.(enter|leave)|wl_pointer1.frame)', 'Rust does not tell lock surfaces that they are on an output')
    w.known(r'preferred_buffer_scale|wl_pointer\d+.motion\(t, 640, 400', 'see the scenes of the lock')
    a = _app(w); f = _hands(w, keys=_map())
    f.p.motion_absolute(1, 1, 1, 2, 2); f.p.button(1, LEFT, 1); f.k.key(1, SHIFT, 1); f.k.key(1, 30, 1); f.p.axis(1, 0, 15); f.sync(); w.look('held')
    c = w.client('locker'); c.outs = [c.registry.bind(n, 'wl_output', 4) for n in c.outputs]; c.locks = c.bind('ext_session_lock_manager_v1'); c.compositor = c.bind('wl_compositor')
    c.seat = c.bind('wl_seat'); c.keys = c.seat.get_keyboard(); c.hand = c.seat.get_pointer(); c.sync(); c.log.clear()
    lock = c.locks.lock(); _panes(w, c, lock); time.sleep(.2); w.look('locked, and all is up')
    _tap(f, 30); f.p.motion(1, 50, 50); f.p.button(1, LEFT, 1); f.p.button(1, LEFT, 0); f.p.axis(1, 0, 9); f.p.frame(); f.sync(); w.look('nothing gets in')
    f.p.axis(1, 9, 9); f.p.axis_source(77); k = f.keyboards.create_virtual_keyboard(f.seat); k.key(1, 30, 1); k.modifiers(1, 0, 0, 0); f.sync(); w.look('not even what is wrong')
    _give(f.k, _map('de')); f.sync(); w.key('b'); w.look('a key from here does')
    lock.unlock_and_destroy(); c.sync(); w.look('open'); f.p.frame(); _tap(f, 21); w.look('a z, by the keymap that came meanwhile; no wheel')
far_lock.config = BINDS + '[binds]\n"a" = { action = "spawn true", allow_when_locked = true }\n'


def far_outputs(w):
    a = _app(w); f = _hands(w); outs = [f.registry.bind(n, 'wl_output', 4) for n in f.outputs]; f.sync(); f.log.clear()
    f.p.motion_absolute(1, 1, 1, 4, 2); f.sync(); w.look('over all'); f.p.motion_absolute(1, 3, 1, 4, 2); f.sync(); w.look('the second half')
    for i, o in enumerate(outs):
        p = f.pointers.create_virtual_pointer_with_output(f.seat, o)
        for x in (0, 1, 2): p.motion_absolute(1, x, 1, 2, 2); f.sync(); w.look(f'on {i} at {x}'); w.shot('pointer', True)
    f.pointers.create_virtual_pointer_with_output(None, None).motion_absolute(1, 1, 1, 4, 4); f.sync(); w.look('no output, no seat')
far_outputs.config = ON
far_outputs.flags = ('--outputs', '2')


def far_reload(w):
    w.known(r'(?s)^refused: could not reload', 'the file is refused in other words')
    path = w.dir + '/config/scoot/config.toml'
    for text in ('[virtual_input]\nenabled = false\n', '[virtual_input]\nenabled = false\n', ON + 'binds = true\n', '', ON, '[virtual_input]\nbind = true\n', '[virtual_input]\nenabled = 1\n'):
        open(path, 'w').write(text); r = w.ask(type='reload'); w.note('reload', {k: r[k] for k in sorted(r) if k != 'message'})
    c = w.client('c'); w.note('there', sorted(n for n in c.globals if 'virtual' in n))
far_reload.config = ON


def far_idle(w):
    a = w.client('a'); a.seat = a.bind('wl_seat'); f = _hands(w, keys=_map())
    n = a.bind('ext_idle_notifier_v1').get_idle_notification(300, a.seat); a.sync(); time.sleep(.5); w.look('nobody')
    for name, g in (('a move', lambda: f.p.motion(1, 1, 1)), ('a key', lambda: _tap(f, 30)), ('a wheel', lambda: (f.p.axis(1, 0, 5), f.p.frame())), ('a button', lambda: f.p.button(1, LEFT, 0))):
        g(); f.sync(); w.look(name); time.sleep(.5); w.look('nobody')
    f.p.frame(); f.k.modifiers(1, 0, 0, 0); f.sync(); w.look('nothing that is input')
far_idle.config = ON

def far_input_method(w):
    """An input method that gives back keys through a keyboard of its own."""
    from compositor_scenes import _type
    w.known(r'm: zwp_input_method_keyboard_grab_v2\S*\.(key\(#, t, (48|42|46)|modifiers|keymap)', 'Rust gives the input method its own keys to deal with once more')
    w.known(r'a: wl_keyboard1\.(key\(#, t, (48|42|46)|modifiers)', 'so they never reach the application, as they do here')
    a = _app(w); a.input = a.bind('zwp_text_input_manager_v3').get_text_input(a.seat); a.sync()
    m = _hands(w, 'm', _map()); m.method = m.bind('zwp_input_method_manager_v2').get_input_method(m.seat); m.sync(); _type(a); w.fresh()
    grab = m.method.grab_keyboard(); m.sync(); w.look('a grab')
    f = _hands(w, 'f', _map()); _tap(f, 30); w.look('from afar, to the input method')
    _tap(m, 48); w.look('it gives back b'); _tap(m, SHIFT, 48); w.look('and a large one')
    m.k.key(1, 46, 1); m.sync(); grab.release(); m.sync(); w.look('it lets go with c down'); m.k.key(1, 46, 0); m.sync(); w.look('c')
    _tap(m, 30); w.look('without a grab')
far_input_method.config = ON
