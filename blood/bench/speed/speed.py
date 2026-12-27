#!/usr/bin/env python3
"""speed.py RUST_DIR BLOOD_DIR [ROUNDS [PROGRAM...]]: every program of scoot in Blood
against the one in Rust, in turns: medians, with the least and the most.

Time is the processor time the kernel counts for the process, its ended threads and
helpers too: a busy machine moves that less than a clock. "start" is all of it until
the program rests. Memory is what it has with no second copy of it running (as
memory.sh). Each program runs in a headless scoot and on a bus of its own; the
login screen is in greet-cost.sh. BLOOD_DIR's lock-check is bench/probes/lock-check, the
locker with a pretended PAM. FONT, LOOKS (the folder of shipped looks); SAVE, a file that
keeps the rounds, so that several short runs make one table. STARTS=1 measures only
the start, which varies most and needs 40 rounds; OLD=1 has the launcher's programs installed for a while; COLD=1 has the program and the font
read from the disk again. A row is won or lost when a sign test on the pairs says so
(p < 0.05), else the two are not to be told apart. The clock of a machine
that has no room lies, also about processor time: run it when nothing else does."""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import atexit, collections, glob, json, math, os, resource, shutil, socket, statistics, stopped, struct, subprocess, sys, tempfile, time, zlib, shipped
if len(sys.argv) < 3: sys.exit(__doc__)
DIRS = {"rust": os.path.realpath(sys.argv[1]), "blood": os.path.realpath(sys.argv[2])}
ROUNDS = int(sys.argv[3]) if len(sys.argv) > 3 else 9
FONT = os.environ.get("FONT") or subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"], capture_output=True, text=True).stdout
LOOKS = os.path.realpath(os.environ.get("LOOKS", os.path.dirname(os.path.realpath(__file__)) + "/../../../looks"))
OTHER = {"blood": {"scootgreet": "scoot-greet", "scoot-globalshortcuts-portal": "scoot-portal", "scootlock": "lock-check"}}
shipped.start(DIRS)
# STAND_IN: the shipped lockers with a stand-in for libpam (../shipped.py). Else each has a pretended checker.
if os.environ.get("STAND_IN"): del OTHER["blood"]["scootlock"]
else: OTHER["rust"] = {"scootlock": "lock-probe"}
guard = shipped.guard
STARTS, COLD = bool(os.environ.get("STARTS")), bool(os.environ.get("COLD"))
class Started(Exception): pass
# A run that is ended from outside must still end what it started.
stopped.on_term()

def forget(path, done=set()):
    """How a file came into the kernel's cache decides how much of it a page brings in: one program, written by the
    linker or moved from another disk, held 10,914 or 11,918 KB. So each is read from the disk again, once."""
    if path in done: return
    done.add(path); fd = os.open(path, os.O_RDONLY); os.fsync(fd); os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED); os.close(fd)
def program(who, name):
    path = DIRS[who] + "/" + OTHER.get(who, {}).get(name, name)
    if not os.access(path, os.X_OK): sys.exit("no program " + path)
    forget(path)
    return path
def children(pid):
    out = []
    for f in glob.glob("/proc/%d/task/*/children" % pid):
        for c in open(f).read().split(): out += [int(c)] + children(int(c))
    return out
def cpu(pid):
    """Microseconds: its own clock has the threads that ended, stat the helpers."""
    t = 0
    for p in [pid] + children(pid):
        t += time.clock_gettime((~p << 3) | 2) * 1e6
        s = open("/proc/%d/stat" % p).read().rsplit(")", 1)[1].split()
        t += (int(s[13]) + int(s[14])) * 1e6 / os.sysconf("SC_CLK_TCK")
    return t
def memory(pid):
    """KB. What hides its memory gives only what is resident."""
    t = 0
    for p in [pid] + children(pid):
        try:
            exe, own = os.readlink("/proc/%d/exe" % p), False
            for l in open("/proc/%d/smaps" % p):
                w = l.split()
                if "-" in w[0] and not w[0].endswith(":"): own = len(w) > 5 and w[5] == exe
                elif w[0] == ("Rss:" if own else "Pss:"): t += int(w[1])
        except PermissionError:
            t += sum(int(l.split()[1]) for l in open("/proc/%d/status" % p) if l.startswith(("RssAnon", "RssFile", "RssShmem")))
    return t
