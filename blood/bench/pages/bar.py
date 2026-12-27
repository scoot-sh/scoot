"""The tables of scootbar/modules.md and scootbar/cli.md: which icons each module takes, what a press runs, what a
module answers, and the daemon's flags. Modules, keys, counts and answers are read out of the page."""
import concurrent.futures, json, os, re, shutil, subprocess, time
import blocks, commands, read, settings

MODULES, CLI, CONFIGURE = 'scootbar/modules.md', 'scootbar/cli.md', 'scootbar/configure.md'
PATH = 'M0 0h24v24H0z'
# What the machine must have for it.
NEEDS = {'volume': 'bar/sound.sh', 'microphone': 'bar/sound.sh', 'battery': 'bar/bus-modules.py', 'network': 'bar/network.sh', 'brightness': 'bar/bus-modules.py', 'tray': 'bar/bus-modules.py', 'media': 'bar/bus-modules.py', 'bluetooth': 'bar/bus-modules.py', 'bell': 'bar/bell.sh'}


def table(module, key, value):
    """bar.toml with this key of this module."""
    more = {'exec': 'command = ["true"]\n', 'push': ''}
    return f'right = ["{"it" if module in more else module}"]\n[{module}{".it" if module in more else ""}]\n{more.get(module, "")}{key} = {value}\n'


def icons(said):
    """(statement, module, key, value, whether it is taken)"""
    glyphs = lambda n: json.dumps(['x'] * n)
    for s in said:
        if s.page == MODULES and s.under == 'Per-state and per-level icons' and s.kind == 'row':
            module = read.codes(s.key)[0]; counts = {k: int(m[1]) for k in read.codes(s.cells['Keys']) if (m := re.search(r'(?:one glyph, or|glyph, or) (\d+) \(', s.cells['Picks'])) and k in ('icon', 'icon-wifi')}
            for k in read.codes(s.cells['Keys']):
                if k.endswith('-path'): yield from ((s, module, k, f'"{PATH}"', True), (s, module, k, '"M0 0 nonsense"', False)); continue
                yield from ((s, module, k, '"x"', True), (s, module, k, '"xy"', False)); n = counts.get(k)
                if n: yield from ((s, module, k, glyphs(n), True), (s, module, k, glyphs(n - 1), False), (s, module, k, glyphs(n + 1), False))
                else: yield s, module, k, glyphs(4), False
        if (s.page, s.under) in ((MODULES, 'Icons'), (CONFIGURE, 'Icons')) and s.kind == 'row':
            k = read.codes(s.key)[0].split(' ')[0]
            for v, good in {'icon': (('"x"', True), ('"xy"', False), ('""', False)), 'icon-path': ((f'"{PATH}"', True), ('"M0 0 nonsense"', False), (f'"{PATH}"\nicon = "x"', False), ('"' + 'M0 0' * 1025 + '"', False)), 'icon-viewbox': ((f'"0 0 512 512"\nicon-path = "{PATH}"', True), ('"0 0 512 512"', False), (f'"0 0"\nicon-path = "{PATH}"', False)),
                            # Neither build has it.
                            'icon-image': (('"/x.png"', False),)}[k]: yield s, 'clock', k, v, good


class Bar(commands.House):
    """A desk with two windows, the second in front, and a bar with this file or these flags."""
    def __init__(self, programs, file=None, flags=()):
        super().__init__(programs, pictures=False); f = f'{self.at}/home/.config/scoot/bar.toml'
        if file is None: os.remove(f)
        else: open(f, 'w').write(file.replace('AT', self.at))
        self.desk()
        for n in ('one', 'two'): self.start(shutil.which('foot'), '--override=font=monospace:size=8', '-a', n, '--title', n + ' title', 'sleep', '600')
        time.sleep(0.3); self.bar = self.start('scootbar', 'daemon', *flags, there='run/scootbar-wayland-1.sock'); time.sleep(0.4)
        if self.bar.poll() is not None: said = open(self.at + '/log-scootbar').read()[-300:]; self.end(); raise SystemExit(f'WRONG  {programs}/scootbar is not up with {flags}: {said}')
    def ask(self, *words): r = subprocess.run([self.programs + '/' + words[0], *words[1:]], env=self.env, capture_output=True, text=True, timeout=20); return r.returncode, r.stdout
    def shot(self):
        out = []
        for n in ('1', '2'): self.ask('scoot', 'msg', 'screenshot', '--no-cursor', '--output', n, '--out', self.at + '/x.png'); out.append((n, subprocess.run(['magick', self.at + '/x.png', '-alpha', 'off', '-depth', '8', 'rgb:-'], capture_output=True).stdout))
        return out


