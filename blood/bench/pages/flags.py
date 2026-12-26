"""The flags and variables of scoot and scoot msg: the tables of scoot/index.md, msg/screenshots.md and reference/cli.md.
Each flag is given, and what its row says must come of it; a value out of its range must be refused."""
import concurrent.futures, json, os, re, shutil, signal, socket, subprocess, tempfile, time
import commands, read

START, SHOTS, CLI = 'scoot/index.md', 'msg/screenshots.md', 'reference/cli.md'


class Up:
    """A headless scoot, started with these words and no others, in a room of its own."""
    def __init__(self, programs, words=(), text='', env={}):
        self.at = d = tempfile.mkdtemp(prefix='blood-pages-', dir='/tmp'); self.scoot = programs + '/scoot'; os.makedirs(d + '/config/scoot'); open(d + '/config/scoot/config.toml', 'w').write(text)
        open(d + '/other.toml', 'w').write('[layout]\ngap = 77\n'); self.env = {k: v for k, v in os.environ.items() if k not in ('DISPLAY', 'WAYLAND_DISPLAY', 'SCOOT_SOCKET', 'SCOOT_RENDERER')} | dict(XDG_RUNTIME_DIR=d, XDG_CONFIG_HOME=d + '/config') | {k: v.replace('DIR', d) for k, v in env.items()}
        self.log = open(d + '/log', 'w+'); self.proc = subprocess.Popen([self.scoot, *(w.replace('DIR', d) for w in words)], env=self.env, stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log); end = time.time() + 10
        while time.time() < end and self.proc.poll() is None and not self.sockets(): time.sleep(0.02)

    def sockets(self): return [n for n in ('scoot.sock', 'mine') if os.path.exists(f'{self.at}/{n}') and self.takes(n)]
    def takes(self, name):
        s = socket.socket(socket.AF_UNIX)
        try: s.connect(f'{self.at}/{name}'); return True
        except OSError: return False
        finally: s.close()
    def said(self): return open(self.at + '/log', errors='replace').read()
    def msg(self, *words, **env):
        r = subprocess.run([self.scoot, 'msg', *(w.replace('DIR', self.at) for w in words)], env=self.env | {k: v.replace('DIR', self.at) for k, v in env.items()}, capture_output=True, timeout=20); return r.returncode, r.stdout, r.stderr.decode(errors='replace')
    def outputs(self): r = json.loads(self.msg('outputs')[1]); return [[*(o['rect'][k] for k in ('x', 'y', 'width', 'height'))] for o in (r if isinstance(r, list) else r['outputs'])]
    def end(self):
        if self.proc.poll() is None: self.proc.send_signal(signal.SIGTERM)
        try: self.proc.wait(5)
        except subprocess.TimeoutExpired: self.proc.kill(); self.proc.wait()
        self.log.close(); shutil.rmtree(self.at, True)


def up(words, tell, text='', **env):
    def scene(programs):
        u = Up(programs, ['--headless', *words], text, env)
        try: return tell(u) if u.proc.poll() is None else ['it ended', u.proc.returncode, u.said()[-300:]]
        finally: u.end()
    return scene


def not_up(words, *named):
    """It ends, with a fault, and its words name these."""
    def scene(programs):
        u = Up(programs, ['--headless', *words])
        try: return [u.proc.poll() not in (0, None), *(n in u.said() for n in named)]
        finally: u.end()
    return scene


def run(*words, keep=(), give=lambda r: r.returncode, **env):
    """A line without any compositor, and without the variables that name one."""
    return lambda programs: give(subprocess.run([f'{programs}/{words[0]}', *words[1:]], env={k: v for k, v in os.environ.items() if k not in ('WAYLAND_DISPLAY', 'SCOOT_SOCKET', 'XDG_RUNTIME_DIR') or k in keep} | env, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=20))


