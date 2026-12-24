"""More scenes for compositor-talk.py: presentation, activation, the pointer's
constraints and what else clients ask of a compositor's looks and motion."""
import os, struct, tempfile, time


def _hand(w, name='a'):
    c = w.client(name); c.seat = c.bind('wl_seat'); c.kb = c.seat.get_keyboard(); c.ptr = c.seat.get_pointer()
    return c


def _attempt(w, name, f, *binds):
    """A client of its own that does one thing, right or wrong."""
    c = _hand(w, name); c.objects = [c.bind(b) for b in binds]
    s = c.window(name); c.log.clear()
    try: f(c, s, *c.objects)
    except Exception as e: c.log.append(f'{type(e).__name__} {e}')
    w.look(name)
    c.sock.close(); w.clients.remove(c); time.sleep(.05)


def _fill(c, s, w=300, h=200, color=0xff884422, format=0): s.attach(c.buffer(w, h, color, format), 0, 0); s.damage_buffer(0, 0, w, h)


def presentation(w):
    w.known(r'(wl_keyboard1.leave|wl_surface1.leave)', 'Rust also tells what a destroyed surface leaves')
    w.known(r'wl_buffer6.release|wp_presentation_feedback7.discarded', 'Rust lets go of a frame a part never showed only when its window commits')
    a = _hand(w); p = a.bind('wp_presentation'); a.out = a.registry.bind(a.outputs[0], 'wl_output', 4)
    w.look('bound')
    s = a.window('a'); w.fresh()
    p.feedback(s); s.commit(); w.look('a commit of nothing')
    _fill(a, s); p.feedback(s); p.feedback(s); s.commit(); w.look('two for one frame')
    p.feedback(s); s.top.destroy(); s.xdg.destroy(); s.destroy(); w.look('gone before it was committed')
    b = a.window('b'); w.fresh(); w.act('focus-workspace', 'down'); w.fresh()
    _fill(a, b); p.feedback(b); b.commit(); w.look('nobody sees it')
    _fill(a, b); p.feedback(b); b.commit(); w.look('and it is passed over')
    w.act('focus-workspace', 'up'); w.look('seen')
    t = a.compositor.create_surface(); sub = a.bind('wl_subcompositor').get_subsurface(t, b)
    _fill(a, t, 20, 20); p.feedback(t); t.commit(); w.look('held back')
    _fill(a, t, 20, 20); p.feedback(t); t.commit(); w.look('and again')
    b.commit(); w.look('let go')
    p.destroy(); w.look('without it')


def one_color(w):
    a = _hand(w); s = a.window('a'); m = a.bind('wp_single_pixel_buffer_manager_v1'); v = a.bind('wp_viewporter').get_viewport(s); w.fresh()
    full = 0xffffffff
    def color(name, *rgba):
        b = m.create_u32_rgba_buffer(*rgba); s.attach(b, 0, 0); s.damage_buffer(0, 0, 1, 1); s.commit(); w.look(name); w.shot(name); return b
    v.set_destination(400, 300)
    b = color('red', full, 0, 0, full); b.destroy(); w.look('forgotten'); w.shot('still red')
    color('half', 0x40000000, 0x20000000, 0x10000000, 0x80000000); color('odd', 0x12345678, 0x01020304, 0x00ffffff, 0x20000000)
    color('nothing', 0, 0, 0, 0); color('nearly', full, full, full, full - 1); color('dark', 0, 0, 0, full)
    v.set_source(0, 0, 1, 1); s.commit(); w.shot('cropped')
    m.destroy(); v.destroy(); s.commit(); w.look('one pixel'); w.shot('one pixel')
one_color.config = '[animation]\nenabled = false\n'


