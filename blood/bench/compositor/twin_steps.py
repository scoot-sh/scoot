"""The steps of twin-storm.py: what programs, a user and scootctl do, each a name and
plain values, and a drawing of sessions from a number. What a step makes is called by the
step's own name, so a session stays a session when others of its steps are left out."""
import json, os, random, struct, time

COLORS = (0xff336699, 0xffcc8844, 0xff44aa55, 0xff9955bb, 0xffbb3344, 0x8020a0c0)
# Each binds another seat: a wheel is told in other words before 5, 6, 8 and 9.
CLIENTS = {'a': 9, 'b': 6, 'c': 7, 'd': 4}
BASE = '[virtual_input]\nenabled = true\n[animation]\nenabled = false\n'
CONFIGS = [
    BASE, BASE + '[layout]\ngap = 0\n', BASE + '[layout]\ngap = 24\ncolumn_widths = [0.3, 0.6]\n[appearance]\nfocus_ring_width = 2\n',
    BASE + '[floating]\nauto = false\n', BASE + '[[window_rule]]\nmatch_app_id = "w1*"\nfloat = true\nsize = [300, 200]\n',
    BASE + '[binds]\n"super+x" = "toggle-floating"\n"F6" = "focus-column left"\n', BASE + '[binds]\n"super+x" = "toggle-floating"\n',
    BASE + '[appearance]\nbackground_color = "#203040"\ncorner_radius = 0\n', BASE + '[layout]\ngap = "wide"\n', BASE + '[output]\nscale = 1.5\n',
]


class Skip(Exception):
    """What the step is about is not there."""


class Room:
    """One compositor, and what the steps made in it."""

    def __init__(self, w, Knows):
        self.w, self.Knows, self.made, self.clients, self.knows, self.at, self.down = w, Knows, {}, {}, {}, (0, 0), set()
        self.pressed, self.menus, self.gone, self.icons, self.count, self.pressed_at, self.asked, self.latest = None, False, {}, [], 0, 0, {}, {}
        self.bar = self.client('bar', 7)

    def client(self, name, seat):
        c = self.w.client(name); c.patience = 60; c.serials, c.pressed, c.entered = [0], 0, 0
        self.everybody.append(c); self.clients[name] = c; self.knows[name] = self.Knows(c)
        for iface, attr in (('wl_compositor', 'compositor'), ('wl_subcompositor', 'subs'), ('wl_shm', 'shm'), ('xdg_wm_base', 'shell'), ('zwlr_layer_shell_v1', 'layers'), ('wl_data_device_manager', 'data'),
                            ('zwp_primary_selection_device_manager_v1', 'primary'), ('wp_fractional_scale_manager_v1', 'scales'), ('xdg_wm_dialog_v1', 'dialogs'), ('zxdg_decoration_manager_v1', 'frames'),
                            ('wp_viewporter', 'views'), ('ext_session_lock_manager_v1', 'locks'), ('zwp_text_input_manager_v3', 'texts'), ('zwp_input_method_manager_v2', 'methods')): setattr(c, attr, c.bind(iface))
        c.outs = {}; c.fresh_outs = lambda: self.outputs(c)
        c.outputs_seen = 0; self.outputs(c)
        c.seat = c.bind('wl_seat', seat); c.hand = c.seat.get_pointer(); c.keys = c.seat.get_keyboard()
        c.device = c.data.get_data_device(c.seat); c.second = c.primary.get_device(c.seat)
        if name == 'bar':
            c.spaces = c.bind('ext_workspace_manager_v1'); c.list = c.bind('ext_foreign_toplevel_list_v1'); c.dock = c.bind('zwlr_foreign_toplevel_manager_v1')
            c.far = c.bind('zwlr_virtual_pointer_manager_v1'); c.typing = c.bind('zwp_virtual_keyboard_manager_v1')
        return c

    def outputs(self, c):
        """Binds the outputs that came, lets go of those that went, as programs do."""
        for thing, name, v in c.got:
            if thing is not c.registry: continue
            if name == 'global' and v[1] == 'wl_output' and v[0] not in c.outs:
                o = c.outs[v[0]] = c.registry.bind(v[0], 'wl_output', 4); c.outputs_seen += 1; o.label = f'screen{c.outputs_seen}'
            elif name == 'global_remove' and v[0] in c.outs: o = c.outs.pop(v[0]); self.knows[c.name].forget(o.label); o.release()

    def within(self, x, y): return any(o['rect']['x'] <= x < o['rect']['x'] + o['rect']['width'] and o['rect']['y'] <= y < o['rect']['y'] + o['rect']['height'] for o in self.w.ask(type='outputs')['outputs'])

    def on(self):
        """The name of what the pointer is on."""
        return next((v[0].split('.')[0] for k in self.knows.values() for l, v in k.now.items() if l.startswith('wl_pointer') and type(v) is tuple), None)

    def seen(self, x): return any(v.get('app_id') == x.name and v.get('visible') for v in self.w.ask(type='windows')['windows'])

    def fresh(self):
        """Whether the last press was just now. In Rust one is good for ten seconds, in Blood while it is held: PARITY.md."""
        return self.count - self.pressed_at <= 6

    def refused(self, who):
        """Whether who was dropped on had not said that it takes it."""
        c = self.clients[who]; return not getattr(c, 'takes', (None, 0))[0] or not c.takes[1]

    def of(self, name, kind=None):
        x = self.made.get(name)
        if x is None or x.client.gone or kind and x.kind != kind: raise Skip
        return x

    def who(self, name):
        c = self.clients.get(name)
        if c is None:
            if name not in CLIENTS: raise Skip
            c = self.client(name, CLIENTS[name]); self.w_sync(c)
        if c.gone: raise Skip
        return c

    def w_sync(self, c):
        c.sync(); self.outputs(c); self.knows[c.name].hear()

    def meet(self):
        """Hands on what each has heard; whether that was anything."""
        said = False
        for c in self.clients.values():
            while c.hear(0): pass
            self.outputs(c); said |= bool(c.got)
            for thing, name, v in c.got:
                if name == 'send' and v[1] is not None:
                    try: os.write(v[1], f'{c.name} gives {v[0]}'.encode())
                    except OSError: pass
                    os.close(v[1]); v[1] = None
            self.knows[c.name].hear()
            # A field is given up with the keyboard, and asked for anew with it.
            if getattr(c, 'came', False) and getattr(c, 'writes', False): self.write(c)
            c.came = False
        return said

    def write(self, c): c.text.enable(); c.text.set_cursor_rectangle(10, 10, 2, 20); c.text.commit()

    def rest(self):
        """Until everybody has heard all there is."""
        while self.icons and not self.down:
            c, i = self.icons.pop()
            if not c.gone: i.destroy(); self.knows[c.name].forget(i.label)
        for _ in range(4):
            for c in self.clients.values(): c.sync()
            self.w.still(20)
            if not self.meet(): break
            for x in [x for x in self.made.values() if getattr(x, 'pop' if x.kind == 'popup' else 'shell', None) is not None and getattr(x.pop if x.kind == 'popup' else x.shell, 'over', False)]: self.close(x)

    def lift(self):
        """Lets go of every button: before what they were pressed on is gone, and before a lock.
        Rust hands them on to what is there then, Blood to nobody (PARITY.md)."""
        for b in sorted(self.down): do_far(self, '', 'button', 0x112, 0) if b == 'far' else do_button(self, '', b, False)

    def close(self, x):
        """Menus go from the last to the first, as the protocol has it, and before their window; so do parts."""
        for y in [y for y in self.made.values() if y.kind in ('popup', 'part') and y.over is x]: self.close(y)
        if x.name not in self.made or x.client.gone: return
        if x.name == self.pressed: self.lift()
        for t in x.late.values(): t.destroy(); self.knows[x.client.name].forget(t.label)
        x.late = {}
        if x.kind == 'window':
            if getattr(x, 'dialog', None): x.dialog.destroy()
            x.top.destroy(); x.shell.destroy()
        elif x.kind == 'popup': x.pop.destroy(); x.shell.destroy()
        else: x.shell.destroy()
        if getattr(x, 'scale', None): x.scale.destroy()
        x.s.destroy(); self.drop(x)
        # Rust shows a part that is gone until its window's next commit: RUST-BUGS.md S66.
        while x.kind == 'part' and x.over.name in self.made: x = x.over; x.s.commit()

    def play(self, step):
        n, verb, *args = step; self.count += 1; self.verb = verb
        # Which press each program knew before the last step.
        self.before = self.latest; self.latest = {c: c.pressed for c in self.clients.values()}
        # It closes after ten seconds by the clock, and these two need not be equally slow.
        if getattr(self, 'cycled', self.count) < self.count - 5: del self.cycled; self.w.ask(type='action', action='switcher', step='cancel')
        try: globals()['do_' + verb](self, n, *args)
        except Skip: return False
        return True

    def drop(self, x):
        """Everything about `x` is gone from the client's side."""
        self.gone[x.name] = x
        for t in x.things: self.knows[x.client.name].forget(t.label)
        for k in [k for k, y in self.made.items() if y is x]: del self.made[k]


