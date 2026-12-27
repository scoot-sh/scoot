#!/usr/bin/env python3
"""app-cost.py APP ROUNDS NAME=FOLDER...: what a program takes to show itself and in use, for
several builds of it in turns, each against the first with a sign test on the rounds. The
first folder is Rust's and has scoot too. APP is launcher, gallery, cards, lock or login.

A program talks to a headless scoot of its own through a relay that hands every message on and
sees when the first picture is committed; from there on it is up to the compositor, which is the
same for all. At that moment the processor time that the program has used is read, and the clock
since it was started. "until rest" is all it used until a second later. Then it is used: 24 keys
in the launcher; six looks further in the gallery; six notifications; 20 letters in the lock and
the login, which are never sent.

  FRESH=1   the launcher in a new scoot for every start, as when nothing has run for long
  AGE=3     how many seconds the programs' files are there before the first start
  KEYS=0    only the start
  EACH=1    also each step by itself
  SAVE=FILE keeps the rounds, so that several short runs make one table
  LOOKS     the folder of shipped looks; FONT the font file, else fc-match's DejaVu Sans"""
import array, glob, json, math, os, shutil, socket, statistics, struct, subprocess, sys, tempfile, threading, time
HERE = os.path.dirname(os.path.realpath(__file__)); sys.path.insert(0, HERE + "/.."); import shipped
if len(sys.argv) < 4 or sys.argv[1] not in ("launcher", "gallery", "cards", "lock", "login"): sys.exit(__doc__)
APP, ROUNDS = sys.argv[1], int(sys.argv[2]); WHO = {a.split("=", 1)[0]: os.path.realpath(a.split("=", 1)[1]) for a in sys.argv[3:]}; FIRST = next(iter(WHO))
if APP == "login" and os.path.exists("/run/dbus/system_bus_socket"):
    # The machine's own bus is hidden: no button there may reach it.
    os.execvp("unshare", ["unshare", "-rm", "sh", "-c", 'mount -t tmpfs none /run/dbus && [ ! -e /run/dbus/system_bus_socket ] && exec "$@"', "sh", sys.executable, os.path.realpath(__file__)] + sys.argv[1:])
shipped.start(WHO)
FONT = os.environ.get("FONT") or subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"], capture_output=True, text=True).stdout
LOOKS = os.path.realpath(os.environ.get("LOOKS", HERE + "/../../../looks"))
SCOOT = WHO[FIRST] + "/scoot"
FRESH, KEYS = os.environ.get("FRESH") == "1" or APP in ("lock", "login"), os.environ.get("KEYS") != "0"


def program(who, *names): return next((p for p in (WHO[who] + "/" + n for n in names) if os.access(p, os.X_OK)), None) or sys.exit("no %s in %s" % (names[-1], WHO[who]))
# STAND_IN: the shipped lockers with a stand-in for libpam (../shipped.py). Else each has a pretended checker.
def locker(who): return program(who, *([] if os.environ.get("STAND_IN") else ["lock-check", "lock-probe"]), "scootlock")
SAFE = shipped.guard(*map(locker, WHO)) if APP == "lock" else None
def children(pid):
    out = []
    for f in glob.glob("/proc/%d/task/*/children" % pid):
        for c in open(f).read().split(): out += [int(c)] + children(int(c))
    return out
def clock(pid): return time.clock_gettime((~pid << 3) | 2) * 1e6
def cpu(pid): return sum(clock(p) for p in [pid] + (children(pid) if APP == "lock" else []))
def memory(pid):
    """KB: its own text whole, whoever else runs it, and a share of what others have too. What hides it tells only what is resident."""
    t, own = 0, False
    try:
        exe = os.readlink("/proc/%d/exe" % pid)
        for l in open("/proc/%d/smaps" % pid):
            w = l.split()
            if "-" in w[0] and not w[0].endswith(":"): own = len(w) > 5 and w[5] == exe
            elif w[0] == ("Rss:" if own else "Pss:"): t += int(w[1])
        return t
    except PermissionError: return sum(int(l.split()[1]) for l in open("/proc/%d/status" % pid) if l.startswith(("RssAnon", "RssFile", "RssShmem")))


