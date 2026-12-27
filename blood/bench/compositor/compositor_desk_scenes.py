"""Scenes for compositor-talk.py: menus, panels, lockers and limits."""
import array, os, socket, struct, time
from compositor_scenes import _locker, _known_lock, _state


def _app(w, name='a'):
    c = w.client(name); c.seat = c.bind('wl_seat', 7); c.hand = c.seat.get_pointer(); c.keys = c.seat.get_keyboard(); c.layers = c.bind('zwlr_layer_shell_v1', 4); c.sync()
    return c


def _known(w):
    w.known(r'wl_keyboard\d+.modifiers|wl_pointer\d+.frame', 'modifiers and frames come in another number')
    w.known(r'wl_surface\d+.(enter|preferred)', 'told a little earlier or later')
    w.known(r'xdg_(surface|toplevel)\d+.configure\(', 'Rust tells some states twice, or tells one that another follows at once')
    w.known(r'wl_pointer\d+.motion', 'Rust tells the place again after commits')
    w.known(r'wl_shm1', 'formats come in any order')
    w.known(r'wl_buffer\d+.release', 'a moment earlier or later')
    w.known(r'wl_pointer\d+.(enter|leave)', 'what opens under a resting pointer has it at once, in Rust when it moves next')
    w.known(r'input_method_v21.(deactivate|done)|grab_v21.keymap', 'Rust says again that nobody types; the keymap is a byte longer')


def _place(c, x, y, reactive=False, adjust=0, w=80, h=60):
    p = c.shell.create_positioner(); p.set_size(w, h); p.set_anchor_rect(x, y, 1, 1); p.set_anchor(8); p.set_gravity(8); p.set_constraint_adjustment(adjust)
    if reactive: p.set_reactive()
    return p


def _popup(w, c, xdg, place, grab=False, panel=None):
    s = c.compositor.create_surface(); x = c.shell.get_xdg_surface(s); p = x.get_popup(xdg, place)
    if panel: panel.get_popup(p)
    if grab: p.grab(c.seat, c.value('wl_pointer', 'button'))
    s.commit(); c.sync()
    s.xdg, s.pop = x, p
    if (x.label, 'configure') in c.last:
        x.ack_configure(c.value(x.label, 'configure')); s.attach(c.buffer(80, 60, 0xffcc4400), 0, 0); s.commit(); c.sync()
    w.still()
    return s