class Made:
    def __init__(self, room, name, kind, client, **things):
        self.kind, self.client, self.name, self.things, self.serial, self.late = kind, client, name, [], None, {}
        for k, t in things.items():
            setattr(self, k, t)
            if hasattr(t, 'label'): t.label = f'{name}.{k}'; self.things.append(t)
        room.made[name] = self


def fill(x, w, h, color=None):
    c = x.client; x.color = color or getattr(x, 'color', COLORS[0]); b = c.buffer(w, h, x.color); x.size, x.filled = (w, h), c.sent; x.drawn = getattr(x, 'drawn', 0) + 1; b.label = f'{x.name}.picture{x.drawn}'
    x.s.attach(b, 0, 0); x.s.damage_buffer(0, 0, w, h)


def waits(x):
    """Whether a part's picture is kept until what it hangs off commits."""
    of, y = None, x
    while y.kind == 'part':
        if not y.free: of = y.over
        y = y.over
    return of is not None and hasattr(x, 'filled') and getattr(of.s, 'committed', 0) < x.filled


def answers(x, how):
    """Takes the size it was told last, or the one before that first."""
    shell = x.shell
    told = getattr(shell, 'told', [])
    if how == 'older' and len(told) > 1: shell.ack_configure(told[-2])
    if told: shell.ack_configure(told[-1]); shell.told = []; x.ready = True
    if not getattr(x, 'ready', False): raise Skip


def do_nothing(r, n): pass


# Windows.

def do_window(r, n, who, title, w, h, over=None, modal=False, early=False):
    c = r.who(who); s = c.compositor.create_surface(); shell = c.shell.get_xdg_surface(s); top = shell.get_toplevel()
    x = Made(r, n, 'window', c, s=s, shell=shell, top=top); x.color, x.wish = COLORS[len(r.made) % 5], (w, h); s.label = n
    x.scale = c.scales.get_fractional_scale(s); x.scale.label = n + '.scale'; x.things.append(x.scale)
    top.set_title(title); top.set_app_id(n)
    if over in r.made and r.made[over].kind == 'window' and r.made[over].client is c: top.set_parent(r.made[over].top)
    if modal: x.dialog = c.dialogs.get_xdg_dialog(top); x.dialog.set_modal()
    s.commit()
    if early: return
    c.sync(); r.w.still(20); r.meet(); do_draw(r, n, n, 'told')


def do_draw(r, n, name, how, w=0, h=0):
    x = r.of(name)
    if x.kind not in ('window', 'layer', 'popup', 'pane') or getattr(x, 'asleep', False): raise Skip
    # One that no output shows may know of an older size in Blood: PARITY.md.
    # And one that comes back unseen keeps its old size in Rust: RUST-BUGS.md S87.
    if x.kind == 'window' and (getattr(x, 'up', False) or getattr(x, 'woken', False)) and not r.seen(x): raise Skip
    if how != 'again': answers(x, how)
    elif not getattr(x, 'ready', False): raise Skip
    # Small, or Blood would learn that it does not get smaller; Rust has not asked it (S68).
    if getattr(x, 'woken', False): w, h = 100, 90
    told = getattr(x.top if x.kind == 'window' else x.shell if x.kind != 'popup' else x.pop, 'size', None) or (0, 0)
    size = (w, h) if w else (told[0] or getattr(x, 'wish', (300, 200))[0], told[1] or getattr(x, 'wish', (300, 200))[1])
    if min(size) <= 0 or max(size) > 4000: raise Skip
    fill(x, *size); x.s.commit(); x.up = True; x.apart = False


