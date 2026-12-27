#!/usr/bin/env python3
"""order-cost.py RUST_DIR OLD_DIR NEW_DIR [ROUNDS [SCENE...]]: what another order of the
functions (order.py) gives and costs: two builds of the same code, in turns.

A scene is a program of speed.py and plays what it plays there: processor time and page
faults of the start, memory at rest, after use and at its most, and faults of it all.
"NAME, dressed" is the same on a desktop that wears a look (WEAR, else linen), and "NAME,
first" the time by the clock until the first picture is sent to the compositor; that of
scoot is its first answer to a program, that of scootnotify when the bus knows its name; "scootbg, fades" has transitions. The login screen is in lock/greet-cost.sh. FONT, LOOKS and
SAVE as in speed.py. Name the rounds before you look. An order is kept where no row says
LOSS, by the sign test of speed.py; of twenty rows that are level one says so by chance: play
those again with twice the rounds, and take what that says. Run it under "unshare -rm", or
the lock hides what is its own."""
import json, os, resource, select, shutil, socket, statistics, struct, sys, tempfile, threading, time
if len(sys.argv) < 4: sys.exit(__doc__)
RUST, OLD, NEW = map(os.path.realpath, sys.argv[1:4]); ROUNDS = int(sys.argv[4]) if len(sys.argv) > 4 else 10; WANT = sys.argv[5:]
file = os.path.dirname(os.path.realpath(__file__)) + "/../speed/speed.py"; speed = {"__file__": file, "__name__": "speed"}
sys.path.insert(0, os.path.dirname(file) + "/.."); import shipped; shipped.start({"rust": RUST, "old": OLD, "new": NEW})
# The rounds are of three folders, and speed.py knows of two. After start(), which may begin this script anew.
keep = os.environ.pop("SAVE", None); sys.argv = [file, RUST, NEW, "1"]; exec(compile(open(file).read().partition("ALL = collections")[0], file, "exec"), speed)
if keep: os.environ["SAVE"] = keep
import importlib.util; _s = importlib.util.spec_from_file_location("stuck", os.path.dirname(file) + "/../hostile/stuck-disk.py"); _m = importlib.util.module_from_spec(_s); _s.loader.exec_module(_m); CONN = _m.Conn
speed["OTHER"].clear(); speed["DIRS"].update(old=OLD, new=NEW); speed["PICTURES"] = top = tempfile.mkdtemp(prefix="blood-order-cost-")
# STAND_IN: the shipped lockers with a stand-in for libpam (../shipped.py). Else they are of order.sh, with a checker that asks no PAM.
if not os.environ.get("STAND_IN"): speed["guard"] = shipped.made_up
DRESSED = False

def faults(pid):
    n = 0
    for p in [pid] + speed["children"](pid): n += sum(int(x) for x in open("/proc/%d/stat" % p).read().rsplit(")", 1)[1].split()[7:11])
    return n
class Watch(speed["Watch"]):
    def __init__(self, w, p, settle, right=None): super().__init__(w, p, settle, right); self.got["page faults of the start"] = faults(p.pid)
    def end(self): got = super().end(); got["page faults in the end"] = faults(self.p.pid); return got
class World(speed["World"]):
    def __init__(self, *a, **k):
        super().__init__(*a, **k)
        if DRESSED:
            self.env["SCOOT_LOOKS_DIR"] = speed["LOOKS"]; path, self.env["PATH"] = self.env["PATH"], os.path.dirname(shutil.which("sh"))
            # A headless scoot keeps its look apart from the person's.
            self.env["SCOOT_LOOK_STATE"] = self.dir + "/scoot-look-" + self.env["WAYLAND_DISPLAY"]; self.run(RUST + "/scoot", "look", "apply", os.environ.get("WEAR", "linen"), "--no-toolkit"); self.env["PATH"] = path
speed["Watch"], speed["World"] = Watch, World

