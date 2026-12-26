"""What scootlaunch/ says of its keys, flags and answers: dmenu's flags and the keys of the panel by what is
printed (cli.md, panel.md), one entry started without a panel (cli.md), and the gallery of looks by its keys,
its requests and what it runs (looks.md)."""
import concurrent.futures, json, os, re, subprocess, time
import commands, read

CLI, PANEL, LOOKS = 'scootlaunch/cli.md', 'scootlaunch/panel.md', 'scootlaunch/looks.md'


class Desk(commands.House):
    def __init__(self, programs, up=True):
        super().__init__(programs, pictures=False); self.up = up; apps = f'{self.at}/home/.local/share/applications/'
        for n, more in (('Two', ''), ('same.x', ''), ('fails', 'Exec=/nowhere/at-all\n')): open(f'{apps}{n}.desktop', 'w').write(f'[Desktop Entry]\nType=Application\nName={n}\n' + (more or 'Exec=said\n'))
        os.makedirs(apps + 'same'); os.rename(apps + 'same.x.desktop', apps + 'Same.desktop'); os.rmdir(apps + 'same'); open(apps + 'same.desktop', 'w').write('[Desktop Entry]\nType=Application\nName=other\nExec=said\n')
        for n in ('said', 'firefox'): open(f'{self.at}/bin/{n}', 'w').write(f'#!/bin/sh\necho "{n} $*" >> {self.at}/started\n'); os.chmod(f'{self.at}/bin/{n}', 0o755)
        if up: self.desk()
    def scoot(self, *words): return subprocess.run([self.programs + '/scoot', 'msg', *map(str, words)], env=self.env, capture_output=True, timeout=10).stdout
    def keys(self, *keys):
        for k in keys: self.scoot('type', k[1:]) if k[0] == '"' else self.scoot('key', k); time.sleep(0.06)
    def open(self, *words, feed=None):
        """Starts a launcher and waits for its picture; gives it, or how it ended without one."""
        bare = self.scoot('screenshot'); f = open(self.at + '/fed', 'wb+'); f.write((feed or '').encode()); f.seek(0)
        p = subprocess.Popen([self.programs + '/scootlaunch', *words], env=self.env, stdin=f, stdout=subprocess.PIPE, stderr=subprocess.PIPE); self.kids.append(p); end = time.time() + 5
        while p.poll() is None and time.time() < end and self.scoot('screenshot') == bare: time.sleep(0.05)
        time.sleep(0.15); return p
    def pick(self, *keys, words=(), feed='\n'.join(f'line {i}' for i in range(30)) + '\n', act=None):
        """[how it ends, what it prints], or open."""
        p = self.open('--dmenu', *words, feed=feed)
        if p.poll() is None: self.keys(*keys); act and act()
        try: said, _ = p.communicate(timeout=1.5); return [p.returncode, said.decode()]
        except subprocess.TimeoutExpired: p.kill(); p.communicate(); return 'open'
    def one(self, *words):
        r = subprocess.run([self.programs + '/scootlaunch', '--run-id', *words], env=self.env, capture_output=True, text=True, timeout=10)
        try: return r.returncode, json.loads(r.stdout)
        except ValueError: return r.returncode, r.stdout + r.stderr
    def ask(self, *words):
        r = subprocess.run([self.programs + '/scootlaunch', '--looks-msg', ' '.join(words)], env=self.env, capture_output=True, text=True, timeout=10)
        try: return json.loads(r.stdout)
        except ValueError: return dict(ok=False, why=r.stdout + r.stderr, how=r.returncode)


def done(programs, scene, up=True):
    h = Desk(programs, up)
    try: return scene(h)
    except Exception as e: return f'the scene broke: {type(e).__name__} {e}'
    finally: h.end()


def fields(h):
    how, a = h.one('org.mozilla.firefox.desktop'); _, b = h.one('org.mozilla.firefox', '--action', 'new-private-window'); time.sleep(0.4); return [how, a.get('ok'), type(a.get('pid')).__name__, a.get('detached', 'none'), sorted(k for k in a if k not in ('ok', 'pid', 'detached')), b.get('ok'), sorted(open(h.at + '/started').read().split('\n')[:-1])]