def do_still(r, n, name):
    """Asks when to draw next, with nothing new to show."""
    x = r.of(name)
    # Before it shows anything only Rust answers: PARITY.md.
    if not getattr(x, 'up', False): raise Skip
    r.asked[n] = x; cb = x.s.frame(); cb.label = n; x.s.commit()


def do_hide(r, n, name):
    x = r.of(name, 'window')
    # Rust leaves the menus of a hidden window up; its program takes them down.
    for y in [y for y in r.made.values() if y.kind == 'popup' and y.over is x]: r.close(y)
    y = r.made.get(r.pressed)
    while y is not None and y.kind == 'part': y = y.over
    if y is x: r.lift()
    # Of one that is both fullscreen and maximized Rust keeps the second: RUST-BUGS.md S73.
    if any(v.get('app_id') == name and v.get('fullscreen') for v in r.w.ask(type='windows')['windows']): x.top.unset_maximized()
    # Its limits go with its picture, as the protocol has it; in Rust they stay: RUST-BUGS.md S70.
    if getattr(x, 'sized', False): x.top.set_min_size(0, 0); x.top.set_max_size(0, 0); x.s.commit(); x.top.set_title('sized by ' + n); x.sized = False
    x.s.attach(None, 0, 0); x.s.commit(); x.ready = x.up = False; x.asleep = True


def do_rewake(r, n, name):
    """A hidden window asks to be shown once more. Rust has answered that already as it was hidden,
    and says nothing now: RUST-BUGS.md S68. It may have said 0 by 0, and forgets the name."""
    x = r.of(name, 'window')
    if getattr(x, 'up', False): raise Skip
    x.asleep = False; x.woken = True; x.top.set_title('title ' + name); x.top.set_app_id(name); x.s.commit()


def do_close(r, n, name):
    x = r.of(name)
    if x.kind not in ('window', 'popup', 'layer', 'part', 'pane'): raise Skip
    r.close(x)


def do_wish(r, n, name, what, *args):
    x = r.of(name, 'window')
    # Rust forgets the name of a window that shows nothing, and tells so with the next change.
    if getattr(x, 'asleep', False): raise Skip
    if what == 'fullscreen': outs = list(x.client.outs.values()); x.top.set_fullscreen(outs[args[0] % len(outs)] if args and args[0] >= 0 and outs else None)
    elif what == 'modal':
        if not getattr(x, 'dialog', None): x.dialog = x.client.dialogs.get_xdg_dialog(x.top)
        (x.dialog.set_modal if args[0] else x.dialog.unset_modal)()
    elif what == 'geometry': x.shell.set_window_geometry(*args); x.s.commit()
    elif what in ('set_min_size', 'set_max_size'):
        # Rust looks at these when the title changes, the app id or the parent: RUST-BUGS.md S70.
        getattr(x.top, what)(*args); x.s.commit(); x.top.set_title('sized by ' + n); x.sized = True
    elif what == 'frame':
        if getattr(x, 'frame', None) is None: raise Skip
        x.frame.set_mode(args[0])
    else: getattr(x.top, what)(*args)


def do_haul(r, n, name, edges):
    """The window asks to be moved, or pulled at its edges, by the button that is down."""
    x = r.of(name, 'window'); c = x.client
    # One as large as its screen, or larger than what panels leave of it, is asked to fit with each
    # picture, and Rust forgets the pull: RUST-BUGS.md S75.
    mine = [w['rect'] for w in r.w.ask(type='windows')['windows'] if w.get('app_id') == name]
    if edges and not getattr(x, 'up', False): raise Skip
    if edges and any(x.size[0] > m['width'] or x.size[1] > m['height'] or m['height'] >= o['rect']['height'] or m['width'] >= o['rect']['width'] for m in mine for o in r.w.ask(type='outputs')['outputs']): raise Skip
    r.hauled = r.pressed_at
    x.top.move(c.seat, c.pressed) if edges == 0 else x.top.resize(c.seat, c.pressed, edges)


# What a program may ask for whenever it likes: before a window has its picture, while it is hidden, and again.

def tool(c, iface):
    if not hasattr(c, 'tools'): c.tools = {}
    if iface not in c.tools: c.tools[iface] = c.bind(iface)
    return c.tools[iface]


LATE = {
    'frame': (lambda x: x.client.frames.get_toplevel_decoration(x.top), lambda t, k: t.unset_mode() if k == 0 else t.set_mode(k)),
    'fraction': (lambda x: x.client.scales.get_fractional_scale(x.s), None),
    'view': (lambda x: x.client.views.get_viewport(x.s), lambda t, k: t.set_destination(*((-1, -1), (150, 120), (260, 90))[k])),
    'alpha': (lambda x: tool(x.client, 'wp_alpha_modifier_v1').get_surface(x.s), lambda t, k: t.set_multiplier((0xffffffff, 0x80000000, 0)[k])),
    'content': (lambda x: tool(x.client, 'wp_content_type_manager_v1').get_surface_content_type(x.s), lambda t, k: t.set_content_type(k + 1)),
    'awake': (lambda x: tool(x.client, 'zwp_idle_inhibit_manager_v1').create_inhibitor(x.s), None),
}


