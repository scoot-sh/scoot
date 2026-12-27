"""The settings of config.toml, as the pages give them: each default, each word a value may be, each
range and each "live" or "restart" is put to a running scoot, which says itself what a reload changed."""
import json, os, re, socket, subprocess, tempfile, time, shutil, signal
import read

SECTIONS = {'scoot/layout.md': 'layout', 'scoot/appearance.md': 'appearance'}
# Another value than the usual one, where the page names none.
OTHER = {'layout.gap': '31', 'layout.column_widths': '[0.4, 0.8]', 'layout.default_column_width': '0', 'lock.command': '"true"', 'autostart.commands': '["spawn true"]',
         'switcher.command': '["true"]', 'floating.modifier': '"alt"', 'tty.gpu': '"/dev/dri/none"', 'appearance.cursor_theme': '"nobody"', 'appearance.focus_ring_inactive_width': '1'}
# A row whose value is more than a key with a value.
TABLES = {'outputs.name', 'outputs.scale', 'outputs.mode', 'outputs.position'}


def spot(s, fences):
    """The table of the file that a row is about, and its keys."""
    m = re.match(r'`\[+([\w.]+)\]+ ([\w-]+)`', s.key)
    if m: return m[1], [m[2]]
    near = [t for line, under, t in fences if under == s.under and line > s.line] or [t for line, under, t in fences if line > s.line]
    return SECTIONS.get(s.page) or (near[0] if near else None), read.codes(s.key)


def rows(said):
    """Every row about a key of config.toml, with its table."""
    pages = {}
    for s in said: pages.setdefault(s.page, []).append(s)
    for name, on in pages.items():
        if not name.startswith('scoot/'): continue
        fences = [(s.line, s.under, m[1]) for s in on if s.kind == 'block' and s.key == 'toml' for m in [re.search(r'^\[+([\w.]+)\]+', s.text, re.M)] if m]
        for s in on:
            if s.kind == 'row' and 'Field' in s.cells and 'Default' in s.cells:
                table, keys = spot(s, fences)
                yield s, table, keys


def literal(word):
    """A value as the file has it, from how the page writes it."""
    if re.fullmatch(r'#[0-9a-f]{6,8}', word): return f'"{word}"'
    if re.fullmatch(r'\[[\d/., ]+\]', word): return str(eval(word))
    if re.fullmatch(r'true|false|-?\d+(\.\d+)?|"[^"]*"|\[.*\]', word): return word


def others(s, key, usual):
    """Values that a page names beside the usual one."""
    kind, means = s.cells['Type'], s.cells.get('Meaning', '')
    if usual in ('true', 'false'): return ['false' if usual == 'true' else 'true']
    if usual and usual.startswith('"') and '#' not in usual:
        words = [w for w in map(literal, read.codes(kind + ' ' + means)) if w and w.startswith('"') and '#' not in w and w != usual]
        if words: return list(dict.fromkeys(words))
    if key in OTHER: return [OTHER[key]]
    if 'rrggbb' in kind: return ['"#12345678"', '"#123456"']
    choice = [w for w in map(literal, read.codes(kind)) if w and w != usual]
    if choice and 'to' not in kind: return choice
    if re.match('int|number|float', kind): return [str(float(usual or 0) + 0.5) if 'float' in kind or 'number' in kind else str(int(usual or 0) + 7)]
    return []