def activation(w):
    w.known(r'^b: wl_pointer1.(enter|frame)', 'when the client under the pointer dies, Rust tells the one that moves there only when the pointer moves')
    a, b = _hand(w), _hand(w, 'b')
    for c in (a, b): c.act = c.bind('xdg_activation_v1')
    sa, sb = a.window('a'), b.window('b'); w.fresh()
    def token(c, serial=None, surface=None, app=None):
        t = c.act.get_activation_token()
        if serial is not None: t.set_serial(serial, c.seat)
        if surface: t.set_surface(surface)
        if app: t.set_app_id(app)
        t.commit(); c.sync(); x = c.last.get((t.label, 'done'), [''])[0]; t.destroy()
        c.log[:] = [l for l in c.log if '.done(' not in l]
        w.note('a token', len(x) > 8); return x
    a.act.activate('nonsense', sa); w.look('nonsense')
    x = token(a); a.act.activate(x, sa); w.look('without a serial')
    w.key('x'); w.fresh(); n = b.value('wl_keyboard', 'key')
    x = token(a, n); a.act.activate(x, sa); w.look("another's serial")
    x = token(b, n + 1000); a.act.activate(x, sa); w.look('no such serial')
    x = token(b, n, sb, 'b'); a.act.activate(x, sa); w.look('after a key')
    x2 = x; w.act('focus-column', 'right'); w.fresh(); a.act.activate(x2, sa); w.look('used twice')
    w.move(300, 300); w.button(True); w.button(False); w.fresh(); n = a.value('wl_pointer', 'button')
    x = token(a, n); b.act.activate(x, sb); w.look('after a click')
    x = token(a, a.value('wl_pointer', 'enter')); a.act.activate(x, sa); w.look('after no more than an enter')
    t = a.act.get_activation_token(); t.commit(); a.sync(); a.log.clear(); t.set_app_id('late'); w.look('too late')
def activation_errors(w):
    def twice(c, s, m): t = m.get_activation_token(); t.commit(); c.sync(); c.log.clear(); t.commit()
    def serial(c, s, m): t = m.get_activation_token(); t.commit(); c.sync(); c.log.clear(); t.set_serial(1, c.seat)
    def surface(c, s, m): t = m.get_activation_token(); t.commit(); c.sync(); c.log.clear(); t.set_surface(s)
    def fine(c, s, m): t = m.get_activation_token(); t.commit(); c.sync(); c.log.clear(); t.destroy(); m.destroy()
    for f in (twice, serial, surface, fine): _attempt(w, f.__name__, f, 'xdg_activation_v1')


def partly(w):
    """A surface that lets only some of itself show."""
    a = _hand(w); s = a.window('a'); m = a.bind('wp_alpha_modifier_v1'); v = m.get_surface(s); w.fresh()
    def at(factor): v.set_multiplier(factor); s.commit(); w.look(f'{factor:x}'); w.shot(f'{factor:x}')
    for f in (0x80000000, 0xffffffff, 0x00400000, 0, 0xfeffffff, 0x33333333): at(f)
    v.set_multiplier(0xffffffff); w.shot('not yet'); s.commit(); w.shot('now')
    at(0x80000000); v.destroy(); w.shot('not yet'); s.commit(); w.shot('whole')
    v = m.get_surface(s); t = a.compositor.create_surface(); sub = a.bind('wl_subcompositor').get_subsurface(t, s); sub.set_position(10, 10)
    _fill(a, t, 60, 60); t.commit(); m.get_surface(t).set_multiplier(0x90000000); t.commit(); s.commit(); w.look('a part'); w.shot('a part')
    at(0x80000000)
partly.config = '[animation]\nenabled = false\n'


def partly_errors(w):
    def twice(c, s, m): m.get_surface(s); m.get_surface(s)
    def gone(c, s, m): t = c.compositor.create_surface(); v = m.get_surface(t); t.destroy(); c.sync(); c.log.clear(); v.set_multiplier(1)
    def dropped(c, s, m): t = c.compositor.create_surface(); v = m.get_surface(t); t.destroy(); c.sync(); c.log.clear(); v.destroy()
    def again(c, s, m): m.get_surface(s).destroy(); m.get_surface(s)
    for f in (twice, gone, dropped, again): _attempt(w, f.__name__, f, 'wp_alpha_modifier_v1')


def content(w):
    def kinds(c, s, m):
        t = m.get_surface_content_type(s)
        for k in range(4): t.set_content_type(k); s.commit()
        t.destroy(); m.get_surface_content_type(s)
    def twice(c, s, m): m.get_surface_content_type(s); m.get_surface_content_type(s)
    def gone(c, s, m): x = c.compositor.create_surface(); t = m.get_surface_content_type(x); x.destroy(); t.set_content_type(1); t.destroy()
    for f in (kinds, twice, gone): _attempt(w, f.__name__, f, 'wp_content_type_manager_v1')


def drift(w):
    a, b = _hand(w), _hand(w, 'b')
    for c in (a, b): c.rel = c.bind('zwp_relative_pointer_manager_v1').get_relative_pointer(c.ptr)
    a.window('a'); b.window('b'); w.move(300, 300); w.fresh()
    w.move(310, 320); w.look('moved'); w.move(310, 320); w.look('not moved'); w.move(900, 300); w.look('to b'); w.move(890.5, 299.25); w.look('back a little')
    w.move(640, 2); w.look('off'); w.move(300, 300); w.look('on'); b.rel.destroy(); w.move(900, 300); w.look('to b, who does not care'); w.move(901, 300); w.look('there')