def code(*words): return lambda h: (lambda r: [r[0], (r[1].get('error') or {}).get('code') if isinstance(r[1].get('error'), dict) else r[1].get('code')])(h.one(*words)) if isinstance(h.one(*words)[1], dict) else str(h.one(*words))


CODES = {'invalid-id': [('',), ('x' * 1025,), ('a\nb',)], 'unknown-id': [('nobody',), ('firefo',)], 'ambiguous-id': [], 'invalid-action': [('Two', '--action', ''), ('Two', '--action', 'x' * 1025)], 'unknown-action': [('Two', '--action', 'nope')], 'launch-failed': [('fails',)]}
# Flags of --dmenu: what is seen, the scene, what must come of it.
FLAGS = {
    '--prompt-only TEXT': [('what is typed is printed, and nothing read', lambda h: h.pick('"me', 'Return', words=['--prompt-only', 'Name: '], feed=''), [0, 'me\n']), ('it needs --dmenu', lambda h: h.open('--prompt-only', 'x').wait(3), 2)],
    '--password': [('what is typed is printed, for the list is hidden', lambda h: h.pick('"line', 'Return', words=['--password']), [0, 'line\n'])],
    '--no-run-if-empty': [('nothing fed, nothing opened', lambda h: h.pick(words=['--no-run-if-empty'], feed=''), [1, '']), ('else it opens', lambda h: h.pick('Return', words=['--no-run-if-empty']), [0, 'line 0\n'])],
    '--only-match': [('Enter does nothing without a match', lambda h: h.pick('"zzz', 'Return', words=['--only-match']), 'open'), ('but with Ctrl', lambda h: h.pick('"zzz', 'ctrl+Return', words=['--only-match']), [0, 'zzz\n']), ('without the flag it prints', lambda h: h.pick('"zzz', 'Return'), [0, 'zzz\n'])],
    '--index': [('the place, counted from 0', lambda h: h.pick('Down', 'Down', 'Return', words=['--index']), [0, '2\n']), ('the place in what was fed', lambda h: h.pick('"17', 'Return', words=['--index']), [0, '17\n'])],
    '--layer overlay': [(f'{l} is taken', lambda h, l=l: h.pick('Return', words=['--layer=' + l]), [0, 'line 0\n']) for l in ('overlay', 'top')] + [('no other', lambda h: h.pick(words=['--layer=bottom'])[0], 2)],
}


def outside(h): return h.pick(act=lambda: h.scoot('pointer', 'click', 5, 700))
KEYS = {
    'typing': [('it filters', lambda h: h.pick('"17', 'Return'), [0, 'line 17\n'])],
    'Up / Down': [(f'{" ".join(k)}: line {n}', lambda h, k=k: h.pick(*k, 'Return'), [0, f'line {n}\n']) for k, n in ((('Down', 'Down', 'Up'), 1), (('ctrl+n', 'ctrl+n', 'ctrl+p'), 1), (('Tab', 'Tab', 'shift+Tab'), 1))],
    'Page Up / Page Down': [('by ten, and back', lambda h: [h.pick('Page_Down', 'Return'), h.pick('Page_Down', 'Page_Up', 'Return')], [[0, 'line 10\n'], [0, 'line 0\n']]), ('to the ends', lambda h: [h.pick('ctrl+End', 'Return'), h.pick('ctrl+End', 'ctrl+Home', 'Return')], [[0, 'line 29\n'], [0, 'line 0\n']])],
    'Enter': [('it is picked', lambda h: h.pick('Return'), [0, 'line 0\n'])],
    'Ctrl+Enter': [('the words as typed', lambda h: h.pick('"line 1', 'ctrl+Return'), [0, 'line 1\n']), ('run as a command', lambda h: (p := h.open(), h.keys('"said one', 'ctrl+Return'), p.wait(3), time.sleep(0.3), open(h.at + '/started').read())[4], 'said one\n')],
    'Escape': [('it is over', lambda h: h.pick('Escape'), [1, '']), ('so with a click beside it', outside, [1, ''])],
}
COLORS = ['--background-color', '--text-color', '--border-color', '--selection-color', '--selection-text-color', '--match-color', '--prompt-color']