class _Held:
    """Keeps what a client sends until all of it goes at once."""
    def __init__(self, c): self.c, self.sock, self.data, self.fds = c, c.sock, b'', []
    def __enter__(self): self.c.sock = self
    def __exit__(self, *_):
        self.c.sock = self.sock
        self.sock.sendmsg([self.data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', self.fds))] if self.fds else [])
    def sendmsg(self, data, fds): self.data += b''.join(data); self.fds += [f for x in fds for f in x[2]]


def _panel(w, c, name, level=2, size=(200, 100), anchor=0, keyboard=0, zone=0):
    for need, attr in (('wl_compositor', 'compositor'), ('wl_shm', 'shm'), ('xdg_wm_base', 'shell')):
        if not hasattr(c, attr): setattr(c, attr, c.bind(need))
    s = c.compositor.create_surface(); l = c.layers.get_layer_surface(s, None, level, name)
    l.set_size(*size); l.set_anchor(anchor); l.set_keyboard_interactivity(keyboard); l.set_exclusive_zone(zone); s.commit(); c.sync()
    l.ack_configure(c.value(l.label, 'configure')); s.attach(c.buffer(*c.last[l.label, 'configure'][1:3], 0xff00aa66), 0, 0); s.commit(); c.sync(); w.still()
    s.panel = l
    return s


def _press(w, x, y): w.move(x, y); w.button(True); w.button(False); w.still()


def _menu(w, c, win, x=20, y=20):
    w.move(300, 300); w.button(True); w.still(); c.sync()
    s = _popup(w, c, win.xdg, _place(c, x, y), grab=True); w.button(False); w.still(); c.sync()
    return s


def panel_outside(w):
    """The launcher and the notification center close at a press beside them; no other panel does."""
    _known(w); a = _app(w); b = _app(w, 'b'); b.window('under')
    for name in ('scootlaunch', 'scootnotify-center', 'other'):
        s = _panel(w, a, name, 3, keyboard=1); w.fresh()
        _press(w, 640, 400); w.look(name + ': inside')
        w.move(100, 700); w.button(True); w.still(); w.look(name + ': pressed outside'); w.button(False); w.look(name + ': let go')
        _press(w, 100, 700); w.look(name + ': once more')
        s.panel.destroy(); s.destroy(); w.still()


def panel_and_menu(w):
    """A panel that wants the keyboard for itself closes others' menus, and may open its own."""
    _known(w); a = _app(w); b = _app(w, 'b'); win = a.window('app')
    _menu(w, a, win); w.look('a menu')
    p = _panel(w, b, 'launcher', 3, keyboard=1); w.look('a panel opens')
    w.move(640, 400); w.button(True); w.still(); b.sync()
    own = _popup(w, b, None, _place(b, 10, 10), grab=True, panel=p.panel); w.button(False); w.look('its own menu')
    w.key('Escape'); w.look('a key'); own.pop.destroy(); w.look('its menu goes'); w.key('a'); w.look('another key')


def menu_and_method(w):
    """An input method that takes the keyboard closes menus, and none opens meanwhile."""
    _known(w); a = _app(w); m = w.client('method'); m.seat = m.bind('wl_seat', 7)
    win = a.window('app'); im = m.bind('zwp_input_method_manager_v2').get_input_method(m.seat); m.sync()
    _menu(w, a, win); w.look('a menu')
    k = im.grab_keyboard(); m.sync(); w.look('the method takes the keys')
    _menu(w, a, win); w.look('a menu meanwhile')
    k.release(); m.sync(); _menu(w, a, win); w.look('a menu afterwards')


def fullscreen_unmapped(w):
    """A window that covered the screen comes back as one of the others."""
    a = w.client('a'); w.known(r'^a: (?!xdg_toplevel1.configure)', 'only the window counts'); s = a.window('one'); a.window('two')
    for name, on in (('fullscreen', s.top.set_fullscreen), ('maximized', s.top.set_maximized)):
        on(None) if name == 'fullscreen' else on(); a.sync(); w.still(); a.sync()
        s.xdg.ack_configure(a.value(s.xdg.label, 'configure')); s.attach(a.buffer(*a.last[s.top.label, 'configure'][:2], 0xff00ff00), 0, 0); s.commit(); a.sync()
        w.still(); w.tell('windows', 'title', 'fullscreen', 'maximized', 'width', 'height', type='windows')
        s.attach(None, 0, 0); s.commit(); a.sync(); w.still(); w.fresh()
        s.commit(); a.sync(); w.still(); a.sync()
        s.xdg.ack_configure(a.value(s.xdg.label, 'configure')); size = a.last[s.top.label, 'configure'][:2]
        s.attach(a.buffer(size[0] or 300, size[1] or 200, 0xff00ff00), 0, 0); s.commit(); a.sync(); w.still(); a.sync()
        w.note(name + ': came back with', a.last[s.top.label, 'configure']); w.tell('windows', 'title', 'fullscreen', 'maximized', 'width', 'height', type='windows'); a.log.clear()


def reactive_popups(w):
    """Popups that want to be placed again are, when a bar pushes their window."""
    _known(w); a = _app(w); b = _app(w, 'b'); w.move(5, 5); win = a.window('app')
    for reactive in (False, True): _popup(w, a, win.xdg, _place(a, 10, 720, reactive, adjust=3))
    w.look('two popups'); s = _panel(w, b, 'bar', 2, (0, 40), 13, zone=40); w.look('a bar')
    s.panel.destroy(); s.destroy(); w.look('no bar')


def out_of_order(w):
    """A popup closed before the one on top of it."""
    _known(w); a = _app(w); win = a.window('app'); one = _popup(w, a, win.xdg, _place(a, 20, 20)); _popup(w, a, one.xdg, _place(a, 5, 5)); w.fresh()
    one.pop.destroy(); w.look('the lower one')


def _attempt(w, name, f):
    _ = w.fresh(); c = w.client(name); c.compositor = c.bind('wl_compositor'); c.shell = c.bind('xdg_wm_base'); c.subs = c.bind('wl_subcompositor'); c.sync(); c.log.clear()
    f(c); c.sync(); w.still(); c.sync(); w.note(name, [l for l in c.log if 'error' in l or 'cut' in l or 'finished' in l]); w.clients.remove(c); c.sock.close()


def nesting(w):
    """How deep subsurfaces and popups may nest."""
    w.known('^65 popups: .*, 3, ', 'the error is on the new xdg_surface, in Rust on the popup')
    def subs(n):
        def f(c):
            p = c.compositor.create_surface()
            for _ in range(n): s = c.compositor.create_surface(); c.subs.get_subsurface(s, p); p = s
        return f
    def pops(n):
        def f(c):
            s = c.window('w'); x = s.xdg
            for _ in range(n): t = c.compositor.create_surface(); y = c.shell.get_xdg_surface(t); y.get_popup(x, _place(c, 1, 1)); x = y
        return f
    for n in (33, 63, 64, 65): _attempt(w, f'{n} subsurfaces', subs(n)); _attempt(w, f'{n} popups', pops(n))


def many_lists(w):
    """How many lists of windows and outputs one client may have."""
    w.known(r'ext_foreign_toplevel_list_v1\d+.finished', 'which is told first')
    for iface in ('ext_foreign_toplevel_list_v1', 'zwlr_foreign_toplevel_manager_v1', 'zwlr_output_manager_v1', 'ext_workspace_manager_v1'):
        def f(c):
            for _ in range(10): c.bind(iface)
        _attempt(w, iface, f)


def stray_descriptors(w):
    """Descriptors that no request asks for."""
    def f(n):
        def g(c):
            e = os.open('/dev/null', os.O_RDWR); left = n
            while left:
                k = min(left, 20); left -= k
                try: c.sock.sendmsg([struct.pack('=III', 1, 12 << 16, c.next)], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', [e] * k))])
                except OSError: break
                c.thing('wl_callback', c.next, 1); c.next += 1; time.sleep(.002)
            os.close(e); time.sleep(.1)
            for _ in range(200):
                if not c.hear(.01): break
            c.log = [l for l in c.log if 'callback' not in l]
        return g
    for n in (40, 100, 2000): _attempt(w, f'{n} descriptors', f(n))


def locker_slow(w):
    """A locker that has drawn on one screen of two is not told that all is hidden."""
    _known_lock(w); c = _locker(w, 'locker'); panes = []
    with _Held(c):
        l = c.locks.lock()
        for o in c.outs: s = c.compositor.create_surface(); s.pane = l.get_lock_surface(s, o); panes.append(s)
    c.sync()
    for i, s in enumerate(panes):
        n, width, height = c.last[s.pane.label, 'configure']; s.pane.ack_configure(n); s.attach(c.buffer(width, height, 0xff2040a0), 0, 0); s.commit(); c.sync(); time.sleep(2.5 if i == 0 else .2)
        w.look(f'{i + 1} drawn'); w.note('locked', w.ask(type='locked'))
locker_slow.flags = ['--outputs', '2']


def locker_lazy(w):
    """A locker that leaves one screen without a surface."""
    _known_lock(w); c = _locker(w, 'locker')
    with _Held(c): l = c.locks.lock(); s = c.compositor.create_surface(); p = l.get_lock_surface(s, c.outs[0])
    c.sync(); n, width, height = c.last[p.label, 'configure']; p.ack_configure(n); s.attach(c.buffer(width, height, 0xff2040a0), 0, 0); s.commit(); c.sync()
    time.sleep(.3); w.look('one drawn'); time.sleep(2.5); w.look('later'); w.note('locked', w.ask(type='locked'))
locker_lazy.flags = ['--outputs', '2']
