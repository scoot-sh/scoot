"""What Rust and Blood say differently on purpose, or for good reason: one function each,
that knows its case (twin_state.Case) and says whether this is it."""
import twin_steps, json, time

WANTED = []
# And of the pictures, where: one function each, that gives a function of a pixel's place, or None.
PLACES = []
# As far as a ring reaches beyond its window, in the output's own pixels at scale 1.
RING = 8
# And its shadow.
SHADOW = 32


def wanted(f): WANTED.append(f); return f


def bare(turns): return [[e for e in t if e[0] != 'axis_discrete'] if type(t) is tuple else t for t in turns]


def shown(x, name): m = x.room.made.get(name); return m is not None and getattr(m, 'up', False)


def is_shut(x): return 'True' in str(x.blood.get('ipc locked')) or any(m.kind == 'lock' for m in x.room.made.values())


def seen(x, name): return any(x.blood.get(f'ipc windows {k.split(" ")[2]} visible') for k, v in x.blood.items() if k.startswith('ipc windows ') and k.endswith(' app_id') and v == name)


def place(f): PLACES.append(f); return f


def on_screen(x, rect):
    """A window's rectangle as IPC has it, on the picture this is about: left, top, right, bottom in logical pixels."""
    at = x.blood.get(f'ipc outputs {x.name} rect') or {'x': 0, 'y': 0}
    l, t = rect['x'] - at['x'], rect['y'] - at['y']; return l, t, l + rect['width'], t + rect['height']


def rects(x, apps, sides=('blood',)):
    """Where the windows of those apps are on it, as each of `sides` says."""
    keys = [k[:-6] + 'rect' for k, v in x.blood.items() if k.startswith('ipc windows ') and k.endswith(' app_id') and v in apps]
    return [on_screen(x, r) for k in keys for side in sides if (r := getattr(x, side).get(k))]


@wanted
def each_pixel_has_its_reason(x):
    """Every pixel that differs is at one of the PLACES below."""
    if not (x.key.startswith('picture ') and hasattr(x.a, 'only_in') and hasattr(x.b, 'only_in')): return False
    k = float(x.blood.get(f'ipc outputs {x.name} scale', 1)); there = [at for f in PLACES if (at := f(x)) is not None]
    return bool(there) and x.a.only_in(x.b, lambda px, py: any(at(px / k, py / k) for at in there))


@wanted
def words_of_a_bad_config(x):
    """PARITY.md: Blood says what is wrong with a config in its own words."""
    a, b = str(x.a), str(x.b)
    return x.key in ('reload', 'refused', 'ear of toast: toast ') and all('could not reload config file `ITS FOLDER/config/scoot/config.toml`: ' in y for y in (a, b)) and ('keeping the running config' in a) == ('keeping the running config' in b)


@wanted
def no_ring_around_nothing(x):
    """PARITY.md: a window that shows nothing has no ring yet, and no keyboard."""
    who = x.key.split(' ')[0]; on = x.rust.get(who + ' wl_keyboard1')
    if ' zwp_text_input_v3' in x.key: return type(x.a) is str and x.a in x.room.made and not shown(x, x.a)
    if x.key.endswith(' mods'): return x.b == 'nothing' and type(on) is tuple and not shown(x, on[0])
    if x.key.endswith(' active'): return x.a is True and any(' zwp_text_input_v3' in k and type(v) is str and v in x.room.made and not shown(x, v) for k, v in x.rust.items())
    if x.key.endswith(' selection'): return type(on) is tuple and not shown(x, on[0]) and x.blood.get(who + ' wl_keyboard1') is None
    if ' wl_keyboard' in x.key and x.key.endswith(': this step'): return x.b == 'nothing' and type(on) is tuple and not shown(x, on[0]) and all(k[0] == 'key' for k in x.a)
    return ' wl_keyboard' in x.key and type(x.a) is tuple and x.b in (None, 'nothing') and len(x.a) > 0 and x.room.made.get(x.a[0]) is not None and x.room.made[x.a[0]].kind == 'window' and not shown(x, x.a[0])


