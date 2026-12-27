#!/usr/bin/env python3
"""The log lines that the pages tell people to look for: does each program say them?

    log-lines.py RUST_DIR BLOOD_DIR

Everything runs headless, in folders of its own."""
import os, re, shutil, socket, subprocess, sys, tempfile, time

class Room:
    def __init__(self, bin):
        self.bin, self.dir, self.all, self.n = bin, tempfile.mkdtemp(prefix='blood-lines.', dir='/tmp'), [], 0
        self.env = {**{k: v for k, v in os.environ.items() if k not in ('WAYLAND_DISPLAY', 'SCOOT_SOCKET', 'DISPLAY')}, 'XDG_RUNTIME_DIR': self.dir, 'XDG_CONFIG_HOME': self.dir + '/config', 'XDG_STATE_HOME': self.dir + '/state'}
    def start(self, *words, config='', **env):
        self.n += 1; log = f'{self.dir}/log{self.n}'; open(f'{self.dir}/c{self.n}', 'w').write(config)
        words = [self.bin + '/' + words[0], *words[1:]] + (['--config', f'{self.dir}/c{self.n}'] if words[0] == 'scoot' else [])
        p = subprocess.Popen(words, env={**self.env, **env}, stdout=open(log, 'w'), stderr=subprocess.STDOUT); p.log = log; self.all.append(p); return p
    def says(self, p, pattern, within=5):
        end = time.time() + within
        while True:
            text = re.sub(r'\x1b\[[0-9;]*m', '', open(p.log).read())
            if re.search(pattern, text): return 'says it'
            if time.time() > end: return 'NOT SAID: ' + text[-300:]
            time.sleep(.05)
    def end(self):
        for p in reversed(self.all):
            if p.poll() is None: p.terminate()
            p.wait(5)
        shutil.rmtree(self.dir, ignore_errors=True)

def up(r):
    p = r.start('scoot', '--headless', '--socket', r.dir + '/s'); return r.says(p, r'scoot is up.*wayland=.*ipc=.*renderer=')
def no_xwayland(r):
    p = r.start('scoot', '--headless', '--xwayland', '--socket', r.dir + '/s', PATH='/nowhere/bin:/tmp'); return r.says(p, r'(?s)[Ww]ayland-only.*/nowhere/bin:/tmp|/nowhere/bin:/tmp.*Wayland-only')
def switcher(r):
    p = r.start('scoot', '--headless', '--socket', r.dir + '/s', config='[switcher]\ncommand = ["true"]\n'); r.says(p, 'scoot is up|SCOOT_SOCKET', 3); s = socket.socket(socket.AF_UNIX); s.connect(r.dir + '/s'); f = s.makefile('rw')
    a = subprocess.Popen(['foot', 'sleep', '60'], env={**r.env, 'WAYLAND_DISPLAY': 'wayland-1'}, stderr=subprocess.DEVNULL); r.all.append(a); time.sleep(1)
    for _ in range(4):
        for step in ('next', 'cancel'): f.write('{"type":"action","action":"switcher","step":"%s"}\n' % step); f.flush(); f.readline()
        time.sleep(2.2)
    return r.says(p, 'keeps exiting right after it starts')
def host_lost(r):
    h = r.start('scoot', '--headless', '--socket', r.dir + '/h'); r.says(h, 'scoot is up|SCOOT_SOCKET', 3); time.sleep(.3)
    p = r.start('scoot', '--nested', '--socket', r.dir + '/s', WAYLAND_DISPLAY='wayland-1'); time.sleep(2); h.kill(); said = r.says(p, 'lost the connection to the host compositor')
    return f'{said}, exit {p.wait(5)}'
def host_silent(r):
    s = socket.socket(socket.AF_UNIX); s.bind(r.dir + '/quiet'); s.listen(5)
    p = r.start('scoot', '--nested', '--socket', r.dir + '/s', WAYLAND_DISPLAY='quiet'); said = r.says(p, 'could not reach the host compositor during startup', 25); return f'{said}, exit {p.wait(5)}'
def minimap(r):
    h = r.start('scoot', '--headless', '--socket', r.dir + '/h'); r.says(h, 'scoot is up|SCOOT_SOCKET', 3); time.sleep(.3)
    os.makedirs(r.dir + '/config/scoot', exist_ok=True); open(r.dir + '/config/scoot/bar.toml', 'w').write('left = ["minimap"]\n')
    p = r.start('scootbar', 'daemon', WAYLAND_DISPLAY='wayland-1', SCOOT_SOCKET=r.dir + '/none.sock')
    return r.says(p, r"minimap.*cannot subscribe to scoot's columns at .*/none.sock: No such file or directory")

bad = 0
for case in (up, no_xwayland, switcher, host_lost, host_silent, minimap):
    said = []
    for bin in sys.argv[1:3]:
        r = Room(os.path.realpath(bin))
        try: said.append(case(r))
        except Exception as e: said.append(f'broke: {e!r}')
        finally: r.end()
    ok = said[0] == said[1] and said[0].startswith('says it'); bad += not ok
    print(f'{"ok " if ok else "BAD"} {case.__name__}: {said[1]}' + ('' if ok else f'\n    Rust: {said[0]}'), flush=True)
    # Without a compositor the rest is only waiting.
    if case is up and not said[0].startswith('says it'): sys.exit(75)
    if case is up and not ok: sys.exit(1)
sys.exit(bad > 0)