def warned(name): return lambda u: any(name in l for l in u.said().split('\n') if 'WARN' in l or 'ignored' in l or 'ignoring' in l)
def png(data): return [data[:8] == b'\x89PNG\r\n\x1a\n', int.from_bytes(data[16:20]), int.from_bytes(data[20:24])]
def into(u): how, out, _ = u.msg('screenshot', '--out', 'DIR/x.png'); return [how, png(open(u.at + '/x.png', 'rb').read()), b'PNG' in out]
def second(u): n = json.loads(u.msg('outputs')[1]); n = n if isinstance(n, list) else n['outputs']; return [png(u.msg('screenshot', '--output', str(n[1]['id']))[1]), png(u.msg('screenshot')[1])]
def nowhere(u): return [u.msg('screenshot', '--output', '99')[0], u.msg('output-power', 'all', 'off')[0], u.msg('screenshot')[0], re.search('output-power|power', u.msg('screenshot')[2]) is not None]
def pointer(u): u.msg('move', '300', '300'); a, b, c = (u.msg('screenshot', *w)[1] for w in ((), ('--no-cursor',), ())); return [a == c, a != b]
def shown(u):
    """DISPLAY, as a program of its is given it."""
    u.msg('action', 'spawn', 'sh', '-c', f'echo "x$DISPLAY" > {u.at}/new; mv {u.at}/new {u.at}/d'); end = time.time() + 5
    while not os.path.exists(u.at + '/d') and time.time() < end: time.sleep(0.02)
    return bool(re.fullmatch(r'x:\d+\n', open(u.at + '/d').read()))
def gap(u): r = json.loads(u.msg('outputs')[1]); return (r if isinstance(r, list) else r['outputs'])[0].get('gap')
def renderer(u): return re.findall(r'renderer chosen requested=(\w+) source=(\w+) tier=(\w+)', re.sub(r'\x1b\[\d*m', '', u.said()))
def keys(*names): return lambda r: [r.returncode, *(n in json.loads(r.stdout) for n in names)]
def bar(programs, **env):
    """Whether a bar comes up in a house, or how it ends."""
    h = commands.House(programs, pictures=False)
    try: open(f'{h.at}/home/.config/scoot/bar.toml', 'w').write('[bar]\n'); h.desk(); h.env.update(env); k = h.start('scootbar', 'daemon', there=None if env else 'run/scootbar-wayland-1.sock'); return ended(k)
    finally: h.end()


def refused(programs):
    """Whether bar.toml is read: a wrong line in it is told. (Rust's bar ends with it, Blood's comes up all the same.)"""
    h = commands.House(programs, pictures=False)
    try: open(f'{h.at}/home/.config/scoot/bar.toml', 'w').write('[bar]\nheight = 0\n'); h.desk(); ended(h.start('scootbar', 'daemon')); return 'height' in open(h.at + '/log-scootbar').read()
    finally: h.end()


def ended(kid):
    try: return kid.wait(1.5)
    except subprocess.TimeoutExpired: return 'up'


def paper(programs):
    """Whether the daemon is up, whether it keeps its state where the variable says, and how it ends without a desk."""
    h = commands.House(programs, pictures=False)
    try:
        h.desk(); h.env['XDG_STATE_HOME'] = h.at + '/state'; k = h.start('scootbg', 'daemon'); time.sleep(0.3); h.run("scootbg set '#010203'"); time.sleep(0.5); out = [ended(k), any('010203' in open(f'{d}/{f}', errors='replace').read() for d, _, fs in os.walk(h.at + '/state') for f in fs)]
        for v in (dict(WAYLAND_DISPLAY='nobody'), dict(XDG_RUNTIME_DIR='/nowhere')): kept = dict(h.env); h.env.update(v); out.append(ended(h.start('scootbg', 'daemon'))); h.env = kept
        return out
    finally: h.end()


