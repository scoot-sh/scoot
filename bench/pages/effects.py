"""What each setting of config.toml does, seen: a small scene in which it must show. The scene is
played with the usual value and with others, in both programs. It holds when nothing said and the
usual value look alike, another value looks otherwise, and Blood shows what Rust shows."""
import concurrent.futures, difflib, importlib.util, os, re, shutil, subprocess, sys, tempfile, time
import config, read

HERE = os.path.dirname(os.path.realpath(__file__)); DESK = os.path.join(HERE, '../compositor')


def talk():
    """compositor-talk.py, which takes its programs from the command line."""
    if 'talk' not in sys.modules:
        sys.path.insert(0, DESK); spec = importlib.util.spec_from_file_location('talk', DESK + '/compositor-talk.py'); m = importlib.util.module_from_spec(spec); sys.modules['talk'] = m; spec.loader.exec_module(m)
    return sys.modules['talk']


def run(words, env):
    """How a command ends, and what it says."""
    r = subprocess.run(words, env=env, capture_output=True, text=True, errors='replace', stdin=subprocess.DEVNULL, timeout=30); return r.returncode, r.stdout + r.stderr


def places(w): w.tell('windows', 'app_id', 'rect', 'floating', 'visible', 'focused', 'workspace', type='windows')
def said_by(w, name): return open(f'{w.room}/{name}', errors='replace').read() if os.path.exists(f'{w.room}/{name}') else 'nothing'
def until(w, name, seconds=5):
    end = time.time() + seconds
    while not os.path.exists(f'{w.room}/{name}') and time.time() < end: time.sleep(0.02)
    time.sleep(0.05); return said_by(w, name)


def tiles(w):
    c = w.client('a')
    for n, color in (('org.one', 0xffc04040), ('org.two', 0xff40c040)): c.window(n, color); w.still()
    places(w); w.shot('the desktop')


def pointer(w): w.client('a').window('one'); w.move(300, 300); w.still(); w.shot('the pointer', cursor=True, crop=(200, 200, 400, 400))


def given(w):
    """What a program is started with."""
    w.act('spawn', 'sh', f'{w.room}/tell'); w.note('XCURSOR', until(w, 'told'))


def hidden(w):
    c = w.client('a'); c.window('one'); w.act('toggle-fullscreen'); w.move(300, 300); w.still(); time.sleep(0.6); w.shot('a while later', cursor=True, crop=(280, 280, 60, 60)); w.move(310, 300); w.shot('moved', cursor=True, crop=(280, 280, 60, 60))


def frames(w):
    """Asked for before the first picture, as most do, and after it."""
    c = w.client('a'); m = c.bind('zxdg_decoration_manager_v1'); m.last = lambda: c.last.get(('zxdg_toplevel_decoration_v1', 'configure'))
    s = c.window('one'); d = m.get_toplevel_decoration(s.top); c.sync(); w.still(); c.sync(); w.note('late, it is told at once', (m.last(), 'cut off' if c.gone else 'there')); d.set_mode(1); c.sync(); w.still(); c.sync(); w.note('late, it is told', (m.last(), 'cut off' if c.gone else 'there'))
    n = c.compositor.create_surface(); x = c.shell.get_xdg_surface(n); t = x.get_toplevel(); d = m.get_toplevel_decoration(t); d.set_mode(1); n.commit(); c.sync(); w.still(); c.sync(); w.note('in time, it is told', (m.last(), 'cut off' if c.gone else 'there'))


def locks(w): w.act('lock'); w.note('it ran', until(w, 'ran', 2))
def idles(w): time.sleep(1.6); w.note('it ran', said_by(w, 'ran'))
def starts(w): until(w, 'ran', 2); time.sleep(0.2); w.note('they ran', sorted(said_by(w, 'ran').split('\n')))


def moves(w):
    """How long a window is under way."""
    c = w.client('a'); took = []
    for n in ('one', 'two', 'three'): c.window(n, 0xffc04040)
    for way in ('left', 'right') * 4:
        for _ in 'ab': w.act('focus-column', way)
        began = time.time(); last = w.pixels(); moved = 0
        while time.time() < began + 1:
            now = w.pixels()
            if now != last: moved = time.time() - began
            last = now
        took.append(moved)
    # A busy machine makes it longer, never shorter.
    w.note('under way for', 'no time' if min(took) < 0.05 else 'a while' if min(took) < 0.42 else 'half a second'); w.shot('there')


