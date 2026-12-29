#!/usr/bin/env python3
"""first-shown.py ROUNDS NAME=DIR...: until something new is on the screen, headless at 1280x720, ms by the clock, for the
programs in each DIR, on that DIR's scoot. A client films the output, and its next picture that looks another way is the end of each round:

  launcher  from the start of scootlaunch, with a new home each time
  bar       from the start of scootbar, the same way
  card      from the start of busctl, which tells a scootnotify that waits, on a bus of its own
  panel     a bare layer surface asks for its size with an empty commit; from the commit of its picture, 1.5 ms after
            that one and 60 ms after

All scoots are up at once and take turns, in an order by chance, at moments by chance. Told are median, tenth and nine
tenths, in how many rounds each took less than the first, and p of the sign test. ONLY=launcher,panel plays some,
SAVE=FILE keeps every round. Needs SCOOT_TEST_FONTS, and dbus-daemon and busctl for the card.

Why not by screenshots: two commands of scoot msg for each look take about 2 ms, which is more than the launcher needs
to its picture, and a screenshot is drawn for who asks, so it hides how long the screen waits.
Headless is no screen: there a frame is seen as soon as it is drawn. A real screen shows it at its next refresh."""
import json, math, mmap, os, random, shutil, statistics, subprocess, sys, tempfile, time
if len(sys.argv) < 3 or not sys.argv[1].isdigit(): sys.exit(__doc__)
HERE = os.path.dirname(os.path.abspath(__file__)); N, WHO = int(sys.argv[1]), dict(a.split("=", 1) for a in sys.argv[2:]); ONLY = os.environ.get("ONLY", "launcher,bar,card,panel").split(",")
sys.path.insert(0, HERE + "/.."); import shipped, filmed
APPS = {"launcher": "scootlaunch", "bar": "scootbar", "card": "scootnotify"}
shipped.start({k + "'s " + p: d + "/" + p for k, d in WHO.items() for p in ["scoot"] + [APPS[o] for o in ONLY if o in APPS]})
FONTS = os.environ.get("SCOOT_TEST_FONTS") or sys.exit("SCOOT_TEST_FONTS is not set"); FONT = FONTS + "/dejavu/DejaVuSans.ttf"; GAPS = (1.5, 60)


