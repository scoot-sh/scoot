#!/usr/bin/env python3
"""crowd-cost.py SCOOT [HELD...]: what a turn costs a headless scoot beside HELD (5 50 1000)
connections that say nothing: its processor time and the wait of one client that asks again and
again, then the same of a session in which a window draws at every frame. ROUNDS=n: how many asks."""
import importlib.util, os, resource, socket, struct, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); args = sys.argv[1:]; sys.argv = ['x', args[0]]
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
n = int(os.environ.get('ROUNDS', 20000)); resource.setrlimit(resource.RLIMIT_NOFILE, (4096, resource.getrlimit(resource.RLIMIT_NOFILE)[1]))

def spent(w): return sum(int(open(f'/proc/{w.proc.pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{w.proc.pid}/task'))

def asks(w):
    """wl_display.sync, the id used again once it is free; a python that does no more than that."""
    s = socket.socket(socket.AF_UNIX); s.connect(w.dir + '/wayland-1'); ask = struct.pack('=III', 1, 12 << 16, 2); waits = []; c = spent(w)
    for _ in range(n):
        t = time.perf_counter_ns(); s.sendall(ask); have = 0
        # done and delete_id, of 12 bytes each.
        while have < 24:
            got = len(s.recv(4096)); have += got
            if not got: sys.exit('cut off')
        waits.append(time.perf_counter_ns() - t)
    c = spent(w) - c; waits.sort(); s.close()
    return c / n / 1000, waits[n // 2] / 1000, waits[n * 99 // 100] / 1000

def draws(w, c, s, secs=4):
    """Every frame another picture; milliseconds of a second, and frames."""
    a, b = c.buffer(300, 200, 0xff000000), c.buffer(300, 200, 0xffffffff); frames = 0; cost = spent(w); end = time.time() + secs
    while time.time() < end:
        cb = s.frame(); s.attach(a, 0, 0); s.damage_buffer(0, 0, 300, 200); s.commit(); a, b = b, a; frames += 1
        while cb.id in c.things and c.things[cb.id] is cb and not c.gone: c.hear(1)
        c.log.clear(); c.got.clear()
    return (spent(w) - cost) / secs / 1e6, frames / secs

for held in map(int, args[1:] or ['5', '50', '1000']):
    w = talk.World(args[0]); c = w.client('w'); s = c.window(); all = []
    for _ in range(held):
        x = socket.socket(socket.AF_UNIX); x.connect(w.dir + '/wayland-1'); x.sendall(struct.pack('=III', 1, 12 << 16 | 1, 2)); all.append(x); x.recv(8)
    w.still(); idle = spent(w); time.sleep(1); idle = spent(w) - idle
    cost, half, late = asks(w); busy, frames = draws(w, c, s)
    print(f'{held:5} held: {cost:6.2f} us of work for an answer, which takes {half:6.1f} us, 99% {late:6.1f}; a window drawing {frames:.0f} times a second {busy:6.2f} ms/s; idle {idle / 1e6:.2f} ms/s', flush=True)
    for x in all: x.close()
    w.end()
