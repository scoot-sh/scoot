#!/usr/bin/env python3
"""door.py SCOOT KIND=PROGRAM...: a program that has no descriptor left while somebody waits at its
control socket. It must not spin meanwhile, and once there are some again it must answer by itself:
nothing else happens that would wake it. KIND is scoot, bar, notify, bg, looks (the gallery of
scootlaunch) or panel (its panel, which answers by closing). Each has a scoot and folders of its own, all at once; needs FONT. Ends with 1 if one
spins, or answers late or never."""
import glob, os, resource, shutil, socket, subprocess, sys, tempfile, time

# The socket's name, what starts the program, and how long its door rests, in seconds.
KINDS = {"scoot": ("ipc.sock", [], .1), "bar": ("scootbar-*.sock", ["daemon", "--left", "", "--center", "", "--right", "", "--font", os.environ.get("FONT", "")], 1), "notify": ("scootnotify-*.sock", ["daemon", "--font", os.environ.get("FONT", "")], 1),
         "bg": ("scootbg-*.sock", ["daemon"], 1), "looks": ("scootlaunch-looks-*.sock", ["--looks", "--font", os.environ.get("FONT", "")], 1),
         "panel": ("scootlaunch-*.sock", ["--font", os.environ.get("FONT", "")], 1)}
SHUT = 5  # Seconds without a descriptor.

def woken(pid):
    n = 0
    for task in os.listdir("/proc/%d/task" % pid):
        with open("/proc/%d/task/%s/status" % (pid, task)) as f: n += sum(int(l.split()[1]) for l in f if l.startswith("voluntary_ctxt"))
    return n

def spent(pid):
    """Seconds of processor. One that spins never sleeps, so its wakes do not tell."""
    with open("/proc/%d/stat" % pid) as f: return sum(map(int, f.read().rsplit(") ", 1)[1].split()[11:13])) / os.sysconf("SC_CLK_TCK")

def lowest(pid):
    """The first number that is free, or that scoot keeps to lend."""
    have = {}
    for fd in os.listdir("/proc/%d/fd" % pid):
        try: have[int(fd)] = os.readlink("/proc/%d/fd/%s" % (pid, fd))
        except OSError: pass
    return next(i for i in range(4096) if "memfd:spare" in have.get(i, "memfd:spare"))

class Case:
    def __init__(self, kind, scoot, program):
        self.kind, self.kids, self.top = kind, [], tempfile.mkdtemp(prefix="blood-door")
        name, words, self.rest = KINDS[kind]; none = "unix:path=" + self.top + "/none"
        self.env = {"PATH": "/nowhere", "HOME": self.top, "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": self.top, "XDG_CONFIG_HOME": self.top + "/f", "XDG_STATE_HOME": self.top + "/s", "XDG_CACHE_HOME": self.top + "/c", "XDG_DATA_HOME": self.top + "/d",
                    "XDG_DATA_DIRS": self.top + "/d", "SCOOT_SOCKET": self.top + "/ipc.sock", "DBUS_SESSION_BUS_ADDRESS": none, "DBUS_SYSTEM_BUS_ADDRESS": none}
        for d in ("f/scoot", "s", "c", "d/scoot/user-looks"): os.makedirs(self.top + "/" + d)
        open(self.top + "/f/scoot/config.toml", "w").close()
        shutil.copytree(os.path.dirname(os.path.realpath(__file__)) + "/../../../looks/linen", self.top + "/d/scoot/user-looks/linen")
        self.it = self.start(program if kind == "scoot" else scoot, "--headless", "--width", "800", "--height", "600", "--socket", self.env["SCOOT_SOCKET"])
        self.found("wayland-?"); self.found("ipc.sock"); self.env["WAYLAND_DISPLAY"] = "wayland-1"
        if kind == "notify":
            with open(self.top + "/bus.conf", "w") as f: f.write('<busconfig><type>session</type><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy></busconfig>' % self.top)
            self.start(shutil.which("dbus-daemon"), "--nofork", "--config-file", self.top + "/bus.conf"); self.env["DBUS_SESSION_BUS_ADDRESS"] = "unix:path=" + self.found("bus")
        if words: self.it = self.start(program, *words)
        self.path = self.found(name)
    def start(self, *words):
        self.kids.append(subprocess.Popen(words, env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.top + "/said", "a"))); return self.kids[-1]
    def found(self, name):
        for _ in range(200):
            there = glob.glob(self.top + "/" + name)
            if there: return there[0]
            time.sleep(.05)
        return ""
    def call(self):
        """What is asked does not matter: that it is not known is an answer too."""
        s = socket.socket(socket.AF_UNIX); s.connect(self.path); s.sendall(b"close\n" if self.kind == "panel" else b'{"type":"version"}\n'); return s
    def ask(self):
        if self.kind == "panel": return True  # It would go.
        try:
            with self.call() as s: s.settimeout(5); return bool(s.recv(100))
        except OSError: return False
    def answered(self):
        if self.kind == "panel": return self.it.wait(5) is not None
        return bool(self.caller.recv(100))
    def files(self, n): resource.prlimit(self.it.pid, resource.RLIMIT_NOFILE, (n, resource.prlimit(self.it.pid, resource.RLIMIT_NOFILE)[1]))
    def said(self): return open(self.top + "/said").read().strip()[-400:]
    def end(self):
        for k in reversed(self.kids):
            if k.poll() is None: k.kill()
            k.wait()
        shutil.rmtree(self.top, ignore_errors=True)