class Tap:
    """Stands between a program and the compositor, and sees when its first picture is sent."""
    def __init__(self, w):
        self.at = None; self.held = set(); self.rest = b""; self.real = w.dir + "/" + w.env["WAYLAND_DISPLAY"]
        self.door = socket.socket(socket.AF_UNIX); self.door.bind(w.dir + "/wayland-tap"); self.door.listen(9); w.env["WAYLAND_DISPLAY"] = "wayland-tap"
        threading.Thread(target=self.serve, daemon=True).start()
    def serve(self):
        while True:
            try: a, _ = self.door.accept()
            except OSError: return
            threading.Thread(target=self.pass_on, args=(a,), daemon=True).start()
    def pass_on(self, a):
        b = socket.socket(socket.AF_UNIX); b.connect(self.real)
        try:
            while True:
                for s in select.select([a, b], [], [])[0]:
                    data, fds, _, _ = socket.recv_fds(s, 65536, 32)
                    if not data: return
                    if s is a and self.at is None: self.read(data)
                    to = b if s is a else a; sent = socket.send_fds(to, [data], fds) if fds else 0
                    if sent < len(data): to.sendall(data[sent:])
                    for f in fds: os.close(f)
        except OSError: pass
        finally: a.close(); b.close()
    def read(self, data):
        data = self.rest + data
        while len(data) >= 8:
            who, what = struct.unpack_from("=II", data); size, call = what >> 16, what & 0xffff
            if size < 8 or len(data) < size: break
            # wl_surface.attach with a buffer, then its commit.
            if (call, size) == (1, 20) and struct.unpack_from("=I", data, 8)[0]: self.held.add(who)
            if (call, size) == (6, 8) and who in self.held: self.at = time.monotonic(); return
            data = data[size:]
        self.rest = data

SHOWS = {"scootbar": ["daemon", "--font", speed["FONT"]], "scootbg": ["daemon"], "scootlaunch": ["--font", speed["FONT"]], "scootlock": ["--font", speed["FONT"]]}
def named(who):
    """Until the bus knows the notifier's name, asked over one connection that is open before."""
    w = World(bus=True)
    try:
        c = CONN(w.dir + "/bus"); d = "org.freedesktop.DBus"; me = speed["program"](who, "scootnotify"); time.sleep(.1)
        begun = time.monotonic(); p = w.start([me, "daemon", "--font", speed["FONT"]])
        while not c.call(d, "/org/freedesktop/DBus", d, "NameHasOwner", "s", ("org.freedesktop.Notifications",))[0]:
            if time.monotonic() > begun + 9 or p.poll() is not None: sys.exit("no name: " + open(w.dir + "/log").read()[-600:])
        return {"the bus knows it, ms by the clock": (time.monotonic() - begun) * 1000}
    finally: w.close()
def first(who, name):
    if name == "scootnotify": return named(who)
    w = World()
    try:
        me = speed["program"](who, name)
        if name == "scoot":
            d = w.dir + "/own"; os.mkdir(d, 0o700); w.env.update(XDG_RUNTIME_DIR=d, SCOOT_SOCKET=d + "/ipc.sock"); begun = time.monotonic()
            p = w.start([me, "--headless", "--width", "1920", "--height", "1080", "--socket", d + "/ipc.sock"])
            while p.poll() is None and time.monotonic() < begun + 9:
                s = socket.socket(socket.AF_UNIX); there = [x for x in os.listdir(d) if x.startswith("wayland-") and not x.endswith(".lock")]
                if there and not s.connect_ex(d + "/" + there[0]): break
                s.close(); time.sleep(.0002)
            else: sys.exit("no scoot: %s %s" % (os.listdir(d), open(w.dir + "/log").read()[-600:]))
            # get_registry and sync: it has answered when the callback is done.
            s.sendall(struct.pack("=III", 1, 12 << 16 | 1, 2) + struct.pack("=III", 1, 12 << 16, 3)); s.settimeout(9); said = b""
            while struct.pack("=II", 3, 12 << 16) not in said: said += s.recv(65536)
            return {"the first answer, ms by the clock": (time.monotonic() - begun) * 1000}
        # What it shows at its start is what it was told in an earlier life.
        if name == "scootbg": p = w.start([me, "daemon"]); time.sleep(.4); w.run(me, "set", "#224466"); p.terminate(); p.wait(5); w.kids.remove(p)
        safe = speed["guard"](me) if name == "scootlock" else None
        tap = Tap(w); begun = time.monotonic(); p = w.start([me, *SHOWS[name]], **shipped.with_(safe))
        while tap.at is None:
            if time.monotonic() > begun + 9 or p.poll() is not None: sys.exit("%s showed nothing: %s" % (name, open(w.dir + "/log").read()[-600:]))
            time.sleep(.001)
        if safe: time.sleep(1); shipped.mapped(p.pid, safe, me)
        tap.door.close(); return {"the first picture, ms by the clock": (tap.at - begun) * 1000}
    finally: w.close()