def told(w):
    """What a program that listens for toasts is told of one from each source."""
    import json, socket
    s = socket.socket(socket.AF_UNIX); s.settimeout(1); s.connect(w.dir + '/s'); f = s.makefile('rw'); f.write('{"type":"subscribe","events":["toast"]}\n'); f.flush(); f.readline()
    for source in ('screenshot', 'clipboard', 'look', 'volume', 'brightness', 'microphone', 'reload', 'mine'):
        if source == 'reload': open(w.dir + '/config/scoot/config.toml', 'a').write('\n[layout]\ngap = "x"\n'); w.ask(type='reload')
        else: r = w.ask(type='toast', source=source, message='x', value=3, max=9); w.note(source, r)
        try: w.note('heard', f.readline().strip().replace(w.dir, 'DIR'))
        except OSError: w.note('heard', 'nothing'); s.close(); s = socket.socket(socket.AF_UNIX); s.settimeout(1); s.connect(w.dir + '/s'); f = s.makefile('rw'); f.write('{"type":"subscribe","events":["toast"]}\n'); f.flush(); f.readline()


def wheel(w):
    c = w.client('a')
    for n in 'abcdef': c.window(n)
    w.move(400, 300); p = w.ask(type='windows')
    for dy in (15, 15, 15, 15): w.ask(type='scroll', dx=0, dy=dy); places(w)


def floats(w):
    c = w.client('a'); p = c.window('org.gnome.Nautilus', 0xffc04040); d = c.compositor.create_surface(); x = c.shell.get_xdg_surface(d); t = x.get_toplevel(); t.set_title('Properties of x'); t.set_app_id('org.gnome.Nautilus'); t.set_parent(p.top); d.commit(); c.sync(); x.ack_configure(c.value(x.label, 'configure')); d.attach(c.buffer(300, 200, 0xff40c040), 0, 0); d.commit(); c.sync(); w.still()
    c.window('org.gnome.Calculator', 0xff4040c0); c.window('A Picture-in-Picture of it', 0xffc0c040); w.still(); places(w)


def switching(w):
    """One window here, two on another workspace, one on another output."""
    c = w.client('a'); c.window('one'); c.window('two'); w.act('focus-workspace', 'down'); c.window('three'); w.move(1400, 300); c.window('far'); w.move(300, 300); w.act('focus-output-index', '0'); w.act('switcher', 'next'); r = w.ask(type='switcher'); w.note('it lists', [x.get('app_id', x) for x in r.get('windows', r.get('switcher', {}).get('windows', []))] or r); w.note('it ran', until(w, 'ran', 1)); w.act('switcher', 'cancel')

switching.flags = ('--outputs', '2')


def offered(w): w.note('offered', sorted(n for n in w.client('a').globals if 'virtual' in n or 'gesture' in n))


def heard(w):
    import json, socket
    s = socket.socket(socket.AF_UNIX); s.settimeout(1); s.connect(w.dir + '/s'); f = s.makefile('rw'); f.write('{"type":"subscribe","events":["accessibility"]}\n'); f.flush(); w.note('told', (f.readline(), f.readline()))


def screens(w): w.tell('outputs', 'name', 'rect', 'usable', 'scale', 'gap', type='outputs'); w.client('a').window('one'); places(w)


RUNS = 'sh DIR/locker.sh a'
# The setting, the scene it shows in, what else the file says, and other values if the page's or config.OTHER do not show.
SCENES = {
    'layout.*': (tiles, '', None), 'layout.default_column_width': (tiles, '', ['0', '2', '99']), 'appearance.*': (tiles, '', None), 'appearance.window_shadow': (tiles, 'corner_radius = 12', None),
    'appearance.corner_radius': (tiles, '', ['7', '20', '9999']), 'appearance.corner_profile': (lambda w: (w.client('a').window('one'), w.shot('one window')), 'corner_radius = 24', None), 'appearance.focus_ring_app_tint': (tiles, '', ['0.35', '1.0']), 'appearance.focus_ring_glow': (tiles, '', ['0.3', '1.0']),
    'appearance.cursor_color': (pointer, '', ['"#ff0000"', '"#11111180"']), 'appearance.cursor_size': (given, '', ['24', '4', '300']), 'appearance.cursor_theme': (given, '', None), 'appearance.cursor_hide_after_ms': (hidden, '', ['200']), 'appearance.prefer_no_csd': (frames, '', None),
    'lock.command': (locks, '', [f'"{RUNS}"', '["sh", "DIR/locker.sh", "a b", "c"]']), 'lock.idle_timeout': (idles, f'command = "{RUNS}"', ['1']), 'autostart.commands': (starts, '', [f'["spawn {RUNS}", "spawn {RUNS}2"]']),
    'animation.enabled': (moves, 'duration_ms = 500', None), 'animation.duration_ms': (moves, 'enabled = true', ['0', '500', '9999']), 'accessibility.reduce-transparency': (heard, '', None), 'accessibility.reduce-motion': (heard, '', None), 'toast.*': (told, '', None), 'toast.duration': (told, '', ['500', '10000', '4000']),
    'scroll.step': (None, 'compositor-words.txt and compositor_remote_scenes.py far_wheel_binds: it counts only for a pad', None), 'floating.auto': (floats, '', None),
    'switcher.scope': (switching, 'command = []', None), 'switcher.command': (switching, '', ['["sh", "DIR/locker.sh", "x"]']), 'gestures.client_gestures': (None, 'nested-host.py: only offered where a pad can be', None), 'virtual_input.enabled': (offered, '', None),
    'output.scale': (screens, '', ['1.5', '1.33', '9.0']),
}


