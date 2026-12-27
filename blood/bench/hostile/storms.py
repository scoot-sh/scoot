"""A compositor of its own for each case, and clients that send without end."""
import importlib.util, os, select, signal, sys, time
import limits
from limits import Slow

HERE = os.path.dirname(os.path.abspath(__file__))


def load(scoot):
    """compositor-talk.py, which speaks Wayland; its name is not one to import."""
    sys.argv = ['compositor-talk.py', scoot]
    spec = importlib.util.spec_from_file_location('talk', HERE + '/../compositor/compositor-talk.py')
    talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
    return talk


class Buf:
    def __init__(self): self.d = b''
    def sendmsg(self, data, anc=()): self.d += b''.join(data)


def batch(c, f):
    """The bytes of the requests that f() makes, not sent."""
    real, c.sock = c.sock, Buf()
    try: f(); return c.sock.d
    finally: c.sock = real


def pour(c, data):
    """Sends all of it, reading meanwhile. False when we were cut off."""
    c.sock.setblocking(False); at = 0; end = time.time() + 60
    while at < len(data) and time.time() < end:
        r, w, _ = select.select([c.sock], [c.sock], [], 1)
        if r and not c.hear() and c.gone: break
        if w:
            try: at += c.sock.send(data[at:at + 65536])
            except BlockingIOError: pass
            except OSError: break
    c.sock.settimeout(5)
    return not c.gone and at >= len(data)


def apart(play):
    """play() in a process of its own; its id."""
    parent = os.getpid(); pid = os.fork()
    if pid: return pid
    try:
        limits.hold()
        if os.getppid() == parent: play()
    except BaseException: pass
    finally: os._exit(0)


def storm(c, blob, seconds):
    """The same bytes again and again, by a process of its own."""
    def play():
        s = c.sock; s.setblocking(False); end = time.time() + seconds; at = 0
        while time.time() < end:
            r, w, _ = select.select([s], [s], [], .5)
            if r and not s.recv(1 << 20): return
            if w:
                try: at += s.send(blob[at:at + (1 << 18)])
                except BlockingIOError: pass
            if at >= len(blob): at = 0
    return apart(play)


def reap(pid): os.waitpid(pid, 0)


def refused(c):
    e = c.last.get(('wl_display', 'error'))
    return f'refused: {e[2]}' if e else 'cut off' if c.gone else 'taken'


def waited(w, o, seconds):
    """How long somebody else, `o`, waits for each answer, the shortest first; nothing if it gets none."""
    start = time.time(); all = []
    while time.time() < start + seconds:
        t = time.time(); cb = o.display.sync(); o.syncs = {cb.label}
        while cb.label in o.syncs and not o.gone and time.time() < t + 30: o.hear(.5)
        all.append((time.time() - t) * 1000)
        if w.proc.poll() is not None: return []
        if o.gone: w.faults.append('somebody else was cut off'); return []
        if all[-1] > 29_000: break
        time.sleep(.005)
    return sorted(all)


def waits(w, o, seconds, median=50, worst=500):
    """What is over the limits (ms) is a fault."""
    all = waited(w, o, seconds)
    if not all: return
    mid = all[len(all) // 2]
    if mid > median: w.faults.append(Slow(f'others wait {mid:.1f} ms in the median, over {median}'))
    if all[-1] > worst: w.faults.append(Slow(f'others wait up to {all[-1]:.0f} ms, over {worst}'))
    w.notes.append(f'others wait {mid:.1f} ms, {all[-1]:.0f} at worst')


def pile(c, s, n, make):
    """n subsurfaces of s, each made by make(surface, i)."""
    c.subs = getattr(c, 'subs', None) or c.bind('wl_subcompositor'); out = []
    def f():
        for i in range(n):
            x = c.compositor.create_surface(); c.subs.get_subsurface(x, s).set_desync(); make(x, i); x.commit(); out.append(x)
    pour(c, batch(c, f))
    return out


def play(talk, scoot, f, mb=300):
    """f(world) against a compositor of its own: it must live, end when asked, and stay small."""
    w = talk.World(scoot, getattr(f, 'config', ''), [], {}); w.faults, w.notes = [], []
    try:
        try: f(w)
        except limits.NotRun: raise
        except Exception as e:
            # What the clients heard last tells a refusal from a machine that stood still.
            if w.proc.poll() is None: w.faults.append(f'the case itself broke: {type(e).__name__}: {e}; ' + '; '.join(f'{c.name} {refused(c)}, heard {c.log[-3:]}' for c in w.clients))
        time.sleep(.1)
        if w.proc.poll() is None:
            most = int(next(l for l in open(f'/proc/{w.proc.pid}/status') if 'VmHWM' in l).split()[1]) >> 10
            w.notes.append(f'{most} MB')
            if most > mb: w.faults.append(f'the compositor used {most} MB, over {mb}')
    finally:
        gone = w.proc.poll(); w.end()
        for x in (w.file, w.ipc, *(c.sock for c in w.clients)): x.close()
    if gone is not None: w.faults.insert(0, f'THE COMPOSITOR IS GONE, exit {gone}: ' + limits.trap(w.said))
    elif w.proc.returncode not in (0, -signal.SIGTERM): w.faults.append(f'it did not end well when asked: {w.proc.returncode}')
    return w.faults, '; '.join(w.notes)


def run(cases, scoot):
    talk = load(scoot); inside = limits.held(scoot)
    for name, f in cases.items(): limits.case(name, lambda: play(talk, inside, f, getattr(f, 'mb', 300)))
    limits.finish()


def cases(names):
    """The functions of a file that take a world and nothing else."""
    return {n: f for n, f in names.items() if getattr(f, '__code__', None) and f.__code__.co_varnames[:f.__code__.co_argcount] == ('w',) and (f.__module__, f.__name__) == (names['__name__'], n)}