def pressed(programs):
    """What ran after each of the five, one at a time, on a module with a command for each."""
    h = Bar(programs, 'left = ["clock"]\ncenter = []\nright = []\n[clock]\n' + ''.join(f'{k} = {{ exec = ["sh", "-c", "echo {k} >> AT/pressed"] }}\n' for k in KEYS)); out = {}
    try:
        for k, way in KEYS.items():
            open(h.at + '/pressed', 'w').close(); h.ask('scoot', 'msg', 'pointer', 'move', '20', '12'); h.ask('scoot', 'msg', 'pointer', *way); end = time.time() + 2
            while time.time() < end and not open(h.at + '/pressed').read(): time.sleep(0.02)
            time.sleep(0.1); out[k] = sorted(set(open(h.at + '/pressed').read().split()))
        return out
    finally: h.end()


KEYS = {'on-click': ('click', '20', '12'), 'on-right-click': ('click', '20', '12', 'right'), 'on-middle-click': ('click', '20', '12', 'middle'), 'on-scroll-up': ('scroll', '0', '-15'), 'on-scroll-down': ('scroll', '0', '15')}


def answers(programs):
    """The value of each module that needs nothing but a desk."""
    ids = ['clock', 'workspaces', 'window-title', 'minimap', 'power', 'looks']; h = Bar(programs, f'left = {json.dumps(ids)}\ncenter = []\nright = []\n[clock]\nformat = "it is now"\n')
    try: return {i: h.ask('scootbar', 'msg', 'query', i) for i in ids}
    finally: h.end()


def find(x, key):
    """Everything under this key, however deep."""
    if isinstance(x, dict): return [v for k, v in x.items() if k == key] + [y for v in x.values() for y in find(v, key)]
    return [y for v in x for y in find(v, key)] if isinstance(x, list) else []


# A flag: values that are taken, values that are not, and those that show.
FLAGS = {'--outputs': (['all', 'headless-2'], [], ['headless-2']), '--edge': (['top', 'bottom'], ['left'], ['bottom']), '--layer': (['bottom', 'top', 'overlay'], ['x'], []), '--exclusive': (['true', 'false'], ['maybe'], ['false']), '--height': (['1', '1024'], ['0', '1025'], ['50']), '--margin': (['0', '1024', '1,2', '1,2,3', '1,2,3,4'], ['1025', '1,2,3,4,5', 'gap'], ['3,20,9,40']),
         '--background': (['#123456'], ['red', '#12345'], ['#123456']), '--foreground': (['#123456'], ['red', '#12345'], ['#ff0000']), '--font': ([commands.FONT], [], []), '--font-size': (['1', '256'], ['0', '257'], ['20']), '--left': (['clock', 'clock,power', ''], ['nobody'], ['power']), '--padding': (['0', '1024'], ['-1', '1025'], ['30']), '--spacing': (['0', '1024'], ['-1', '1025'], ['30']), '--clock-format': (['%H', 'x' * 256], ['x' * 257], ['then'])}
PLAIN = ('--clock-format', 'now', '--left', 'clock,window-title', '--center', '', '--right', 'power,looks')


def plus(f, v):
    """The plain flags with this one among them; one given twice is refused."""
    d = dict(zip(PLAIN[::2], PLAIN[1::2])) | {f: v}
    # A module has one place.
    if f == '--left': d['--right'] = 'looks'
    return [w for x in d.items() for w in x]


def flagged(programs, *flags):
    # The table's defaults are those of a file that says nothing; the bar without a file is another one.
    h = Bar(programs, '', flags)
    try: return h.shot() + [('its places', json.dumps(json.loads(h.ask('scootbar', 'msg', 'layout')[1] or '{}'), sort_keys=True))]
    finally: h.end()


def checked(programs, *flags):
    """How a line of the daemon with --check ends; it needs no desk."""
    r = subprocess.run([programs + '/scootbar', 'daemon', *flags, '--check'], env={k: v for k, v in os.environ.items() if k not in ('WAYLAND_DISPLAY', 'XDG_CONFIG_HOME')} | dict(XDG_CONFIG_HOME='/none', SCOOTBAR_FONT=commands.FONT), capture_output=True, text=True, timeout=20); return r.returncode


def ends(programs):
    """The three statuses: well; a malformed file, no compositor, no daemon; a word that is none."""
    h = commands.House(programs, pictures=False)
    try: open(h.at + '/bad.toml', 'w').write('[bar\n'); return {n: [h.run(l)[0] for l in ls] for n, ls in {'0': ('scootbar --help', 'scootbar --version', 'scootbar daemon --check'), '1': ('scootbar daemon --config ../bad.toml --check', 'scootbar daemon --config ../bad.toml', 'WAYLAND_DISPLAY=nobody scootbar daemon', 'scootbar msg query', 'scootbar msg subscribe'), '2': ('scootbar nonsense', 'scootbar daemon --nonsense', 'scootbar msg nonsense', 'scootbar daemon --height 0')}.items()}
    finally: h.end()