def _region(c, *rects):
    r = c.compositor.create_region()
    for x in rects: r.add(*x)
    return r


def tethers(w):
    """The pointer locked and confined, for good and once."""
    a, b = _hand(w), _hand(w, 'b')
    for c in (a, b): c.rel = c.bind('zwp_relative_pointer_manager_v1').get_relative_pointer(c.ptr); c.hold = c.bind('zwp_pointer_constraints_v1')
    sa = a.window('a'); b.window('b'); w.move(300, 300); w.fresh()
    l = a.hold.lock_pointer(sa, a.ptr, None, 2); w.look('locked'); w.move(400, 350); w.look('it stands'); w.move(900, 300); w.look('and stands')
    l.set_cursor_position_hint(5, 5); sa.commit(); w.button(True); w.button(False); w.look('clicked'); l.destroy(); w.look('let go')
    w.move(320, 300); w.look('moves'); w.move(900, 300); w.fresh()
    l = a.hold.lock_pointer(sa, a.ptr, None, 1); w.look('not there yet'); w.move(300, 300); w.look('caught'); l.destroy(); w.fresh()
    w.move(300, 300); c = a.hold.confine_pointer(sa, a.ptr, None, 2); w.look('confined'); w.move(310, 310); w.look('inside'); w.move(900, 300); w.look('not out'); w.move(310, 790); w.look('nor down')
    c.set_region(_region(a, (0, 0, 100, 100))); w.move(320, 320); w.look('not yet'); sa.commit(); w.move(330, 330); w.look('from outside the region'); c.destroy(); w.fresh()
    w.move(60, 60); w.fresh(); c = a.hold.confine_pointer(sa, a.ptr, _region(a, (0, 0, 100, 100)), 2); w.look('to a corner'); w.move(90, 95); w.look('in it'); w.move(300, 80); w.look('along its edge'); w.move(400, 400); w.look('at its end')
    c.destroy(); w.move(400, 400); w.look('free')


def tether_left(w):
    """The locked window's workspace is left, and come back to."""
    w.known(r'^a: (wl_pointer1|zwp_)', 'Rust keeps the pointer locked to a window nobody sees any more')
    a = _hand(w); a.hold = a.bind('zwp_pointer_constraints_v1'); s = a.window('a'); w.move(300, 300); w.fresh(); a.hold.lock_pointer(s, a.ptr, None, 1); w.look('locked')
    w.act('focus-workspace', 'down'); w.look('left'); w.move(301, 301); w.look('moved'); w.note('pointer', 'ok'); w.act('focus-workspace', 'up'); w.look('back')


def tether_errors(w):
    def twice(c, s, m): m.lock_pointer(s, c.ptr, None, 2); m.confine_pointer(s, c.ptr, None, 2)
    def after(c, s, m): m.lock_pointer(s, c.ptr, None, 2).destroy(); m.confine_pointer(s, c.ptr, None, 2)
    def gone(c, s, m): x = c.compositor.create_surface(); l = m.lock_pointer(x, c.ptr, None, 2); x.destroy(); l.set_region(None); l.set_cursor_position_hint(1, 1); l.destroy()
    for f in (twice, after, gone): _attempt(w, f.__name__, f, 'zwp_pointer_constraints_v1')


def dialogs(w):
    w.known(r'xdg_(surface|toplevel)[23].configure\((#|622, 776, \[4, 5|622, 776, \[5, 6)', 'Rust also tells sizes a new window will not have')
    w.known(r'wl_buffer3.release', 'Rust keeps the buffer of a window that is gone')
    a = _hand(w); m = a.bind('xdg_wm_dialog_v1'); a.window('a'); w.fresh()
    def child(name, modal, parent=None):
        s = a.compositor.create_surface(); x = a.shell.get_xdg_surface(s); t = x.get_toplevel(); t.set_title(name); d = m.get_xdg_dialog(t)
        if parent: t.set_parent(parent)
        if modal: d.set_modal()
        s.commit(); w.look(name); a.sync()
        x.ack_configure(a.value(x.label, 'configure')); _fill(a, s, 200, 100); s.commit(); w.look(name + ', up'); w.tell('windows', 'title', 'floating', type='windows')
        return s, x, t, d
    child('no more than a dialog', False); s, x, t, d = child('a modal one', True)
    d.unset_modal(); w.look('changed its mind'); w.tell('windows', 'title', 'floating', type='windows'); d.destroy(); m.get_xdg_dialog(t); w.look('anew')
    t.destroy(); w.look('gone')
