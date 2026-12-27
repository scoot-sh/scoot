"""What scripts and programs of others rely on: the JSON documents of looks/index.md, held against the shape that
the page writes down; the tables of reference/look-targets.md and the base16 slots of look-format.md, done;
the kinds of events by protocol."""
import concurrent.futures, json, os, re, shutil, subprocess, tempfile, time, tomllib
import commands, effects, read

LOOKS, TARGETS, FORMAT, EVENTS = 'looks/index.md', 'reference/look-targets.md', 'reference/look-format.md', 'msg/events.md'


# A shape as the page writes it, such as {"active": {`name`, `rendered`} or null, "notes": [...]}.
def shape(text):
    text = re.sub(r'\(\{(.*?)\}[^)]*\)', r': {\1}', re.sub(r'\(`[^{]*?\)', '', text)).replace('`', '').replace('\\', '')
    words = re.findall(r'"[^"]*"|[\w-]+|\.\.\.|[{}\[\]:,|]', text); at = 0
    def skip():
        nonlocal at
        while at < len(words) and words[at] not in ',}]': at += 1
    def value():
        nonlocal at
        w = words[at]
        if w == '{':
            out = {}; at += 1
            while words[at] != '}':
                if words[at] in (',', '...'): at += 1; continue
                name = words[at].strip('"'); at += 1; out[name] = None
                if words[at] == ':': at += 1; out[name] = value()
                skip()
            at += 1; return out
        if w == '[':
            at += 1; one = value() if words[at] in '{[' else None
            while words[at] != ']': at += 1
            at += 1; return [one]
        at += 1; return None
    return value()


def unlike(want, got, at='it'):
    """What the page names and is not there, and what is there without a name."""
    if want is None or got is None: return []
    if isinstance(want, list): return [f'{at} is no list'] if not isinstance(got, list) else [p for x in got[:3] for p in unlike(want[0], x, at + '[]')]
    if not isinstance(got, dict): return [f'{at} is {json.dumps(got)[:60]}']
    return [f'{at} has no {k}' for k in want if k not in got] + [f'{at} has {k}, which the page does not name' for k in got if k not in want] + [p for k in want if k in got for p in unlike(want[k], got[k], f'{at}.{k}')]


class Home(commands.House):
    def look(self, *words, wait=20):
        r = subprocess.run([self.programs + '/scoot', 'look', *words], env=self.env, cwd=self.at + '/work', capture_output=True, text=True, timeout=wait, stdin=subprocess.DEVNULL); return r.returncode, r.stdout, r.stderr