def check(rust, blood, said, tell):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); both = lambda f, *a: [pool.submit(f, p, *a) for p in (rust, blood)]; got = lambda two: [f.result() for f in two]
    rows = [s for s in said if s.kind == 'row' and s.page in (MODULES, CLI)]
    asked = [(s, f'{m}.{k} = {v[:40]!r}', k, good, both(blocks.taken, 'bar.toml', table(m, k, v))) for s, m, k, v, good in icons(said)]; press, answer, status = both(pressed), both(answers), both(ends)
    flags = []
    for s in rows:
        if s.page == CLI and s.under.startswith('`daemon`'):
            f = read.codes(s.key)[0]
            if f in ('--config', '--check'): flags.append((s, f, None, None)); continue
            good, bad, shows = FLAGS[f]; usual = read.codes(s.cells['Default'])[:1]; usual = usual[0].strip("'") if usual and f not in ('--left', '--font') else s.cells['Default'].strip() if s.cells['Default'].strip().isdigit() else None
            flags.append((s, f, [(v, v in good, both(checked, f, v)) for v in good + bad], (both(flagged, *PLAIN), usual, usual and f != '--clock-format' and both(flagged, *plus(f, usual)), [(v, both(flagged, *plus(f, v))) for v in shows])))
    for s, what, key, good, two in asked:
        r, b = got(two); ok = settings.kept(b) == good and (good or key in b[1]); tell(s, ok, f'{what} is ' + ('taken' if good else 'refused by name') + ('' if ok else f': NOT SO: {b[1][-200:]}'), settings.kept(r) == good)
    (rp, bp), (ra, ba), (re_, be) = map(got, (press, answer, status))
    for s in rows:
        k = (read.codes(s.key) or [s.key])[0]
        if s.under == 'Pointer input': tell(s, bp[k] == [k], f'{k} runs its command and no other' + ('' if bp[k] == [k] else f': NOT SO: {bp[k]}'), rp[k] == [k])
        elif s.under == 'Modules' or s.under.startswith('`scootbar msg`') and s.page == CLI:
            if k in NEEDS: tell(s, None, f'{k}: {NEEDS[k]}'); continue
            if k not in ba: continue
            r, b = ra[k], ba[k]; plain = lambda x: re.sub(r'"window":\s*\d+', '"window":N', x[1]); ok = b[0] == 0 and plain(r) == plain(b); tell(s, ok, f'{k} answers as in Rust' + ('' if ok else f': NOT SO: {r} and here {b}'))
            if s.page == CLI and (m := re.match(r'`({.*?})`', s.cells['`value`'])):
                want = set(re.findall(r'"([\w-]+)":', m[1])); have = set(re.findall(r'"([\w-]+)":', json.dumps((find(json.loads(b[1]), 'value') or [{}])[0]))); tell(s, want == have, f'{k} answers with {sorted(want)}' + ('' if want == have else f': NOT SO: {sorted(have)}'))
        elif s.page == CLI and s.under == 'Exit status': tell(s, set(be[k]) == {int(k)}, f'{k}: {be[k]}', set(re_[k]) == {int(k)})
    for s, f, words, shows in flags:
        if words is None: tell(s, None, f'{f}: commands.py and the exit statuses'); continue
        for v, good, two in words: r, b = got(two); tell(s, (b == 0) == good, f'{f} {v[:20]!r} ends with {b}', (r == 0) == good); tell(s, r == b, f'{f} {v[:20]!r} as in Rust: {r}, {b}')
        plain, usual, same, other = shows
        for v, two in ([(None, plain)] if other or same else []) + ([(usual, same)] if same else []) + other:
            for again in (0, 1):
                (r0, b0), (r, b) = got(plain), got(two); apart, change = settings.like(r, b), settings.like(b0, b, 0)
                if v is None: change = None if not apart else apart
                if not apart and (v is None or (not change) == (v == usual and two is same)): break
                if not again: two = both(flagged, *(PLAIN if v is None else plus(f, v))); concurrent.futures.wait(two)
            tell(s, not apart, f'{f} {v} as in Rust' + (f': NOT SO: {apart}' if apart else ''))
            if v is not None: still = two is same or v == usual; tell(s, (not change) == still, f'{f} {v} ' + ('looks as nothing said' if still else 'shows') + ('' if (not change) == still else f': NOT SO: {change or "nothing changes"}'), (not settings.like(r0, r, 0)) == still)