def do_late(r, n, name, what, k, commits):
    """Makes it, or sets it, or with 3 takes it away."""
    x = r.of(name); t = x.late.get(what)
    if x.kind == 'pane' or what == 'frame' and x.kind != 'window': raise Skip
    if t is None:
        if k == 3: raise Skip
        if what == 'fraction' and getattr(x, 'scale', None): x.scale.destroy(); r.knows[x.client.name].forget(x.scale.label); x.scale = None
        t = x.late[what] = LATE[what][0](x); t.label = f'{n}.{what}'
    elif k == 3:
        t.destroy(); r.knows[x.client.name].forget(t.label); del x.late[what]; x.twice = x.__dict__.get('twice', set()) | {what}
    elif LATE[what][1]: LATE[what][1](t, k)
    else: raise Skip
    # In Rust it is seen who draws the frame only from the next commit.
    # And in Rust some of it counts for a part with its window's commit, before the part's own.
    if (commits or what == 'frame' or x.kind == 'part') and not getattr(x, 'asleep', False): x.s.commit()


def do_present(r, n, name):
    x = r.of(name)
    if not getattr(x, 'up', False): raise Skip
    t = tool(x.client, 'wp_presentation').feedback(x.s); t.label = n; x.s.commit()


def do_icon(r, n, name, icon):
    x = r.of(name, 'window'); m = tool(x.client, 'xdg_toplevel_icon_manager_v1'); i = m.create_icon()
    i.set_name(icon); m.set_icon(x.top, i); i.destroy(); x.s.commit()


def do_activate(r, n, name, real):
    """A token for the press just now, or for none, and its window asks to be in front."""
    x = r.of(name, 'window'); c = x.client; m = tool(c, 'xdg_activation_v1')
    if real and not r.fresh() or getattr(x, 'asleep', False): raise Skip
    t = m.get_activation_token(); t.label = n
    if real: t.set_serial(c.pressed, c.seat)
    t.commit(); c.sync(); r.meet()
    if getattr(t, 'said', None): m.activate(t.said[0], x.s)
    t.destroy()


def do_another(r, n, who, what):
    """One more of what every program has from its start."""
    c = r.who(who)
    if what == 'pointer': c.seat.get_pointer().label = 'wl_pointer_' + n
    elif what == 'keyboard': c.seat.get_keyboard().label = 'wl_keyboard_' + n
    elif what == 'device': c.data.get_data_device(c.seat).label = 'wl_data_device_' + n
    elif what == 'seat': c.bind('wl_seat', 7).get_pointer().label = 'wl_pointer_' + n
    elif what == 'relative': tool(c, 'zwp_relative_pointer_manager_v1').get_relative_pointer(c.hand).label = n
    elif what == 'shape': tool(c, 'wp_cursor_shape_manager_v1').get_pointer(c.hand).set_shape(c.entered, 1 + r.count % 34)
    elif what == 'sizes':
        for o in c.outs.values(): tool(c, 'zxdg_output_manager_v1').get_xdg_output(o).label = f'{n}.{o.label}'
    elif what == 'power':
        for o in c.outs.values(): tool(c, 'zwlr_output_power_manager_v1').get_output_power(o).label = f'{n}.{o.label}'
    elif what in ('ext_data_control', 'zwlr_data_control'): tool(c, what + '_manager_v1').get_data_device(c.seat).label = n
    else: c.bind(what)


# Parts, menus, panels.

def do_part(r, n, over, x, y, w, h, free, shows):
    o = r.of(over); c = o.client; s = c.compositor.create_surface(); shell = c.subs.get_subsurface(s, o.s); shell.set_position(x, y)
    m = Made(r, n, 'part', c, s=s, shell=shell); s.label = n; m.over, m.wish, m.color, m.free = o, (w, h), COLORS[(x + y) % 5], free
    if free: shell.set_desync()
    if shows: fill(m, w, h)
    s.commit(); o.s.commit()


def do_repart(r, n, name, what, x=0, y=0):
    m = r.of(name, 'part')
    if what == 'draw': fill(m, *m.wish); m.s.commit()
    elif what == 'both': fill(m, *m.wish); m.s.commit(); m.over.s.commit()
    elif what == 'hide': m.hid = getattr(m, 'drawn', 0); m.s.attach(None, 0, 0); m.s.commit(); m.over.s.commit()
    elif what == 'move':
        # Rust does not measure a window anew when a part with parts of its own moves: RUST-BUGS.md S69.
        if any(y.kind == 'part' and y.over is m for y in r.made.values()): raise Skip
        m.shell.set_position(x, y)
        # Rust moves one that draws for itself only with its own commit: S77.
        if m.free: m.s.commit()
        m.over.s.commit()
    elif what == 'below': m.shell.place_below(m.over.s); m.over.s.commit(); m.under = True
    else:
        getattr(m.shell, what)(); m.free = what == 'set_desync'
        # What it had kept for its window counts now; in Rust with its next commit: S77.
        for y in [m] + [y for y in r.made.values() if y.kind == 'part' and y.over is m]: y.s.commit()


def do_popup(r, n, over, x, y, w, h, grab, adjust, reactive):
    o = r.of(over)
    if o.kind not in ('window', 'layer', 'popup') or not getattr(o, 'up', False): raise Skip
    c = o.client; p = c.shell.create_positioner(); p.set_size(w, h); p.set_anchor_rect(x, y, 10, 10); p.set_anchor(8); p.set_gravity(8); p.set_constraint_adjustment(adjust)
    if reactive: p.set_reactive()
    s = c.compositor.create_surface(); shell = c.shell.get_xdg_surface(s); pop = shell.get_popup(None if o.kind == 'layer' else o.shell, p); p.destroy()
    m = Made(r, n, 'popup', c, s=s, shell=shell, pop=pop); s.label = n; m.color, m.wish, m.over = 0xffcc4400, (w, h), o
    if o.kind == 'layer': o.shell.get_popup(pop)
    # The far mouse's own press opens none in Rust: RUST-BUGS.md S67.
    # Beside another menu Rust sends the program away, as the protocol has it; Blood takes the new one.
    # Only with the press just made: the two forget older ones by different rules, PARITY.md.
    grab = grab and c.pressed != r.before.get(c, 0) and 'far' not in r.down and (not r.down or r.pressed in r.made and r.made[r.pressed].client is c) and not any(y.kind == 'popup' and y is not m and y.grabs for y in r.made.values()); m.grabs = grab; r.menus |= grab
    if grab: pop.grab(c.seat, c.pressed)
    s.commit(); c.sync(); r.w.still(20); r.meet()
    try: do_draw(r, n, n, 'told')
    except Skip: pass


