#!/usr/bin/env python3
"""last-lines.py RUST_PROGRAMS BLOOD_PROGRAMS [CHECK...]: rows of PARITY.md that no test
holds, asked of both programs and compared: the accessibility event, captures in a row,
what the terminal of the keymap is started with, margins wider than the screen, a bar
whose compositor goes away or that has little memory, the limits of `msg set`, a fifth
subscriber, waiting for a notification, cards while nobody is there or it is locked, and
the look targets that docs/examples ships.
Each in a headless scoot, folders and a bus of its own; FONT is a .ttf file."""
import difflib, hashlib, json, os, re, resource, shutil, socket, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__)); FONT = os.environ['FONT']


class Never(Exception): pass


class Room:
    """One set of programs with a desktop of its own."""

    def __init__(self, programs, config='', bus=False):
        self.at, self.kids, self.lines = os.path.abspath(programs), [], []; self.top = t = tempfile.mkdtemp(prefix='blood-last-', dir='/tmp')
        for d in ('run', 'cfg/scoot', 'bin'): os.makedirs(f'{t}/{d}')
        os.chmod(t + '/run', 0o700); open(t + '/cfg/scoot/config.toml', 'w').write(config)
        self.env = dict(PATH=f'{t}/bin:{os.environ["PATH"]}', HOME=t, LANG='C.UTF-8', XDG_RUNTIME_DIR=t + '/run', XDG_CONFIG_HOME=t + '/cfg', XDG_DATA_HOME=t + '/data', XDG_DATA_DIRS=t, XDG_STATE_HOME=t + '/state', XDG_CACHE_HOME=t + '/cache',
                        SCOOT_SOCKET=t + '/run/ipc.sock', DBUS_SESSION_BUS_ADDRESS=f'unix:path={t}/bus', DBUS_SYSTEM_BUS_ADDRESS=f'unix:path={t}/none', PULSE_SERVER=f'unix:{t}/pulse', SCOOT_LOOKS_DIR=os.environ.get('LOOKS', os.path.abspath(HERE + '/../../looks')))
        if bus:
            open(t + '/bus.conf', 'w').write(f'<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path={t}/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
            self.spawn('dbus-daemon', '--nofork', '--config-file', t + '/bus.conf', log='bus.log'); self.until('the bus', lambda: os.path.exists(t + '/bus'))
        self.scoot = self.start('scoot', '--headless', '--width', '600', '--height', '400', '--socket', t + '/run/ipc.sock'); self.until('scoot', lambda: os.path.exists(t + '/run/ipc.sock') and os.path.exists(t + '/run/wayland-1')); self.env['WAYLAND_DISPLAY'] = 'wayland-1'

    def spawn(self, *a, log='log', **more): f = open(f'{self.top}/{log}', 'ab'); self.kids.append(subprocess.Popen(a, env=self.env, stdin=subprocess.DEVNULL, stdout=f, stderr=f, **more)); return self.kids[-1]
    def start(self, name, *a, **more): return self.spawn(f'{self.at}/{name}', *a, log=name, **more)
    def said(self, name): return open(f'{self.top}/{name}', errors='replace').read()

    def until(self, what, true, seconds=10):
        end = time.time() + seconds
        while not true():
            if time.time() > end: raise Never(what)
            time.sleep(0.03)

    def run(self, name, *a, seconds=20): r = subprocess.run([f'{self.at}/{name}', *map(str, a)], env=self.env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=seconds); return r.returncode, r.stdout.strip(), r.stderr.strip()
    def msg(self, *a): return self.run('scoot', 'msg', *a)
    def note(self, what, value): self.lines.append(f'{what}: {value}')
    def still(self): self.msg('wait-idle', '--quiet-ms', 200, '--timeout-ms', 3000)
    def pixels(self): self.still(); self.msg('screenshot', '--no-cursor', '--out', self.top + '/p.png'); return subprocess.run(['magick', self.top + '/p.png', '-alpha', 'off', 'rgb:-'], capture_output=True).stdout

    def socket(self, name):
        s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(f'{self.top}/run/{name}'); return s, s.makefile('rw')

    def bar(self, config, *flags, **more): open(self.top + '/cfg/scoot/bar.toml', 'w').write(config); return self.start('scootbar', 'daemon', '--font', FONT, *flags, **more)
    def bar_up(self): self.until('the bar', lambda: self.run('scootbar', 'msg', 'version')[0] == 0); self.still()
    def cards(self): self.start('scootnotify', 'daemon', '--font', FONT); self.until('the notifier', lambda: self.run('scootnotify', 'msg', 'version')[0] == 0)
    def tell(self, app, words): subprocess.run(['busctl', f'--address=unix:path={self.top}/bus', 'call', 'org.freedesktop.Notifications', '/org/freedesktop/Notifications', 'org.freedesktop.Notifications', 'Notify', 'susssasa{sv}i', '--', app, '0', '', words, 'body', '0', '0', '-1'], env=self.env, capture_output=True, check=True)
    def live(self): return re.findall(r'"summary":\s*"([^"]*)"', self.run('scootnotify', 'msg', 'list', '--json')[1])

    def end(self):
        for k in reversed(self.kids): k.kill(); k.wait()
        shutil.rmtree(self.top, True)


def accessibility(r):
    s, f = r.socket('ipc.sock'); f.write('{"type":"subscribe","events":["accessibility"]}\n'); f.flush(); r.note('first', (f.readline(), f.readline()))
    for yes in ('true', 'false'):
        open(r.top + '/cfg/scoot/config.toml', 'w').write(f'[accessibility]\nreduce-transparency = {yes}\n'); code, out, _ = r.msg('reload'); r.note('reload', 'reduce-transparency' in out); r.note('event', f.readline())


def captures(r):
    """Rust refuses the second of two in one frame, and says so first; Blood answers both, in order."""
    s, f = r.socket('ipc.sock'); f.write('{"type":"screenshot"}\n{"type":"screenshot","cursor":false}\n'); f.flush(); got = [json.loads(f.readline()) for _ in range(2)]
    pictures = [x for x in got if x['type'] != 'error']; r.note('pictures, or a refusal that says to try again', bool(pictures) and all('retry' in x['message'].lower() or 'again' in x['message'].lower() for x in got if x['type'] == 'error'))
    print(f'      {len(pictures)} of 2 captures in a row are answered', flush=True)


def keymap(r):
    open(r.top + '/bin/foot', 'w').write(f'#!/bin/sh\nprintf "%s\\n" "$@" > {r.top}/args.new; mv {r.top}/args.new {r.top}/args\n'); os.chmod(r.top + '/bin/foot', 0o755)
    r.msg('action', 'show-keymap'); r.until('the terminal', lambda: os.path.exists(r.top + '/args')); r.note('arguments', re.sub(r'/\S*/scoot\b', 'scoot', r.said('args')))


# The one place where the programs are to differ: where margins leave exactly nothing Rust draws a
# column of one pixel, and Blood no bar.
NOTHING_LEFT = 'columns that differ from no bar where nothing is left: '
WANTED = dict(margins=(NOTHING_LEFT + '1', NOTHING_LEFT + '0'))


def margins(r):
    seen = {}
    for n in (0, 299, 300, 1000):
        p = r.bar(f'left = ["clock"]\n[clock]\nformat = "x"\n[bar]\nmargin = "4,{n}"\n')
        try: r.bar_up()
        except Never: r.note(n, ('ended', p.poll(), r.said('scootbar')[-200:])); continue
        seen[n] = r.pixels(); r.note(n, [o.get('usable') for o in json.loads(r.msg('outputs')[1])['outputs']]); r.run('scootbar', 'msg', 'kill'); p.wait(5)
        if n != 300: r.note(n, hashlib.sha256(seen[n]).hexdigest()[:16])
    bare = r.pixels(); r.note('nothing is left, and less', seen.get(1000) == bare and len(bare) == 600 * 400 * 3)
    r.lines.append(NOTHING_LEFT + str(len({i // 3 % 600 for i, (a, b) in enumerate(zip(seen.get(300, b''), bare)) if a != b})) if 300 in seen else 'no picture where nothing is left')


def alone(r):
    """The compositor goes away."""
    p = r.bar(''); r.bar_up(); r.scoot.terminate(); r.note('exit', p.wait(10)); r.note('lines that say why', len(r.said('scootbar').strip().splitlines()))


def sets(r):
    r.bar('left = ["a"]\n[push.a]\n'); r.bar_up(); back = chr(92)
    deep = lambda n: '{"text":"x","tooltip":' + '[' * n + ']' * n + '}'
    values = dict(plain='"hello"', cut=json.dumps('e' * 199 + chr(233) * 60), long=json.dumps({'text': 'x' * 300, 'tooltip': 'y' * 300}), most=json.dumps('z' * 4094), more=json.dumps('z' * 4095), eight=deep(7), nine=deep(8), ten=deep(9), number='5', nothing='null', list='[]', broken='{"text"', twice='{"text":"a","text":"b"}', control=json.dumps('a' + chr(1) + 'b' + chr(10) + 'c'), lone=f'"{back}ud800"', empty='""')
    for name, value in values.items():
        code, out, err = r.run('scootbar', 'msg', 'set', 'a', value); text = re.sub(r'\s+', '', r.run('scootbar', 'msg', 'query', 'a')[1]); r.note(name, f'{code} {"refused" if err else "taken"} {hashlib.sha256(text.encode()).hexdigest()[:12]} {text[:160]}')
    r.note('no such module', r.run('scootbar', 'msg', 'set', 'b', '"x"')[0])


def little(r):
    """Ever less memory: a bar runs, or ends and says why. Never a crash, a hang or silence."""
    seen = {}
    for mb in (4000, 400, 200, 120, 80, 60, 45, 35, 28, 22, 17, 13, 10, 7):
        open(r.top + '/scootbar', 'w').close(); p = r.bar('', preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_AS, (mb << 20,) * 2)); end = time.time() + 5; up = False
        while time.time() < end and p.poll() is None and not up: up = r.run('scootbar', 'msg', 'version')[0] == 0; time.sleep(0.05)
        words = r.said('scootbar').strip(); how = 'runs' if up else 'hangs' if p.poll() is None else 'ends' if words else f'{p.poll()} {words[-100:]!r}'
        print(f'      {mb} MB: {how}; {words.splitlines()[0][:150] if words else ""}', flush=True); seen[mb] = how
        if up: r.run('scootbar', 'msg', 'kill')
        p.kill(); p.wait(); r.kids.remove(p)
    # From where on it ends depends on where the kernel puts things: 7 MB are enough in one start and not in the next.
    r.note('with much memory', seen[4000]); r.note('with less, neither runs nor says why it ends', sorted(set(seen.values()) - {'runs', 'ends'}))


def subscribers(r):
    r.cards(); name = next(f for f in os.listdir(r.top + '/run') if f.startswith('scootnotify') and f.endswith('.sock')); held = []
    for i in range(6): s, f = r.socket(name); f.write('{"type":"subscribe","events":["notify"]}\n'); f.flush(); held.append((s, f)); r.note(i, f.readline().strip())
    r.note('a wait', r.run('scootnotify', 'msg', 'wait', '--timeout', '3')); held[0][0].shutdown(2); held.pop(0); time.sleep(0.2); r.note('one left, a wait', r.run('scootnotify', 'msg', 'wait', '--timeout', '1'))


def waits(r):
    r.cards(); steady = lambda x: re.sub(r'"(id|key|entry|age_ms|at|received|time[a-z_]*)":\d+', r'"\1":#', re.sub(r'\d{13}', '#', x))
    p = subprocess.Popen([r.at + '/scootnotify', 'msg', 'wait', '--app', 'mail', '--summary-contains', 'New', '--timeout', '8'], env=r.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True); time.sleep(0.5)
    for app, words in (('other', 'New mail'), ('mail', 'Old mail'), ('mail', 'A New mail')): r.note('waits', p.poll()); r.tell(app, words); time.sleep(0.2)
    out, err = p.communicate(timeout=10); r.note('told', (p.returncode, steady(out), err)); r.note('at once', steady(r.run('scootnotify', 'msg', 'wait', '--app', 'mail')[1])); r.note('never', r.run('scootnotify', 'msg', 'wait', '--app', 'none', '--timeout', '1'))


def pauses(r):
    """A card's time stands still while nobody is there."""
    open(r.top + '/cfg/scoot/notify.toml', 'w').write('timeout_normal_ms = 2000\npause_when_idle_secs = 1\n'); r.cards()
    r.msg('pointer', 'move', 300, 300); r.tell('a', 'seen'); time.sleep(5); r.note('nobody is there, after 5 s', r.live())
    for i in range(12): r.msg('pointer', 'move', 300 + i % 2, 300); time.sleep(0.25)
    r.note('somebody is, for 3 s', r.live())


def locked(r):
    """A card that comes behind a lock has its time from when it is seen."""
    sys.argv[1:] = ['-', '-']; sys.path[:0] = [HERE, HERE + '/../compositor']; import importlib.util as u; spec = u.spec_from_file_location('talk', HERE + '/../compositor/compositor-talk.py'); talk = u.module_from_spec(spec); spec.loader.exec_module(talk); import compositor_scenes as cs
    open(r.top + '/cfg/scoot/notify.toml', 'w').write('timeout_normal_ms = 2000\npause_when_idle_secs = 0\n'); r.cards()
    class W: dir = r.top + '/run'; clients = []; still = staticmethod(r.still); client = talk.World.client
    os.symlink('ipc.sock', r.top + '/run/s'); w = W(); r.tell('a', 'before'); time.sleep(0.4); c = cs._locker(w, 'locker'); l = c.locks.lock(); cs._panes(w, c, l); r.tell('a', 'behind'); time.sleep(3.5); r.note('after 3.5 s behind the lock', r.live())
    l.unlock_and_destroy(); c.sync(); time.sleep(1); r.note('1 s after it', r.live()); time.sleep(2); r.note('3 s after it', r.live())


def without_scoot(r): r.scoot.kill(); r.scoot.wait(); [r.env.pop(k) for k in ('SCOOT_SOCKET', 'WAYLAND_DISPLAY')]


def targets(r):
    """The templates that docs/examples ships, in two looks, and what starts with them."""
    without_scoot(r); where = next((d for d in (os.environ.get('TARGETS'), HERE + '/../../docs/examples/look-targets') if d and os.path.isdir(d)), None); shutil.copytree(where, r.top + '/cfg/scoot/look-targets')
    for toml in sorted(os.listdir(r.top + '/cfg/scoot/look-targets')):
        text = open(f'{r.top}/cfg/scoot/look-targets/{toml}/target.toml').read()
        for name in re.findall(r'argv\s*=\s*\[\s*"([^"/]+)"', text): open(f'{r.top}/bin/{name}', 'w').write(f'#!/bin/sh\necho "$(basename $0) $*" >> {r.top}/called\n'); os.chmod(f'{r.top}/bin/{name}', 0o755)
    for look in ('afterglow', 'linen'):
        open(r.top + '/called', 'w').close(); code, out, err = r.run('scoot', 'look', 'apply', look); r.note(look, (code, err.replace(r.top, 'TOP')[-300:])); at = r.top + '/state/scoot/look/targets'; n = 0
        for d, _, files in sorted(os.walk(at, followlinks=True)):
            for f in sorted(files): n += 1; r.note(os.path.relpath(f'{d}/{f}', at), hashlib.sha256(open(f'{d}/{f}', 'rb').read()).hexdigest()[:16])
        if n < 7: raise Never(f'seven files, only {n}')
        r.note('called', sorted(set(r.said('called').replace(r.top, 'TOP').splitlines())))


def reload_ends(r):
    """What a target's command starts ends with it, once its time is over."""
    without_scoot(r); d = r.top + '/cfg/scoot/look-targets/slow'; os.makedirs(d); open(d + '/t', 'w').write('{{ polarity }}'); script = r.top + '/bin/slow'
    open(script, 'w').write(f'#!/bin/sh\nsleep 300 &\necho $! > {r.top}/child\necho $$ > {r.top}/own\nwait\n'); os.chmod(script, 0o755)
    open(d + '/target.toml', 'w').write('name = "slow"\noutput = "slow/x"\ntemplate = "t"\n[reload]\nargv = ["slow"]\ntimeout_secs = 1\n')
    r.note('code', r.run('scoot', 'look', 'apply', 'linen')[0]); time.sleep(0.3)
    for who in ('own', 'child'): r.note(who, os.path.exists('/proc/' + r.said(who).strip()))
    r.note('it stands', os.path.exists(r.top + '/state/scoot/look/targets/slow/x'))


CHECKS = dict(targets=False, reload_ends=False, accessibility=False, captures=False, keymap=False, margins=False, alone=False, sets=False, little=False, subscribers=True, waits=True, pauses=True, locked=True)
if __name__ == '__main__':
    rust, blood, names = *sys.argv[1:3], sys.argv[3:]; bad = 0
    for name in names or CHECKS:
        got = []
        for programs in (rust, blood):
            r = None
            try: r = Room(programs, bus=CHECKS[name]); globals()[name](r)
            except (Never, OSError, ValueError, StopIteration, subprocess.SubprocessError) as e:
                if r is None: print(f'WRONG  {programs} does not come up: {type(e).__name__} {e}'); sys.exit(1)
                r.note('the check broke', f'{type(e).__name__} {e}; ' + r.said('scoot')[-300:])
            got.append(r.lines); r.end()
        # Only from the one to the other: a Blood that does as Rust there is wrong.
        if name in WANTED: got[0] = [WANTED[name][1] if l == WANTED[name][0] else l for l in got[0]]
        same = got[0] == got[1] and not any('the check broke' in l for l in got[0]); bad += not same; print(f"{'same' if same else 'DIFFERENT'}  {name}: {len(got[0])} answers", flush=True)
        if os.environ.get('SHOW'): print('\n'.join('    ' + l[:260] for l in got[0]))
        if not same: print('\n'.join('    ' + l[:400] for l in difflib.unified_diff(*got, 'rust', 'blood', lineterm='', n=1)) or '    ' + str(got))
    print(f'{bad} different'); sys.exit(bad > 0)