class Scoot:
    def __init__(self, program):
        self.top = t = tempfile.mkdtemp(prefix='blood-pages-', dir='/tmp'); os.makedirs(t + '/cfg/scoot'); os.mkdir(t + '/run', 0o700)
        self.env = dict(PATH=os.environ['PATH'], HOME=t, LANG='C.UTF-8', XDG_RUNTIME_DIR=t + '/run', XDG_CONFIG_HOME=t + '/cfg', XDG_STATE_HOME=t + '/state', XDG_DATA_HOME=t + '/data', XDG_CACHE_HOME=t + '/cache', SCOOT_SOCKET=t + '/run/s', DBUS_SESSION_BUS_ADDRESS=f'unix:path={t}/no', DBUS_SYSTEM_BUS_ADDRESS=f'unix:path={t}/no')
        self.write(''); self.log = open(t + '/log', 'w')
        self.proc = subprocess.Popen([program, '--headless', '--socket', t + '/run/s'], env=self.env, stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log)
        end = time.time() + 10
        while not os.path.exists(t + '/run/s'):
            if time.time() > end or self.proc.poll() is not None: raise OSError('scoot does not come up: ' + open(t + '/log').read()[-300:])
            time.sleep(0.02)

    def write(self, text): open(self.top + '/cfg/scoot/config.toml', 'w').write(text)

    def ask(self, **request):
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(10); s.connect(self.top + '/run/s'); f = s.makefile('rw'); f.write(json.dumps(request) + '\n'); f.flush(); return json.loads(f.readline())

    def load(self, text):
        """What a reload of this file says it did."""
        self.write(text); r = self.ask(type='reload'); return {k: r[k] for k in ('applied', 'refused', 'invalid', 'shadowed', 'message') if r.get(k)}

    def end(self):
        self.proc.send_signal(signal.SIGTERM)
        try: self.proc.wait(5)
        except subprocess.TimeoutExpired: self.proc.kill(); self.proc.wait()
        self.log.close(); shutil.rmtree(self.top, True)


def names(said, key): return any(re.match(re.escape(k) + r'( |$)', x) for x in said for k in (key, key.split('.')[0]))


def ask(scoot, s, table, key, put=None):
    """What one row says, tried: (what was tried, what came, whether the page is right)."""
    full, put = f'{table}.{key}', put or (lambda v: f'[{table}]\n{key} = {v}\n')
    word, live = (read.codes(s.cells['Default']) or [''])[0], s.cells.get('Reload', 'live' if table == 'appearance' else '')
    usual, means = literal(word), s.cells.get('Meaning', ''); scoot.load('')
    # A color of the page is rounded to what a hex number can say: effects.py looks at it.
    if usual is not None and '#' not in usual:
        got = scoot.load(put(usual)); yield f'{full} = {usual} is the usual value', got, not got.get('applied') and not got.get('refused') and not got.get('message')
        scoot.load('')
    for v in others(s, full, usual):
        got = scoot.load(put(v)); where = 'refused' if 'restart' in live else 'applied'
        yield f'{full} = {v} is {where}', got, names(got.get(where, []), full)
        again = scoot.load(put(v)); yield f'{full} = {v} stays', again, not again.get('applied')
        scoot.load('')
    if m := re.search(r'[Cc]lamped (?:into |to )?`(-?[\d.]+)\.\.=(-?[\d.]+)`', means):
        for end, past in ((m[1], str(float(m[1]) - 1) if '.' in m[1] else str(int(m[1]) - 1)), (m[2], str(float(m[2]) + 1) if '.' in m[2] else str(int(m[2]) + 1))):
            scoot.load(put(end)); got = scoot.load(put(past)); yield f'{full} = {past} is as {end}', got, not got.get('applied') and not got.get('message')
        scoot.load('')
    if re.search(r'(Anything|Any|anything).{0,30}(else|other|but).{0,40}(warns|logs a warning|default)', means):
        got = scoot.load(put('"nonsense"')); yield f'{full} = "nonsense" is as the usual one', got, not got.get('applied'); scoot.load('')


def check(rust, blood, said, tell):
    pair = [Scoot(p + '/scoot') for p in (rust, blood)]
    try:
        for s, table, keys in rows(said):
            for key in keys:
                if f'{table}.{key}' in TABLES or table is None or table in ('window_rule', 'binds'): tell(s, None, 'has no answer here yet'); continue
                seen = list(zip(ask(pair[0], s, table, key), ask(pair[1], s, table, key)))
                if not seen: tell(s, None, f'{table}.{key}: nothing to try'); continue
                for (what, r, well), (_, b, good) in seen: tell(s, good and (r == b or not well), what + ('' if good else f': NOT SO: {b}') + ('' if r == b else f'; Rust: {r}; Blood: {b}'), well)
    finally:
        for p in pair: p.end()