def main():
    if len(sys.argv) < 3: sys.exit(__doc__)
    cases, bad = [], 0
    try:
        for a in sys.argv[2:]: kind, program = a.split("=", 1); cases.append(Case(kind, sys.argv[1], program))
        time.sleep(3)
        for c in cases:
            if not c.path or c.it.poll() is not None or not c.ask(): sys.exit("BAD: %s does not answer at all: %s" % (c.kind, c.said()))
        time.sleep(1)
        for c in cases: c.first = woken(c.it.pid)
        time.sleep(SHUT)
        for c in cases: c.idle = woken(c.it.pid) - c.first; c.had = resource.prlimit(c.it.pid, resource.RLIMIT_NOFILE)[0]; c.files(lowest(c.it.pid)); c.caller = c.call()
        time.sleep(.3)
        for c in cases: c.first = woken(c.it.pid); c.busy = spent(c.it.pid)
        time.sleep(SHUT)
        for c in cases:
            c.shut = woken(c.it.pid) - c.first; c.busy = spent(c.it.pid) - c.busy; c.caller.setblocking(False)
            try: c.early = c.caller.recv(100) or b"closed"
            except BlockingIOError: c.early = b""
        for c in cases:
            c.caller.settimeout(5); c.files(c.had); since = time.monotonic()
            try: c.late = time.monotonic() - since if c.answered() else None
            except (OSError, subprocess.TimeoutExpired): c.late = None
            c.caller.close()
        time.sleep(1)
        for c in cases: c.first = 0 if c.it.poll() is not None else woken(c.it.pid)
        time.sleep(SHUT)
        for c in cases:
            after = 0 if c.it.poll() is not None else woken(c.it.pid) - c.first; most = c.idle + 2 * SHUT / c.rest + 5; notes = []
            if c.early: notes.append("proves nothing: it had a descriptor left, and said %r" % c.early)
            if c.shut > most or c.busy > .05 * SHUT: notes.append("it spins")
            if c.shut - c.idle < .5 * SHUT / c.rest: notes.append("it does not look again")
            if c.late is None: notes.append("it never answers")
            elif c.late > c.rest + .5: notes.append("it answers late")
            if after > c.idle + 3: notes.append("it does not come to rest")
            print("%s: %d wakes in %d s at rest, %d and %.2f s of processor with somebody at the door; %s; then %d%s" % (c.kind, c.idle, SHUT, c.shut, c.busy, "no answer in 5 s" if c.late is None else "answered after %.2f s" % c.late, after, "".join(" BAD: " + n for n in notes)), flush=True)
            bad |= bool(notes)
    finally:
        for c in cases: c.end()
    sys.exit(bad)

if __name__ == "__main__": main()
