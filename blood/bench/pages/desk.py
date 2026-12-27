"""What scoot/windows.md and scoot/outputs.md say of window rules, the open switcher and the entries for
outputs: each said thing is done in a headless scoot, and must be as the page says and as in Rust."""
import concurrent.futures, json, os, re
import effects, read

WINDOWS, OUTPUTS = 'scoot/windows.md', 'scoot/outputs.md'


def opened(c, app, title=None, size=None, parent=None):
    """A window with an app id and a title of its own."""
    if not hasattr(c, 'shell'): c.compositor, c.shm, c.shell = (c.bind(n) for n in ('wl_compositor', 'wl_shm', 'xdg_wm_base'))
    s = c.compositor.create_surface(); x = c.shell.get_xdg_surface(s); t = x.get_toplevel(); t.set_app_id(app); t.set_title(title or app)
    if parent: t.set_parent(parent.top)
    s.commit(); c.sync(); c.world.still(); c.sync(); s.asked = c.last[t.label, 'configure'][:2]; w, h = s.asked if s.asked[0] else size or (300, 200)
    x.ack_configure(c.value(x.label, 'configure')); s.attach(c.buffer(w, h, 0xff40c040), 0, 0); s.commit(); c.sync(); c.world.still(); c.sync(); s.top = t; return s


def windows(w): return {x['app_id'] + ('' if x['title'] == x['app_id'] else '/' + x['title']): x for x in w.ask(type='windows')['windows']}
def floating(w): return sorted(n for n, x in windows(w).items() if x['floating'])
def rect(x): return [x['rect'][k] for k in ('x', 'y', 'width', 'height')] if 'width' in x['rect'] else list(x['rect'].values())
def reload(w, text): open(w.dir + '/config/scoot/config.toml', 'w').write(text); return w.ask(type='reload')
def outputs(w): return {o['name']: o for o in w.ask(type='outputs')['outputs']}
def rule(**said): return '[[window_rule]]\n' + ''.join(f'{k} = {json.dumps(v)}\n' for k, v in said.items())


def floats(*names):
    """Which of these float once they are open; "app/title" names both."""
    def scene(w):
        c = w.client('a')
        for n in names: opened(c, *n.split('/'))
        return floating(w)
    return scene


def dialog(w): c = w.client('a'); opened(c, 'dialog', parent=opened(c, 'app')); return floating(w)
def centered(w):
    """A dialog's middle, less its parent's."""
    c = w.client('a'); opened(c, 'dialog', size=(300, 200), parent=opened(c, 'app')); a, d = (rect(windows(w)[n]) for n in ('app', 'dialog')); return [abs(d[i] + d[i + 2] / 2 - a[i] - a[i + 2] / 2) <= 1 for i in (0, 1)]
def asked(w): return list(opened(w.client('a'), 'x').asked)
def usable(w): got = asked(w); o = next(iter(outputs(w).values())); u = o.get('usable') or o['rect']; return [got[0] <= u['width'], got[1] <= u['height'], got[0] > 1000]
def tiled(w): return asked(w) == list(opened(w.client('b'), 'y').asked)
def later(w): c = w.client('a'); opened(c, 'foot'); reload(w, rule(match_app_id='foot*', float=True)); opened(c, 'foot2'); return floating(w)


def refused(text):
    """A reload with a rule that is of no use says which, each time."""
    def scene(w): return ['window_rule' in json.dumps(reload(w, text)) for _ in 'ab']
    return scene


def stepped(*keys):
    """The switcher over four windows, opened on the one used before; what it stands on after each key, and in the end which window has the focus."""
    def scene(w):
        c = w.client('a')
        for n in 'dcba': opened(c, n)
        at = lambda: (lambda s: s['windows'][s['selected']]['app_id'] if s.get('open') else 'closed')(w.ask(type='switcher')); w.act('switcher', 'next'); got = [at()]
        for k in keys: w.key(k); got.append(at())
        w.still(); return got + [next(n for n, x in windows(w).items() if x['focused'])]
    return scene


def places(w): return {n: rect(o) for n, o in outputs(w).items()}
def scales(w): return {n: round(o['scale'], 4) for n, o in outputs(w).items()}
def msg(w, *words): r = effects.run([w.scoot, 'msg', *words], dict(os.environ, SCOOT_SOCKET=w.dir + '/s')); return r[0]
def after(text, tell): return lambda w: (reload(w, text), tell(w))[1]
def live(w): one = msg(w, 'output-scale', 'headless-2', '1.5'), scales(w); two = msg(w, 'output-scale', 'headless-2', 'reset'), scales(w); three = msg(w, 'output-scale', 'headless-2', '9'), scales(w); msg(w, 'output-scale', 'headless', '3'); reload(w, SCALED); return [*one, *two, *three, scales(w)]
def entry(name, **said): return f'[[outputs]]\nname = "{name}"\n' + ''.join(f'{k} = {json.dumps(v)}\n' for k, v in said.items())