dialogs.config = '[animation]\nenabled = false\n'


def dialog_errors(w):
    def twice(c, s, m): m.get_xdg_dialog(s.top); m.get_xdg_dialog(s.top)
    def again(c, s, m): m.get_xdg_dialog(s.top).destroy(); m.get_xdg_dialog(s.top); m.destroy()
    for f in (twice, again): _attempt(w, f.__name__, f, 'xdg_wm_dialog_v1')


def hauling(w):
    """Floating windows moved and resized by their own frame."""
    a, b = _hand(w), _hand(w, 'b'); sb = b.window('b'); sa = a.window('a', size=(300, 200)); w.act('toggle-floating'); w.fresh()
    w.known(r'^a: wl_pointer1.(enter|leave|frame|motion)|^b: wl_pointer1.(enter|frame)', 'Rust notices only when the pointer moves again what is under it after a hold')
    def answer(size=None):
        a.sync(); n = a.last.get((sa.top.label, 'configure'), [300, 200]); x, y = size or n[:2]
        sa.xdg.ack_configure(a.value(sa.xdg.label, 'configure')); _fill(a, sa, x or 300, y or 200); sa.commit(); w.still(); a.sync()
    def where(what): w.note(what, ''); w.tell('windows', 'title', 'rect', 'floating', type='windows')
    answer(); w.fresh(); where('floats')
    r = next(x for x in w.ask(type='windows')['windows'] if x['title'] == 'a')['rect']; x, y = r['x'] + 20, r['y'] + 10
    def press(dx=0, dy=0): w.move(x + dx, y + dy); w.button(True); a.sync(); return a.value('wl_pointer', 'button')
    n = press(); w.fresh(); sa.top.move(a.seat, n); w.look('taken'); w.move(x + 50, y + 30.6); w.look('moved'); where('moved'); w.shot('moved', cursor=True); w.move(x - 2000, y); w.look('far'); where('far')
    w.button(True, 'right'); w.look('another button ends it'); w.move(x, y); w.look('no more'); where('stays'); w.button(False, 'right'); w.button(False); w.look('up')
    r = next(x for x in w.ask(type='windows')['windows'] if x['title'] == 'a')['rect']; x, y = r['x'] + r['width'] - 5, r['y'] + 10
    n = press(); w.fresh(); sa.top.resize(a.seat, n, 10); w.look('by its corner'); w.move(x + 40, y + 60); w.look('grows'); w.move(x + 60, y + 70); w.look('not told yet'); answer(); w.move(x + 61, y + 71); w.look('told the next'); answer(); where('sized'); w.shot('sized', cursor=True)
    w.button(False); w.look('let go'); answer(); where('in the end'); w.shot('in the end')
    for e, name in ((4, 'left'), (1, 'top'), (5, 'top left'), (9, 'top right'), (6, 'bottom left'), (2, 'bottom'), (8, 'right')):
        r = next(x for x in w.ask(type='windows')['windows'] if x['title'] == 'a')['rect']; x, y = r['x'] + 100, r['y'] + 60
        n = press(); w.fresh(); sa.top.resize(a.seat, n, e); w.move(x + 13, y + 7); w.look(name); w.shot(name, cursor=True); answer(); w.button(False); w.look(name + ', let go'); answer(); where(name)


def haul_wishes(w):
    """What asks for a hold that is not to be had."""
    w.known(r'^a: (wl_keyboard1.leave|wl_pointer1.(enter|leave|frame))', 'Rust also tells a surface that is gone')
    a, b = _hand(w), _hand(w, 'b'); sb = b.window('b'); sa = a.window('a', size=(300, 200)); w.act('toggle-floating'); a.sync(); sa.xdg.ack_configure(a.value(sa.xdg.label, 'configure')); sa.commit(); w.fresh()
    def where(what): w.look(what); w.tell('windows', 'title', 'rect', type='windows')
    r = next(x for x in w.ask(type='windows')['windows'] if x['title'] == 'a')['rect']; x, y = r['x'] + 20, r['y'] + 20
    w.move(x, y); w.fresh(); sa.top.move(a.seat, 1); w.move(x + 9, y); where('nothing is pressed'); w.move(x, y)
    w.button(True); a.sync(); n = a.value('wl_pointer', 'button'); sa.top.move(a.seat, n + 1000); w.move(x + 9, y); where('no such press'); w.button(False); sa.top.move(a.seat, n); w.move(x, y); where('it is over')
    w.button(True); a.sync(); n = a.value('wl_pointer', 'button'); sb.top.move(b.seat, n); w.move(x + 9, y); where("another's press"); sa.top.resize(a.seat, n, 0); w.move(x + 11, y); where('no edge'); w.button(False)
    w.move(100, 100); w.button(True); b.sync(); n = b.value('wl_pointer', 'button'); sb.top.move(b.seat, n); w.move(140, 100); where('one that does not float'); w.button(False)
    w.move(x, y); w.button(True); a.sync(); n = a.value('wl_pointer', 'button'); w.fresh(); sa.top.move(a.seat, n); w.move(x + 5, y + 5); w.fresh(); w.act('focus-workspace', 'down'); w.look('its workspace is left'); w.move(x + 90, y); w.act('focus-workspace', 'up'); where('and come back to'); w.button(False); w.look('up')
    w.move(x + 30, y); w.button(True); a.sync(); n = a.value('wl_pointer', 'button'); w.fresh(); sa.top.move(a.seat, n); w.move(x + 35, y + 5); w.fresh(); sa.top.destroy(); sa.xdg.destroy(); sa.destroy(); w.look('it closes'); w.move(x + 90, y); w.button(False); w.look('up')