def png(path, seed, w=1920, h=1080):
    rows = b"".join(b"\0" + b"".join(bytes(((x * 2 + y * seed) // 9 & 255, (x + y) // 12 & 255, (x * y * seed >> 11) & 255)) for x in range(w)) for y in range(h))
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows, 6)) + part(b"IEND", b""))

class World:
    """A headless scoot and a bus of its own; none of it is the person's."""
    def __init__(self, who="rust", bus=False, config="", flags=()):
        self.dir = tempfile.mkdtemp(prefix="blood-speed-run-"); self.kids = []; atexit.register(self.close)
        d = self.dir; os.chmod(d, 0o700)
        for x in ("home", "cfg/scoot", "state/scoot/look", "cache", "data/applications"): os.makedirs(d + "/" + x)
        with open(d + "/cfg/scoot/config.toml", "w") as f: f.write(config)
        self.env = {"PATH": "/nowhere", "HOME": d + "/home", "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_CACHE_HOME": d + "/cache", "XDG_DATA_HOME": d + "/data", "XDG_DATA_DIRS": d + "/none",
                    "SCOOT_SOCKET": d + "/ipc.sock", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + d + "/bus", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + d + "/nobus"}
        self.scoot = self.start([program(who, "scoot"), "--headless", "--width", "1920", "--height", "1080", "--socket", d + "/ipc.sock", *flags])
        self.until(lambda: os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?"), "scoot")
        self.env["WAYLAND_DISPLAY"] = os.path.basename(glob.glob(d + "/wayland-?")[0])
        if bus:
            open(d + "/bus.conf", "w").write('<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' % d)
            self.start([shutil.which("dbus-daemon"), "--nofork", "--config-file", d + "/bus.conf"]); self.until(lambda: os.path.exists(d + "/bus"), "the bus")
    def start(self, argv, **more):
        if COLD:
            for f in (argv[0], FONT):
                fd = os.open(f, os.O_RDONLY); os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED); os.close(fd)
        p = subprocess.Popen(argv, env={**self.env, **more}, cwd=self.dir, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.dir + "/log", "a")); self.kids.append(p); return p
    def until(self, ready, what):
        end = time.time() + 15
        while not ready():
            if time.time() > end or any(k.poll() is not None for k in self.kids): raise SystemExit("%s does not come up: %s" % (what, open(self.dir + "/log").read()[-800:]))
            time.sleep(.01)
    def run(self, *argv):
        r = subprocess.run(argv, env=self.env, cwd=self.dir, capture_output=True, text=True, timeout=30)
        if r.returncode: raise SystemExit("%s: %s" % (argv, (r.stdout + r.stderr)[-500:]))
        return r.stdout
    def msg(self, *words): return self.run(program("rust", "scoot"), "msg", *words)
    def call(self, *words): return self.run(shutil.which("busctl"), "--address=" + self.env["DBUS_SESSION_BUS_ADDRESS"], "call", *words)
    def close(self):
        for p in reversed(self.kids): p.poll() is None and p.terminate()
        for p in self.kids:
            try: p.wait(5)
            except subprocess.TimeoutExpired: p.kill(); p.wait()
        shutil.rmtree(self.dir, ignore_errors=True)

def peak(pid): return next(int(l.split()[1]) for l in open("/proc/%d/status" % pid) if l.startswith("VmHWM"))

class Watch:
    """What a process has used since it was last asked."""
    def __init__(self, w, p, settle, right=None):
        self.w, self.p, self.got = w, p, {}; time.sleep(settle); self.alive(); self.last = cpu(p.pid); self.got["start, ms"] = self.last / 1000
        if right: right()
        if STARTS: raise Started(self.got)
    def alive(self):
        if self.p.poll() is not None: raise SystemExit("it ended: " + open(self.w.dir + "/log").read()[-800:])
    def rest(self):
        self.got["memory, KB"] = memory(self.p.pid); self.last = cpu(self.p.pid); time.sleep(1.5); self.mark("a second at rest, us", 1.5)
    def end(self):
        """What it kept of all that, and the most that was resident at once, shared libraries included."""
        time.sleep(.5); self.alive(); self.got["memory in the end, KB"] = memory(self.p.pid); self.got["peak of resident memory, KB"] = peak(self.p.pid); return self.got
    def mark(self, what, times, unit=1):
        self.alive(); now = cpu(self.p.pid); self.got[what] = (now - self.last) / times / unit; self.last = now

def scoot(who):
    w = World(who)
    try:
        s = Watch(w, w.scoot, .7); s.rest()
        f = w.start([shutil.which("foot"), "-f", "monospace:size=11", shutil.which("cat")]); w.until(lambda: '"id"' in w.msg("windows"), "foot"); time.sleep(.8)
        s.mark("a window that opens, ms", 1, 1000); s.got["memory with a window, KB"] = memory(w.scoot.pid); s.last = cpu(w.scoot.pid)
        for i in range(100): w.msg("pointer", "move", str(i * 15), str(i * 9))
        time.sleep(.2); s.mark("a move of the pointer, us", 100)
        for i in range(40): w.msg("key", "abcdefghij"[i % 10])
        time.sleep(.2); s.mark("a letter in a terminal, us", 40)
        for i in range(10): w.msg("action", "focus-workspace", "down"); time.sleep(.12); w.msg("action", "focus-workspace", "up"); time.sleep(.12)
        s.mark("a workspace switch, ms", 20, 1000)
        for i in range(10): w.msg("screenshot", "--out", w.dir + "/s.png")
        s.mark("a screenshot, ms", 10, 1000)
        return s.end()
    finally: w.close()
