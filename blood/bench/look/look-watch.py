#!/usr/bin/env python3
"""look watch of the Rust scoot and of Blood's: the same saves, one after the
other, in a home of its own each. What is printed after each save and the look
that is worn then must be the same.
  look-watch.py RUST_SCOOT BLOOD_SCOOTCTL LOOKS_DIR [TEXT]
ONCE=1 leaves out Rust against itself. Also told: how long from a save to the
look being worn, and the processor time of a minute's tenth with nothing saved."""
import collections, json, os, re, shutil, signal, subprocess, sys, tempfile, time
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from verdict import judge, there
RUST, BLOOD, LOOKS = map(os.path.abspath, sys.argv[1:4])
there(RUST, BLOOD)
ONLY = sys.argv[4] if len(sys.argv) > 4 else ''
TOP = tempfile.mkdtemp(prefix='blood-look-watch.', dir='/tmp')
TWICE = 'rendered watched save into HOME/cache/scoot/rendered/mine-watch'
OK = 'schema = 1\nname = "mine"\ntitle = "Mine"\npolarity = "light"\nextends = "linen"\n'
ink = lambda c: OK + f'[palette]\naccent = "{c}"\n'

def write(d, text, name='look.toml'):
    os.makedirs(os.path.dirname(f'{d}/{name}'), exist_ok=True)
    with open(f'{d}/{name}', 'w') as f: f.write(text)
def renamed(d, text): write(d, text, '.look.toml.new'); os.rename(f'{d}/.look.toml.new', f'{d}/look.toml')
def slowly(d, text):
    with open(f'{d}/look.toml', 'w') as f:
        for i in range(0, len(text), 40): f.write(text[i:i + 40]); f.flush(); time.sleep(.02)
