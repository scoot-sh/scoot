"""Scenes with outputs that come, go and change under windows, menus, bars, a
fullscreen window and a lock. compositor-talk.py plays them without a screen
(Rust: a debug build, for $SCOOT_TEST_HOTPLUG), seat-talk.py on a pretended
machine's connectors, where those of seat_plug_scenes.py come on top."""
import time
from compositor_scenes import _pixels, _known_lock, _known_many
from compositor_desk_scenes import _place, _popup

ENV = {'SCOOT_TEST_HOTPLUG': '1'}
COLORS = (0xff336699, 0xffcc8844, 0xff44aa55, 0xff9955bb)


def _comes(w, name='DP-1', size=None):
    now = w.ask(type='outputs')
    w.machine.plug(name, size) if hasattr(w, 'machine') else w.replug('+')
    # Rust asks the kernel a while after it was told.
    end = time.time() + 3
    while w.ask(type='outputs') == now and time.time() < end: time.sleep(0.02)
    _met(w)


def _goes(w, name='DP-1'):
    w.machine.unplug(name) if hasattr(w, 'machine') else w.replug('-')
    _met(w)


def _met(w):
    """Every client binds the outputs that came and lets go of those that went, as programs do."""
    time.sleep(0.2)
    for c in w.clients:
        c.sync()
        if not hasattr(c, 'outs'): continue
        # In order: Rust gives a number that is free again to the next output.
        for t, what, v in [x for x in c.got if x[0] is c.registry]:
            if what == 'global_remove' and v[0] in c.outs: c.left(v[0]); c.outs.pop(v[0]).release()
            elif what == 'global' and v[1] == 'wl_output': c.outs[v[0]] = c.registry.bind(v[0], 'wl_output', 4); c.about.get_xdg_output(c.outs[v[0]]); c.met(v[0])
        c.got.clear(); c.sync()


def _program(w, name):
    """A client that follows its outputs. `met` and `left` say what else it does then."""
    c = w.client(name); c.outs, c.shown = {}, []; c.met = c.left = lambda n: None
    c.about = c.bind('zxdg_output_manager_v1'); c.compositor = c.bind('wl_compositor'); c.shm = c.bind('wl_shm'); c.shell = c.bind('xdg_wm_base')
    c.seat = c.bind('wl_seat', 7); c.hand = c.seat.get_pointer(); c.keys = c.seat.get_keyboard(); c.scales = c.bind('wp_fractional_scale_manager_v1')
    _met(w)
    return c


def _window(w, c, title):
    s = c.window(title, COLORS[len(c.shown) % 4]); s.color = COLORS[len(c.shown) % 4]; c.scales.get_fractional_scale(s)
    s.asked, s.took = lambda: c.last.get((s.top.label, 'configure'), (0, 0))[:2], None
    s.serial = lambda: c.value(s.xdg.label, 'configure'); s.ack = lambda: s.xdg.ack_configure(s.serial()); s.last = s.first; c.shown.append(s)
    return s


def _pane(w, c, s, of, color):
    """A bar's or a lock's surface: of has told, or tells, its size."""
    c.sync(); s.color, s.took, s.of = color, None, of
    s.asked = lambda: c.last.get((of.label, 'configure'), (0, 0, 0))[1:3]
    s.serial = lambda: c.last.get((of.label, 'configure'), (None,))[0]; s.ack = lambda: of.ack_configure(s.serial()); s.last = None; c.shown.append(s)
    return s


def _hung(w, c, s, x=30, y=30):
    """A popup that may be placed anew, and draws again when it is."""
    p = _popup(w, c, s.xdg, _place(c, x, y, reactive=True, adjust=63)); p.color, p.took = 0xffcc4400, None
    p.asked = lambda: c.last[p.pop.label, 'configure'][2:4]; p.serial = lambda: c.value(p.xdg.label, 'configure'); p.last = p.serial(); p.ack = lambda: p.xdg.ack_configure(p.serial()); c.shown.append(p)
    return p


def _bars(w):
    """A bar on every output, as scootbar has them."""
    b = _program(w, 'bar'); b.layers = b.bind('zwlr_layer_shell_v1'); b.bars = {}
    def met(n):
        s = b.compositor.create_surface(); l = b.layers.get_layer_surface(s, b.outs[n], 2, 'bar'); l.set_anchor(13); l.set_size(0, 30); l.set_exclusive_zone(30); s.commit()
        b.bars[n] = _pane(w, b, s, l, 0xff202830)
    def left(n):
        s = b.bars.pop(n); b.shown.remove(s); s.of.destroy(); s.destroy()
    b.met, b.left = met, left
    for n in b.outs: met(n)
    return b


def _settle(w):
    """Everybody draws at the size it was given."""
    for _ in range(3):
        w.still()
        for c in w.clients:
            c.sync()
            for i, s in enumerate(getattr(c, 'shown', ())):
                size, serial = tuple(s.asked()), s.serial()
                if serial == s.last: continue
                s.last = serial; s.ack()
                if size != s.took and all(size): s.attach(c.buffer(*size, s.color), 0, 0); s.damage(0, 0, 99999, 99999); s.took = size
                s.commit()
            c.sync()


