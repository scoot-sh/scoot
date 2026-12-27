#!/usr/bin/env python3
"""notify-disk.py SCOOT SCOOTNOTIFY...: what a disk with the icon themes on it does
to each notification daemon: one that never answers, and one that does. How soon a
card is there, whether its icon comes, what stays behind when the daemon is killed.
The disk is a file system of this script's own, in a mount namespace of its own.
Stops with 1 if a card has to wait, an icon does not come or a helper stays."""
import ctypes, glob, json, os, shutil, signal, struct, subprocess, sys, tempfile, time, zlib

if len(sys.argv) < 3: sys.exit(__doc__)
if os.environ.get("NOTIFY_DISK") != "in":
    os.execvpe("unshare", ["unshare", "-Urm", "--kill-child", sys.executable, os.path.realpath(__file__)] + [os.path.realpath(a) for a in sys.argv[1:]], dict(os.environ, NOTIFY_DISK="in"))
FONT = os.environ["SCOOT_TEST_FONTS"] + "/dejavu/DejaVuSans.ttf"
RED = (250, 10, 20)

def png(path, side):
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    rows = (b"\0" + bytes(RED + (255,)) * side) * side
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))

def pixels(path):
    """How many pixels of a picture are the icon's red."""
    d = open(path, "rb").read(); at, data = 8, b""
    while at < len(d):
        n = struct.unpack(">I", d[at:at + 4])[0]; kind = d[at + 4:at + 8]; body = d[at + 8:at + 8 + n]; at += 12 + n
        if kind == b"IHDR": w, h, _, color = struct.unpack(">IIBB", body[:10])
        if kind == b"IDAT": data += body
    k, raw, found = {2: 3, 6: 4}[color], zlib.decompress(data), 0
    old = bytearray(w * k)
    for y in range(h):
        f, row = raw[y * (w * k + 1)], bytearray(raw[y * (w * k + 1) + 1:(y + 1) * (w * k + 1)])
        for x in range(len(row)):
            a, b, c = row[x - k] if x >= k else 0, old[x], old[x - k] if x >= k else 0
            if f == 1: row[x] = row[x] + a & 255
            elif f == 2: row[x] = row[x] + b & 255
            elif f == 3: row[x] = row[x] + (a + b) // 2 & 255
            elif f == 4:
                p = a + b - c; q = min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c)); row[x] = row[x] + q[2] & 255
        found += sum(1 for x in range(0, len(row), k) if abs(row[x] - RED[0]) < 6 and abs(row[x + 1] - RED[1]) < 6 and abs(row[x + 2] - RED[2]) < 6)
        old = row
    return found