def do_replace(r, n, name, x, y):
    m = r.of(name, 'popup'); c = m.client; p = c.shell.create_positioner(); p.set_size(*m.wish); p.set_anchor_rect(x, y, 10, 10); p.set_anchor(8); p.set_gravity(8); p.set_constraint_adjustment(3)
    m.pop.reposition(p, 7); p.destroy()


def do_layer(r, n, who, level, anchor, w, h, zone, margin, keyboard, out, early=False):
    c = r.who(who); outs = list(c.outs.values()); s = c.compositor.create_surface()
    shell = c.layers.get_layer_surface(s, outs[out % len(outs)] if out >= 0 and outs else None, level, n)
    m = Made(r, n, 'layer', c, s=s, shell=shell); s.label = n; m.color, m.wish = 0xff00aa66, (w or 200, h or 100)
    shell.set_size(w, h); shell.set_anchor(anchor); shell.set_exclusive_zone(zone); shell.set_margin(*margin); shell.set_keyboard_interactivity(keyboard); s.commit()
    if early: return
    c.sync(); r.w.still(20); r.meet(); do_draw(r, n, n, 'told')


def do_relayer(r, n, name, what, *args): m = r.of(name, 'layer'); getattr(m.shell, what)(*args); m.s.commit()


# The user, and programs that act for one.

def do_move(r, n, x, y):
    # Past the edges Rust has it nowhere, Blood at the nearest one (PARITY.md).
    if not r.within(x, y): raise Skip
    r.at = (x, y); r.w.ask(type='pointer_move', x=x, y=y)
def do_over(r, n, name, x, y):
    """Points at a window, wherever it is."""
    m = r.of(name, 'window'); all = r.w.ask(type='windows')['windows']; hit = [v['rect'] for v in all if v.get('app_id') == name and v.get('visible')]
    if not hit: raise Skip
    do_move(r, n, hit[0]['x'] + x, hit[0]['y'] + y)
def do_button(r, n, which, down):
    # Never pressed twice, nor let go of twice, nor while the other mouse has its button down:
    # RUST-BUGS.md S3 and S67.
    if (which in r.down) == down or down and r.down: raise Skip
    (r.down.add if down else r.down.discard)(which); r.pressed = r.on() if down else None; r.pressed_at = r.count
    if down: r.menus = any(m.kind == 'popup' and m.grabs for m in r.made.values())
    r.w.ask(type='pointer_button', button=which, pressed=down)
    # In Rust the press that closes another program's menu holds nothing: RUST-BUGS.md S83.
    if down and r.menus and r.pressed is None: r.lift()
def do_scroll(r, n, dx, dy): r.w.ask(type='scroll', dx=dx, dy=dy)
def do_key(r, n, keys): r.w.ask(type='key', keys=keys)
def do_type(r, n, text): r.w.ask(type='type', text=text)
def do_action(r, n, action):
    # Put elsewhere in the middle of a pull, it is back where the pull has it sooner in Rust: PARITY.md.
    if action['action'].startswith(('move_floating', 'resize_floating', 'move_window_to', 'move_focused_window')) and r.down and getattr(r, 'hauled', None) == r.pressed_at: raise Skip
    said = r.w.ask(type='action', **action)
    if action['action'] == 'switcher': r.cycled = r.count; r.cycled_at = time.time()
    # One that neither program can read would do the same nothing in both.
    if said.get('type') == 'error' and any(w in said['message'] for w in ('invalid type', 'unknown variant', 'missing field')): raise ValueError(f'{action}: {said["message"]}')
    if 'column_width' in action['action']: all_draw(r, n)


def _far(r):
    if not hasattr(r, 'far'): r.far = r.bar.far.create_virtual_pointer(r.bar.seat)
    return r.far


def do_far(r, n, what, *args):
    f = _far(r)
    if what == 'wheel':
        source, axis, value, clicks = args; f.axis_source(source)
        f.axis_discrete(1, axis, value, clicks) if clicks else f.axis(1, axis, value)
        f.frame()
    elif what == 'stop': f.axis_source(1); f.axis_stop(1, args[0]); f.frame()
    elif what == 'button':
        if ('far' in r.down) == bool(args[1]) or args[1] and r.down: raise Skip
        if args[1]: r.menus = any(m.kind == 'popup' and m.grabs for m in r.made.values())
        (r.down.add if args[1] else r.down.discard)('far'); r.pressed = r.on() if args[1] else None; r.pressed_at = r.count; f.button(1, *args); f.frame()
        if args[1] and r.menus and r.pressed is None: r.lift()
    elif what == 'gone': f.destroy(); del r.far; r.down.discard('far')
    # Before what another program does next.
    r.bar.sync()


# Copy, paste, drag.

def do_copy(r, n, who, types, first):
    c = r.who(who); manager, device = (c.data, c.device) if not first else (c.primary, c.second)
    # In Blood one whose window shows nothing has no keyboard, and may not copy.
    if any(x.kind == 'window' and x.client is c and not getattr(x, 'up', False) for x in r.made.values()): raise Skip
    s = manager.create_data_source() if not first else manager.create_source(); m = Made(r, n, 'source', c, s=s); s.label = n
    for t in types: s.offer(t)
    device.set_selection(s, c.serials[-1])


def do_uncopy(r, n, name): m = r.of(name, 'source'); m.s.destroy(); r.drop(m)


def do_paste(r, n, who, mime, first):
    c = r.who(who); offer = getattr(c.second if first else c.device, 'offer', None)
    if offer is None or offer.id not in c.things: raise Skip
    a, b = os.pipe(); offer.receive(mime, b); os.close(b); c.sync()
    for _ in range(3): r.meet(); [x.sync() for x in r.clients.values()]
    r.meet(); os.set_blocking(a, False)
    try: got = os.read(a, 4096)
    except BlockingIOError: got = b'still open'
    os.close(a); r.w.pasted = got.decode()