class Relay(threading.Thread):
    """One client's connection, handed on both ways."""
    def __init__(self, path, to):
        super().__init__(daemon=True); self.to = to; self.pid = None; self.drawn = None; self.attached = set()
        self.door = socket.socket(socket.AF_UNIX); self.door.bind(path); self.door.listen(1); self.path = path
    def run(self):
        a, _ = self.door.accept(); self.pid = struct.unpack("iII", a.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))[0]; b = socket.socket(socket.AF_UNIX); b.connect(self.to)
        t = threading.Thread(target=self.hand, args=(b, a, None), daemon=True); t.start(); self.hand(a, b, self.asked)
    def hand(self, a, b, see):
        rest = b""
        while True:
            try: data, extra, _, _ = a.recvmsg(65536, socket.CMSG_SPACE(4 * 28))
            except OSError: data, extra = b"", []
            if not data:
                for s in (a, b):
                    try: s.shutdown(socket.SHUT_RDWR)
                    except OSError: pass
                return
            now = (time.perf_counter(), clock(self.pid)) if see and self.drawn is None else None
            fds = array.array("i")
            for level, kind, d in extra: fds.frombytes(d[:len(d) - len(d) % 4])
            try: sent = b.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, fds)] if fds else []); b.sendall(data[sent:])
            except OSError: pass
            for f in fds: os.close(f)
            if now is None: continue
            rest += data
            while len(rest) >= 8:
                who, word = struct.unpack("=II", rest[:8]); size = word >> 16
                if size < 8 or len(rest) < size: break
                see(who, word & 0xffff, rest[8:size], now); rest = rest[size:]
    def asked(self, who, op, args, now):
        # wl_surface: attach(buffer, 0, 0), commit().
        if op == 1 and len(args) == 12 and args[4:] == bytes(8) and args[:4] != bytes(4): self.attached.add(who)
        elif op == 6 and not args and who in self.attached and self.drawn is None: self.drawn = now