@place
def rings_around_nothing(x):
    """The same."""
    rings = rects(x, {m.name for m in x.room.made.values() if m.kind == 'window' and not getattr(m, 'up', False)} | {v for k, v in x.blood.items() if k.startswith('ipc windows ') and k.endswith(' app_id') and v not in x.room.made})
    return (lambda px, py: any(l - RING <= px < r + RING and t - RING <= py < b + RING and not (l + 2 <= px < r - 2 and t + 2 <= py < b - 2) for l, t, r, b in rings)) if rings else None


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
    name = x.name.split('.')[0]; m = x.room.made.get(name)
    if x.key.endswith('.pop configure'):
        while m is not None and m.kind == 'popup': m = m.over
        return m is not None and m.kind == 'window' and not seen(x, m.name)
    if not x.key.endswith('.top configure'): return False
    if m is not None and (not getattr(m, 'up', False) or not seen(x, name)): m.apart = True; return True
    return False


def apart(x): return {m.name for m in x.room.made.values() if getattr(m, 'apart', False)}


@wanted
def and_is_as_large_as_it_drew(x):
    """The same: until it draws anew, such a window is as large as it was told by each."""
    if not (x.key.startswith('ipc windows ') and x.key.endswith(' rect') and x.blood.get(x.key[:-4] + 'app_id') in apart(x)): return False
    return type(x.a) is type(x.b) is dict and (x.a['x'], x.a['y']) == (x.b['x'], x.b['y'])


@place
def what_it_drew_for_the_older_size(x):
    """The same."""
    all = rects(x, apart(x), ('rust', 'blood'))
    return (lambda px, py: any(l - SHADOW <= px <= r + SHADOW and t - SHADOW <= py <= b + SHADOW for l, t, r, b in all)) if all else None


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
        if m.kind == 'part' and (getattr(m, 'drawn', 0) == getattr(m, 'hid', 0) or twin_steps.waits(m)): return True
        m = m.over
    if m.name not in x.room.made or m.kind == 'window' and not seen(x, m.name): return True
    return m.kind == 'layer' and any(k.endswith(' fullscreen') and v and x.blood.get(k[:-10] + 'visible') for k, v in x.blood.items() if k.startswith('ipc windows '))


@place
def who_locks_and_dies_is_told_of(x):
    """PARITY.md: Blood says on the red screen how to get out of it; in Rust it is only red."""
    if 'True' not in str(x.blood.get('ipc locked')) or any(m.kind == 'lock' for m in x.room.made.values()): return None
    w = x.b.w / float(x.blood.get(f'ipc outputs {x.name} scale', 1)); return lambda px, py: w * .1 < px < w * .9


@wanted
def the_lock_ends_at_the_edge_of_its_screen(x):
    """RUST-BUGS.md S74: on a screen that became smaller, the pane still has the pointer that is on another screen."""
    # So it hears of buttons there too.
    on = x.rust.get(x.key[:-11]) if x.key.endswith(': this step') and x.b == 'nothing' else x.a
    m = x.room.made.get(on[0]) if type(on) is tuple and on and ' wl_pointer' in x.key else None
    if m is not None and m.kind == 'pane' and on is not x.a: return x.blood.get(x.key[:-11]) is None
    # And its part of a click stays, when the screen is large again.
    if x.key.endswith(': this step') and type(x.a) is type(x.b) is list and x.rust.get(x.key[:-11]) == x.blood.get(x.key[:-11]) and is_shut(x): return bare(x.a) == bare(x.b)
    # Pressed there, it keeps the other one.
    if m is not None and m.kind == 'pane' and x.room.down and type(x.b) is tuple and x.b[0] != x.a[0] and x.b[0] in x.room.made: return x.room.made[x.b[0]].kind == 'pane'
    return m is not None and m.kind == 'pane' and (x.b is None or type(x.b) is tuple and x.b[0] != x.a[0] and x.b[0] in x.room.made and x.room.made[x.b[0]].kind == 'pane') and not any(x.blood.get(k, {}) and x.a[1] < v['width'] and x.a[2] < v['height'] for k, v in x.blood.items() if k.startswith('ipc outputs 1 ') and k.endswith(' rect'))