def gallery(h):
    """The gallery of looks, walked by keys and by requests: what its state is after each, and which looks were applied."""
    os.remove(h.at + '/bin/scoot'); open(h.at + '/bin/scoot', 'w').write(f'#!/bin/sh\n[ "$2" != apply ] || echo "$*" >> {h.at}/applied\nexec {h.programs}/scoot "$@"\n'); os.chmod(h.at + '/bin/scoot', 0o755); out = {}
    applied = lambda: open(h.at + '/applied').read().split('\n')[:-1] if os.path.exists(h.at + '/applied') else []
    h.run('scoot look apply afterglow'); os.remove(h.at + '/applied')
    def start():
        p = subprocess.Popen([h.programs + '/scootlaunch', '--looks'], env=h.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE); h.kids.append(p); end = time.time() + 6
        while time.time() < end and not (h.ask('state').get('keyboard') and h.ask('state').get('shown')): time.sleep(0.05)
        return p
    def calm():
        end = time.time() + 6
        while time.time() < end and (h.ask('state').get('previewing') or time.time() < end - 5.7): time.sleep(0.05)
        return h.ask('state')
    def note(name, s): out[name] = dict(focus=s.get('focus'), applied=s.get('applied'), query=s.get('query'), names=[l['name'] for l in s.get('looks', [])], ok=s.get('ok'))
    p = start(); s = calm(); out['state'] = s; note('open', s)
    for name, key in (('right', 'Right'), ('left', 'Left'), ('l', 'ctrl+l'), ('h', 'ctrl+h'), ('down', 'Down'), ('up', 'Up'), ('j', 'ctrl+j'), ('k', 'ctrl+k'), ('tab', 'Tab'), ('back', 'shift+Tab'), ('filter', '"ag'), ('shorter', 'BackSpace'), ('no filter', 'Escape')): h.keys(key); note(name, calm())
    for name, words in (('focus', ('focus', 'linen')), ('wallpaper', ('wallpaper', 'afterglow')), ('own', ('wallpaper', 'own')), ('query', ('query', 'lin')), ('all', ('query', '')), ('move', ('move', 'left')), ('move back', ('move', 'right')), ('nobody', ('focus', 'nobody'))): out[name + ' ok'] = h.ask(*words).get('ok'); note(name, calm())
    w = subprocess.Popen([h.programs + '/scootlaunch', '--looks-msg', 'watch'], env=h.env, stdout=open(h.at + '/watched', 'w'), stderr=subprocess.DEVNULL); h.kids.append(w); time.sleep(0.3); h.ask('move', 'left'); calm(); h.ask('move', 'right'); calm(); out['previews'] = applied(); n = len(applied())
    h.keys('Escape'); out['escape'] = p.wait(5); time.sleep(0.3); out['back to'] = applied()[n:]; out['look after escape'] = json.loads(h.look('current', '--json'))['active']['name']; w.wait(5); seen = [json.loads(l) for l in open(h.at + '/watched')]; out['watched'] = [bool(seen[0].get('looks')), len(seen) > 2, seen[-1].get('event')]
    p = start(); h.ask('focus', 'linen'); calm(); n = len(applied()); h.keys('Return'); out['enter'] = p.wait(8); time.sleep(0.5); out['kept'] = applied()[n:]; out['look after enter'] = json.loads(h.look('current', '--json'))['active']['name']
    p = start(); h.ask('focus', 'afterglow'); calm(); out['keep'] = [h.ask('keep').get('ok'), p.wait(8)]; time.sleep(0.4); out['look after keep'] = json.loads(h.look('current', '--json'))['active']['name']
    p = start(); h.ask('focus', 'linen'); calm(); out['cancel'] = [h.ask('cancel').get('ok'), p.wait(8)]; time.sleep(0.4); out['look after cancel'] = json.loads(h.look('current', '--json'))['active']['name']; out['closed'] = h.ask('state')['how']; return out