def bar(who):
    w = World(bus=True)
    try:
        s = Watch(w, w.start([program(who, "scootbar"), "daemon", "--font", FONT]), 1.5); s.rest()
        w.start([shutil.which("foot"), shutil.which("cat")]); time.sleep(1); s.mark("a window that opens, us", 1)
        for i in range(25): w.msg("action", "focus-workspace", "down"); time.sleep(.03); w.msg("action", "focus-workspace", "up"); time.sleep(.03)
        time.sleep(.3); s.mark("a workspace switch, us", 50); return s.end()
    finally: w.close()
def background(who):
    w = World(); me = program(who, "scootbg")
    try:
        s = Watch(w, w.start([me, "daemon", "--no-restore"]), 1); s.rest()
        for i in range(5): w.run(me, "set", "#22446%d" % i); time.sleep(.2)
        s.mark("a color, ms", 5, 1000)
        # A helper reads it, and the time of one that ended is only told in steps of 10 ms: so eight.
        for i in range(8): w.run(me, "set", PICTURES + "/%d.png" % (i % 2 + 1)); time.sleep(.9)
        s.mark("a picture of 1920x1080, ms", 8, 1000); s.got["memory with a picture, KB"] = memory(s.p.pid); return s.end()
    finally: w.close()
def control(who):
    w = World(); me = [program("blood", "scootctl")] if who == "blood" else [program("rust", "scoot")]; got = {}
    try:
        for what, words in (("a question, ms", ["windows"]), ("a move of the pointer, ms", ["pointer", "move", "9", "9"])):
            a = resource.getrusage(resource.RUSAGE_CHILDREN); t = time.time()
            for i in range(100): w.run(*me, "msg", *words)
            b = resource.getrusage(resource.RUSAGE_CHILDREN); got[what] = (b.ru_utime + b.ru_stime - a.ru_utime - a.ru_stime) * 10; got[what[:-4] + ", ms by the clock"] = (time.time() - t) * 10
        return got
    finally: w.close()
def launcher(who, count=200):
    w = World(); me = program(who, "scootlaunch")
    try:
        for i in range(count): open(w.dir + "/data/applications/app%d.desktop" % i, "w").write("[Desktop Entry]\nType=Application\nName=Program %d\nComment=Does thing %d\nExec=app%d %%U\nKeywords=a;b%d;\n" % (i, i, i, i))
        got = {}
        # The first run leaves an index on the disk; it is how it starts from then on. Blood keeps none of files
        # that were written less than two seconds before, as these: OLD=1 waits until they are older.
        if os.environ.get("OLD"): time.sleep(3)
        for turn in ("first start, ms", "start, ms"):
            p = w.start([me, "--font", FONT]); s = Watch(w, p, 1.2); got[turn] = s.got["start, ms"]
            if turn == "start, ms": break
            p.terminate(); p.wait(5); w.kids.remove(p); time.sleep(.2)
        s.got = got; s.rest()
        for c in "program1": w.msg("key", c); time.sleep(.05)
        for c in range(8): w.msg("key", "BackSpace"); time.sleep(.05)
        time.sleep(.2); s.mark("a key, us", 16); return s.end()
    finally: w.close()
def gallery(who):
    w = World(); w.env["SCOOT_LOOKS_DIR"] = LOOKS; w.env["PATH"] = DIRS[who]
    try:
        # Each has its own scootbg make the small pictures.
        s = Watch(w, w.start([program(who, "scootlaunch"), "--looks", "--font", FONT]), 2.5); s.got["start without the helpers, ms"] = time.clock_gettime((~s.p.pid << 3) | 2) * 1e3; s.rest()
        for i in range(6): w.msg("key", "Right" if i % 2 == 0 else "Left"); time.sleep(.5)
        s.mark("a look further, ms", 6, 1000); return s.end()
    finally: w.close()
def lock(who):
    # Only letters are typed and never sent: no try of a password.
    me = program(who, "scootlock"); safe = guard(me); w = World()
    try:
        p = w.start([me, "--font", FONT], **shipped.with_(safe)); s = Watch(w, p, 2, (lambda: shipped.mapped(p.pid, safe, me)) if safe else None)
        if "true" not in w.msg("locked"): raise SystemExit("it did not lock: " + open(w.dir + "/log").read()[-500:])
        s.last = cpu(s.p.pid); s.rest()
        for c in "abcdefghijklmnopqrst": w.msg("key", c); time.sleep(.03)
        time.sleep(.6); s.mark("a key, us", 20); return s.end()
    finally: w.close()
