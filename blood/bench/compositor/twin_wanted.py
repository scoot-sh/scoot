"""What Rust and Blood say differently on purpose, or for good reason: one function each,
that knows its case (twin_state.Case) and says whether this is it."""
WANTED = []
# As far as a ring reaches beyond its window, in the output's own pixels at scale 1.
RING = 8


def wanted(f): WANTED.append(f); return f


def shown(x, name): m = x.room.made.get(name); return m is not None and getattr(m, 'up', False)


def is_shut(x): return 'True' in str(x.blood.get('ipc locked')) or any(m.kind == 'lock' for m in x.room.made.values())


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
    if x.key.endswith(' mods'): return x.b == 'nothing' and type(on) is tuple and not shown(x, on[0])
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
    m = x.room.made.get(x.name); return x.key.endswith(' on') and (m is None or m.kind != 'pane') and is_shut(x)


@wanted
def who_drags_hears_what_is_taken(x):
    """RUST-BUGS.md S13."""
    if ' wl_data_device' in x.key and x.key.endswith('this step'): return x.a == [('drop',)] and x.b == 'nothing' and x.room.refused(x.key.split(' ')[0])
    # RUST-BUGS.md S80: one that gave the offer away before the drop gets it, and never says that it is done.
    if x.a == [('dnd_drop_performed',)] and x.b == [('cancelled',)]: return any(' wl_data_device' in k and v == [('drop',)] and x.blood.get(k) is None and x.room.refused(k.split(' ')[0]) for k, v in x.rust.items())
    return x.key.endswith(' target') and x.a == 'nothing'


@wanted
def pictures_come_back_from_what_is_gone(x):
    """PARITY.md: a buffer that was waiting to be shown is released when its surface goes, or another takes its place."""
    if not (x.key.endswith(' free') and x.a == 'nothing' and x.b is True): return False
    m = x.room.made.get(x.name.split('.')[0]); return m is None or m.kind == 'part' and (x.name != f'{m.name}.picture{m.drawn}' or getattr(m, 'hid', -1) == m.drawn)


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
    if x.key.endswith('.frame configure'): return any(t.label == x.name and not getattr(m, 'up', False) for m in x.room.made.values() for t in m.late.values())
    if not x.key.endswith('.top configure'): return False
    name = x.name.split('.')[0]; m = x.room.made.get(name)
    if m is not None and (not getattr(m, 'up', False) or not seen(x, name)): m.apart = True; return True
    return False


@wanted
def and_shows_what_it_drew_for_it(x):
    """The same: until it draws anew, such a window is as large as it was told by each."""
    apart = {m.name for m in x.room.made.values() if getattr(m, 'apart', False)}
    rects = [(x.rust.get(f[:-6] + 'rect'), x.blood[f[:-6] + 'rect']) for f, v in x.blood.items() if f.startswith('ipc windows ') and f.endswith(' app_id') and v in apart]
    if x.key.startswith('ipc windows ') and x.key.endswith(' rect'): return any(a == x.a and b == x.b and a and (a['x'], a['y']) == (b['x'], b['y']) for a, b in rects)
    # Its limits too it has forgotten, in Rust not: RUST-BUGS.md S70.
    if x.key.startswith('ear of columns: ') and apart: plain = lambda e: {**e, 'columns': [{**c, 'x': 0, 'width': 0} for c in e['columns']]}; return type(x.a) is type(x.b) is dict and plain(x.a) == plain(x.b)
    if not (x.key.startswith('picture ') and rects and hasattr(x.a, 'only_in') and hasattr(x.b, 'only_in')): return False
    k = float(x.blood.get(f'ipc outputs {x.key.split(" ")[1]} scale', 1))
    return x.a.only_in(x.b, lambda px, py: any(-RING <= px / k - r['x'] <= r['width'] + RING and -RING <= py / k - r['y'] <= r['height'] + RING for both in rects for r in both if r))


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
        if m.kind == 'part' and getattr(m, 'drawn', 0) == getattr(m, 'hid', 0): return True
        m = m.over
    if m.name not in x.room.made or m.kind == 'window' and not seen(x, m.name): return True
    return m.kind == 'layer' and any(k.endswith(' fullscreen') and v and x.blood.get(k[:-10] + 'visible') for k, v in x.blood.items() if k.startswith('ipc windows '))


@wanted
def who_locks_and_dies_is_told_of(x):
    """PARITY.md: Blood says on the red screen how to get out of it; in Rust it is only red."""
    return x.key.startswith('picture ') and 'True' in str(x.blood.get('ipc locked')) and not any(m.kind == 'lock' for m in x.room.made.values()) and hasattr(x.a, 'only_in') and hasattr(x.b, 'w') and x.a.only_in(x.b, lambda px, py: x.b.w * .1 < px < x.b.w * .9)


