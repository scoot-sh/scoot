"""What Rust and Blood say differently on purpose, or for good reason: one function each,
that knows its case (twin_state.Case) and says whether this is it."""
WANTED = []
# As far as a ring reaches beyond its window, in the output's own pixels at scale 1.
RING = 8


def wanted(f): WANTED.append(f); return f


def shown(x, name): m = x.room.made.get(name); return m is not None and getattr(m, 'up', False)


def seen(x, name): return any(x.blood.get(f'ipc windows {k.split(" ")[2]} visible') for k, v in x.blood.items() if k.startswith('ipc windows ') and k.endswith(' app_id') and v == name)


def frames(x, output):
    """The windows on that output that show nothing, as (x, y, w, h) of their place."""
    ids = {k.split(' ')[2]: v for k, v in x.blood.items() if k.startswith('ipc windows ') and k.endswith(' app_id')}
    for i, app in ids.items():
        at = lambda f: x.blood.get(f'ipc windows {i} {f}')
        if at('visible') and not shown(x, app): r = at('rect'); yield r['x'], r['y'], r['w'] if 'w' in r else r['width'], r['h'] if 'h' in r else r['height']


@wanted
def words_of_a_bad_config(x):
    """PARITY.md: Blood says what is wrong with a config in its own words."""
    a, b = str(x.a), str(x.b)
    return x.key in ('reload', 'refused', 'ear of toast: toast ') and all('could not reload config file `ITS FOLDER/config/scoot/config.toml`: ' in y for y in (a, b)) and ('keeping the running config' in a) == ('keeping the running config' in b)


@wanted
def no_ring_around_nothing(x):
    """PARITY.md: a window that shows nothing has no ring yet, and no keyboard."""
    if x.key.startswith('picture ') and hasattr(x.a, 'far') and hasattr(x.b, 'far'):
        k = float(x.blood.get(f'ipc outputs {x.key.split(" ")[1]} scale', 1))
        rings = [(k * (l - RING), k * (t - RING), k * (l + w + RING), k * (t + h + RING), k * (l + 2), k * (t + 2), k * (l + w - 2), k * (t + h - 2)) for l, t, w, h in frames(x, x.name)]
        return bool(rings) and x.a.only_in(x.b, lambda px, py: any(l <= px < r and t <= py < b and not (il <= px < ir and it <= py < ib) for l, t, r, b, il, it, ir, ib in rings))
    who = x.key.split(' ')[0]; on = x.rust.get(who + ' wl_keyboard1')
    if ' zwp_text_input_v3' in x.key: return type(x.a) is str and x.a in x.room.made and not shown(x, x.a)
    if x.key.endswith(' active'): return x.a is True and any(' zwp_text_input_v3' in k and type(v) is str and v in x.room.made and not shown(x, v) for k, v in x.rust.items())
    if x.key.endswith(' selection'): return x.b in (None, 'nothing') and type(on) is tuple and not shown(x, on[0]) and x.blood.get(who + ' wl_keyboard1') is None
    if ' wl_keyboard' in x.key and x.key.endswith(': this step'): return x.b == 'nothing' and type(on) is tuple and not shown(x, on[0]) and all(k[0] == 'key' for k in x.a)
    return ' wl_keyboard' in x.key and type(x.a) is tuple and x.b in (None, 'nothing') and len(x.a) > 0 and x.room.made.get(x.a[0]) is not None and x.room.made[x.a[0]].kind == 'window' and not shown(x, x.a[0])


@wanted
def lock_surfaces_know_their_output(x):
    """RUST-BUGS.md S45."""
    m = x.room.made.get(x.name); return x.key.endswith(' on') and m is not None and m.kind == 'pane' and x.a == 'nothing' and len(x.b) == 1


@wanted
def no_other_program_types_on_the_lock(x):
    """PARITY.md M7: neither what it writes nor its hold on the keys reaches the lock."""
    if any(m.kind == 'lock' for m in x.room.made.values()) and x.key.endswith('this step') and (' zwp_text_input_v3' in x.key or ('.grab' in x.key or ' wl_keyboard' in x.key) and any(m.kind == 'method' and m.grab for m in x.room.made.values())): return True
    if x.key.endswith(' active'): return x.a is True and not x.b == True and any(m.kind == 'lock' for m in x.room.made.values())
    m = x.room.made.get(x.a) if type(x.a) is str else None; return ' zwp_text_input_v3' in x.key and m is not None and m.kind == 'pane' and x.b in (None, 'nothing')


@wanted
def not_on_an_output_before_it_is_seen(x):
    """PARITY.md: behind the lock nobody hears of outputs, only once it is open."""
    m = x.room.made.get(x.name); return x.key.endswith(' on') and (m is None or m.kind != 'pane') and any(m.kind == 'lock' for m in x.room.made.values())