@wanted
def the_lock_keeps_the_keyboard_on_one_pane(x):
    """RUST-BUGS.md S76: any change of a window behind the lock moves it to the screen the pointer is on. PARITY.md: in
    Blood it goes there with the pointer, at once."""
    return ' wl_keyboard' in x.key and all(type(v) is tuple and v and v[0] in x.room.made and x.room.made[v[0]].kind == 'pane' for v in (x.a, x.b))


@wanted
def a_menu_goes_with_its_window_out_of_sight(x):
    """PARITY.md: with a button down nobody has the pointer then; in Rust the menu
    stays, and its program has it. Nor does a press that closes a menu hold the pointer there: RUST-BUGS.md S83."""
    if not (' wl_pointer' in x.key and x.room.menus): return False
    # That button's end is told to nobody then.
    if x.key.endswith(': this step'): return x.b == 'nothing' and type(x.a) is list and all(e[0] == 'button' and e[2] == 0 for e in x.a) and x.room.verb in ('button', 'far')
    if not (x.room.down and type(x.a) is tuple): return False
    whose = lambda name: getattr(x.room.made.get(name), 'client', name)
    return x.b in (None, 'nothing') or whose(x.b[0]) == whose(x.room.pressed)


@wanted
def an_instant_may_be_drawn(x):
    """PARITY.md: until a new window has said whose dialog it is, it lies in the strip, and what that brings into sight may be drawn."""
    m = x.room.asked.get(x.name.split(':')[0])
    return m is not None and x.key.endswith(': this step') and x.room.verb == 'window' and x.a == 'nothing' and x.b == [('done',)] and not seen(x, m.name)


@wanted
def frames_are_for_what_is_shown(x):
    """PARITY.md: one that asked when to draw next, and shows nothing now, hears so once it is seen again."""
    m = x.room.asked.get(x.name.split(':')[0])
    return m is not None and x.key.endswith(': this step') and x.b == 'nothing' and x.a == [('done',)] and not (getattr(m, 'up', False) and m.name in x.room.made)


@wanted
def a_second_frame_is_answered_too(x):
    """RUST-BUGS.md S78: Rust answers only a window's first xdg-decoration, unless the mode changes."""
    return x.key.endswith('.frame configure') and x.a == 'nothing' and any(t.label == x.name and 'frame' in getattr(m, 'twice', ()) for m in x.room.made.values() for t in m.late.values())


@place
def who_gives_its_frame_back_draws_its_own(x):
    """RUST-BUGS.md S78: without its decoration a window draws its frame itself, and has the color of
    the ring under its corners; in Rust it keeps the look it had."""
    all = rects(x, {m.name for m in x.room.made.values() if 'frame' in getattr(m, 'twice', ()) and 'frame' not in m.late})
    near = lambda p, a, b: -RING <= p - a <= 25 or -RING <= b - p <= 25
    return (lambda px, py: any(near(px, l, r) and near(py, t, b) for l, t, r, b in all)) if all else None


@wanted
def the_pointer_stays_where_it_was_on_the_glass(x):
    """PARITY.md: on an output that is scaled anew the pointer stays on the same pixel; in Rust it jumps."""
    return x.key.endswith(': this step') and x.room.verb in ('scale', 'reload', 'plug') and x.a == 'nothing' and type(x.b) is list and all(e[0] == 'relative_motion' for e in x.b)


@wanted
def each_pointer_counts_its_own_clicks(x):
    """RUST-BUGS.md S79: two old wl_pointers of one program count the parts of a click together there."""
    return ' wl_pointer' in x.key and type(x.a) is type(x.b) is list and bare(x.a) == bare(x.b) and sum(k.startswith(x.key.split(' ')[0] + ' wl_pointer') and k.endswith(': this step') for k in x.rust) > 1