def pieces(d, text):
    for i in range(3): write(d, text[:len(text) // (3 - i)]); time.sleep(.1)
W = lambda t: lambda d: write(d, t)
STEPS = {
  'colors': [W(ink('#4b4588')), W(ink('#3a3a99')), lambda d: renamed(d, ink('#553399')), lambda d: slowly(d, ink('#333366')), lambda d: pieces(d, ink('#224466')), lambda d: write(d, open(f'{d}/look.toml').read())],
  'wrong': [W('x'), W(OK), W('schema = = 1'), W(OK.replace('mine', 'other')), W(ink('red')), W(ink('#4b4588') + 'what = 1\n'), W(OK + '[palette]\nforeground = "#f5f1f4"\n'), W(OK.replace('linen', 'nobody')), W(OK + '[wallpaper]\nimage = "gone.png"\n'), W(OK + '[wallpaper]\nimage = "/etc/passwd"\n'), lambda d: os.remove(f'{d}/look.toml'), W(ink('#4b4588'))],
  'beside': [W(OK), lambda d: write(d, 'x', 'notes.txt'), lambda d: write(d, '# x', 'apps/tmux.conf'), lambda d: write(d, OK), lambda d: os.symlink('/etc/passwd', f'{d}/a'), lambda d: os.mkdir(f'{d}/fonts')],
  'gone': [W(OK), lambda d: os.rename(d, d + '-moved')],
  'removed': [W(OK), lambda d: shutil.rmtree(d)],
  'linked': [W(OK), W(ink('#4b4588'))],
}
CASES = {f'{n}{s}': (steps, a) for n, steps in STEPS.items() for s, a in (('', []), ('-json', ['--json', '--no-toolkit']))}
CASES['shipped'] = ([W(OK), W(OK + 'license = "MIT"\ndescription = "x"\n')], ['--origin', 'shipped'])
CASES['bad-record'] = ([W(OK), W(ink('#4b4588'))], [])
CASES['trial'] = ([W(OK)], [])

def plain(home, t):
    t = t.replace(home, 'HOME').replace('scoot: ', '')
    t = re.sub(r' \(os error \d+\)', '', t)
    # Blood has two folders in turn, so that the worn one is never written to.
    t = t.replace('mine-watch-2', 'mine-watch')
    # Rust says this twice.
    t = t.replace(TWICE + '","' + TWICE, TWICE)
    return re.sub(r'((look|target).toml: )?(TOML parse error|line \d|(?<=.toml: )(unknown|missing) field)([^(]|\((?!keeping))*', 'NO TOML ', t.replace('\\n', ' ').replace('  |', ' ')) if 'TOML' in t or 'line ' in t or 'field' in t else t

def worn(home):
    s = f'{home}/state/scoot'
    try: r = json.load(open(f'{s}/look.json'))
    except (OSError, ValueError): r = 'none'
    link = f'{s}/look'; files = {}
    for d, _, fs in os.walk(link):
        for f in fs: files[os.path.relpath(f'{d}/{f}', link)] = plain(home, open(f'{d}/{f}').read())
    return plain(home, json.dumps(r, sort_keys=True)), files

def cpu(pid):
    f = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split(); return (int(f[11]) + int(f[12])) * 10

def run(name, side, exe):
    steps, words = CASES[name]; home = f'{TOP}/{name}.{side}'; d = f'{home}/work/mine'
    os.makedirs(d); os.makedirs(f'{home}/run', mode=0o700)
    given = d
    if name.startswith('linked'): os.symlink(d, f'{home}/mine'); given = f'{home}/mine'
    if name == 'bad-record': write(f'{home}/state/scoot', '{', 'look.json')
    if name == 'trial': write(f'{home}/state/scoot', '{"revert-to":null,"from-generation":3,"id":"abc"}', 'look-preview.json')
    env = {'HOME': home, 'PATH': f'{os.path.dirname(RUST)}:/run/current-system/sw/bin', 'SCOOT_LOOKS_DIR': LOOKS, 'XDG_RUNTIME_DIR': f'{home}/run', 'XDG_STATE_HOME': f'{home}/state', 'XDG_CACHE_HOME': f'{home}/cache', 'LANG': 'C.UTF-8'}
    steps[0](d); out, times = [], []
    log = open(f'{home}/log', 'w+')
    p = subprocess.Popen([exe, 'look', 'watch', given, *words], env=env, cwd=home, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT)
    seen = 0; idle = None
    try:
        for i, step in enumerate(steps):
            t0 = time.time()
            if i: step(d)
            size, still, first = seen, time.time(), None
            while time.time() - still < (1.5 if first else 5) and time.time() - t0 < 30:
                n = os.path.getsize(f'{home}/log')
                if n != size: size, still = n, time.time(); first = first or still - t0
                time.sleep(.01)
            log.seek(seen); said = log.read(); seen = size
            if first and i: times.append(first)
            # Two streams in one file: in which order their lines come is chance.
            lines = sorted(plain(home, said).splitlines()); out.append(([l for i, l in enumerate(lines) if not (i and l == lines[i - 1] and TWICE in l)], worn(home), p.poll()))
            if p.poll() is not None: break
        if p.poll() is None and name == 'colors': a = cpu(p.pid); time.sleep(6); idle = cpu(p.pid) - a
    finally:
        if p.poll() is None: p.send_signal(signal.SIGTERM); p.wait()
        shutil.rmtree(home, ignore_errors=True)
    return out, times, idle

bad = {'rust': [], 'blood': []}; saves = heard = 0
try:
    for n in [n for n in CASES if ONLY in n]:
        want, t1, i1 = run(n, 'a', RUST); saves += len(want); heard += len(t1)
        for side, exe in [('blood', BLOOD)] if os.environ.get('ONCE') else [('rust', RUST), ('blood', BLOOD)]:
            got, t2, i2 = run(n, 'b', exe)
            if len(want) != len(got): bad[side].append(n); print(f'{n}: {side} ended elsewhere: {len(want)} {len(got)}')
            for i, (x, y) in enumerate(zip(want, got)):
                if x == y: continue
                bad[side].append(f'{n} {i}'); print(f'{n} save {i}: {side} differs')
                for l, o in zip((collections.Counter(x[0]) - collections.Counter(y[0])).elements(), list((collections.Counter(y[0]) - collections.Counter(x[0])).elements()) + [''] * 99):
                    j = next((j for j in range(min(len(l), len(o))) if l[j] != o[j]), 0); j = max(0, j - 80); print(f'   - {l[j:j + 260]}\n   + {o[j:j + 260]}')
                for l in list((collections.Counter(y[0]) - collections.Counter(x[0])).elements())[sum((collections.Counter(x[0]) - collections.Counter(y[0])).values()):]: print('   + ' + l[:260])
                if x[1][0] != y[1][0]: print(f'   record {x[1][0][:400]}\n          {y[1][0][:400]}')
                for f in sorted(set(x[1][1]) | set(y[1][1])):
                    if x[1][1].get(f) != y[1][1].get(f): print(f'   file {f}')
                if x[2] != y[2]: print(f'   exit {x[2]} {y[2]}')
            if side == 'blood' and i1 is not None: print(f'{n}: save to worn, ms: Rust {[int(t * 1000) for t in t1]}, Blood {[int(t * 1000) for t in t2]}; processor in 6 s at rest, ms: Rust {i1}, Blood {i2}')
finally: shutil.rmtree(TOP, ignore_errors=True)
print(f'{saves} saves: ' + ('' if os.environ.get('ONCE') else f'Rust against itself differs in {len(bad["rust"])}, ') + f'Blood in {len(bad["blood"])}')
sys.exit(judge(saves, bad['rust'], bad['blood'], heard))