def documents(programs):
    """Every document of the table, from a desk of its own."""
    h = Home(programs); out = {}
    def take(name, *words):
        how, said, err = h.look(*words, '--json')
        try: out[name] = json.loads(said)
        except ValueError: out[name] = f'ends with {how}: {(said + err)[-200:]}'
    try:
        h.desk(); take('list', 'list'); take('names', 'list', '--names'); take('apply', 'apply', 'linen'); take('current', 'current'); take('show', 'show', 'linen'); take('validate', 'validate', 'linen'); take('build', 'build', './my-look', '--out', 'built')
        for w in ('next', 'prev', 'random', 'sync', 'toolkit', 'wiring'): take(w, w)
        take('new', 'new', 'fresh', '--from', 'linen'); take('preview', 'preview', 'linen'); take('install', 'install', './handed-over'); take('capture', 'preview', 'handed-over', '--capture'); take('export', 'export', 'linen', '--out', 'linen.tar'); take('save', 'save', 'tweaked')
        take('target add', 'target', 'add', './pack'); take('trusted', 'target', 'add', './pack', '--trust')
        w = subprocess.Popen([h.programs + '/scoot', 'look', 'watch', './my-look', '--json'], env=h.env, cwd=h.at + '/work', stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        try: out['watch'] = first(w.stdout)
        finally: w.terminate(); w.wait(5)
        take('off', 'auto'); take('schedule on', 'auto', '--light', 'linen', '--dark', 'afterglow', '--schedule', '07:00/19:00'); take('schedule', 'auto'); take('off now', 'auto', '--off')
        take('sun on', 'auto', '--light', 'linen', '--dark', 'afterglow', '--sun', '--latitude', '52.5', '--longitude', '13.4'); take('sun', 'auto'); h.look('auto', '--off'); take('portal on', 'auto', '--light', 'linen', '--dark', 'afterglow', '--follow-portal'); take('portal', 'auto'); return out
    finally: h.end()


def first(stream):
    """The first document of a stream."""
    said = ''
    while l := stream.readline():
        said += l
        try: return json.loads(said)
        except ValueError: pass
    return 'nothing: ' + said


def told(programs, scene, *a):
    """Something done in a home without a desk."""
    h = Home(programs, pictures=False)
    try: return scene(h, *a)
    except Exception as e: return f'the scene broke: {type(e).__name__} {e}'
    finally: h.end()


def target(at, name='t', toml=None, template='x {{ palette.accent }}', **say):
    """A target: its folder with the two files."""
    d = f'{at}/{name}'; os.makedirs(d, exist_ok=True); say = dict(name=f'"{name}"', output='"t/out"', template='"a.tmpl"') | say
    open(d + '/target.toml', 'w').write(toml or ''.join(f'{k} = {v}\n' for k, v in say.items() if v is not None and not k.startswith('reload')) + ('[reload]\n' + ''.join(f'{k[7:]} = {v}\n' for k, v in say.items() if k.startswith('reload')) if any(k.startswith('reload') for k in say) else ''))
    if template is not None: open(d + '/a.tmpl', 'wb').write(template if isinstance(template, bytes) else template.encode())
    return d


def mine(h): return f'{h.at}/home/.config/scoot/look-targets'


def rendered(h, make, look='linen'):
    """What a build of this look renders of the targets that make() puts there: {file: text}, or refused."""
    make(h); how, said, err = h.look('build', look, '--out', h.at + '/work/out')
    if how: return 'refused'
    t = h.at + '/work/out/targets'; return {os.path.relpath(f'{d}/{f}', t): open(f'{d}/{f}').read() for d, _, fs in os.walk(t) for f in fs}


def one(**say): return lambda h: target(mine(h), **say)
def two(a, b): return lambda h: (target(mine(h), 'a', output=a), target(mine(h), 'b', output=b))
def linked(h): d = target(mine(h), template=None); open(h.at + '/work/real', 'w').write('x'); os.symlink(h.at + '/work/real', d + '/a.tmpl')
def out_of(h): target(mine(h)); os.symlink(h.at, f'{h.at}/home/.config/t')


def reloaded(h, argv, seconds):
    """What a reload's program was given, how long the change took, and how it ended."""
    open(h.at + '/bin/told', 'w').write(f'#!/bin/sh\nprintf "%s|" "$@" > {h.at}/heard\n'); os.chmod(h.at + '/bin/told', 0o755)
    target(mine(h), **{'reload.argv': argv, 'reload.timeout_secs': seconds}); h.desk(); since = time.time(); how = h.look('apply', 'linen')[0]; took = time.time() - since; return [how, open(h.at + '/heard').read() if os.path.exists(h.at + '/heard') else '', took < 4, os.path.exists(h.at + '/run/scoot-look-wayland-1/look/targets/t/out')]


A = {'t/out': 'x '}
OPTIONS = {
    'name': [('matches its folder', one(), True), ('not another', one(name='t', toml='name = "u"\noutput = "o"\ntemplate = "a.tmpl"\n'), False), ('required', one(toml='output = "o"\ntemplate = "a.tmpl"\n'), False), ('32 letters', lambda h: target(mine(h), 'a' * 32), True), ('not 33', lambda h: target(mine(h), 'a' * 33), False), ('no capitals', lambda h: target(mine(h), 'Kitty'), False), ('unknown keys refuse', one(color='"x"'), False)],
    'output': [('required', one(output=None), False), ('ASCII', one(output='"é"'), False), ('no ..', one(output='"../x"'), False), ('not absolute', one(output='"/x"'), False), ('nothing hidden', one(output='"a/.x"'), False), ('through no link out of the home', out_of, False), ('not the same twice', two('"x"', '"X"'), False), ('no file where another needs a folder', two('"x"', '"X/y"'), False), ('two of two', two('"x"', '"y"'), True)],
    'template': [('required', one(template=None), False), ('it must be there', lambda h: os.remove(target(mine(h)) + '/a.tmpl'), False), ('no link', linked, False)],
    'reload.argv': [('sixteen', one(**{'reload.argv': json.dumps(['x'] * 16)}), True), ('not 17', one(**{'reload.argv': json.dumps(['x'] * 17)}), False), ('not none', one(**{'reload.argv': '[]'}), False), ('no path that is relative', one(**{'reload.argv': '["./x"]'}), False)],
    'reload.timeout_secs': [(v, one(**{'reload.argv': '["true"]', 'reload.timeout_secs': v}), good) for v, good in (('1', True), ('300', True), ('0', False), ('301', False), ('1.5', False))],
}


def refuses(h, make):
    make(h); return h.look('validate', 'linen')[0] == 0


# What a token's row says of its values.
FORMS = [(r'^palette|^terminal|cursor.accent|cursor.body|wallpaper.(color|fill)', r'#[0-9a-fA-F]{6}|none'), (r'size', r'\d+(\.\d*[1-9])?'), (r'ui-weight', r'[1-9]00'), (r'opacity|motion-bounce', r'0(\.\d+)?|1'), (r'shape|duration', r'\d+'), (r'polarity', 'dark|light'), (r'temperature', r'\d{4,5}'), ('', r'[\w][\w .+-]*')]
FULL = '\n[effects]\nshadow = "soft"\nfill = "gradient"\nmotion = "spring"\nmotion-duration-ms = 300\nmotion-bounce = 0.5\n'


def tokens(key):
    a = read.codes(key); return [f'terminal.color{n}' for n in range(16)] if '…' in key else a


def looked(h, look, names):
    """What each token renders in this look, one build each."""
    if look == 'full':
        t = open(h.at + '/work/my-look/look.toml').read(); t = re.sub(r'(?ms)^\[effects\]\n.*?(?=^\[|\Z)', '', t); t = re.sub(r'(?m)^\[cursor\]\n(body = .*\n)?', '[cursor]\nbody = "#123456"\n', re.sub(r'(?m)^body = .*\n', '', t)); t = re.sub(r'(?ms)^\[wallpaper\]\n.*?(?=^\[|\Z)', '', t) + '\n[wallpaper]\ncolor = "#102030"\ntransition = "fade"\n' + FULL
        open(h.at + '/work/my-look/look.toml', 'w').write(t + ('' if '[night]' in t else '\n[night]\ntemperature = 3500\n')); look = './my-look'
    out = {}
    for n in names:
        shutil.rmtree(h.at + '/work/out', True); r = rendered(h, one(template='{{ ' + n + ' }}'), look); out[n] = r if isinstance(r, str) else r.get('t/out')
    return out


def over(h, key, value):
    """What a target renders of a token that the look sets anew for it, and what another target does."""
    f = h.at + '/work/my-look/look.toml'; open(f, 'a').write(f'\n[targets.t]\n"{key}" = {value}\n'); target(mine(h), 'u', output='"u/out"', template='{{ ' + key + ' }}'); r = rendered(h, one(template='{{ ' + key + ' }}'), './my-look'); return r if isinstance(r, str) else [r['t/out'], r['u/out'] != r['t/out']]


def starter(h, name):
    shutil.copytree(f'{read.DOCS}/../../../../docs/examples/look-targets/{name}', f'{mine(h)}/{name}'); return rendered(h, lambda h: None, 'afterglow')


def added(h, make):
    """A pack that make() puts into work/p: whether --trust lands it, and what stands there."""
    p = h.at + '/work/p'; os.makedirs(p); make(h, p); return h.look('target', 'add', './p', '--trust')[0] == 0, len(os.listdir(mine(h))) if os.path.isdir(mine(h)) else 0


def many(n): return lambda h, p: [target(p, f't{i}', output=f'"o/{i}"') for i in range(n)]
def beside(name, big=0): return lambda h, p: (target(p), open(f'{p}/{name}', 'w').write('x' * (big or 1)))
def with_link(h, p): target(p); os.symlink('/etc/hostname', p + '/README')
def hard(h, p): d = target(p); open(h.at + '/work/one', 'w').write('x'); os.remove(d + '/a.tmpl'); os.link(h.at + '/work/one', d + '/a.tmpl')
def stray(h, p): open(target(p) + '/more', 'w').write('x')
def nested(h, p): d = target(p, template=None); os.mkdir(d + '/s'); open(d + '/s/a.tmpl', 'w').write('x'); target(p, template='x', toml='name = "t"\noutput = "o"\ntemplate = "s/a.tmpl"\n')
def heavy(h, p):
    for i in range(2): d = target(p, f't{i}', output=f'"o/{i}"'); open(d + '/target.toml', 'a').write(('#' * 1000 + '\n') * 2500)
def there(h, p): target(p); target(mine(h), output='"else"')
def same(a, b): return lambda h, p: (target(p, output=b), target(mine(h), 'mine', output=a))
def of(**say): return lambda h, p: target(p, **say)


PACK = {'Source shape': [('README and LICENSE may be there', lambda h, p: (beside('README.md')(h, p), beside('LICENSE')(h, p)), True), ('no link', with_link, False), ('no hard link', hard, False), ('no look', beside('look.toml'), False), ('no other file beside', beside('notes.txt'), False), ('no other file within', stray, False), ('no template in a folder', nested, False)],
        'Limits': [('32', many(32), True), ('not 33', many(33), False), ('64 KiB', of(template='x' * 65536), True), ('not a byte more', of(template='x' * 65537), False), ('UTF-8', of(template=b'\xff\xfe'), False), ('not past 4 MiB', heavy, False)],
        'Each target': [('its name', of(toml='name = "u"\noutput = "o"\ntemplate = "a.tmpl"\n'), False), ('its output', of(output='"../x"'), False), ('its reload', of(**{'reload.argv': '[]'}), False), ('its braces', of(template='{{ palette.accent'), False), ('its tokens', of(template='{{ palette.nobody }}'), False)],
        'Collisions': [('a name that is there', there, False), ('an output that is there', same('"A/x"', '"a/x"'), False), ('a file for a folder', same('"x"', '"x/y"'), False), ('beside another', same('"x"', '"y"'), True)]}


SLOTS = [f'#{i:02x}{255 - i:02x}{i * 16:02x}' for i in range(16)]
# What a look says of a token that it leaves out (the table of look.toml).
USUAL = {'surface': 'background', 'hover': 'accent', 'focus': 'accent', 'border': 'dim', 'accent-fg': 'background', 'selection': 'accent', 'selection-text': 'accent-fg', 'match': 'hover'}


def imported(h, *more):
    open(h.at + '/work/s.yaml', 'w').write('scheme: "Mine"\nauthor: "x"\n' + ''.join(f'base{i:02X}: "{c}"\n' for i, c in enumerate(SLOTS)))
    r = subprocess.run([h.programs + '/scoot-look', 'import-base16', 's.yaml', *more], env=h.env, cwd=h.at + '/work', capture_output=True, text=True, timeout=20); return tomllib.loads(r.stdout) if not r.returncode else r.stderr[-300:]


def worn(h, edit, look='mine'):
    """The files that are made of linen with its words changed by edit(), its fonts where they are; or refused."""
    d = f'{h.at}/work/{look}'; shutil.copytree(commands.LOOKS + '/linen', d); os.chmod(d, 0o755); f = d + '/look.toml'; os.chmod(f, 0o644); text = re.sub('(?m)^name = .*', f'name = "{look}"', open(f).read()); new = edit(text)
    if new == text: raise ValueError('the edit changes nothing')
    open(f, 'w').write(new); shutil.copy(commands.FONT, d + '/a.ttf'); os.makedirs(d + '/fonts', exist_ok=True); shutil.move(d + '/a.ttf', d + '/fonts/a.ttf'); how, said, err = h.look('build', './' + look, '--out', d + '-out')
    if how: return ['refused', re.sub(r'\S*blood-pages-\w+', 'AT', said + err)[-300:]]
    return {os.path.relpath(f'{a}/{n}', d + '-out'): re.sub(r'"source_hash":"\w+"|\S*blood-pages-\w+', '', open(f'{a}/{n}', errors='replace').read()) for a, _, ns in os.walk(d + '-out') for n in ns}


def table(name, body):
    """Puts this in the place of a whole table of the look, or at its end."""
    def edit(t):
        t2 = re.sub(rf'(?ms)^\[{re.escape(name)}\]\n.*?(?=^\[|\Z)', '', t); return t2 + (f'\n[{name}]\n{body}\n' if body is not None else '')
    return edit


FIVE = 'background = "#f5f1f4"\nforeground = "#241f33"\ndim = "#6c6577"\naccent = "#4b4588"\nurgent = "#b03e5c"\n'
FILLED = FIVE + 'surface = "#f5f1f4"\nhover = "#4b4588"\nfocus = "#4b4588"\nborder = "#6c6577"\naccent-fg = "#f5f1f4"\nselection = "#4b4588"\nselection-text = "#f5f1f4"\nmatch = "#4b4588"\n'
HUES = lambda n: 'colors = [' + ', '.join(['"#102030"'] * n) + ']'
taken = lambda g: isinstance(g, dict); refused = lambda g: isinstance(g, list) and g[0] == 'refused'
# What a row of look.toml says of a whole table: (what, the edit, what must come of it).
TABLES = {
    'palette': [(f'without {n} it refuses', table('palette', re.sub(f'{n} = .*\n', '', FIVE)), refused) for n in ('background', 'foreground', 'dim', 'accent', 'urgent')],
    'terminal': [('16 hues', table('terminal', HUES(16)), taken), ('not 15', table('terminal', HUES(15)), refused), ('not 17', table('terminal', HUES(17)), refused), ('none: no foot fragment', table('terminal', None), lambda g: taken(g) and not any('foot' in f for f in g))],
    'fonts.files': [('a file', table('fonts.files', 'ui = "fonts/a.ttf"'), taken), ('it needs a license', lambda t: table('fonts.files', 'ui = "fonts/a.ttf"')(re.sub('(?m)^license.*\n', '', t)), refused), ('no other kind of file', table('fonts.files', 'ui = "fonts/a.woff"'), refused)],
    'fonts.nix': [('several paths', table('fonts.nix', 'ui = ["inter", "dejavu_fonts"]'), taken), ('a path of eight', table('fonts.nix', 'ui = "a.b.c.d.e.f.g.h"'), taken), ('not of nine', table('fonts.nix', 'ui = "a.b.c.d.e.f.g.h.i"'), refused), ('not none', table('fonts.nix', 'ui = ""'), refused)],
    'targets.<name>': [('ignored without such a target', table('targets.nobody', '"palette.accent" = "#101820"'), taken)],
    'apps.<app>': [('a key that is none refuses by its name', table('apps.scootbar', '"bar.nonsense" = 1'), lambda g: refused(g) and 'bar.nonsense' in g[1]), ('so does an app', table('apps.nobody', '"a" = 1'), lambda g: refused(g) and 'nobody' in g[1])],
}


def filled(h):
    """Whether the roles that are left out make what the row says they are."""
    a, b = worn(h, table('palette', FIVE)), worn(h, table('palette', FILLED), 'same'); return a if refused(a) else b if refused(b) else [f for f in a.keys() | b.keys() if (a.get(f) or '').replace('mine', 'same') != b.get(f)] or True


# The pairs of "Translucent surfaces over any wallpaper", and a look that fails each and no other surface.
SHEER = {'bar': ('bar = 1.0', 'bar = 0.2'), 'terminal': ('terminal = 1.0', 'terminal = 0.2'), 'popup': ('popups = 1.0', 'popups = 0.2')}


def unlit(t): return re.sub('(?m)^"workspaces.inactive-color".*\n', '', t).replace('[apps.scootbar]\n', '[apps.scootbar]\n"workspaces.inactive-color" = "#8a8394"\n')


def sheer(h, edit):
    """What validate says of contrast over any wallpaper: [ends well, {pair: (warned or refused, the least that is asked, the words)}]."""
    d = h.at + '/work/mine'; shutil.copytree(commands.LOOKS + '/linen', d); os.chmod(d, 0o755); f = d + '/look.toml'; os.chmod(f, 0o644); text = edit(re.sub('(?m)^name = .*', 'name = "mine"', open(f).read()).replace('terminal = 0.9', 'terminal = 1.0')); open(f, 'w').write(text)
    how, said, _ = h.look('validate', './mine', '--json'); said = json.loads(said); out = {}
    for kind in ('errors', 'warnings'):
        for w in said[kind]:
            if m := re.search(r'([\w -]+/\w+ over any wallpaper).*?needs ([\d.]+)', w): out[m[1].strip()] = [kind, float(m[2]), w]
    return [how == 0, out]


def borrowed(h):
    """Whose wallpaper is worn after each of the page's changes, and what a name that is none does."""
    h.desk(); out = []
    for words in (['afterglow', '--wallpaper', 'linen'], ['afterglow'], ['linen'], ['afterglow', '--wallpaper', 'linen'], ['afterglow', '--wallpaper', 'own'], ['afterglow', '--wallpaper', 'afterglow'], ['afterglow', '--wallpaper', 'nobody']):
        how = h.look('apply', *words)[0]; now = json.loads(h.look('current', '--json')[1])['active']; out.append([how, now['name'], now['wallpaper']])
    return out


WORN = [[0, 'afterglow', 'linen'], [0, 'afterglow', 'linen'], [0, 'linen', None], [0, 'afterglow', 'linen'], [0, 'afterglow', None], [0, 'afterglow', None], [1, 'afterglow', None]]


def kinds(program):
    """Which kinds of events may be asked for, and the version that says so."""
    w = effects.talk().World(program + '/scoot', ''); import socket
    def ask(k):
        s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(w.dir + '/s'); s.sendall(json.dumps(dict(type='subscribe', events=[k])).encode() + b'\n'); r = json.loads(s.makefile().readline()); s.close(); return r['type'] != 'error'
    try: return {k: ask(k) for k in ('output', 'keyboard', 'workspace', 'lock', 'look', 'global_shortcut', 'global-shortcut', 'columns', 'switcher', 'accessibility', 'nonsense')} | dict(version=w.ask(type='version')['protocol'])
    finally: w.end()


def check(rust, blood, said, tell):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); both = lambda f, *a: [pool.submit(told, p, f, *a) for p in (rust, blood)]; got = lambda two: [f.result() for f in two]
    rows = [s for s in said if s.kind == 'row' and s.page in (LOOKS, TARGETS, FORMAT, EVENTS)]; effects.talk(); docs = [pool.submit(documents, p) for p in (rust, blood)]; todo = []; hand = read.ByHand('reference.py'); wall = both(borrowed)
    def put(s, what, two, right): todo.append((s, what, two, right))
    for s in rows:
        k = (read.codes(s.key) or [s.key])[0]
        if s.page == TARGETS and s.under == 'target.toml' and k in OPTIONS:
            hand.row(s)
            for what, make, good in OPTIONS[k]: put(s, f'{k}: {what}', both(refuses, make), lambda g, good=good: g is good)
            if k == 'output': put(s, 'output: it lies in targets/', both(rendered, one()), lambda g: isinstance(g, dict) and list(g) == ['t/out'])
            if k == 'reload.argv': put(s, 'reload.argv: no shell', both(reloaded, '["told", "a b", "$HOME", "*"]', '30'), lambda g: g == [0, 'a b|$HOME|*|', True, True])
            if k == 'reload.timeout_secs': put(s, 'reload.timeout_secs: ended after it, and the look stands', both(reloaded, '["sleep", "20"]', '1'), lambda g: g == [0, '', True, True])
        elif s.page == TARGETS and s.under == 'Template tokens':
            only = 'only' in s.cells['Renders']; full, plain = both(looked, 'full', tokens(s.key)), both(looked, 'linen', tokens(s.key))
            for t in tokens(s.key):
                form = next(f for p, f in FORMS if re.search(p, t))
                # The one or the other: a look has a color or a picture.
                put(s, f'{t} renders', full if not re.search('wallpaper.(mode|fill)|icons', t) else plain, lambda g, t=t, form=form: isinstance(g, dict) and re.fullmatch(form, g[t] or '') is not None or 'wallpaper.fill' in t and g == {**g, t: 'refused'} )
                put(s, f'{t} in linen', plain, lambda g, t=t, form=form, only=only: isinstance(g, dict) and (only and g[t] == 'refused' or re.fullmatch(form, g[t] or '') is not None))
            if k.startswith('palette'):
                for f, form in (('hex', '#[0-9a-fA-F]{6}'), ('nohash', '[0-9a-fA-F]{6}'), ('rgb', r'\d+,\d+,\d+'), ('rgba(0.5)', r'rgba\(\d+,\d+,\d+,0.5\)'), ('bold', None)): put(s, f'the filter {f}', both(rendered, one(template='{{ palette.accent | ' + f + ' }}')), lambda g, form=form: g == 'refused' if form is None else isinstance(g, dict) and re.fullmatch(form, g['t/out']) is not None)
        elif s.page == TARGETS and s.under == 'Overrides from a look':
            hand.row(s); names = ['palette.' + r for r in ('background', 'accent', 'match')] if '<role>' in s.key else ['terminal.color0', 'terminal.color15'] if 'color0' in s.key else [c.strip('"') for c in read.codes(s.key)]
            size, face = 'size' in names[0], 'fonts.ui' in names
            for n in names:
                good, bad = (['4', '192', '12.5'], ['3', '193', '"13"', 'true']) if size else (['"Some Face"'], ['"é"', '"-x"', '13']) if face else (['"#101820"'], ['"red"', '"#12"', '3'])
                for v in good: put(s, f'{n} = {v}, for that target alone', both(over, n, v), lambda g, v=v: g == [v.strip('"'), True])
                for v in bad: put(s, f'{n} = {v} is refused', both(over, n, v), lambda g: g == 'refused')
        elif s.page == FORMAT and s.under == 'look.toml' and k in TABLES:
            hand.row(s)
            for what, edit, right in TABLES[k]: put(s, f'{k}: {what}', both(worn, edit), right)
            if k == 'palette': put(s, 'palette: what is left out is as the row says', both(filled), lambda g: g is True)
        elif s.page == FORMAT and 'Shipped looks' in s.cells:
            place = re.search(r'/(\w+) over', k)[1]
            thin = lambda t, place=place, k=k: t.replace(*SHEER[place]) if 'inactive' not in k else unlit(t.replace(*SHEER[place]))
            put(s, f'{k}: a warning, with {s.cells["Bar"]}, and it names the opacity', both(sheer, thin), lambda g, k=k, least=float(s.cells['Bar']), place=place: g[0] is True and k in g[1] and g[1][k][:2] == ['warnings', least] and all(p.split('/')[1].startswith(place) for p in g[1]) and 'opacity' in g[1][k][2])
            put(s, f'{k}: none where it is opaque', both(sheer, lambda t: t), lambda g: g == [True, {}])
        elif s.page == LOOKS and s.under == "Another look's wallpaper": hand.row(s); put(s, f'{k}: whose wallpaper is worn', wall, lambda g: g == WORN)
        elif s.page == TARGETS and s.under == 'Starter pack': put(s, f'{k} renders', both(starter, k), lambda g: isinstance(g, dict) and len(g) == 1 and '{{' not in str(g))
        elif s.page == TARGETS and s.under == 'Add a pack':
            hand.row(s)
            for what, make, good in PACK[s.key]: put(s, f'{s.key}: {what}', both(added, make), lambda g, good=good: g[0] is good and (good or g[1] <= 1))
        elif s.page == FORMAT and s.under == 'Import from base16':
            def slots(g, names=read.codes(s.key), into=re.findall(r'base[0-9A-F]{2}', s.cells['Slot'])):
                if not isinstance(g, dict): return False
                at = lambda c: SLOTS[int(c[4:], 16)]
                if names == ['[terminal]']: return [c.lower() for c in g['terminal']['colors']] == [at(c) for c in into]
                p = g['palette']
                def value(n): return p[n].lower() if n in p else value(USUAL[n])
                return [value(n) for n in names] == [at(into[i] if len(into) > 1 else into[0]) for i, n in enumerate(names)]
            put(s, f'{s.key} is {s.cells["Slot"][:40]}', both(imported), slots)
            if k == '[terminal]': put(s, 'none with --extends', both(imported, '--extends', 'afterglow'), lambda g: isinstance(g, dict) and 'terminal' not in g)
    for s, what, two, right in todo:
        r, b = got(two); ok = right(b); tell(s, ok, what + ('' if ok else f': NOT SO: {str(b)[:300]}'), right(r))
        if not isinstance(r, list): tell(s, r == b, f'{what}, as in Rust' + ('' if r == b else f': NOT SO: {str(r)[:200]} and here {str(b)[:200]}'))
    r, b = (d.result() for d in docs)
    for s in rows:
        if s.page != LOOKS or s.under != 'Exit codes and JSON': continue
        text = list(s.cells.values())[1]; names = read.codes(s.key)
        if names == ['pick']: tell(s, None, 'pick: launch/launch-looks.py'); continue
        if names == ['show']:
            want = [c for c in read.codes(text)]; lacks = lambda d: [c for c in want if c not in d]; tell(s, not lacks(b['show']), f'show has {want}' + ('' if not lacks(b['show']) else f': NOT SO: {lacks(b["show"])}'), not lacks(r['show'])); continue
        whole = shape(text)
        for n in names:
            pairs = [(n, whole)]
            if n == 'sync': pairs = [(n, whole | dict(target=None, removed=None))]
            if n == 'list': pairs += [('names', [None])]
            if n == 'preview': pairs += [('capture', dict.fromkeys(('name', 'preview', 'width', 'height', 'bytes')))]
            if n == 'target add': pairs += [('trusted', whole)]
            if n == 'auto':
                # The page gives what each trigger adds after its name in brackets.
                more = dict(schedule=('light_from', 'dark_from', 'due'), sun=('latitude', 'longitude', 'due', 'next_change', 'next_timer'), portal=('watch', 'color_scheme')); lost = [k for ks in more.values() for k in ks if f'`{k}`' not in text]; tell(s, not lost, f'auto: the page names {lost or "what each trigger adds"}')
                on = dict.fromkeys(('wrote', 'unit_dir', 'apply_error')); pairs = [('off', dict(enabled=None)), ('off now', dict.fromkeys(('enabled', 'removed', 'next_timer_removed', 'left', 'manager_skipped')))] + [(t, whole | dict.fromkeys(ks)) for t, ks in more.items()]
            for name, want in pairs:
                bad, theirs = (unlike(want, d[name]) for d in (b, r)); tell(s, not bad, f'{n} ({name}) is as written' + ('' if not bad else f': NOT SO: {bad[:4]}'), not theirs)
                same = unlike(keyed(r[name]), b[name]) if not isinstance(r[name], str) else ['Rust: ' + r[name]]; tell(s, not same, f'{n} ({name}) has the names of Rust' + ('' if not same else f': NOT SO: {same[:4]}'))
    rk, bk = (pool.submit(kinds, p).result() for p in (rust, blood))
    for s in rows:
        if s.page == EVENTS and 'Adds' in s.cells:
            m = re.match(r'the `([\w-]+)` kind', s.cells['Adds']); tell(s, bk['version'] >= int(s.key), f'protocol {bk["version"]} is past {s.key}', rk['version'] >= int(s.key))
            if m: ok = lambda d: (d.get(m[1]) or d.get(m[1].replace('-', '_'))) and not d['nonsense']; tell(s, bool(ok(bk)), f'{m[1]} may be asked for, and no nonsense', bool(ok(rk)))
    hand.end(tell)


def keyed(x): return {k: keyed(v) for k, v in x.items()} if isinstance(x, dict) else [keyed(x[0])] if isinstance(x, list) and x else None