class World:
    def __init__(self, scoot, program, hung, config=""):
        self.program, self.kids = program, []
        d = self.dir = tempfile.mkdtemp(prefix="blood-apps3-disk")
        for x in ["cfg", "state", "data", "disk"]: os.mkdir(d + "/" + x)
        self.fuse = -1
        if hung:
            self.fuse = os.open("/dev/fuse", os.O_RDWR | os.O_CLOEXEC)
            options = ("fd=%d,rootmode=40000,user_id=0,group_id=0" % self.fuse).encode()
            if ctypes.CDLL(None, use_errno=True).mount(b"never", (d + "/disk").encode(), b"fuse", 6, options): raise OSError(ctypes.get_errno(), "no disk of our own")
        else:
            os.makedirs(d + "/disk/icons/hicolor/48x48/apps")
            open(d + "/disk/icons/hicolor/index.theme", "w").write("[Icon Theme]\nName=Hicolor\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\nType=Fixed\n")
            for n in ["one", "two", "three"]: png(d + "/disk/icons/hicolor/48x48/apps/%s.png" % n, 48)
        self.env = {"PATH": os.environ["PATH"], "HOME": d, "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_DATA_HOME": d + "/data", "XDG_DATA_DIRS": d + "/data",
                    "SCOOT_SOCKET": d + "/ipc.sock", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + d + "/bus", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + d + "/none"}
        self.scoot = scoot; os.mkdir(d + "/cfg/scoot"); open(d + "/cfg/scoot/notify.toml", "w").write(config)
        self.start([scoot, "--headless", "--width", "1280", "--height", "720", "--socket", d + "/ipc.sock"])
        self.until(lambda: os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?"))
        self.env["WAYLAND_DISPLAY"] = os.path.basename(glob.glob(d + "/wayland-?")[0])
        open(d + "/bus.conf", "w").write('<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' % d)
        self.start(["dbus-daemon", "--nofork", "--config-file", d + "/bus.conf"]); self.until(lambda: os.path.exists(d + "/bus"))
        self.env["XDG_DATA_DIRS"] = d + "/disk"
        self.daemon = self.start([program, "daemon", "--font", FONT])
        self.until(lambda: self.ask("version") is not None)
        time.sleep(.3)
    def start(self, argv):
        p = subprocess.Popen(argv, env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.dir + "/log", "a")); self.kids.append(p); return p
    def until(self, ready, most=10):
        end = time.time() + most
        while not ready():
            if time.time() > end: raise SystemExit("it does not come up: " + open(self.dir + "/log").read()[-800:])
            time.sleep(.01)
    def ask(self, *words):
        try: r = subprocess.run([self.program, "msg", *words], env=self.env, capture_output=True, text=True, timeout=1)
        except subprocess.TimeoutExpired: return None
        return r.stdout if r.returncode == 0 else None
    def notify(self, icon, summary):
        """Milliseconds until a card of that summary is placed; -1 for more than 5 s."""
        at = time.time()
        subprocess.Popen(["busctl", "--address=" + self.env["DBUS_SESSION_BUS_ADDRESS"], "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "--", "app", "0", icon, summary, "", "0", "0", "0"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        want = len(self.seen) + 1; self.seen.append(summary)
        while time.time() < at + 5:
            said = self.ask("stack")
            if said and len(json.loads(said).get("cards", [])) >= want: return (time.time() - at) * 1000
        return -1
    seen = []
    def red(self):
        subprocess.run([self.scoot, "msg", "screenshot", "--no-cursor", "--out", self.dir + "/shot.png"], env=self.env, check=True, capture_output=True, timeout=10)
        return pixels(self.dir + "/shot.png")
    def helpers(self):
        out = []
        for p in glob.glob("/proc/[0-9]*/stat"):
            try: s = open(p).read()
            except OSError: continue
            if int(s[s.rindex(")") + 2:].split()[1]) == self.daemon.pid: out.append(int(p.split("/")[2]))
        return out
    def close(self):
        for p in reversed(self.kids):
            if p.poll() is None: p.kill()
        if self.fuse >= 0: os.close(self.fuse)
        for p in self.kids: p.wait()
        if self.fuse >= 0: ctypes.CDLL(None).umount2((self.dir + "/disk").encode(), 2)
        shutil.rmtree(self.dir, ignore_errors=True)

def gone(pids, most):
    end = time.time() + most
    while time.time() < end:
        if not any(os.path.exists("/proc/%d" % p) for p in pids): return True
        time.sleep(.02)
    return False

def memory(pid):
    return sum(int(l.split()[1]) for l in open("/proc/%d/smaps_rollup" % pid) if l.startswith("Private"))

bad = False
def tell(who, what, value, fine=True):
    global bad
    bad |= not fine; print("%s | %s | %s%s" % (who, what, value, "" if fine else " | BAD"), flush=True)

for program in sys.argv[2:]:
    who = "/".join(program.split("/")[-2:])
    if b"__icon-reader" in open(program, "rb").read():
        alone = subprocess.run([program, "__icon-reader", "1"], stdin=subprocess.DEVNULL).returncode
        tell(who, "a helper whose daemon is gone already", "ends with %d" % alone, alone == 1)
    w = World(sys.argv[1], program, True); w.seen = []
    try:
        a = w.notify("one", "first"); tell(who, "a disk that hangs: a card with an icon", "%.0f ms" % a, 0 <= a < 1000)
        b = w.notify("", "second"); tell(who, "a disk that hangs: the next card", "%.0f ms" % b, 0 <= b < 1000)
        kids = w.helpers(); w.daemon.kill(); w.daemon.wait()
        left = not gone(kids, 1); tell(who, "the daemon is killed", "its %d helpers %s" % (len(kids), "stay" if left else "end too"), not left)
    finally: w.close()
    w = World(sys.argv[1], program, False); w.seen = []
    try:
        rest = memory(w.daemon.pid)
        a = w.notify("one", "first"); time.sleep(.6); n = w.red()
        tell(who, "a card with an icon", "%.0f ms, %d pixels of it" % (a, n), a >= 0 and n > 300)
        kids = w.helpers()
        for k in kids: os.kill(k, signal.SIGKILL)
        time.sleep(.1); b = w.notify("two", "second"); time.sleep(.6); m = w.red()
        tell(who, "another after its %d helpers were killed" % len(kids), "%.0f ms, %d pixels" % (b, m), b >= 0 and m > 1.6 * n)
        tell(who, "private memory at rest, with two cards, of helpers", "%d KB, %d KB, %s KB" % (rest, memory(w.daemon.pid), [memory(k) for k in w.helpers()]))
        w.ask("dismiss", "--all"); time.sleep(7); kids = w.helpers()
        tell(who, "seven seconds after the last card: helpers, private memory", "%d, %d KB" % (len(kids), memory(w.daemon.pid)), not kids)
        w.seen = []; c = w.notify("three", "third"); time.sleep(.6); tell(who, "a card after that", "%.0f ms, %d pixels" % (c, w.red()), c >= 0)
        kids = w.helpers(); w.daemon.terminate(); w.daemon.wait(); left = not gone(kids, 1); tell(who, "it is told to end", "its %d helpers %s" % (len(kids), "stay" if left else "end too"), not left)
    finally: w.close()
    w = World(sys.argv[1], program, False, 'output = "gone"\n'); w.seen = []
    try:
        for n in ("one", "two", "three"):
            w.notify("", n); time.sleep(.3); w.ask("dismiss", "--all"); w.seen = []; time.sleep(.4)
        said = [l for l in open(w.dir + "/log") if "is gone; showing" in l]; tell(who, "an output that is gone, three stacks", "said %d times: %s" % (len(said), "".join(said[:1]).strip()), len(said) == 1)
    finally: w.close()
sys.exit(bad)
