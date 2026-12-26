#!/usr/bin/env python3
"""How a compositor comes up when the GPU's libraries are missing, or never
answer: who draws then, how long it takes, and what the log says.
    gpu-absent.py RUST_SCOOT|- BLOOD_SCOOT [NAME...]
Needs cc, and for --tty what vkms-room.sh needs (CARD=card1); without a CARD
only --headless is tried, best under no-card.sh."""
import json, os, re, shutil, socket, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__)); RUST, BLOOD, *NAMES = sys.argv[1:]
WORK = tempfile.mkdtemp(prefix='blood-absent.', dir='/tmp')
STUCK = '#include <unistd.h>\n__attribute__((constructor)) static void f(void) { for (;;) pause(); }\n'


def library(name, text):
    """A library of that name, in a folder of its own that is looked in first."""
    folder = f'{WORK}/{name}-{len(text)}'; os.makedirs(folder, exist_ok=True)
    if text is None: open(f'{folder}/{name}', 'w').close(); return folder
    open(folder + '/a.c', 'w').write(text); subprocess.run(['cc', '-shared', '-fPIC', '-o', f'{folder}/{name}', folder + '/a.c'], check=True); return folder


def first(folder): return {'LD_LIBRARY_PATH': folder + ':' + os.environ.get('LD_LIBRARY_PATH', '')}


def broken(name):
    folder = f'{WORK}/no-{name}'; os.makedirs(folder, exist_ok=True); open(f'{folder}/{name}', 'w').close(); return first(folder)


def vendor():
    """What libEGL itself loads, once it is asked for a display."""
    folder = library('libEGL_stuck.so.0', STUCK); open(folder + '/stuck.json', 'w').write(json.dumps({'file_format_version': '1.0.0', 'ICD': {'library_path': folder + '/libEGL_stuck.so.0'}})); return {'__EGL_VENDOR_LIBRARY_FILENAMES': folder + '/stuck.json'}


CASES = {
    'as it is': lambda: {}, 'no libEGL': lambda: broken('libEGL.so.1'), 'no libgbm': lambda: broken('libgbm.so.1'),
    'libEGL never answers': lambda: first(library('libEGL.so.1', STUCK)), 'libgbm never answers': lambda: first(library('libgbm.so.1', STUCK)), "the driver's own library never answers": vendor,
}


def up(scoot, where, env):
    run = tempfile.mkdtemp(prefix='run.', dir=WORK); os.makedirs(run + '/config/scoot'); err = open(run + '/err', 'w')
    env = dict(os.environ, XDG_RUNTIME_DIR=run, XDG_CONFIG_HOME=run + '/config', RUST_LOG='info', NO_COLOR='1', **env); [env.pop(k, None) for k in ('WAYLAND_DISPLAY', 'SCOOT_SOCKET', 'DISPLAY')]
    room = ['bash', HERE + '/vkms-room.sh'] if where == '--tty' else []
    began = time.time(); p = subprocess.Popen([*room, scoot, where, '--renderer', 'gpu', '--socket', run + '/s'], env=env, stdout=err, stderr=err)
    if room:
        # Others may have the card first.
        while 'the room has ' not in open(run + '/err').read() and p.poll() is None and time.time() < began + 100: time.sleep(.01)
        began = time.time()
    while time.time() < began + 8 and p.poll() is None and not os.path.exists(run + '/s'): time.sleep(.002)
    took = time.time() - began; alive = p.poll() is None and os.path.exists(run + '/s'); shot = ''
    if alive:
        s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(run + '/s'); s.sendall(b'{"type":"screenshot"}\n')
        try: shot = 'a picture' if b'png' in s.makefile('rb').readline()[:200] else 'no picture'
        except OSError: shot = 'no answer'
    mine = subprocess.run(['pgrep', '-f', f'^{re.escape(scoot)} {where} .*{run}/s'], capture_output=True, text=True).stdout.split()
    left = [q for q in subprocess.run(['pgrep', '-P', ','.join(mine or ['1000000'])], capture_output=True, text=True).stdout.split()]
    for q in mine: os.kill(int(q), 15 if alive else 9)
    try: code = p.wait(10)
    except subprocess.TimeoutExpired: p.kill(); code = 'it had to be killed'
    said = re.sub(r'\x1b\[[0-9;]*m', '', open(run + '/err').read()); tier = re.search(r'renderer chosen .*?tier=(\w+).*?reason=([\w-]+)', said); shutil.rmtree(run, ignore_errors=True)
    # A warning, or why it did not start.
    words = [l.strip()[-170:] for l in said.splitlines() if re.search(r'warn|WARN|error|ERROR|scoot: .*(GPU|gbm|EGL)|falling back', l) and 'MESA' not in l]
    return alive, took, tier and tier.groups(), shot, code, words, left


bad = 0
for where in ('--headless', *(['--tty'] if os.environ.get('CARD') else [])):
    for name, make in CASES.items():
        if NAMES and name not in NAMES: continue
        env = make()
        for who, scoot in (('rust', RUST), ('blood', BLOOD)):
            if scoot == '-': continue
            alive, took, tier, shot, code, words, left = up(scoot, where, env); want = 'gpu' if name == 'as it is' else 'cpu'; bad_ = took > 3.5 or bool(left) or want == 'cpu' and not words
            # Without a screen, one that was asked for by name and is not to be had is refused.
            bad_ = bad_ or ((alive or code != 1) if want == 'cpu' and where == '--headless' else not alive or not tier or tier[0] != want or shot != 'a picture'); wrong = who == 'blood' and bad_
            bad += wrong; print(f"{where} | {name} | {who} | {'up' if alive else 'NOT UP'} after {took * 1000:.0f} ms | {tier} | {shot} | ends with {code}{' | children left' if left else ''} | {words[:2]}{'  WRONG' if wrong else ''}", flush=True)
shutil.rmtree(WORK, ignore_errors=True); print(f'{bad} wrong'); sys.exit(bad > 0)