@wanted
def who_drags_hears_what_is_taken(x):
    """RUST-BUGS.md S13."""
    if ' wl_data_device' in x.key and x.key.endswith('this step'): return x.a == [('drop',)] and x.b == 'nothing' and x.room.refused(x.key.split(' ')[0])
    return x.key.endswith(' target') and x.a == 'nothing'


@wanted
def pictures_come_back_from_what_is_gone(x):
    """PARITY.md: a buffer that was waiting to be shown is released when its surface goes, or another takes its place."""
    if not (x.key.endswith(' free') and x.a == 'nothing' and x.b is True): return False
    m = x.room.made.get(x.name.split('.')[0]); return m is None or m.kind == 'part' and x.name != f'{m.name}.picture{m.drawn}'


@wanted
def the_order_a_reload_is_told_in(x):
    """PARITY.md: Blood names what a reload has changed in the order of its own table."""
    return x.key == 'reload' and type(x.a) is type(x.b) is dict and {k: sorted(map(str, v)) if isinstance(v, list) else v for k, v in x.a.items()} == {k: sorted(map(str, v)) if isinstance(v, list) else v for k, v in x.b.items()}


@wanted
def a_press_is_for_what_was_seen(x):
    """PARITY.md: while a button is down, the place on the window is counted from where it was
    pressed, also when that press or somebody else has the window slide away."""
    if ' wl_pointer' not in x.key: return False
    # In Rust nobody gets the press if its window is no longer below: RUST-BUGS.md S71.
    if x.key.endswith(': this step'): return x.a == 'nothing' and type(x.b) is list and len(x.b) == 1 and x.b[0][0] == 'button'
    return bool(x.room.down) and type(x.b) is tuple and (x.a is None or type(x.a) is tuple and len(x.a) == 3 and x.a[0] == x.b[0])


@wanted
def a_hidden_window_is_told_when_it_comes_back(x):
    """PARITY.md: one that took its picture away hears of its size with the first commit after that; and
    one that no output shows may know of an older size, until it is seen."""
    if not x.key.endswith('.top configure'): return False
    name = x.name.split('.')[0]; m = x.room.made.get(name)
    return m is not None and (not getattr(m, 'up', False) or not seen(x, name))


@wanted
def a_window_over_the_left_edge_knows_its_output(x):
    """RUST-BUGS.md S33: nor does one whose menus or parts begin there."""
    m = x.room.made.get(x.name)
    if not x.key.endswith(' on') or m is None or x.a not in ('nothing', ()) or len(x.b) != 1: return False
    return m.kind == 'popup' or m.kind == 'window' and any(x.blood.get(f'ipc windows {k.split(" ")[2]} rect')['x'] < 0 for k, v in x.blood.items() if k.startswith('ipc windows ') and k.endswith(' app_id') and v == m.name)


@wanted
def menus_go_with_what_they_hang_off(x):
    """PARITY.md: Rust says nothing to the menus of a panel that is closed with its output."""
    m = x.room.gone.get(x.name.split('.')[0])
    return x.key.endswith('.pop: this step') and x.a == 'nothing' and x.b == [('popup_done',)] and m is not None and m.over.name not in x.room.made


@wanted
def the_order_within_one_turn_of_the_wheel(x):
    """All of it comes before one wl_pointer.frame: the order says nothing."""
    return ' wl_pointer' in x.key and type(x.a) is type(x.b) is list and [sorted(map(str, e)) for e in x.a] == [sorted(map(str, e)) for e in x.b]


@wanted
def parts_are_where_their_window_is(x):
    """PARITY.md: Rust says of each part of a window alone whether it can be seen."""
    m = x.room.made.get(x.name); return x.key.endswith(' on') and m is not None and m.kind == 'part' and x.a in ('nothing', ()) and len(x.b) == 1


@wanted
def what_is_covered_is_on_no_output(x):
    """PARITY.md: Rust says of a panel under a fullscreen window, of some windows that were scrolled
    away, and of parts that show nothing, that they are on the output."""
    m = x.room.made.get(x.name)
    if not x.key.endswith(' on') or m is None or x.a in ('nothing', ()) or x.b not in ('nothing', ()): return False
    while m.kind in ('part', 'popup'):
        if m.kind == 'part' and not getattr(m, 'drawn', 0): return True
        m = m.over
    if m.name not in x.room.made or m.kind == 'window' and not seen(x, m.name): return True
    return m.kind == 'layer' and any(k.endswith(' fullscreen') and v and x.blood.get(k[:-10] + 'visible') for k, v in x.blood.items() if k.startswith('ipc windows '))
