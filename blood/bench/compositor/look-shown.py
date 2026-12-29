#!/usr/bin/env python3
"""look-shown.py ROUNDS NAME=SCOOT...: a reload with another look, headless at 1280x720, in us by the clock: until the
answer, and until a client that films the output has the picture with the new look. And the processor time that scoot
takes for all of it, which is another thing: who draws at once and who sleeps a tick first may work the same.

A film that waits for something new is asked for before each reload, and the first point of its picture has to have the
new color. All scoots are up at once and asked in turns, in an order by chance, at moments by chance. Told are median,
tenth and nine tenths, and in how many rounds each took less than the first. SAVE=FILE keeps every round.

Headless is no screen: there a frame is seen as soon as it is drawn. A real screen shows it at its next refresh."""
import importlib.util, json, mmap, os, random, statistics, sys, time
if len(sys.argv) < 3 or not sys.argv[1].isdigit(): sys.exit(__doc__)
HERE = os.path.dirname(os.path.abspath(__file__)); N, WHO = int(sys.argv[1]), dict(a.split("=", 1) for a in sys.argv[2:]); sys.argv = ["x", "x"]
sys.path.insert(0, HERE + "/.."); import shipped; shipped.start(WHO)
spec = importlib.util.spec_from_file_location("talk", HERE + "/compositor-talk.py"); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
WHAT = ("until the answer", "until the picture is there", "processor time for all of it")


def put(path, text):
    with open(path + ".new", "w") as f: f.write(text)
    os.rename(path + ".new", path)


class One:
    def __init__(self, program):
        self.w = w = talk.World(program, '[appearance]\nbackground_color = "#102030"\n', size=(1280, 720)); self.c = c = w.client("films"); out = c.bind("wl_output")
        shm = c.bind("wl_shm"); source = c.bind("ext_output_image_capture_source_manager_v1").create_source(out)
        self.session = c.bind("ext_image_copy_capture_manager_v1").create_session(source, 0); c.sync()
        self.size = (W, H) = c.last["ext_image_copy_capture_session_v1", "buffer_size"]; form = c.last["ext_image_copy_capture_session_v1", "shm_format"][0]
        fd = os.memfd_create("film"); os.ftruncate(fd, W * H * 4); self.buffer = shm.create_pool(fd, W * H * 4).create_buffer(0, W, H, W * 4, form); self.seen = mmap.mmap(fd, W * H * 4); self.frame = None
    def film(self):
        if self.frame: self.frame.destroy()
        self.frame = f = self.session.create_frame(); f.attach_buffer(self.buffer); f.damage_buffer(0, 0, *self.size); f.capture()
    def came(self, within):
        end = time.time() + within
        while time.time() < end:
            for who, what, value in self.c.got:
                if who is self.frame and what == "failed": sys.exit("no picture: %s" % value)
                if who is self.frame and what == "ready": return True
            self.c.got.clear(); self.c.hear(within / 3)
        return False
    def arm(self):
        # What was drawn since the last picture comes at once; the one that is asked for after it waits for something new.
        for _ in range(20):
            self.film(); self.c.got.clear()
            if not self.came(.06): return
        sys.exit("it draws all the time")
    def spent(self): p = "/proc/%d/task" % self.w.proc.pid; return sum(int(open("%s/%s/schedstat" % (p, t)).read().split()[0]) for t in os.listdir(p))
    def look(self, i):
        green = 0x20 + (i + 1) % 2 * 0x40; put(self.w.dir + "/config/scoot/config.toml", '[appearance]\nbackground_color = "#10%02x30"\n' % green); self.arm(); time.sleep(random.uniform(.03, .06))
        self.c.got.clear(); work, t = self.spent(), time.perf_counter_ns(); self.w.ipc.sendall(b'{"type":"reload"}\n'); said = b""
        while not said.endswith(b"\n"): said += self.w.ipc.recv(65536)
        answer = time.perf_counter_ns()
        if not self.came(2): sys.exit("no picture came")
        shown = time.perf_counter_ns()
        if b"background_color" not in said: sys.exit(said)
        if self.seen[1] != green: sys.exit("not the new look: %r" % self.seen[:4])
        # A frame that comes after the one that was filmed is work for this look too.
        time.sleep(.04); return (answer - t) / 1e3, (shown - t) / 1e3, (self.spent() - work) / 1e3


up = {}
try:
    for name, program in WHO.items(): up[name] = One(program)
    first = next(iter(up)); got = {k: [] for k in up}
    for i in range(N + 1):
        for k in random.sample(list(up), len(up)):
            r = up[k].look(i)
            if i: got[k].append(r)
    if os.environ.get("SAVE"): json.dump({w: {k: [r[j] for r in v] for k, v in got.items()} for j, w in enumerate(WHAT)}, open(os.environ["SAVE"], "w"))
    for j, what in enumerate(WHAT):
        print(what)
        for k, v in got.items():
            x = sorted(r[j] for r in v)
            print("  %-8s %9.1f us, tenth %9.1f, nine tenths %9.1f" % (k, statistics.median(x), x[N // 10], x[N * 9 // 10]) + ("" if k == first else "; less than %s in %d of %d" % (first, sum(b[j] < a[j] for a, b in zip(got[first], v)), N)))
finally:
    for o in up.values(): o.w.end()
