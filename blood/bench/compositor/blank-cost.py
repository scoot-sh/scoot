#!/usr/bin/env python3
"""blank-cost.py ROUNDS NAME=SCOOT...: the processor time of a headless scoot at 1280x720 in ms for each second, and how many
frames the clients in it hear of:

  rest      a panel is open, and nobody says anything
  draws     it draws again whenever it hears of a frame
  asks      it commits nothing new whenever it hears of a frame, and wants to hear of the next
  turns     it draws again one time, and commits nothing new the next
  flood     it commits nothing new RATE times a second (2000), eight at once, each with another margin, so that
            all is placed again

All scoots are up at once and take turns, in an order by chance. Medians, in how many rounds each took less than the first,
and p of the sign test. HOST=SCOOT puts each in a window of a headless scoot of
its own, whose time does not count. SECONDS=1 is how long each lasts, ONLY=rest,asks plays some, SAVE=FILE keeps every round."""
import json, math, mmap, os, random, statistics, struct, sys, time
if len(sys.argv) < 3 or not sys.argv[1].isdigit(): sys.exit(__doc__)
HERE = os.path.dirname(os.path.abspath(__file__)); N, WHO = int(sys.argv[1]), dict(a.split("=", 1) for a in sys.argv[2:])
RATE, LONG = int(os.environ.get("RATE", 2000)), float(os.environ.get("SECONDS", 1))
sys.path.insert(0, HERE + "/.."); import shipped, filmed
shipped.start(WHO); KINDS = [k for k in ("rest", "draws", "asks", "turns", "flood") if k in os.environ.get("ONLY", k).split(",")]


class One(filmed.One):
    def __init__(self, scoot):
        super().__init__(scoot, os.environ.get("HOST")); c = self.p = self.w.client("panel"); shm = c.bind("wl_shm"); self.turn = 0
        self.s = c.bind("wl_compositor").create_surface(); self.l = c.bind("zwlr_layer_shell_v1").get_layer_surface(self.s, None, 3, "blank"); self.l.set_size(200, 100); self.s.commit(); c.sync()
        fd = os.memfd_create("panel"); os.ftruncate(fd, 160000); m = mmap.mmap(fd, 160000); m[:80000] = b"\x40\x80\xc0\xff" * 20000; m[80000:] = b"\xc0\x80\x40\xff" * 20000
        pool = shm.create_pool(fd, 160000); self.pictures = [pool.create_buffer(at, 200, 100, 800, 0) for at in (0, 80000)]
        serial = c.value(self.l.label, "configure"); self.l.ack_configure(serial[0] if isinstance(serial, (list, tuple)) else serial); self.draw(); c.sync(); time.sleep(.2)
    def draw(self): self.turn ^= 1; self.s.attach(self.pictures[self.turn], 0, 0); self.s.damage_buffer(0, 0, 200, 100); self.s.commit()
    def play(self, kind):
        c = self.p; c.sync(); time.sleep(.1); c.got.clear(); heard = sent = 0; call = None
        work, start = self.spent(), time.perf_counter(); now = 0
        while now < LONG:
            if kind == "rest": time.sleep(LONG)
            elif kind == "flood":
                c.sock.sendall(b"".join(struct.pack("=IIiiiiII", self.l.id, 24 << 16 | 3, 1 + (sent + i) % 50, 0, 0, 0, self.s.id, 8 << 16 | 6) for i in range(8))); sent += 8
                time.sleep(max(0, start + sent / RATE - time.perf_counter())); c.hear(0); c.got.clear()
            else:
                if call is None: call = self.s.frame(); self.draw() if kind == "draws" or kind == "turns" and heard & 1 else self.s.commit()
                c.hear(.02)
                if any(who is call and what == "done" for who, what, _ in c.got): heard += 1; call = None
                c.got.clear()
            now = time.perf_counter() - start
        time.sleep(.02); return (self.spent() - work) / 1e6 / now, heard / now if kind != "flood" else sent / now


up, got = {}, {k: {n: [] for n in WHO} for k in KINDS}
try:
    for name, scoot in WHO.items(): up[name] = One(scoot)
    first = next(iter(up))
    for i in range(N + 1):
        for kind in KINDS:
            for name in random.sample(list(up), len(up)):
                r = up[name].play(kind)
                if i: got[kind][name].append(r)
    if os.environ.get("SAVE"):
        with open(os.environ["SAVE"], "w") as f: json.dump(got, f)
    for kind, by in got.items():
        print(kind)
        for name in WHO:
            v = by[name]; less = sum(b[0] < a[0] for a, b in zip(by[first], v)); n = sum(b[0] != a[0] for a, b in zip(by[first], v)); p = min(1, 2 * sum(math.comb(n, i) for i in range(min(less, n - less) + 1)) / 2 ** n)
            print("  %-8s %8.3f ms a second, %6.1f %s" % (name, statistics.median(x[0] for x in v), statistics.median(x[1] for x in v), "commits" if kind == "flood" else "frames heard of") + ("" if name == first else "; less than %s in %d of %d, p %.2g" % (first, less, N, p)))
finally:
    for o in up.values(): o.end()