def control(who):
    """The short-lived one: what a script asks a hundred times."""
    w = World(); me = speed["program"](who, "scootctl"); got = {}
    try:
        for what, words in ("a question", ["msg", "windows"]), ("the look it wears", ["look", "current"]):
            if words[0] == "look" and not DRESSED: continue
            a = resource.getrusage(resource.RUSAGE_CHILDREN); t = time.monotonic()
            for i in range(50): w.run(me, *words)
            t = time.monotonic() - t; b = resource.getrusage(resource.RUSAGE_CHILDREN)
            got[what + ", us of processor"] = (b.ru_utime + b.ru_stime - a.ru_utime - a.ru_stime) * 2e4; got[what + ", ms by the clock"] = t * 20; got[what + ", page faults"] = (b.ru_minflt - a.ru_minflt) / 50
        return got
    finally: w.close()
def fades(who):
    """Pictures that come by a transition, one of them for a workspace of its own."""
    w = World(); me = speed["program"](who, "scootbg")
    try:
        s = Watch(w, w.start([me, "daemon", "--no-restore"]), 1); s.rest()
        for i, how in enumerate(("fade", "wipe", "grow", "bloom", "dawn", "curtain")): w.run(me, "set", top + "/%d.png" % (i % 2 + 1), "--mode", ("fill", "fit")[i % 2], "--transition", how, "--duration-ms", "300", *(["--workspace", "2"] if i == 4 else []))
        w.msg("action", "focus-workspace", "down"); time.sleep(.6); s.mark("a transition, ms", 6, 1000); return s.end()
    finally: w.close()
PLAYS = {"scoot": "scoot", "scootbar": "bar", "scootbg": "background", "scootlaunch": "launcher", "gallery": "gallery", "scootlock": "lock", "scootnotify": "notify", "portal": "portal"}
def play(who, scene):
    global DRESSED
    name, _, how = scene.partition(", "); DRESSED = how == "dressed"
    if how == "first": return first(who, name)
    if how == "fades": return fades(who)
    return control(who) if name == "scootctl" else speed[PLAYS[name]](who)
try:
    speed["png"](top + "/1.png", 7); speed["png"](top + "/2.png", 5); save = os.environ.get("SAVE"); seen = {}
    if save and os.path.exists(save): seen = {tuple(k): v for k, v in json.load(open(save))}
    for r in range(ROUNDS):
        for scene in WANT:
            for who in ("old", "new") if r % 2 == 0 else ("new", "old"):
                for what, v in play(who, scene).items(): seen.setdefault((scene, what), {}).setdefault(who, []).append(v)
            if save: json.dump([[k, v] for k, v in seen.items()], open(save, "w"))
    # The sign test is speed.py's: old in Rust's place, new in Blood's.
    source = open(file).read(); at = source.index("    def verdict("); test = {**speed}; exec("import math\nif 1:\n" + source[at:source.index("    print(\"load", at)], test); last = ""
    print("load %.1f %.1f %.1f; %d rounds; medians; in how many the new one used less" % (*os.getloadavg(), max((len(v["old"]) for v in seen.values()), default=0)))
    for (scene, what), v in seen.items():
        if scene != last: print(scene); last = scene
        a, b = statistics.median(v["old"]), statistics.median(v["new"])
        print("  %-36s old %9.1f  new %9.1f  %+6.1f%%  %s" % (what, a, b, 100 * (b - a) / a if a else 0, test["verdict"](v["old"], v["new"])))
finally: shutil.rmtree(top, ignore_errors=True)
