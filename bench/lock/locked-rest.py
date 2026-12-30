#!/usr/bin/env python3
"""locked-rest.py ROUNDS NAME=SCOOT NAME=SCOOT...: what a locked session costs scoot while nothing
happens. A client locks it and draws once for each screen; a second later, for SECONDS (5): how
often scoot woke, its processor time and, on a card, its flips. The same is told of the first
second from the lock on. In turns, medians; it stops with 1 if one of them wakes or flips more at
rest than the first does.

Headless, or with CARD=1 under --tty on the pretended machine of card/standin: that needs
STANDIN_SO (card/standin/make.sh builds it) and MSG, a scoot whose "msg" asks.
  OUTPUTS=2   screens (1)"""
import importlib.util, os, statistics, sys, time
if len(sys.argv) < 3: sys.exit(__doc__)
HERE = os.path.dirname(os.path.realpath(__file__)); sys.path.insert(0, HERE + "/..")
ROUNDS, WHO = int(sys.argv[1]), dict(a.split("=", 1) for a in sys.argv[2:]); CARD, OUTPUTS, SECONDS = bool(os.environ.get("CARD")), int(os.environ.get("OUTPUTS", 1)), float(os.environ.get("SECONDS", 5))
import shipped; shipped.start(WHO)
sys.argv = ["x", next(iter(WHO.values()))]


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, HERE + "/" + path); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m


def used(pid):
    """How often its threads went to sleep or were put aside, and its processor time in us."""
    woke = time_ = 0
    for t in os.listdir("/proc/%d/task" % pid):
        woke += sum(int(l.split()[1]) for l in open("/proc/%d/task/%s/status" % (pid, t)) if "ctxt_switches" in l)
        time_ += int(open("/proc/%d/task/%s/schedstat" % (pid, t)).read().split()[0])
    return woke, time_ / 1000


def session(scoot):
    if CARD:
        seat = module("seat", "../card/seat.py"); room = seat.Room(scoot, connectors=[seat.dp(), seat.hdmi()][:OUTPUTS])
        return seat.Talk(room), room.pid(), lambda: sum(room.machine.flips.values()), lambda: room.said("locked"), room.clear
    talk = module("talk", "../compositor/compositor-talk.py"); w = talk.World(scoot, flags=("--outputs", str(OUTPUTS)))
    return w, w.proc.pid, lambda: 0, lambda: w.ask(type="locked"), w.end


def one(scoot):
    w, pid, flips, locked_now, end = session(scoot)
    try:
        c = w.client("locker"); compositor, manager = c.bind("wl_compositor"), c.bind("ext_session_lock_manager_v1"); outs = [c.registry.bind(n, "wl_output", 4) for n in c.outputs]; c.sync(); time.sleep(1)
        at = lambda: (*used(pid), flips()); before = at(); l = manager.lock(); panes = []
        for o in outs: s = compositor.create_surface(); panes.append((s, l.get_lock_surface(s, o)))
        c.sync()
        for s, p in panes:
            serial, wide, high = c.last[p.label, "configure"]; p.ack_configure(serial); s.attach(c.buffer(wide, high, 0xff2040a0), 0, 0); s.frame(); s.commit()
        stop = time.time() + 5
        while (l.iface, "locked") not in c.last or sum(name == "done" and t.iface == "wl_callback" for t, name, _ in c.got) < len(outs):
            if time.time() > stop or c.gone: sys.exit("it is never locked and shown: " + " ".join(c.log[-9:]))
            c.hear(.05)
        time.sleep(1); locked = at(); time.sleep(SECONDS); rest = at()
        if not (locked_now() or {}).get("locked"): sys.exit("it is not locked at the end")
        return [b - a for a, b in zip(before, locked)] + [b - a for a, b in zip(locked, rest)]
    finally: end()


rows = []
for r in range(ROUNDS):
    turn = list(WHO)[r % len(WHO):] + list(WHO)[:r % len(WHO)]; rows.append({n: one(WHO[n]) for n in turn})
first = next(iter(WHO)); bad = False
for n in WHO:
    m = [statistics.median(r[n][i] for r in rows) for i in range(6)]
    print("%-8s the lock and a second: woke %d, %d us, %d flips; %g s at rest: woke %d (%s), %d us, %d flips" % (n, m[0], m[1], m[2], SECONDS, m[3], " ".join(str(r[n][3]) for r in rows), m[4], m[5]))
    bad = bad or any(m[i] > statistics.median(r[first][i] for r in rows) for i in (3, 5))
sys.exit(bad)