Desk.look = lambda h, *words: subprocess.run([h.programs + '/scoot', 'look', *words], env=h.env, capture_output=True, text=True, timeout=20).stdout
PREVIEW = r'look apply {} --wallpaper own --no-toolkit --no-helix --no-btop --no-leaves --only-if-generation \d+'
at = lambda o, n: (o[n]['focus']['look'], o[n]['focus']['wallpaper'])
moved = lambda o, there, back: o[there]['focus'] == o[there]['applied'] != o['open']['focus'] == o[back]['focus'] == o[back]['applied']
steps = lambda o, there, back: moved(o, there, back) and at(o, there) == ('linen', None)
papers = lambda o, there, back: moved(o, there, back) and at(o, there) == ('afterglow', 'evergreen')
ran = lambda o, name, look: len(o[name]) == 1 and re.fullmatch(PREVIEW.format(look), o[name][0]) is not None
FIELD = dict(open=bool, shown=bool, keyboard=bool, output=str, size=2, margin=4, pane=4, field=4, query=str, live=bool, previewing=bool, error=(str, type(None)), thumbs_pending=int, thumbs_drawn=bool, focus=dict, original=dict, applied=dict, looks=list, wallpapers=list)
def shaped(v, k): t = FIELD[k]; return isinstance(v, list) and len(v) == t and all(isinstance(x, int) for x in v) if isinstance(t, int) else isinstance(v, t)
# The tables of looks.md by the first words of a row: what must be so of the whole walk.
GALLERY = {
    '<kbd>←</kbd>': lambda o: steps(o, 'right', 'left') and steps(o, 'l', 'h'),
    '<kbd>↑</kbd>': lambda o: papers(o, 'down', 'up') and papers(o, 'j', 'k') and papers(o, 'tab', 'back'),
    'letters': lambda o: (o['filter']['query'], o['filter']['names']) == ('ag', ['afterglow']),
    '<kbd>Backspace': lambda o: o['shorter']['query'] == 'a',
    '<kbd>Enter': lambda o: o['enter'] == 0 and o['look after enter'] == 'linen',
    '<kbd>Escape': lambda o: o['no filter']['query'] == '' and len(o['no filter']['names']) == 3 and o['escape'] == 1 and o['look after escape'] == 'afterglow',
    'Runs': lambda o: all(re.fullmatch(PREVIEW.format(r'\w+').replace('own', r'\w+'), a) for a in o['previews']) and o['kept'] == ['look apply linen --wallpaper own'] and ran(o, 'back to', 'afterglow'),
    '`state`': lambda o: o['state']['ok'] is True and o['state']['open'] is True,
    '`focus NAME`': lambda o: o['focus ok'] and at(o, 'focus') == ('linen', None) and o['nobody ok'] is False and at(o, 'nobody') == at(o, 'move back'),
    '`wallpaper NAME`': lambda o: at(o, 'wallpaper') == ('linen', 'afterglow') and at(o, 'own') == ('linen', None),
    '`query TEXT`': lambda o: o['query']['query'] == 'lin' and 'afterglow' not in o['query']['names'] and len(o['all']['names']) == 3,
    '`move left`': lambda o: at(o, 'move') == ('afterglow', None) and at(o, 'move back') == ('linen', None),
    '`keep`': lambda o: o['keep'] == [True, 0] and o['look after keep'] == 'afterglow',
    '`cancel`': lambda o: o['cancel'] == [True, 1] and o['look after cancel'] == 'afterglow' and o['closed'] == 1,
    '`watch`': lambda o: o['watched'] == [True, True, 'closed'],
}