class World:
    def __init__(self):
        self.dir = d = tempfile.mkdtemp(prefix="blood-app-cost-"); os.chmod(d, 0o700); self.n = 0; self.kids = []
        for x in ("home", "cfg/scoot", "state/scoot/look", "cache", "data/applications", "root/etc", "root/var/lib/scootgreet", "root/var/lib/AccountsService/icons", "share/wayland-sessions"): os.makedirs(d + "/" + x)
        self.write("cfg/scoot/config.toml", "")
        self.env = {"PATH": "/nowhere", "HOME": d + "/home", "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_CACHE_HOME": d + "/cache", "XDG_DATA_HOME": d + "/data", "XDG_DATA_DIRS": d + "/share", "SCOOT_SOCKET": d + "/ipc.sock",
                    "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + d + "/bus", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + d + "/nobus"}
        self.scoot = self.start([SCOOT, "--headless", "--width", "1920", "--height", "1080", "--socket", d + "/ipc.sock"])
        self.until(lambda: os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?"), "scoot")
        self.display = glob.glob(d + "/wayland-?")[0]
        if APP == "launcher":
            for i in range(200): self.write("data/applications/app%d.desktop" % i, "[Desktop Entry]\nType=Application\nName=Program %d\nComment=Does thing %d\nExec=app%d %%U\nKeywords=a;b%d;\n" % (i, i, i, i))
            # What Blood's launcher read of files younger than two seconds it reads once more when they are older.
            time.sleep(float(os.environ.get("AGE", "3")))
        if APP == "cards":
            self.write("bus.conf", '<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' % d)
            self.start([shutil.which("dbus-daemon"), "--nofork", "--config-file", d + "/bus.conf"]); self.until(lambda: os.path.exists(d + "/bus"), "the bus")
        if APP == "login":
            self.write("root/etc/passwd", "root:x:0:0::/root:/bin/sh\nann:x:1000:100:Ann Example,,,:/people/ann:/bin/sh\n"); self.write("pam", "secret\tPassword:\tnobody-types-it\n")
            self.write("share/wayland-sessions/scoot.desktop", "[Desktop Entry]\nName=Scoot\nExec=start-scoot\nDesktopNames=Scoot;\n"); self.write("greet.toml", 'font-file = "%s"\n' % FONT)
            self.env.update(SCOOTGREET_TEST_ROOT=d + "/root", GREETD_SOCK=d + "/greetd.sock")
            self.start([shutil.which("perl"), HERE + "/../lock/greetd.pl", d + "/greetd.sock", d + "/pam", d + "/asked"]); self.until(lambda: os.path.exists(d + "/greetd.sock"), "greetd")
    def write(self, name, text): open(self.dir + "/" + name, "w").write(text)
    def start(self, argv, **env):
        p = subprocess.Popen(argv, env={**self.env, **env}, cwd=self.dir, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.dir + "/log", "a")); self.kids.append(p); return p
    def said(self): return open(self.dir + "/log").read()[-800:]
    def until(self, ready, what):
        end = time.time() + 15
        while not ready():
            if time.time() > end or self.kids[-1].poll() is not None: sys.exit("%s does not come up: %s" % (what, self.said()))
            time.sleep(.01)
    def run(self, *argv): return subprocess.run(argv, env=self.env, cwd=self.dir, check=True, capture_output=True, text=True, timeout=30).stdout
    def key(self, name): self.run(SCOOT, "msg", "key", name)
    def notify(self, i):
        n = "org.freedesktop.Notifications"
        self.run(shutil.which("busctl"), "--address=" + self.env["DBUS_SESSION_BUS_ADDRESS"], "call", n, "/org/freedesktop/Notifications", n, "Notify", "susssasa{sv}i", "--", "app%d" % (i % 3), "0", "", "Summary %d" % i, "A line of text", "0", "0", "0")
    def launch(self, who, use):
        """Starts it, uses it and ends it; what each step took."""
        self.n += 1; r = Relay("%s/relay-%d" % (self.dir, self.n), self.display); r.start(); env = {"WAYLAND_DISPLAY": os.path.basename(r.path)}
        argv = {"launcher": lambda: [program(who, "scootlaunch"), "--font", FONT], "gallery": lambda: [program(who, "scootlaunch"), "--looks", "--font", FONT], "cards": lambda: [program(who, "scootnotify"), "daemon", "--font", FONT],
                "lock": lambda: [locker(who), "--font", FONT], "login": lambda: [program(who, "scootgreet"), "greet", "--config", self.dir + "/greet.toml"]}[APP]()
        if APP == "gallery": env.update(SCOOT_LOOKS_DIR=LOOKS, PATH=WHO[who])
        env.update(shipped.with_(SAFE))
        t = time.perf_counter(); p = self.start(argv, **env); got = {}
        def drawn():
            while r.drawn is None:
                if time.perf_counter() - t > 10 or p.poll() is not None: sys.exit("%s shows nothing, and %s: %s" % (argv[0], "ended with %s" % p.returncode if p.poll() is not None else "still runs", self.said()))
                time.sleep(.002)
        try:
            if APP == "cards": time.sleep(.8)
            else: drawn(); got["until the first picture, us"] = r.drawn[1]; got["the same by the clock, us"] = (r.drawn[0] - t) * 1e6; time.sleep({"gallery": 2.0}.get(APP, 1.0))
            if APP == "lock" and "true" not in self.run(SCOOT, "msg", "locked"): sys.exit("it did not lock: " + self.said())
            last = got["until rest, us"] = cpu(p.pid); got["memory at rest, KB"] = memory(p.pid)
            if SAFE: shipped.mapped(p.pid, SAFE, argv[0]); last = cpu(p.pid)
            if use:
                each = []; act, wait, steps = {"launcher": (self.key, .04, list("program1") + ["BackSpace"] * 8 + list("program1")), "gallery": (self.key, .4, ["Right", "Left"] * 3), "cards": (self.notify, .4, list(range(6)))}.get(APP, (self.key, .04, list("abcdefghijklmnopqrst")))
                for k in steps: act(k); time.sleep(wait); now = cpu(p.pid); each.append(now - last); last = now
                if APP == "cards": drawn()
                mean = lambda v: sum(v) / len(v)
                got["the first step, us"] = each[0]; got["the second, us"] = each[1]
                if APP == "launcher": got["the second to the fifth, us"] = mean(each[1:5]); got["those after, us"] = mean(each[5:])
                else: got["those after, us"] = mean(each[2:])
                got["each"] = each; got["memory after, KB"] = memory(p.pid)
            return got
        finally:
            self.kids.remove(p)
            if p.poll() is None: p.terminate()
            p.wait(5); r.door.close()
    def close(self):
        for p in reversed(self.kids):
            if p.poll() is None: p.terminate()
            p.wait(5)
        shutil.rmtree(self.dir, ignore_errors=True)


save = os.environ.get("SAVE"); seen = json.load(open(save)) if save and os.path.exists(save) else []
worlds = {}
try:
    for r in range(len(seen), len(seen) + ROUNDS):
        names = list(WHO); names = names[r % len(names):] + names[:r % len(names)]; row = {}
        for w in names:
            if w not in worlds:
                worlds[w] = World()
                if APP == "launcher": worlds[w].launch(w, False)  # It leaves its index.
            row[w] = worlds[w].launch(w, KEYS)
            if FRESH: worlds.pop(w).close()
        seen.append(row)
        if save: json.dump(seen, open(save, "w"))
finally:
    for w in worlds.values(): w.close()


def verdict(a, b):
    pairs = [(x, y) for x, y in zip(a, b) if x != y]; n = len(pairs); k = sum(y < x for x, y in pairs)
    p = min(1, 2 * sum(math.comb(n, i) for i in range(min(k, n - k) + 1)) / 2 ** n) if n else 1
    return "less in %d of %d, %s" % (k, n, ("win" if 2 * k > n else "LOSS") if p < .05 else "not to be told apart")


print("%d rounds, load %.1f; median (quarters)" % (len(seen), os.getloadavg()[0]))
for what in [k for k in seen[0][FIRST] if k != "each"]:
    print(what)
    for w in WHO:
        v = sorted(r[w][what] for r in seen); a = [r[FIRST][what] for r in seen]
        print("  %-8s %8.0f (%.0f to %.0f)  %s" % (w, statistics.median(v), v[len(v) // 4], v[3 * len(v) // 4], "" if w == FIRST else verdict(a, [r[w][what] for r in seen])))
if KEYS and os.environ.get("EACH"):
    for i in range(len(seen[0][FIRST]["each"])): print("%-10d" % (i + 1) + " ".join("%7.0f" % statistics.median(r[w]["each"][i] for r in seen) for w in WHO))