def notify(who):
    w = World(bus=True); me = program(who, "scootnotify"); n = "org.freedesktop.Notifications"
    try:
        p = w.start([me, "daemon", "--font", FONT]); s = Watch(w, p, 1); s.rest()
        for i in range(10): w.call(n, "/org/freedesktop/Notifications", n, "Notify", "susssasa{sv}i", "--", "app%d" % (i % 3), "0", "", "Summary %d" % i, "A line of text", "0", "0", "0"); time.sleep(.35)
        s.mark("a notification, ms", 10, 1000); s.got["memory with cards, KB"] = memory(p.pid); s.last = cpu(p.pid)
        for i in range(5): w.run(me, "msg", "center", "open"); time.sleep(.35); w.run(me, "msg", "center", "close"); time.sleep(.35)
        s.mark("the center opened and closed, ms", 5, 1000); return s.end()
    finally: w.close()
def portal(who):
    w = World(bus=True); at = ["org.freedesktop.impl.portal.desktop.scoot", "/org/freedesktop/portal/desktop", "org.freedesktop.impl.portal.GlobalShortcuts"]
    try:
        s = Watch(w, w.start([program(who, "scoot-globalshortcuts-portal")]), .7); s.rest()
        # A session ends with who made it, so what is asked is what needs none; portal.sh times the lists.
        for i in range(100): w.call(*at[:2], "org.freedesktop.DBus.Properties", "Get", "ss", at[2], "version")
        s.mark("a question, us", 100); return s.end()
    finally: w.close()

ALL = collections.OrderedDict([("scoot", scoot), ("scootbar", bar), ("scootbg", background), ("scootctl", control), ("scootlaunch", launcher), ("scootlaunch --looks", gallery), ("scootlock", lock), ("scootnotify", notify), ("portal", portal)])
def load(): return "%.1f %.1f %.1f" % os.getloadavg()
PICTURES = tempfile.mkdtemp(prefix="blood-speed-pictures-")
try:
    if not FONT: sys.exit("no font")
    png(PICTURES + "/1.png", 7); png(PICTURES + "/2.png", 5); before = load(); save = os.environ.get("SAVE"); seen = {}
    if save and os.path.exists(save): seen = {tuple(k): v for k, v in json.load(open(save))}
    for r in range(ROUNDS):
        # To set beside the load of a machine that has others on it.
        if save: print(time.time(), file=open(save + ".when", "a"))
        for name in sys.argv[4:] or ALL:
            for who in ("rust", "blood") if r % 2 == 0 else ("blood", "rust"):
                try: got = ALL[name](who)
                except Started as e: got = e.args[0]
                for what, v in got.items(): seen.setdefault((name, what), {}).setdefault(who, []).append(v)
                if save: json.dump([[k, v] for k, v in seen.items()], open(save, "w"))
    for name, file in (("scoot", "scoot"), ("scootbar", "scootbar"), ("scootbg", "scootbg"), ("scootlaunch", "scootlaunch"), ("scootnotify", "scootnotify"), ("portal", "scoot-globalshortcuts-portal")):
        if any(k[0] == name for k in seen): seen[(name, "size of the program, KB")] = {w: [os.path.getsize(program(w, file)) / 1024] for w in DIRS}
    def verdict(r, b):
        """Two-sided sign test on the pairs; what is the same each time needs none."""
        pairs = [(x, y) for x, y in zip(r, b) if x != y]; n = len(pairs); k = sum(y < x for x, y in pairs)
        if len(r) == 1 and n: return "win" if k else "LOSS"
        p = min(1, 2 * sum(math.comb(n, i) for i in range(min(k, n - k) + 1)) / 2 ** n) if n else 1
        return ("win" if 2 * k > n else "LOSS") + " %d of %d" % (k, n) if p < .05 else "not to be told apart, %d of %d" % (k, n)
    print("load %s before, %s after; %d rounds; median (least to most); in how many Blood used less" % (before, load(), max(len(x) for v in seen.values() for x in v.values()))); last = ""
    show = lambda v: ("%.0f" if statistics.median(v) >= 100 else "%.1f") % statistics.median(v) + " (%.4g to %.4g)" % (min(v), max(v))
    for (name, what), v in seen.items():
        if name != last: print(name); last = name
        print("  %-36s rust %-28s blood %-28s %s" % (what, show(v["rust"]), show(v["blood"]), verdict(v["rust"], v["blood"])))
finally: shutil.rmtree(PICTURES, ignore_errors=True)