SCALED = '[output]\nscale = 1.5\n' + entry('headless-2', scale=2.0)
TWO = ('--outputs', '2')
# Page, the row's first cell, what is said, config.toml, flags, the scene, and what must come of it.
SAID = [
    (WINDOWS, '`match_app_id`', 'the whole of it, and as it is written', rule(match_app_id='foot', float=True), (), floats('foot', 'foot2', 'Foot', 'a foot'), ['foot']),
    (WINDOWS, '`match_app_id`', '* is anything', rule(match_app_id='*foot*', float=True), (), floats('foot', 'foot2', 'Foot', 'a foot'), ['a foot', 'foot', 'foot2']),
    (WINDOWS, '`match_app_id`', '? is one character', rule(match_app_id='fo?t', float=True), (), floats('foot', 'fot', 'fooot', 'fort'), ['foot', 'fort']),
    (WINDOWS, '`match_app_id`', 'a rule without a matcher is refused by name each time', '', (), refused(rule(float=True)), [True, True]),
    (WINDOWS, '`match_title`', 'the title counts, not the app id', rule(match_title='*Picture*', float=True), (), floats('Picture/no', 'a/My Picture', 'b/other'), ['a/My Picture']),
    (WINDOWS, '`match_title`', 'with both, both must match', rule(match_app_id='a', match_title='one', float=True), (), floats('a/one', 'a/two', 'b/one'), ['a/one']),
    (WINDOWS, '`float`', 'false keeps a dialog in the strip', rule(match_app_id='dialog', float=False), (), dialog, []),
    (WINDOWS, '`float`', 'true also with auto = false', '[floating]\nauto = false\n' + rule(match_app_id='foot', float=True), (), floats('foot', 'b'), ['foot']),
    (WINDOWS, '`float`', 'a later rule overrides an earlier one', rule(match_app_id='*', float=True) + rule(match_app_id='foot', float=False), (), floats('foot', 'b'), ['b']),
    (WINDOWS, '`float`', 'a reload counts for windows that come after it', '', (), later, ['foot2']),
    (WINDOWS, '`size`', 'it is asked for that size', rule(match_app_id='x', float=True, size=[640, 360]), (), asked, [640, 360]),
    (WINDOWS, '`size`', 'a field that a later rule does not set stays', rule(match_app_id='x', float=True, size=[640, 360]) + rule(match_app_id='*', float=True), (), asked, [640, 360]),
    (WINDOWS, '`size`', 'no larger than there is room', rule(match_app_id='x', float=True, size=[65535, 65535]), (), usable, [True, True, True]),
    (WINDOWS, '`size`', 'nothing for a tiled one', rule(match_app_id='x', size=[640, 360]), (), tiled, True),
    (WINDOWS, '`size`', 'a size of nothing is refused by name each time', '', (), refused(rule(match_app_id='x', float=True, size=[0, 5])), [True, True]),
    (WINDOWS, '`[floating] auto`', 'a dialog floats, over the middle of its parent', '', (), centered, [True, True]),
    (WINDOWS, '`[floating] auto`', 'false keeps it in the strip', '[floating]\nauto = false\n', (), dialog, []),
    (WINDOWS, '<kbd>Tab</kbd> / <kbd>Shift</kbd>+<kbd>Tab</kbd>', 'forth, and back', '[switcher]\ncommand = []\n', (), stepped('Tab', 'Tab', 'shift+Tab', 'Return'), ['b', 'c', 'd', 'c', 'closed', 'c']),
    (WINDOWS, 'arrow keys', 'right and down forth, left and up back', '[switcher]\ncommand = []\n', (), stepped('Right', 'Down', 'Left', 'Up', 'Return'), ['b', 'c', 'd', 'c', 'b', 'closed', 'b']),
    (WINDOWS, '<kbd>Return</kbd>', 'switches', '[switcher]\ncommand = []\n', (), stepped('Return'), ['b', 'closed', 'b']),
    (WINDOWS, '<kbd>Escape</kbd>', 'does not switch', '[switcher]\ncommand = []\n', (), stepped('Tab', 'Escape'), ['b', 'c', 'closed', 'a']),
    (WINDOWS, 'any other key', 'does not switch, and does what it does', '[switcher]\ncommand = []\n', (), stepped('Tab', 'super+h'), ['b', 'c', 'closed', 'b']),
    (OUTPUTS, '`[[outputs]] name`', 'exactly, with its case; others wait', entry('Headless', scale=2.0) + entry('DP-1', scale=2.0) + entry('headless-2', scale=2.0), TWO, scales, {'headless': 1.0, 'headless-2': 2.0}),
    (OUTPUTS, '`[output] scale`', 'for each without one of its own; the nearest 1/120', '[output]\nscale = 1.33\n' + entry('headless-2', scale=2.0), TWO, scales, {'headless': 1.3333, 'headless-2': 2.0}),
    (OUTPUTS, '`[output] scale`', 'no more than 4', '[output]\nscale = 9.0\n', (), scales, {'headless': 4.0}),
    (OUTPUTS, '`[output] scale`', 'no less than 0.5', '[output]\nscale = 0.1\n', (), scales, {'headless': 0.5}),
    (OUTPUTS, '`[[outputs]] scale`', 'live', '', TWO, after(SCALED, scales), {'headless': 1.5, 'headless-2': 2.0}),
    (OUTPUTS, '`[[outputs]] scale`', 'msg output-scale beats it until a reset or a reload, and refuses what is out of range', SCALED, TWO, live, [0, {'headless': 1.5, 'headless-2': 1.5}, 0, {'headless': 1.5, 'headless-2': 2.0}, 1, {'headless': 1.5, 'headless-2': 2.0}, {'headless': 1.5, 'headless-2': 2.0}]),
    (OUTPUTS, '`[[outputs]] mode`', "that output's size", entry('headless-2', mode='800x600'), TWO, places, {'headless': [0, 0, 1280, 800], 'headless-2': [1280, 0, 800, 600]}),
    (OUTPUTS, '`[[outputs]] mode`', 'live', '', TWO, after(entry('headless', mode='800x600'), places), {'headless': [0, 0, 800, 600], 'headless-2': [800, 0, 1280, 800]}),
    (OUTPUTS, '`[[outputs]] position`', 'left of the first, and below it', entry('headless-2', position=[-1280, 0]) + entry('headless-3', position=[10, 800]), ('--outputs', '3'), places, {'headless': [0, 0, 1280, 800], 'headless-2': [-1280, 0, 1280, 800], 'headless-3': [10, 800, 1280, 800]}),
    (OUTPUTS, '`[[outputs]] position`', 'those after it go behind it', entry('headless', position=[1280, 0]), ('--outputs', '3'), places, {'headless': [1280, 0, 1280, 800], 'headless-2': [2560, 0, 1280, 800], 'headless-3': [3840, 0, 1280, 800]}),
    (OUTPUTS, '`[[outputs]] position`', 'live', '', TWO, after(entry('headless-2', position=[0, -800]), places), {'headless': [0, 0, 1280, 800], 'headless-2': [0, -800, 1280, 800]}),
]
ELSEWHERE = {'click a card': 'launch/launch-switcher.py', '`[floating] modifier`': 'compositor_motion_scenes.py hauling'}


def did(programs, text, flags, scene):
    w = effects.talk().World(programs + '/scoot', text, flags); w.scoot = programs + '/scoot'
    try: return scene(w)
    except Exception as e: return f'the scene broke: {type(e).__name__} {e}'
    finally: w.end()


def check(rust, blood, said, tell):
    hand = read.ByHand('desk.py'); effects.talk(); pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); rows = {(s.page, s.key): s for s in said if s.kind == 'row'}
    for page, key, what, text, flags, scene, want, sides in [(*t, [pool.submit(did, p, t[3], t[4], t[5]) for p in (rust, blood)]) for t in SAID]:
        s = rows.get((page, key)); r, b = (f.result() for f in sides)
        if s is None: raise SystemExit(f'WRONG  {page} has no row {key} any more: desk.py')
        hand.row(s); tell(s, b == want, f'{key} {what}' + ('' if b == want else f': NOT SO: {b}, not {want}'), r == want); tell(s, b == r, f'{key} {what}, as in Rust' + ('' if b == r else f': NOT SO: {r} and here {b}'))
    for (page, key), s in rows.items():
        if page in (WINDOWS, OUTPUTS) and key in ELSEWHERE: tell(s, None, ELSEWHERE[key])
    hand.end(tell)