@wanted
def a_button_goes_with_its_window(x):
    """PARITY.md: nobody hears that a button is up whose window was closed. Rust says so to
    its last menu, or gives the pointer to whom it is on then."""
    if ' wl_pointer' in x.key and x.room.down and type(x.a) is tuple and x.b in (None, 'nothing'):
        m = x.room.made.get(x.room.pressed); return m is None or m.client.gone
    return x.room.verb in ('close', 'hide') and ' wl_pointer' in x.key and x.b == 'nothing' and type(x.a) is list and all(e[0] == 'button' and e[2] == 0 for e in x.a) and (x.room.verb == 'hide' or x.blood.get(x.key.split(':')[0]) is None)


@wanted
def what_is_above_has_the_pointer(x):
    """RUST-BUGS.md S81: a part that was put below its parent is drawn below it, and has its pointer."""
    if ' wl_pointer' not in x.key and not x.key.endswith(' drag') or type(x.a) is not tuple or not x.a: return False
    m = x.room.made.get(x.a[0])
    while m is not None and m.kind == 'part':
        if getattr(m, 'under', False): return type(x.b) is tuple and bool(x.b)
        m = m.over
    return False


@wanted
def a_picture_that_went_unseen_was_discarded(x):
    """RUST-BUGS.md S82: a program that closes its window before its picture was shown never hears that it was not."""
    return x.a == 'nothing' and x.b == [('discarded',)] and x.room.verb == 'close'


@wanted
def a_pull_goes_on_until_the_button_is_up(x):
    """RUST-BUGS.md S75: Rust forgets it when the window's picture has it ask for another size; here it is resizing (3) still."""
    if not x.key.endswith('.top configure') or not x.room.down or type(x.a) is not tuple or type(x.b) is not tuple: return False
    return x.a[:2] == x.b[:2] and json.loads(x.b[2]) == sorted([3, *json.loads(x.a[2])]) and 3 not in json.loads(x.a[2])


@wanted
def a_new_device_hears_what_was_copied(x):
    """RUST-BUGS.md S86: one that is made while its program has the keyboard is told in Rust only with the next copy."""
    who, _, thing = x.key.partition(' ')
    return thing.startswith('wl_data_device_') and thing.endswith(' selection') and x.a == 'nothing' and x.b == x.blood.get(f'{who} wl_data_device1 selection')


@wanted
def a_name_goes_with_its_workspace(x):
    """RUST-BUGS.md S88: Rust still names the screen that a workspace came from when that workspace is gone."""
    if ' ext_workspace_manager_v1' not in x.key or not isinstance(x.a, list) or not isinstance(x.b, list): return False
    bare = lambda all: [(on, [[(k, v.split(' ')[0] if k == 'name' else v) for k, v in w] for w in has]) for on, has in all]
    more = lambda all: {v for _, has in all for w in has for k, v in w if k == 'name' and ' ' in v}
    return bare(x.a) == bare(x.b) and more(x.b) < more(x.a)


@wanted
def the_switcher_closes_by_the_clock(x):
    """After ten seconds, which on a slow machine may have passed for one of the two."""
    return x.key.startswith(('ipc switcher', 'ear of switcher')) and time.time() - getattr(x.room, 'cycled_at', time.time()) > 8


@wanted
def the_switcher_counts_the_columns_there_are(x):
    """RUST-BUGS.md S85: when a window goes, Rust tells who listens to the switcher the columns and workspaces of before."""
    if not x.key.startswith('ear of switcher: ') or type(x.a) is not dict or type(x.b) is not dict: return False
    bare = lambda e: {**e, 'windows': [{k: v for k, v in w.items() if k not in ('workspace', 'column', 'columns')} for w in e.get('windows', [])]}
    return bare(x.a) == bare(x.b) and all((p.get(k) is None) == (q.get(k) is None) and (p.get(k) or 0) >= (q.get(k) or 0) for k in ('workspace', 'column', 'columns') for p, q in zip(x.a['windows'], x.b['windows']))


@wanted
def what_was_taken_away_was_not_shown(x):
    """RUST-BUGS.md S84: of a picture taken away behind the lock, Rust says when it is open that it was shown."""
    return x.b == 'nothing' and x.a == [('sync_output',), ('presented',)] and x.room.verb == 'unlock'