BIG = '65535'
SAID = [
    (START, '`--headless`', 'no display at all, and a picture all the same', up([], into), [0, [True, 1600, 1000], False]),
    (START, '`--width N`, `--height N`', '1600x1000 as nothing said', up([], Up.outputs), [[0, 0, 1600, 1000]]),
    (START, '`--width N`, `--height N`', 'that size', up(['--width', '640', '--height', '480'], Up.outputs), [[0, 0, 640, 480]]),
    (START, '`--width N`, `--height N`', 'from 1', up(['--width', '1', '--height', '1'], Up.outputs), [[0, 0, 1, 1]]),
    (START, '`--width N`, `--height N`', '0 is a fault that names the range', not_up(['--width', '0'], BIG), [True, True]),
    (START, '`--width N`, `--height N`', '65536 is a fault that names the range', not_up(['--height', '65536'], BIG), [True, True]),
    (START, '`--width N`, `--height N`', "an entry's mode goes over it", up(['--width', '640', '--height', '480', '--outputs', '2'], Up.outputs, '[[outputs]]\nname = "headless"\nmode = "800x600"\n'), [[0, 0, 800, 600], [800, 0, 640, 480]]),
    (START, '`--outputs N`', 'eight from left to right', up(['--width', '100', '--height', '100', '--outputs', '8'], Up.outputs), [[n * 100, 0, 100, 100] for n in range(8)]),
    (START, '`--outputs N`', 'not 9', not_up(['--outputs', '9'], '8'), [True, True]),
    (START, '`--outputs N`', 'not 0', not_up(['--outputs', '0'], '8'), [True, True]),
    (START, '`--renderer cpu|gpu|auto`', 'cpu and auto draw here', lambda p: [up(['--renderer', r], into)(p) for r in ('cpu', 'auto')], [[0, [True, 1600, 1000], False]] * 2),
    (START, '`--renderer cpu|gpu|auto`', 'nothing else', not_up(['--renderer', 'x'], '--renderer'), [True, True]),
    (START, '`--gpu PATH`', 'ignored without --tty, with a warning', up(['--gpu', '/dev/dri/none'], warned('--gpu')), True),
    (START, '`--mode WxH`', 'ignored without --tty, with a warning', up(['--mode', '800x600'], lambda u: [warned('--mode')(u), u.outputs()]), [True, [[0, 0, 1600, 1000]]]),
    (START, '`--xwayland`', 'its programs have a DISPLAY', up(['--xwayland'], shown), True),
    (START, '`--xwayland`', 'none without it', up([], shown), False),
    (START, '`--xwayland`', 'enabled = true does the same', up([], shown, '[xwayland]\nenabled = true\n'), True),
    (START, '`--socket PATH`', 'it is there, and not in the usual place', up(['--socket', 'DIR/mine'], Up.sockets), ['mine']),
    (START, '`--socket PATH`', 'as nothing said', up([], Up.sockets), ['scoot.sock']),
    (START, '`--socket PATH`', 'else where SCOOT_SOCKET says', up([], Up.sockets, SCOOT_SOCKET='DIR/mine'), ['mine']),
    (START, '`--config PATH`', 'this file in place of the usual one', up(['--config', 'DIR/other.toml'], gap, '[layout]\ngap = 3\n'), 77),
    (START, '`--config PATH`', 'the usual one', up([], gap, '[layout]\ngap = 3\n'), 3),
    (START, '`--version`', 'the one line', run('scoot', '--version', give=lambda r: [r.returncode, bool(re.fullmatch(r'scoot \d+\.\d+\.\d+\S* \(ipc protocol \d+\)\n', r.stdout))]), [0, True]),
    (START, '`--help`', 'usage, requests, actions, examples, exit codes, environment, see also', run('scoot', '--help', give=lambda r: [r.returncode, *(w in r.stdout.lower() for w in ('usage', 'requests', 'actions', 'examples', 'exit codes', 'environment', 'see also'))]), [0] + [True] * 7),
    (START, '`--help`', 'a form for machines', run('scoot', '--help', '--json', give=lambda r: [r.returncode, type(json.loads(r.stdout)) is dict]), [0, True]),
    (SHOTS, '`--output ID`', 'that one, else the first', up(['--outputs', '2'], second, '[[outputs]]\nname = "headless-2"\nmode = "800x600"\n'), [[True, 800, 600], [True, 1600, 1000]]),
    (SHOTS, '`--output ID`', 'no unknown one, nor one that is off, and how to turn it on', up([], nowhere), [1, 0, 1, True]),
    (SHOTS, '`--out FILE`', 'there, and not to stdout', up([], into), [0, [True, 1600, 1000], False]),
    (SHOTS, '`--no-cursor`', 'the pointer is left out', up([], pointer), [True, True]),
    (CLI, '`scoot msg`', 'a topic each', lambda p: [run('scoot', 'msg', 'help', *t)(p) for t in ((), ('requests',), ('actions',), ('exit-codes',), ('environment',), ('screenshot',), ('nonsense',))], [0] * 6 + [2]),
    (CLI, '`scootbar`', 'a topic each', lambda p: [run('scootbar', 'help', *t)(p) for t in ((), ('daemon',), ('msg',), ('nonsense',))], [0, 0, 0, 2]),
    (CLI, '`scootbg`', 'a topic each', lambda p: [run('scootbg', 'help', *t)(p) for t in ((), ('daemon',), ('set',), ('clear',), ('query',), ('version',), ('kill',), ('apply-config',), ('nonsense',))], [0] * 8 + [2]),
    (CLI, '`scoot`', 'help config', run('scoot', 'help', 'config'), 0),
    *((CLI, f'`{" ".join(w)}`', 'the same document for machines', lambda p, w=w: json.loads(run(*w, 'help', '--json', give=lambda r: r.stdout)(p)), None) for w in (('scoot',), ('scoot', 'msg'), ('scootbar',), ('scootbg',))),
    (CLI, '`scoot`, `scoot msg`', 'SCOOT_SOCKET, else the one in XDG_RUNTIME_DIR, which must exist', up(['--socket', 'DIR/mine'], lambda u: [u.msg('version', SCOOT_SOCKET='DIR/mine')[0], u.msg('version')[0], u.msg('version', XDG_RUNTIME_DIR='/nowhere')[0]]), [0, 1, 1]),
    (CLI, '`scoot`', 'SCOOT_RENDERER where the flag is absent, over the file', lambda p: [up(w, renderer, '[renderer]\nbackend = "cpu"\n', SCOOT_RENDERER=e)(p) for w, e in (([], 'auto'), (['--renderer', 'cpu'], 'auto'), ([], ''))], [[('auto', 'env', 'cpu')], [('cpu', 'flag', 'cpu')], [('cpu', 'config', 'cpu')]]),
    (CLI, '`scootbar`', 'WAYLAND_DISPLAY, XDG_RUNTIME_DIR and XDG_CONFIG_HOME', lambda p: [bar(p), bar(p, WAYLAND_DISPLAY='nobody'), bar(p, XDG_RUNTIME_DIR='/nowhere'), refused(p)], ['up', 1, 1, True]),
    (CLI, '`scootbg`', 'WAYLAND_DISPLAY, XDG_RUNTIME_DIR and XDG_STATE_HOME', paper, ['up', True, 1, 1]),
]
GREETER = {'session': 'preset', 'fallback-session': 'bare', 'output': 'outputs', 'text-scale': 'large', 'high-contrast': 'contrast', 'user-list': 'unlisted', 'wallpaper.image': 'wall', 'startup-timeout': 'hung', 'power.suspend-command': 'mouse', 'power.reboot-command': 'mouse', 'power.poweroff-command': 'mouse', 'screen-reader.start': 'reads', 'screen-reader.command': 'reads'}
ELSEWHERE = {('scootgreet/screen.md', f'`{k}`'): f'lock/greet-parity.sh, the scene {v}' for k, v in GREETER.items()} | {(START, '`--nested`'): 'compositor/nested.sh', (START, '`--tty`'): 'card/'}