class Room:
    """A folder with the small programs that scoot is told to start: they write down that they ran."""
    def __enter__(self):
        self.at = d = tempfile.mkdtemp(prefix='blood-pages-', dir='/tmp'); open(d + '/locker.sh', 'w').write(f'echo "$# $*" >> {d}/ran\n'); open(d + '/tell', 'w').write(f'env | grep XCURSOR | sort > {d}/new; mv {d}/new {d}/told\n')
        os.mkdir(d + '/bin')
        for n in ('foot', 'scoot', 'scootlock'): open(f'{d}/bin/{n}', 'w').write(f'#!/bin/sh\necho "{n} $*" >> {d}/ran\n'); os.chmod(f'{d}/bin/{n}', 0o755)
        return self
    def __exit__(self, *_): shutil.rmtree(self.at, True)


def play(program, text, scene):
    with Room() as room:
        w = talk().World(program, text.replace('DIR', room.at), getattr(scene, 'flags', ()), dict(PATH=f'{room.at}/bin:{os.environ["PATH"]}')); w.scoot, w.room = program, room.at
        try: scene(w)
        except Exception as e: w.lines.append(f'the scene broke: {type(e).__name__} {e}')
        # One that has quit does not take what is left to write.
        try: w.file.close()
        except OSError: pass
        lines = w.end()
    # How a file is wrong each says in its own words (PARITY.md).
    return [re.sub(r'(Reload failed: could not reload config file).*?(","muted|$)', r'\1\2', re.sub(r'(?s)(refused: could not reload config file).*', r'\1', l.replace(room.at, 'DIR').replace(w.dir, 'RUN'))) for l in lines]


def file(table, key, value, more): return f'[{table}]\n' + (f'{key} = {value}\n' if value is not None else '') + (more + '\n' if more else '')


def check(rust, blood, said, tell):
    talk(); pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); todo = []
    for s, table, keys in config.rows(said):
        for key in keys:
            full = f'{table}.{key}'; scene, more, values = SCENES.get(full) or SCENES.get(f'{table}.*') or (None, None, None)
            if not scene:
                if more: tell(s, None, f'{full}: {more}')
                continue
            usual = config.literal((read.codes(s.cells['Default']) or [''])[0]); values = values or config.others(s, full, usual)
            ask = lambda v, table=table, key=key, more=more, scene=scene: [pool.submit(play, p + '/scoot', file(table, key, v, more), scene) for p in (rust, blood)]
            todo.append((s, full, usual, ask, {v: ask(v) for v in dict.fromkeys([None, usual, *values])}))
    concurrent.futures.wait([f for t in todo for fs in t[4].values() for f in fs])
    for s, full, usual, ask, plays in todo:
        said = judged(full, usual, {v: [f.result() for f in fs] for v, fs in plays.items()})
        # On a busy machine a moment is missed: what is not as it should be is played once more, with nothing beside it.
        if not all(good for good, _, _ in said): said = judged(full, usual, {v: [f.result() for f in ask(v)] for v in plays})
        for one in said: tell(s, *one)


def judged(full, usual, got):
    out, bare = [], got[None]; tell = lambda *a: out.append(a if len(a) == 3 else (*a, True))
    for v, (r, b) in got.items():
        broke = [l for l in b + r if 'the scene broke' in l or 'GONE' in l]; apart = [l for l in difflib.unified_diff(r, b, 'rust', 'blood', lineterm='', n=0) if l[0] in '+-' and l[:3] not in ('+++', '---')]
        if broke: tell(False, f'{full} = {v}: {broke[0]}'); continue
        if apart: tell(False, f'{full} = {v}: Blood shows something else than Rust: ' + ' '.join(apart)[:500]); continue
        if v == usual and v is not None: tell(b == bare[1], f'{full} = {v} looks as nothing said' + ('' if b == bare[1] else ': NOT SO: ' + str([l for l in b if l not in bare[1]])[:300]), r == bare[0])
        elif v is not None: tell(b != bare[1], f'{full} = {v} shows' + ('' if b != bare[1] else ': NOTHING CHANGES'), r != bare[0])
    return out