class One(filmed.One):
    def __init__(self, folder):
        super().__init__(folder + "/scoot"); self.folder, self.homes, self.waits = folder, [], []
        self.socket = next(os.path.join(at, n) for at, _, names in os.walk(self.w.dir) for n in names if n.startswith("wayland-") and "." not in n)
        c = self.p = self.w.client("panel"); self.comp, self.shell, shm = c.bind("wl_compositor"), c.bind("zwlr_layer_shell_v1"), c.bind("wl_shm")
        fd = os.memfd_create("panel"); os.ftruncate(fd, 80000); mmap.mmap(fd, 80000)[:] = b"\x40\x80\xc0\xff" * 20000
        self.picture = shm.create_pool(fd, 80000).create_buffer(0, 200, 100, 800, 0); c.sync()
        if "card" in ONLY: self.notifier()
    def ready(self): self.arm(); time.sleep(random.uniform(.03, .06)); self.c.got.clear()
    def after(self, start, what): return ((self.seems(3) or sys.exit("the %s does not show" % what)) - start) * 1e3
    def home(self):
        home = tempfile.mkdtemp(prefix="blood-first-"); self.homes.append(home)
        with open(home + "/fonts.conf", "w") as f: f.write(f"<fontconfig><dir>{FONTS}</dir><cachedir>{home}/fonts</cachedir></fontconfig>")
        env = {"PATH": os.environ["PATH"], "HOME": home, "XDG_RUNTIME_DIR": os.path.dirname(self.socket), "WAYLAND_DISPLAY": os.path.basename(self.socket), "FONTCONFIG_FILE": home + "/fonts.conf",
               "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + home + "/bus", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + home + "/none", "PULSE_SERVER": "unix:" + home + "/none"}
        for k in ("config", "cache", "state", "data"): env["XDG_%s_HOME" % k.upper()] = home + "/" + k
        return home, env
    def notifier(self):
        home, self.env = self.home()
        with open(HERE + "/../bus.conf") as f, open(home + "/bus.conf", "w") as g: g.write(f.read().replace("unix:tmpdir=/tmp", "unix:path=" + home + "/bus"))
        for argv in (["dbus-daemon", "--nofork", "--config-file", home + "/bus.conf"], [self.folder + "/scootnotify", "daemon", "--font", FONT]):
            self.waits.append(subprocess.Popen(argv, env=self.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)); time.sleep(.5)
            if self.waits[-1].poll() is not None: sys.exit("%s ended" % argv[0])
    def card(self):
        # Gone soon after, so that the next is the only one.
        n = "org.freedesktop.Notifications"; self.ready(); t = time.perf_counter()
        p = subprocess.Popen(["busctl", "--address=" + self.env["DBUS_SESSION_BUS_ADDRESS"], "call", n, "/org/freedesktop/Notifications", n, "Notify", "susssasa{sv}i", "--", "first", "0", "", "Summary", "A line of text", "0", "0", "100"], env=self.env, stdout=subprocess.DEVNULL)
        took = self.after(t, "card"); time.sleep(.6)
        if p.wait(5): sys.exit("busctl failed")
        return took
    def start(self, name, *argv):
        home, env = self.home(); p = None; self.ready()
        try:
            t = time.perf_counter(); p = subprocess.Popen([self.folder + "/" + name, *argv, "--font", FONT], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            took = self.after(t, name); time.sleep(.2)
            if p.poll() is not None: sys.exit("%s ended: %s" % (name, p.stderr.read()))
            return took
        finally:
            if p: p.terminate(); p.wait(5)
            time.sleep(.1); shutil.rmtree(home, ignore_errors=True)
    def bare(self, gap):
        self.ready(); c = self.p; c.got.clear(); s = self.comp.create_surface(); l = self.shell.get_layer_surface(s, None, 3, "first"); l.set_size(200, 100); s.commit(); end = time.time() + 1; serial = None
        while serial is None:
            c.hear(.05); serial = next((v for who, what, v in c.got if who is l and what == "configure"), None)
            if time.time() > end: sys.exit("no size came")
        time.sleep(gap / 1e3); l.ack_configure(serial[0] if isinstance(serial, (list, tuple)) else serial); s.attach(self.picture, 0, 0); s.damage_buffer(0, 0, 200, 100)
        t = time.perf_counter(); s.commit()
        took = self.after(t, "bare one"); time.sleep(.05); l.destroy(); s.destroy(); c.sync(); time.sleep(.03); return took
    def end(self):
        for p in self.waits[::-1]: p.terminate(); p.wait(5)
        self.w.end()
        for h in self.homes: shutil.rmtree(h, ignore_errors=True)


ROWS = {"launcher": ("the launcher", lambda o: o.start("scootlaunch")), "bar": ("the bar", lambda o: o.start("scootbar", "daemon")), "card": ("a card", One.card)}
if not set(ONLY) <= {*ROWS, "panel"}: sys.exit(__doc__)
ROWS = [ROWS[o] for o in ONLY if o in ROWS] + [("a panel, its picture %g ms after its empty commit" % g, lambda o, g=g: o.bare(g)) for g in GAPS if "panel" in ONLY]
up, got = {}, {}
try:
    for name, folder in WHO.items(): up[name] = One(folder)
    first = next(iter(up))
    for i in range(N + 1):
        for name in random.sample(list(up), len(up)):
            for row, play in ROWS:
                took = play(up[name])
                if i: got.setdefault(row, {}).setdefault(name, []).append(took)
    if os.environ.get("SAVE"):
        with open(os.environ["SAVE"], "w") as f: json.dump(got, f)
    for row, by in got.items():
        print(row)
        for name in WHO:
            v = by[name]; x = sorted(v); less = sum(b < a for a, b in zip(by[first], v)); n = sum(b != a for a, b in zip(by[first], v)); p = min(1, 2 * sum(math.comb(n, i) for i in range(min(less, n - less) + 1)) / 2 ** n)
            print("  %-8s %7.2f ms, tenth %7.2f, nine tenths %7.2f" % (name, statistics.median(x), x[N // 10], x[N * 9 // 10]) + ("" if name == first else "; less than %s in %d of %d, p %.2g" % (first, less, N, p)))
finally:
    for o in up.values(): o.end()