def do_drag(r, n, over, types, actions, icon):
    x = r.of(over, 'window'); c = x.client
    # Rust lets none begin while a menu is open, or by the press that closed one: RUST-BUGS.md S83.
    if r.menus or not r.fresh(): raise Skip
    s = c.data.create_data_source(); m = Made(r, n, 'source', c, s=s); s.label = n
    for t in types: s.offer(t)
    s.set_actions(actions); i = None
    if icon: i = c.compositor.create_surface(); i.label = n + '.icon'; r.icons.append((c, i))
    c.device.start_drag(s, x.s, i, c.pressed)
    if icon: i.attach(c.buffer(20, 20, 0xffff00ff), 0, 0); i.commit()


def do_offer(r, n, who, what, *args):
    """What the one below the drag, or the one it left or was dropped on, says of it."""
    c = r.who(who); offer = getattr(c.device, 'drag', None)
    if offer is None or offer.id not in c.things: raise Skip
    mime, does = c.takes if getattr(c, 'takes_of', None) is offer else (None, 0); c.takes_of = offer
    if what == 'accept': offer.accept(c.device.drag_serial, args[0]); mime = args[0]
    elif what == 'set_actions': offer.set_actions(*args); does = args[0]
    c.takes = mime, does
    if what == 'finish':
        if getattr(c.device, 'dropped', None) is not offer or r.refused(who): raise Skip
        offer.finish()
    elif what == 'destroy': offer.destroy(); c.device.drag = None; c.takes = None, 0


# Input methods.

def do_method(r, n, who):
    c = r.who(who); m = Made(r, n, 'method', c, s=c.methods.get_input_method(c.seat)); m.grab = None


def do_methods(r, n, name, what, *args):
    m = r.of(name, 'method')
    if what == 'grab':
        if m.grab: raise Skip
        m.grab = m.s.grab_keyboard(); m.grab.label = name + '.grab'
    elif what == 'release':
        if not m.grab: raise Skip
        m.grab.release(); m.grab = None
    elif what == 'gone':
        if m.grab: m.grab.release()
        m.s.destroy(); r.drop(m)
    else: getattr(m.s, what)(*args); m.s.commit(getattr(m.s, 'count', 0))


def do_text(r, n, who, on):
    c = r.who(who)
    if not hasattr(c, 'text'): c.text = c.texts.get_text_input(c.seat)
    c.writes = on
    if on: r.write(c)
    else: c.text.disable(); c.text.commit()


# The lock, screens, the config, and the end of programs.

def do_lock(r, n, who):
    c = r.who(who)
    r.lift()
    Made(r, n, 'lock', c, s=c.locks.lock())


def do_pane(r, n, name, out):
    m = r.of(name, 'lock'); c = m.client; outs = list(c.outs.values())
    if out >= len(outs): raise Skip
    s = c.compositor.create_surface(); shell = m.s.get_lock_surface(s, outs[out]); x = Made(r, n, 'pane', c, s=s, shell=shell); s.label = n; x.over = m; x.color = 0xff2040a0
    c.sync(); r.w.still(20); r.meet(); do_draw(r, n, n, 'told')


def do_unlock(r, n, name):
    m = r.of(name, 'lock')
    if not any(l == (name + '.s', 'locked') for l in r.once_ever): raise Skip
    r.lift(); r.rest(); m.s.unlock_and_destroy(); r.drop(m)
    for x in [x for x in r.made.values() if x.kind == 'pane' and x.over is m]: r.close(x)


def do_kill(r, n, who):
    c = r.who(who)
    if r.pressed in r.made and r.made[r.pressed].client is c: r.lift()
    c.sock.close(); c.gone = True; r.w.clients.remove(c); del r.clients[who]; del r.knows[who]
    for k in [k for k, x in r.made.items() if x.client is c]: del r.made[k]


def do_scale(r, n, out, scale): r.w.ask(type='output_scale', output=out, scale=scale)
def do_power(r, n, out, on): r.w.ask(type='output_power', output=out, powered=on)
def do_reload(r, n, which):
    open(r.w.dir + '/config/scoot/config.toml', 'w').write(CONFIGS[which]); r.answer = r.w.ask(type='reload'); all_draw(r, n)


def all_draw(r, n):
    """Every window draws the size it was told now. With another commit before that, Rust takes the
    old size for the smallest the window has: RUST-BUGS.md S72."""
    r.rest()
    for x in [x for x in r.made.values() if x.kind == 'window' and getattr(x, 'up', False) and not x.client.gone and r.seen(x)]: do_draw(r, n, x.name, 'told')


def do_settle(r, n): all_draw(r, n)


def do_plug(r, n, what):
    before = len(r.w.ask(type='outputs')['outputs'])
    if what == '+' and before > 3: raise Skip
    r.w.plugged(what)


def do_space(r, n, k):
    """A bar's click on a workspace."""
    all = r.knows['bar'].spaces
    if k >= len(all): raise Skip
    list(all)[k].activate(); r.bar.spaces.commit()


def do_dock(r, n, k, what):
    all = [h for h in r.knows['bar'].handles if h.iface.startswith('zwlr') and h.id in r.bar.things and not getattr(h, 'over', False)]
    if k >= len(all): raise Skip
    all[k].activate(r.bar.seat) if what == 'activate' else getattr(all[k], what)(*([None] if what == 'set_fullscreen' else []))


# Drawing sessions.

ACTIONS = [
    *({'action': a, 'direction': d} for a in ('focus_column', 'move_column', 'consume_or_expel', 'focus_output_direction', 'move_window_to_output_direction') for d in ('left', 'right')),
    *({'action': a, 'direction': d} for a in ('focus_window', 'move_window', 'focus_workspace', 'move_window_to_workspace') for d in ('up', 'down')),
    *({'action': a} for a in ('cycle_column_width', 'toggle_fullscreen', 'toggle_maximize', 'toggle_floating', 'toggle_floating_focus', 'close_focused')),
    *({'action': 'focus_recent', 'n': n} for n in (1, 2)), *({'action': 'set_column_width', 'index': n} for n in (0, 2)), {'action': 'focus_workspace_index', 'index': 1},
    *({'action': 'switcher', 'step': s} for s in ('next', 'prev', 'commit', 'cancel')),
]


# From DESK on most steps of a session arrange its windows; from OPEN on a menu or a dialog mostly stands open meanwhile.
DESK, OPEN = 10_000, 20_000