def check(rust, blood, said, tell):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); both = lambda *a: [pool.submit(done, p, *a) for p in (rust, blood)]; hand = read.ByHand('panel.py'); todo = []; walk = both(gallery); ran_one = both(fields, False)
    def put(s, what, two, right): todo.append((s, what, two, right)); hand.row(s)
    for s in said:
        if s.kind != 'row' or s.page not in (CLI, PANEL, LOOKS): continue
        k = (read.codes(s.key) or [s.key])[0]
        if s.page == CLI and 'Flag' in s.cells and k in FLAGS:
            for what, scene, want in FLAGS[k]: put(s, f'{k}: {what}', both(scene), lambda g, want=want: g == want)
        elif s.page == CLI and k in COLORS:
            put(s, f'{k}: a color that can be seen through is ' + ('taken' if k == COLORS[0] else 'refused'), both(lambda h, k=k: h.pick('Return', words=[f'{k}=10203080'])[0]), lambda g, want=0 if k == COLORS[0] else 2: g == want); put(s, f'{k}: one that cannot is taken', both(lambda h, k=k: h.pick('Return', words=[f'{k}=102030ff'])), lambda g: g == [0, 'line 0\n'])
        elif s.page == CLI and k in CODES:
            for w in CODES[k]: put(s, f'{k}: --run-id {" ".join(w)[:40]!r}', both(code(*w), False), lambda g, k=k: g == [1, k])
            if not CODES[k]: tell(s, None, f'{k}: scootlaunch/choose_tests.blood')
        elif s.page == CLI and 'Field' in s.cells or s.page == CLI and k in ('ok', 'pid', 'scope', 'activated', 'detached'):
            if k in ('ok', 'detached'): put(s, f'{k}: true for a launch without a bus, which runs with its words', ran_one, lambda g: g == [0, True, 'NoneType', True, [], True, ['firefox ', 'firefox --private-window']])
            else: tell(s, None, f'{k}: launch/launch-start.py, with a manager of units on the bus')
        elif s.page == PANEL and 'Action' in s.cells:
            for what, scene, want in next((v for n, v in KEYS.items() if s.key.startswith(n)), []): put(s, f'{s.key[:24]}: {what}', both(scene), lambda g, want=want: g == want)
        elif s.page == PANEL and k in ('width_em', 'rows'):
            low, high = (10, 200) if k == 'width_em' else (1, 64)
            for v, good in ((low, 0), (high, 0), (low - 1, 1), (high + 1, 1)): put(s, f'{k} = {v}', both(lambda h, k=k, v=v: (open(h.at + '/l.toml', 'w').write(f'{k} = {v}\n'), subprocess.run([h.programs + '/scootlaunch', '--check', '--config', h.at + '/l.toml'], env=h.env, capture_output=True).returncode)[1], False), lambda g, good=good: g == good)
        elif s.page == LOOKS and 'Field' in s.cells:
            for n in [c.removesuffix('[]') for c in read.codes(s.key)]: put(s, f'the state has {n}', walk, lambda g, n=n: n in g['state'] and shaped(g['state'][n], n))
            if k.endswith('[]'): put(s, f'{k}: what each has', walk, lambda g, n=k[:-2], names=read.codes(s.cells['Meaning']): all(set(names) == set(x) for x in g['state'][n]))
        elif s.page == LOOKS and (right := next((v for n, v in GALLERY.items() if s.key.startswith(n)), None)): put(s, f'{s.key[:40]}: as the row says', walk, right)
        elif s.page == LOOKS: tell(s, None, f'{s.key[:24]}: launch/launch-looks.py and look/look-commands.sh')
        elif s.under in ('Windows', 'Look', 'Look layer', 'The look layer', 'Theming', 'Depth', 'Motion', 'Depth and motion', 'Effects over any look') or 'Role' in s.cells or 'Part' in s.cells or 'Value' in s.cells or 'What it draws' in s.cells: tell(s, None, f'{k[:24]}: launch/launch-panel.py, whose pictures are held against those of Rust')
    for s, what, two, right in todo:
        r, b = (f.result() for f in two); broke = lambda x: isinstance(x, str) and x.startswith('the scene broke'); ok = not broke(b) and bool(right(b)); tell(s, ok, what + ('' if ok else f': NOT SO: {str(b)[:500]}'), not broke(r) and bool(right(r)))
    hand.end(tell)
