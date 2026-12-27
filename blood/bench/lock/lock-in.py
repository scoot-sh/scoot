#!/usr/bin/env python3
"""lock-in.py SCOOT [PROCESSES]: 64 processes take every place, all the memory and each descriptor
that clients can take of a headless scoot with few of them, and then the session is locked. The
locker is this script, started through a shell. MSG=SCOOT: whose `msg` asks for it. FILES=n: as many
descriptors scoot may have (not said: as this shell). HELD=n: another program has n on their way that nobody takes, LATE=s for
s seconds after the lock is asked for. LOCKER=PROGRAM: locks instead, one with a pretended checker
(bench/probes/lock-probe), and is then given its password.

Only as a user with nothing else running (as-other.sh): the system counts descriptors on their way by
user, so while this runs no other program of the same one can send any."""
import importlib.util, json, os, pwd, resource, select, socket, struct, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
if 'LOCKER' in os.environ and subprocess.run([HERE + '/../pretended.sh', os.environ['LOCKER']]).returncode: sys.exit(9)
args = sys.argv[1:]; sys.argv = ['x', os.environ.get('MSG', args[0])]
spec = importlib.util.spec_from_file_location('talk', HERE + '/../compositor/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)

def known():
    try: return pwd.getpwuid(os.getuid()).pw_name != f'u{os.getuid()}'
    except KeyError: return False

def is_locked(w):
    """Each time anew: scoot lets go of the oldest caller when it has no descriptor left."""
    for _ in range(40):
        try:
            s = socket.socket(socket.AF_UNIX); s.settimeout(2); s.connect(w.dir + '/s'); s.sendall(b'{"type":"locked"}\n'); r = json.loads(s.makefile().readline())
            if 'locked' in r: return r['locked']
        except (OSError, ValueError): pass
        if w.proc.poll() is not None: return False
        time.sleep(.02)

class At:
    """As much of `World` as a client asks for."""
    def __init__(self, dir): self.dir = dir

def locker(dir):
    c = talk.Client(At(dir), 'locker'); m = c.bind('ext_session_lock_manager_v1'); lock = m.lock()
    for name in c.outputs:
        lock.get_lock_surface(c.bind('wl_compositor').create_surface(), c.registry.bind(name, 'wl_output', 4))
    c.buffer(64, 64, 0xff112233); c.sync(); c.sync()
    open(dir + '/locker', 'w').write(f'{c.gone} {c.log[-3:]}')
    while not c.gone: c.hear(1)

def greedy(dir, ready):
    """Takes what it gets: connections, pools and descriptors that nobody asked for."""
    most = resource.getrlimit(resource.RLIMIT_NOFILE)[1]; resource.setrlimit(resource.RLIMIT_NOFILE, (most, most))
    held = []; fd = os.memfd_create('g'); os.ftruncate(fd, 4096); quiet = 0
    while quiet < 20:
        try:
            c = talk.Client(At(dir), 'g'); shm = c.bind('wl_shm'); c.sync()
            if c.gone: raise OSError
            c.sock.settimeout(1)
            for i in range(24): shm.create_pool(fd, 4096)
            c.sync(); held.append(c); quiet = 0
        except Exception as e:
            quiet += 1; time.sleep(.02)
            if not held and quiet == 1: print('a greedy one:', repr(e)[:200], flush=True)
    os.write(ready, b'x')
    for turn in range(10 ** 9):
        # Again and again: what is let go of is taken at once. A few on each stay under what one may have.
        for c in held if turn < 4 else []:
            try: socket.send_fds(c.sock, [b'x'], [fd] * 20)
            except OSError: pass
        try: s = socket.socket(socket.AF_UNIX); s.setblocking(False); s.connect([dir + '/' + f for f in os.listdir(dir) if f.startswith('wayland-') and not f.endswith('.lock')][0]); held.append(talk.Client.__new__(talk.Client)); held[-1].sock = s
        except OSError: pass
        time.sleep(.05)

def main():
    if known(): sys.exit('lock-in.py: not as somebody who works here, whose programs could send no descriptor meanwhile; bench/as-other.sh runs it as nobody else')
    if not os.access(args[0], os.X_OK): sys.exit('no program to try: not run')
    n = int(args[1]) if len(args) > 1 else 64; few = os.environ.get('FILES', ''); away = None
    wrap = '/tmp/lock-in.%d' % os.getpid(); open(wrap, 'w').write(f'#!/usr/bin/env bash\n{f"ulimit -n {few}" if few else ""}\nexec "{args[0]}" "$@"\n'); os.chmod(wrap, 0o755)
    w = talk.World(wrap, f'[lock]\ncommand = ["/bin/sh", "-c", "{sys.executable} {os.path.abspath(__file__)} --locker $XDG_RUNTIME_DIR; true"]\n'); os.unlink(wrap)
    try: first = talk.Client(At(w.dir), 'first'); first.bind('wl_shm'); first.sock.close()
    except Exception as e: w.end(); sys.exit(f'BAD: a first client gets nothing from it: {e!r}')
    pids = []; a, b = os.pipe(); real = os.environ.get('LOCKER')
    if real: open(w.dir + '/config/scoot/config.toml', 'w').write(f'[lock]\ncommand = ["{real}"]\n'); w.ask(type='reload')
    try:
        if int(os.environ.get('HELD', 0)): away = subprocess.Popen([sys.executable, HERE + '/../in-flight.py', os.environ['HELD'], 'cat'], stdin=subprocess.PIPE, stdout=subprocess.PIPE); print(away.stdout.readline().decode().strip())
        for i in range(n):
            pid = os.fork()
            if not pid:
                try: greedy(w.dir, b)
                finally: os._exit(0)
            pids.append(pid)
        # Some may stand at a door that is full, and never get to say so.
        ends = time.time() + 20; ready = 0
        while ready < n and (left := ends - time.time()) > 0:
            if select.select([a], [], [], left)[0]: ready += len(os.read(a, n))
        time.sleep(1); files = len(os.listdir(f'/proc/{w.proc.pid}/fd')); print(f'{n} processes; {files} of {few or "the usual"} descriptors open')
        t = time.time(); w.act('lock'); why = w.lines[-1:]; late = os.environ.get('LATE')
        if late: time.sleep(float(late)); away.stdin.close(); away.wait(); print('let go of what was on its way after', late, 's')
        while time.time() < t + 8 and not is_locked(w) and w.proc.poll() is None: time.sleep(.01)
        time.sleep(.5); locked = is_locked(w); said = open(w.dir + '/locker').read() if os.path.exists(w.dir + '/locker') else 'nothing'
        print('LOCKED' if locked else 'OPEN', f'after {time.time() - t - .5:.2f} s; the locker, cut off and what it heard: {said} {why if not locked else ""}')
        if real and locked:
            time.sleep(1); m = lambda *x: subprocess.run([w.scoot, 'msg', *x], env=dict(os.environ, SCOOT_SOCKET=w.dir + '/s'), capture_output=True)
            m('type', 'right'); m('key', 'Return'); t = time.time()
            while time.time() < t + 8 and is_locked(w): time.sleep(.01)
            said = 'open again with its password' if not is_locked(w) else 'True: its password does not open it'; print(said)
    finally:
        if away: away.kill()
        for p in pids: os.kill(p, 9); os.waitpid(p, 0)
        w.end()
        if w.said.strip(): print('\n'.join('   | ' + l[:160] for l in w.said.strip().splitlines()[-4:]))
    sys.exit(0 if locked and not said.startswith('True') else 1)

if __name__ == '__main__':
    if args[0] == '--locker': locker(args[1])
    else: main()