@wanted
def the_lock_ends_at_the_edge_of_its_screen(x):
    """RUST-BUGS.md S74: on a screen that became smaller, the pane still has the pointer that is on another screen."""
    m = x.room.made.get(x.a[0]) if type(x.a) is tuple and x.a and ' wl_pointer' in x.key else None
    # Pressed there, it keeps the other one.
    if m is not None and m.kind == 'pane' and x.room.down and type(x.b) is tuple and x.b[0] != x.a[0] and x.b[0] in x.room.made: return x.room.made[x.b[0]].kind == 'pane'
    return m is not None and m.kind == 'pane' and (x.b is None or type(x.b) is tuple and x.b[0] != x.a[0] and x.b[0] in x.room.made and x.room.made[x.b[0]].kind == 'pane') and not any(x.blood.get(k, {}) and x.a[1] < v['width'] and x.a[2] < v['height'] for k, v in x.blood.items() if k.startswith('ipc outputs 1 ') and k.endswith(' rect'))


@wanted
def the_lock_keeps_the_keyboard_on_one_pane(x):
    """RUST-BUGS.md S76: any change of a window behind the lock moves it to the screen the pointer is on."""
    return ' wl_keyboard' in x.key and all(type(v) is tuple and v and v[0] in x.room.made and x.room.made[v[0]].kind == 'pane' for v in (x.a, x.b))


@wanted
def a_menu_goes_with_its_window_out_of_sight(x):
    """PARITY.md: with a button down nobody has the pointer then; in Rust the menu
    stays, and its program has it. Nor does a press that closes a menu hold the pointer there: RUST-BUGS.md S65."""
    return ' wl_pointer' in x.key and x.room.menus and bool(x.room.down) and type(x.a) is tuple and (x.b in (None, 'nothing') or x.b[0] == x.room.pressed)


@wanted
def frames_are_for_what_is_shown(x):
    """PARITY.md: one that asked when to draw next, and shows nothing now, hears so once it is seen again."""
    m = x.room.asked.get(x.name.split(':')[0])
    return m is not None and x.key.endswith(': this step') and x.b == 'nothing' and x.a == [('done',)] and not (getattr(m, 'up', False) and m.name in x.room.made)


@wanted
def a_second_frame_is_answered_too(x):
    """RUST-BUGS.md S78: Rust answers only a window's first xdg-decoration, unless the mode changes."""
    return x.key.endswith('.frame configure') and x.a == 'nothing' and any(t.label == x.name and 'frame' in getattr(m, 'twice', ()) for m in x.room.made.values() for t in m.late.values())


@wanted
def who_gives_its_frame_back_draws_its_own(x):
    """RUST-BUGS.md S78: without its decoration a window draws its frame itself, and has the color of
    the ring under its corners; in Rust it keeps the look it had."""
    if not (x.key.startswith('picture ') and hasattr(x.a, 'only_in') and hasattr(x.b, 'only_in')): return False
    k = float(x.blood.get(f'ipc outputs {x.key.split(" ")[1]} scale', 1)); back = {m.name for m in x.room.made.values() if 'frame' in getattr(m, 'twice', ()) and 'frame' not in m.late}
    all = [x.blood[f[:-6] + 'rect'] for f, v in x.blood.items() if f.startswith('ipc windows ') and f.endswith(' app_id') and v in back]
    far = lambda p, at, size: -RING <= p / k - at <= 25 or -RING <= at + size - p / k <= 25
    return bool(all) and x.a.only_in(x.b, lambda px, py: any(far(px, r['x'], r['width']) and far(py, r['y'], r['height']) for r in all))


@wanted
def the_pointer_stays_where_it_was_on_the_glass(x):
    """PARITY.md: on an output that is scaled anew the pointer stays on the same pixel; in Rust it jumps."""
    return x.key.endswith(': this step') and x.room.verb in ('scale', 'reload', 'plug') and x.a == 'nothing' and type(x.b) is list and all(e[0] == 'relative_motion' for e in x.b)


@wanted
def each_pointer_counts_its_own_clicks(x):
    """RUST-BUGS.md S79: two old wl_pointers of one program count the parts of a click together there."""
    bare = lambda turns: [[e for e in t if e[0] != 'axis_discrete'] if type(t) is tuple else t for t in turns]
    return ' wl_pointer' in x.key and type(x.a) is type(x.b) is list and bare(x.a) == bare(x.b) and sum(k.startswith(x.key.split(' ')[0] + ' wl_pointer') and k.endswith(': this step') for k in x.rust) > 1


@wanted
def a_button_goes_with_its_window(x):
    """PARITY.md: nobody hears that a button is up whose window was closed; Rust says so to its last menu."""
    return x.room.verb == 'close' and ' wl_pointer' in x.key and x.b == 'nothing' and type(x.a) is list and all(e[0] == 'button' and e[2] == 0 for e in x.a) and x.blood.get(x.key.split(':')[0]) is None


@wanted
def what_is_above_has_the_pointer(x):
    """RUST-BUGS.md S81: a part that was put below its parent is drawn below it, and has its pointer."""
    if ' wl_pointer' not in x.key and not x.key.endswith(' drag') or type(x.a) is not tuple or not x.a: return False
    m = x.room.made.get(x.a[0])
    while m is not None and m.kind == 'part':
        if getattr(m, 'under', False): return type(x.b) is tuple and bool(x.b)
        m = m.over
    return False