# What takes a window or a screen by its number, and widths in a column.
def _aimed(t):
    w, o = t.randrange(1, 8), t.randrange(1, 4)
    return t.choice((
        {'action': 'scroll_view_to_column', 'index': t.randrange(4)}, {'action': 'focus_window_id', 'id': w}, {'action': 'switcher', 'step': 'commit', 'window': w},
        {'action': 'set_column_width', 'index': t.randrange(3)}, {'action': 'focus_workspace_index', 'index': t.randrange(3)}, {'action': 'focus_output_workspace_index', 'output': o, 'index': t.randrange(3)},
        {'action': 'move_window_to_workspace_index', 'index': t.randrange(3)}, {'action': 'move_focused_window_to_output', 'output': o}, {'action': 'focus_output', 'output': o},
        {'action': 'focus_output_index', 'index': o - 1}, {'action': 'move_focused_window_to_output_index', 'index': o - 1},
        {'action': 'set_fullscreen', 'id': w, 'fullscreen': t.random() < .6}, {'action': 'set_maximized', 'id': w, 'maximized': t.random() < .6}, {'action': 'set_floating', 'id': w, 'floating': t.random() < .6},
        {'action': 'move_floating', 'id': w, 'x': t.randrange(-50, 600), 'y': t.randrange(-50, 380)}, {'action': 'resize_floating', 'id': w, 'width': t.choice((120, 250, 400)), 'height': t.choice((90, 200, 330))}))