def _all(w, what):
    """What was told, where everything is, and what every output shows."""
    _settle(w); w.look(what)
    w.tell('outputs', type='outputs')
    w.tell('windows', 'id', 'title', 'output', 'workspace', 'rect', 'focused', 'visible', 'fullscreen', type='windows')
    for o in w.ask(type='outputs')['outputs']: w.note('picture', _pixels(w.ask(type='screenshot', output=o['id'], cursor=False)))
    if hasattr(w, 'machine'): w.screens(what)


def _known_plugs(w):
    _known_many(w)
    w.known(r'wl_output\d.(mode|geometry|scale|done)|zxdg_output_v1\d.logical_size', 'Rust tells all of every output again when one changes')
    w.known(r'wl_pointer\d+.(enter|leave|motion|frame)', 'what comes under a resting pointer has it at once, in Rust when it moves next')


def plug_windows(w):
    """Windows and a bar on an output that goes and comes back, twice."""
    _known_plugs(w)
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); _window(w, a, 'two'); _all(w, 'one output')
    _comes(w); _all(w, 'another')
    w.act('move-window-to-output-right'); _all(w, 'a window there'); _window(w, a, 'three'); _all(w, 'and a new one')
    w.act('focus-workspace', 'down'); _window(w, a, 'four'); _all(w, 'and one on its second workspace')
    _goes(w); _all(w, 'gone')
    _comes(w); _all(w, 'back')
    w.act('focus-output-left'); _goes(w); _all(w, 'gone, looked at from the other')
    w.act('focus-column-left'); _comes(w); _all(w, 'back again')
plug_windows.env = ENV


def plug_popup(w):
    """A window's popup and menu are open while its output goes, and while another comes."""
    _known_plugs(w)
    a = _program(w, 'a'); _window(w, a, 'one'); _comes(w); w.act('focus-output-right'); s = _window(w, a, 'two'); _all(w, 'two outputs')
    p = _hung(w, a, s); _all(w, 'a popup')
    _goes(w); _all(w, 'its output is gone')
    _comes(w); _all(w, 'and back')
    a.shown.remove(p); p.pop.destroy(); p.xdg.destroy(); p.destroy(); r = w.ask(type='windows')['windows'][-1]['rect']
    w.move(r['x'] + 100, r['y'] + 100); w.button(True); w.still(); a.sync(); m = _popup(w, a, s.xdg, _place(a, 30, 30), grab=True); w.button(False); _all(w, 'a menu')
    _goes(w); _all(w, 'the menu\'s output is gone')
    w.key('b'); _all(w, 'a key')
plug_popup.env = ENV


def plug_fullscreen(w):
    """A fullscreen window on an output that goes; one on the output that stays."""
    _known_plugs(w)
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); _comes(w); w.act('focus-output-right'); s = _window(w, a, 'two'); _window(w, a, 'three'); w.act('focus-column-left'); w.act('toggle-fullscreen'); _all(w, 'all over the second')
    _goes(w); _all(w, 'gone')
    _comes(w); _all(w, 'back')
    s.top.unset_fullscreen(); _all(w, 'not fullscreen')
    first = [o for n, o in sorted(a.outs.items())][0]
    s.top.set_fullscreen(first); _all(w, 'all over the first, as it asked'); _goes(w); _all(w, 'the second is gone'); _comes(w); _all(w, 'the second is back')
plug_fullscreen.env = ENV


def _lock(w):
    c = _program(w, 'locker'); c.locks = c.bind('ext_session_lock_manager_v1'); c.panes = {}; lock = c.locks.lock(); c.lock = lock
    def met(n): s = c.compositor.create_surface(); c.panes[n] = _pane(w, c, s, lock.get_lock_surface(s, c.outs[n]), 0xff2040a0)
    def left(n): s = c.panes.pop(n); c.shown.remove(s); s.of.destroy(); s.destroy()
    c.met, c.left = met, left
    for n in c.outs: met(n)
    return c


def plug_locked(w):
    """Outputs come and go behind a lock: never a glimpse of a window, and the keys stay with the lock."""
    _known_plugs(w); _known_lock(w)
    w.known(r'^locker: wl_keyboard1.leave\(#, wl_surface1\)', 'a surface that the locker destroyed in the same breath is not told of any more')
    a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); _all(w, 'open')
    c = _lock(w); _all(w, 'locked')
    met, c.met = c.met, lambda n: None
    _comes(w); w.note('locked', w.ask(type='locked')); _all(w, 'an output that the lock does not know yet')
    for n in c.outs:
        if n not in c.panes: met(n)
    c.met = met; _all(w, 'now it does'); w.key('a'); _all(w, 'typed')
    _goes(w); w.note('locked', w.ask(type='locked')); _all(w, 'gone'); w.key('b'); _all(w, 'typed again')
    _comes(w); _all(w, 'back')
    _goes(w); c.lock.unlock_and_destroy(); [c.left(n) for n in list(c.panes)]; c.met = lambda n: None; _all(w, 'open again'); _comes(w); _all(w, 'and an output')
plug_locked.env = ENV