def did(scene, programs):
    try: return scene(programs)
    except Exception as e: return f'the scene broke: {type(e).__name__} {e}'


def check(rust, blood, said, tell):
    hand = read.ByHand('flags.py'); pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); rows = {}
    for s in said:
        if s.kind == 'row' and s.page in (START, SHOTS, CLI, 'scootgreet/screen.md'): rows.setdefault((s.page, s.key), []).append(s)
    for page, key, what, want, sides in [(p, k, x, want, [pool.submit(did, scene, at) for at in (rust, blood)]) for p, k, x, scene, want in SAID]:
        r, b = (f.result() for f in sides)
        if (page, key) not in rows: raise SystemExit(f'WRONG  {page} has no row {key} any more: flags.py')
        # Both tables of the CLI's page name some programs in their first cell.
        env = page == CLI and what.split()[0].rstrip(',').isupper(); s = rows[page, key][-1 if env else 0]; broke = isinstance(b, str) and b.startswith('the scene broke')
        hand.row(s)
        if want is not None: tell(s, b == want, f'{key} {what}' + ('' if b == want else f': NOT SO: {str(b)[:300]}, not {want}'), r == want)
        tell(s, b == r and not broke, f'{key} {what}, as in Rust' + ('' if b == r and not broke else f': NOT SO: {str(r)[:300]} and here {str(b)[:300]}'))
    for k, why in ELSEWHERE.items():
        for s in rows.get(k, []): tell(s, None, why)
    hand.end(tell)