def _table(n=1536, pipe=False):
    data = b'\x11' * n
    if pipe: r, wr = os.pipe(); os.write(wr, data); os.close(wr); return r
    fd = os.memfd_create('gamma'); os.write(fd, data); return fd


def gamma(w):
    a, b = _hand(w), _hand(w, 'b')
    for c in (a, b): c.outs = [c.registry.bind(n, 'wl_output', 4) for n in c.outputs]; c.gamma = c.bind('zwlr_gamma_control_manager_v1')
    w.fresh(); x = a.gamma.get_gamma_control(a.outs[0]); y = b.gamma.get_gamma_control(b.outs[1]); w.look('one each')
    def give(g, fd): g.set_gamma(fd); os.close(fd)
    give(x, _table()); w.look('set'); z = b.gamma.get_gamma_control(b.outs[0]); w.look('taken over'); give(x, _table()); w.look('of no use'); x.destroy(); give(z, _table(pipe=True)); w.look('from a pipe')
    z.destroy(); z = b.gamma.get_gamma_control(b.outs[0]); w.look('anew'); give(z, _table(100)); w.look('too short')
gamma.flags = ('--outputs', '2')


def gamma_errors(w):
    def size(n, pipe=False):
        def f(c, s, m): g = m.get_gamma_control(c.registry.bind(c.outputs[0], 'wl_output', 4)); fd = _table(n, pipe); g.set_gamma(fd); os.close(fd)
        return f
    for n in (0, 1535, 1537, 1536, 4000):
        for pipe in (False, True): _attempt(w, f'{n} bytes {"from a pipe" if pipe else ""}', size(n, pipe), 'zwlr_gamma_control_manager_v1')


def heads(w):
    a, old = w.client('a'), w.client('old')
    m = a.bind('zwlr_output_manager_v1'); n = old.bind('zwlr_output_manager_v1', 1); w.look('bound')
    w.note('scale', w.ask(type='output_scale', output=1, scale=1.5)); w.look('scaled'); w.note('scale', w.ask(type='output_scale', output=1, scale=1)); w.look('and back')
    s = a.value('zwlr_output_manager_v1', 'done'); one, two = [t for t in a.things.values() if t.iface == 'zwlr_output_head_v1'][:2]
    c = m.create_configuration(s); h = c.enable_head(one); h.set_scale(2); h.set_custom_mode(800, 600, 0); h.set_position(3, 3); h.set_transform(1); c.disable_head(two); c.apply(); w.look('applied')
    w.tell('outputs', type='outputs'); c.destroy()
    c = m.create_configuration(s - 1); c.test(); w.look('tested'); c.destroy(); one.release(); w.look('released'); w.note('scale', w.ask(type='output_scale', output=1, scale=2)); w.look('scaled')
    m.stop(); w.look('stopped'); w.note('scale', w.ask(type='output_scale', output=2, scale=2)); w.look('scaled')
heads.flags = ('--outputs', '2')


def head_errors(w):
    def used(f):
        def g(c, s, m): c.sync(); one = next(t for t in c.things.values() if t.iface == 'zwlr_output_head_v1'); x = m.create_configuration(1); x.test(); c.sync(); c.log.clear(); f(x, one)
        return g
    for name, f in (('test', lambda x, h: x.test()), ('apply', lambda x, h: x.apply()), ('enable', lambda x, h: x.enable_head(h)), ('disable', lambda x, h: x.disable_head(h)), ('destroy', lambda x, h: x.destroy())): _attempt(w, name + ' after a test', used(f), 'zwlr_output_manager_v1')
