#!/usr/bin/env python3
"""What a window costs a compositor that draws all of itself 300 times, from
dma-bufs and from shared memory: processor milliseconds a frame, and memory.
    compositor-dmabuf-cost.py RUST_SCOOT BLOOD_SCOOT [ROUNDS]
FLAGS are flags for both, such as "--renderer gpu"; run that under no-card.sh."""
import importlib.util, os, statistics, struct, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', os.path.join(HERE, 'compositor-talk.py')); talk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(talk)
import compositor_dmabuf_scenes as d


def spent(pid): return sum(int(open(f'/proc/{pid}/task/{t}/schedstat').read().split()[0]) for t in os.listdir(f'/proc/{pid}/task')) / 1e6


def pss(pid): return next(int(l.split()[1]) for l in open(f'/proc/{pid}/smaps_rollup') if l.startswith('Pss:'))


def one(scoot, kind, frames=300):
    w = talk.World(scoot, d.QUIET, os.environ.get('FLAGS', '').split()); w.scoot = sys.argv[1]
    before = pss(w.proc.pid)
    c = d._client(w); data = d.picture(622, 776, 2488)
    if kind == 'dma-buf': bs = [d._params(c, (d.dmabuf(data)[0], 0, 2488)).create_immed(622, 776, d.XR, 0) for _ in range(3)]
    else:
        c.shm = c.bind('wl_shm'); bs = []
        for _ in range(3):
            fd = os.memfd_create('x'); os.write(fd, data); bs.append(c.shm.create_pool(fd, len(data)).create_buffer(0, 622, 776, 2488, 1))
    s = d._window(c, 622, 776); d._show(s, bs[0]); w.fresh(); at = spent(w.proc.pid)
    for i in range(frames):
        call = s.frame(); s.attach(bs[i % 3], 0, 0); s.damage_buffer(0, 0, 622, 776); s.commit(); end = time.time() + 1
        while not any(t is call for t, _, _ in c.got) and time.time() < end: c.hear(0.1)
        c.got.clear()
    ms = (spent(w.proc.pid) - at) / frames; end = pss(w.proc.pid)
    assert not c.gone and w.end()[-1] == 'the compositor is up'
    return ms, before, end


print('load', open('/proc/loadavg').read().split()[0])
for kind in ('dma-buf', 'shared memory'):
    got = {n: [] for n in ('rust', 'blood')}
    for _ in range(int(sys.argv[3]) if len(sys.argv) > 3 else 3):
        for n, scoot in zip(got, sys.argv[1:3]): got[n].append(one(scoot, kind))
    for n, all in got.items(): print(f'{kind}, {n}: {statistics.median(x[0] for x in all):.3f} ms a frame, PSS {statistics.median(x[1] for x in all) / 1024:.1f} MB at first, {statistics.median(x[2] for x in all) / 1024:.1f} MB at the end')