def session(seed, length=None):
    """Its flags and its steps. The drawing keeps no more in mind than who made what."""
    t = random.Random(seed); steps, alive, down, far = [], {}, set(), []
    desk = seed >= DESK; screens = t.choice((1, 1, 2, 2) if desk else (1, 1, 1, 2))
    of = lambda *kinds, who=None: [n for n, (k, c) in alive.items() if k in kinds and (who is None or c == who)]
    small = lambda: t.choice((0, 5, 10, 30, 60, 120))

    def step(verb, *args):
        n = f'{verb[0]}{len(steps) + 1}'; steps.append([n, verb, *args]); return n

    def window(who=None):
        who = who or t.choice('aabbcd'); over = t.choice(of('window', who=who) or [None]) if t.random() < .25 else None
        n = f'w{len(steps) + 1}'; steps.append([n, 'window', who, f'title {n}', t.choice((200, 300, 500)), t.choice((150, 200, 400)), over, over is not None and t.random() < .5, t.random() < .08]); alive[n] = ('window', who)
        return n

    def press(name=None):
        name = name or t.choice(of('window') or [''])
        if name: step('over', name, t.choice((20, 40, 80)), t.choice((20, 40, 80)))
        lift(); b = t.choice(('left', 'left', 'left', 'right')); step('button', b, True); down.add(b); return name

    def lift():
        for b in sorted(down): step('button', b, False)
        down.clear()

    window(); window()
    for _ in range(t.randrange(1, 4) if desk else 0): window()
    if t.random() < .5: window()
    length = length or t.randrange(20, 60)
    while len(steps) < length:
        w, x = of('window'), t.random()
        if len(w) < 1: window(); continue
        k = t.randrange(39)
        if seed >= OPEN and x < .2:
            over = t.choice(w); grab = t.random() < .6
            if t.random() < .3:
                n = f'w{len(steps) + 1}'; steps.append([n, 'window', alive[over][1], f'title {n}', 200, 150, over, t.random() < .7, False]); alive[n] = ('window', alive[over][1]); continue
            if t.random() < .3 and of('popup'): over = t.choice(of('popup')); grab = False
            if grab: press(over)
            n = f'u{len(steps) + 1}'; steps.append([n, 'popup', over, small(), small(), 80, 60, grab, t.randrange(64), t.random() < .4]); alive[n] = ('popup', alive[over][1])
            if grab: lift()
        elif desk and x < .65:
            step('action', t.choice(ACTIONS) if t.random() < .6 else _aimed(t))
            # Else some are behind with their pictures, as a slow program is.
            if t.random() < .8: step('settle')
        elif desk and x < .75 and len(w) < 7: window()
        elif k == 0 and len(w) < 7: window()
        elif k == 1: step('draw', t.choice(of('window', 'layer', 'popup')), t.choice(('told', 'told', 'older', 'again')))
        elif k == 2: step('draw', t.choice(w), 'told', t.choice((100, 333, 700)), t.choice((90, 222, 500)))
        elif k == 3: step('still', t.choice(of('window', 'layer', 'popup')))
        elif k == 4: n = t.choice(w); step('hide', n); (step('rewake', n), step('draw', n, 'told')) if t.random() < .6 else None
        elif k == 5 and len(w) > 1 or k == 6 and of('layer', 'popup', 'part'):
            n = t.choice(w if k == 5 else of('layer', 'popup', 'part')); step('close', n); del alive[n]
        elif k in (7, 8):
            step('wish', t.choice(w), *t.choice((('fullscreen', t.randrange(-1, 2)), ('fullscreen', 0), ('unset_fullscreen',), ('set_maximized',), ('unset_maximized',), ('set_title', f'new {len(steps)}'), ('modal', True), ('modal', False), ('set_min_size', 250, 150), ('set_max_size', 400, 300), ('set_parent', None), ('set_minimized',))))
        elif k == 9: n = press(); step('haul', n, t.choice((0, 0, 1, 2, 4, 5, 8, 10))); step('move', t.randrange(640), t.randrange(400)); step('draw', n, 'told'); lift() if x < .8 else None
        elif k in (10, 11):
            n = f'p{len(steps) + 1}'; steps.append([n, 'part', t.choice(of('window', 'part', 'layer')), small() - 20, small() - 20, 50, 40, x < .4, t.random() < .75]); alive[n] = ('part', alive[steps[-1][2]][1])
        elif k == 12 and of('part'): step('repart', t.choice(of('part')), t.choice(('draw', 'both', 'hide', 'move', 'below', 'set_sync', 'set_desync')), small(), small())
        elif k in (13, 14):
            over = t.choice(of('window', 'popup', 'layer')); grab = x < .5 and alive[over][0] == 'window'
            if grab: press(over)
            n = f'u{len(steps) + 1}'; steps.append([n, 'popup', over, small(), small(), 80, 60, grab, t.randrange(64), t.random() < .4]); alive[n] = ('popup', alive[over][1])
            if grab: lift()
        elif k == 15 and of('popup'): step('replace', t.choice(of('popup')), small(), small())
        elif k == 16:
            who, side = t.choice('abcd'), t.choice((13, 14, 7, 11, 0, 5)); n = f'l{len(steps) + 1}'
            steps.append([n, 'layer', who, t.randrange(4), side, 0 if side & 12 == 12 else 40, 0 if side & 3 == 3 else 30, t.choice((0, 30, -1, 30)), [t.choice((0, 0, 8)) for _ in range(4)], t.choice((0, 0, 1, 2, 2)), t.randrange(-1, 2)]); alive[n] = ('layer', who)
        elif k == 17 and of('layer'): step('relayer', t.choice(of('layer')), *t.choice((('set_keyboard_interactivity', t.randrange(3)), ('set_exclusive_zone', t.choice((0, 50))), ('set_margin', 4, 4, 4, 4), ('set_layer', t.randrange(4)))))
        elif k == 18: step('move', t.randrange(640), t.randrange(400)) if x < .5 else step('over', t.choice(w), small(), small())
        elif k == 19: press(); lift() if x < .7 else None
        elif k == 20: lift() if down else step('scroll', t.choice((0, 0, 15, -7.5)), t.choice((15, -30, 5)))
        elif k == 21: step('key', t.choice(('a', 'shift+b', 'Escape', 'super+x', 'F6', 'ctrl+c'))) if x < .7 else step('type', 'aB1')
        elif k in (22, 23): step('action', t.choice(ACTIONS))
        elif k == 24: step('far', *t.choice((('wheel', 0, 0, 15, 1), ('wheel', 0, 0, -30, -2), ('wheel', 3, 1, 15, 1), ('wheel', 1, 0, 7, 0), ('stop', 0), ('gone',))))
        elif k in (35, 36):
            what = t.choice(('frame', 'frame', 'fraction', 'view', 'alpha', 'content', 'awake')); m = t.choice(w if what == 'frame' or x < .6 else of('window', 'layer', 'popup', 'part'))
            for _ in range(t.randrange(1, 4)): step('late', m, what, t.randrange(4), t.random() < .7)
        elif k == 37:
            m = t.choice(w); step(*t.choice((('present', m), ('icon', m, 'firefox'), ('activate', m, False), ('activate', m, True))))
        elif k == 38: step('another', *t.choice([(t.choice('abcd'), y) for y in ('pointer', 'keyboard', 'device', 'seat', 'relative', 'shape', 'sizes', 'power', 'ext_data_control', 'zwlr_data_control')] + [('bar', y) for y in ('ext_workspace_manager_v1', 'ext_foreign_toplevel_list_v1', 'zwlr_foreign_toplevel_manager_v1')]))
        elif k == 34:
            # Its own button, and in turns: RUST-BUGS.md S3.
            step('far', 'button', 0x112, 0 if far else 1); far = [] if far else [1]
        elif k == 25: n = f'c{len(steps) + 1}'; who = t.choice('abcd'); steps.append([n, 'copy', who, t.sample(['text/plain', 'text/html', 'image/png'], 2), x < .3]); alive[n] = ('source', who)
        elif k == 26: step('paste', t.choice('abcd'), t.choice(('text/plain', 'image/png')), x < .3)
        elif k == 27:
            n = press(); s = f'g{len(steps) + 1}'; steps.append([s, 'drag', n, ['text/plain', 'x/y'], t.choice((1, 2, 3)), x < .3]); alive[s] = ('source', alive[n][1])
            for _ in range(t.randrange(1, 4)):
                m = t.choice(w); step('over', m, small() + 5, small() + 5); who = alive[m][1] if x < .8 else t.choice('abcd')
                if t.random() < .8: step('offer', who, 'accept', t.choice(('text/plain', None, 'x/y')))
                if t.random() < .8: step('offer', who, 'set_actions', t.randrange(4), t.choice((0, 1, 2)))
            lift()
            if t.random() < .7: step('offer', who, t.choice(('finish', 'finish', 'destroy')))
        elif k == 28:
            m = of('method')
            if not m: n = f'm{len(steps) + 1}'; steps.append([n, 'method', 'd']); alive[n] = ('method', 'd'); step('text', t.choice('abc'), True)
            else: step('methods', m[0], *t.choice((('grab',), ('grab',), ('release',), ('commit_string', 'ü'), ('set_preedit_string', 'pre', 0, 3), ('delete_surrounding_text', 1, 0)))) if x < .8 else step('text', t.choice('abc'), t.random() < .5)
        elif k == 29 and not of('lock') and x < .5:
            n = f'k{len(steps) + 1}'; steps.append([n, 'lock', 'c']); alive[n] = ('lock', 'c')
            for o in range(screens if t.random() < .9 else 1): q = f'q{len(steps) + 1}'; steps.append([q, 'pane', n, o]); alive[q] = ('pane', 'c')
            step('key', 'a'); press('') if t.random() < .5 else step('move', t.randrange(640), t.randrange(400))
        elif k == 29 and of('lock'): n = of('lock')[0]; step('unlock', n); del alive[n]
        elif k == 30 and x < .4:
            who = t.choice('abcd'); step('kill', who); alive = {n: v for n, v in alive.items() if v[1] != who}
        elif k == 31: step('scale', 1, t.choice((1, 1.25, 1.5, 2))) if x < .3 else step('power', 1, t.random() < .6) if x < .4 else step('reload', t.randrange(len(CONFIGS)))
        elif k == 32: step('plug', t.choice('++-'))
        elif k == 33: step('space', t.randrange(3)) if x < .5 else step('dock', t.randrange(3), t.choice(('activate', 'set_fullscreen', 'unset_fullscreen', 'close', 'set_maximized')))
    if of('lock'): step('unlock', of('lock')[0])
    lift()
    return screens, steps
