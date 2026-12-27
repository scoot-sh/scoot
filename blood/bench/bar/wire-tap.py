#!/usr/bin/env python3
"""wire-tap.py RUST BLOOD [SCENE...]: folders of programs. Puts itself between a shell
program and a headless scoot, and plays the compositor that lacks a protocol, closes
the bar, gives no keyboard, or never gives a buffer back. Tells what each of the two does then, side by side."""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import array, glob, json, os, resource, select, shutil, socket, struct, subprocess, sys, tempfile, threading, time, verdict

FONT = os.environ["SCOOT_TEST_FONTS"] + "/dejavu/DejaVuSans.ttf"

class Tap:
    """One compositor socket that hides globals, drops events and adds some."""
    def __init__(self, at, real, hide=(), mute=()):
        self.real, self.hide, self.mute, self.door = real, hide, mute, socket.socket(socket.AF_UNIX)
        self.kinds, self.surfaces, self.pictures, self.up = {1: "wl_display"}, [], 0, None
        self.door.bind(at); self.door.listen(); threading.Thread(target=self.run, daemon=True).start()
    def run(self):
        while True:
            try: down, _ = self.door.accept()
            except OSError: return
            up = socket.socket(socket.AF_UNIX); up.connect(self.real); self.kinds = {1: "wl_display"}; self.down = down
            threading.Thread(target=self.pass_on, args=(down, up), daemon=True).start()
    def pass_on(self, down, up):
        left = {down: b"", up: b""}
        while True:
            for s in select.select([down, up], [], [])[0]:
                fds = array.array("i")
                try: data, more, _, _ = s.recvmsg(65536, socket.CMSG_SPACE(4 * 253))
                except OSError: data, more = b"", []
                for _, _, d in more: fds.frombytes(d[:len(d) - len(d) % 4])
                if not data: down.close(); up.close(); return
                data, out = left[s] + data, b""
                while len(data) >= 8:
                    it, word = struct.unpack("<II", data[:8]); size = word >> 16
                    if len(data) < size: break
                    if self.passes(s is down, it, word & 0xffff, data[8:size]): out += data[:size]
                    data = data[size:]
                left[s] = data
                try: (up if s is down else down).sendmsg([out] if out else [b""], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, fds)] if fds and out else [])
                except OSError: down.close(); up.close(); return
                for f in fds: os.close(f)
    def passes(self, asks, it, op, body):
        kind, word = self.kinds.get(it, ""), lambda at: struct.unpack("<I", body[at:at + 4])[0]
        if not asks:
            if kind == "wl_registry" and op == 0: return body[8:8 + word(4) - 1].decode() not in self.hide
            if kind == "wl_display" and op == 1: self.kinds.pop(word(0), None)
            return (kind, op) not in self.mute
        if kind == "wl_display" and op == 1: self.kinds[word(0)] = "wl_registry"
        if kind == "wl_registry" and op == 0: self.kinds[word(len(body) - 4)] = body[8:8 + word(4) - 1].decode()
        if kind == "wl_shm" and op == 0: self.kinds[word(0)] = "wl_shm_pool"
        if kind == "wl_shm_pool" and op == 0: self.kinds[word(0)] = "wl_buffer"
        if kind == "wl_seat" and op == 1: self.kinds[word(0)] = "wl_keyboard"
        if kind == "wl_compositor" and op == 0: self.kinds[word(0)] = "wl_surface"
        if kind == "wl_surface" and op == 1 and word(0): self.pictures += 1
        if kind == "zwlr_layer_shell_v1" and op == 0: self.surfaces.append(word(0))
        return True
    def close_surface(self): self.down.sendall(struct.pack("<II", self.surfaces[-1], 8 << 16 | 1))

class World:
    def __init__(self, folder, **tap):
        d = self.dir = tempfile.mkdtemp(prefix="blood-apps3-tap"); self.folder, self.kids = folder, []
        for x in ["cfg", "state", "data"]: os.mkdir(d + "/" + x)
        self.env = {"PATH": os.environ["PATH"], "HOME": d, "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_CACHE_HOME": d + "/cache", "XDG_DATA_HOME": d + "/data", "XDG_DATA_DIRS": d + "/data",
                    "SCOOT_SOCKET": d + "/ipc.sock", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + d + "/none", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + d + "/none"}
        self.start([rust + "/scoot", "--headless", "--width", "1280", "--height", "720", "--socket", d + "/ipc.sock"], "scoot.log")
        self.until(lambda: os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?"))
        self.tap = Tap(d + "/wayland-tap", glob.glob(d + "/wayland-?")[0], **tap); self.env["WAYLAND_DISPLAY"] = "wayland-tap"
    def start(self, argv, log="log"):
        p = subprocess.Popen(argv, env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.dir + "/" + log, "a")); self.kids.append(p); return p
    def until(self, ready, most=5):
        end = time.time() + most
        while not ready():
            if time.time() > end: return False
            time.sleep(.01)
        return True
    def ask(self, *argv):
        try: r = subprocess.run([self.folder + "/" + argv[0], *argv[1:]], env=self.env, capture_output=True, text=True, timeout=3)
        except subprocess.TimeoutExpired: return "no answer"
        return (r.stdout + r.stderr).strip().replace(self.dir, "T")
    def log(self): return [l.replace(self.dir, "T") for l in open(self.dir + "/log").read().splitlines()]
    def bar(self, config):
        open(self.dir + "/bar.toml", "w").write(config); had = set(glob.glob(self.dir + "/*.sock"))
        p = self.start([self.folder + "/scootbar", "daemon", "--config", self.dir + "/bar.toml"]); self.until(lambda: p.poll() is not None or self.tap.surfaces and self.ask("scootbar", "msg", "version")); time.sleep(.3)
        self.door = [s for s in glob.glob(self.dir + "/**/*bar*", recursive=True) if s.endswith(".sock")]
        return p
    def close(self):
        for p in reversed(self.kids):
            if p.poll() is None: p.kill()
            p.wait()
        self.tap.door.close(); shutil.rmtree(self.dir, ignore_errors=True)

LOOKS = os.path.expanduser(os.environ.get("LOOKS", "~/bar-rust/looks"))
LETTERS = '\n[bar]\nfont = "%s"\n' % FONT
def lacks(folder):
    w = World(folder, hide=("wp_viewporter", "wp_fractional_scale_manager_v1", "ext_workspace_manager_v1", "zwlr_foreign_toplevel_manager_v1", "wl_seat"))
    try: w.bar('left = ["workspaces", "window-title"]\nright = ["clock"]' + LETTERS); return w.log()
    finally: w.close()
def fractions(folder):
    w = World(folder, hide=("wp_fractional_scale_manager_v1",))
    try: w.bar('left = []\ncenter = []\nright = ["clock"]' + LETTERS); return w.log()
    finally: w.close()
def closed(folder):
    w = World(folder); out = []
    try:
        w.bar('left = []\ncenter = []\nright = ["clock"]' + LETTERS)
        for _ in range(3):
            n = len(w.tap.surfaces); w.tap.close_surface(); time.sleep(.6); out.append("%d made anew" % (len(w.tap.surfaces) - n))
            if len(w.tap.surfaces) == n: break
        n = len(w.tap.surfaces); w.ask("scootbar", "msg", "hide"); w.ask("scootbar", "msg", "show"); time.sleep(.4)
        return out + ["hidden and shown: %d made" % (len(w.tap.surfaces) - n), w.ask("scootbar", "msg", "version")[:20]] + w.log()
    finally: w.close()
def burst(folder):
    w = World(folder); out = []
    try:
        w.bar('left = []\ncenter = []\nright = ["clock"]' + LETTERS)
        for words in (["toggle"] * 40, ["hide", "show"] * 20, ["toggle"] * 41, ["show"]):
            n = len(w.tap.surfaces); s = socket.socket(socket.AF_UNIX); s.connect(w.door[0]); s.settimeout(3)
            s.sendall(b"".join(b'{"protocol":1,"type":"%s"}\n' % x.encode() for x in words)); got = b""
            while got.count(b"\n") < len(words): got += s.recv(65536)
            time.sleep(.3); out.append("%d of %s: %d made, says %s" % (len(words), words[0], len(w.tap.surfaces) - n, got.decode().splitlines()[-1]))
        return out + w.log()
    finally: w.close()
def bare(folder):
    out = []
    for places in ("left = []\ncenter = []\nright = []", 'left = []\ncenter = []\nright = ["battery"]', 'left = []\ncenter = []\nright = ["clock"]'):
        w = World(folder)
        try:
            text = places + '\n[bar]\nfont = "/nowhere/a.ttf"\n'; p = w.bar(text)
            out += [places.split("\n")[-1] + ": " + ("ended with %s" % p.poll() if p.poll() is not None else "runs"), "  --check: " + w.ask("scootbar", "daemon", "--config", w.dir + "/bar.toml", "--check")] + w.log()
            if p.poll() is None:
                open(w.dir + "/bar.toml", "w").write(places.replace('right = []', 'right = ["clock"]') + LETTERS); out.append("  with a clock and a font: " + w.ask("scootbar", "msg", "reload"))
        finally: w.close()
    return out
def dropped(folder):
    w = World(folder); out = []
    try:
        p = w.bar('left = []\ncenter = []\nright = ["clock"]' + LETTERS)
        def one():
            s = socket.socket(socket.AF_UNIX); s.connect(w.door[0]); s.settimeout(1); s.sendall(b'{"protocol":1,"type":"subscribe","events":["module"]}\n'); time.sleep(.1)
            try: s.recv(65536)
            except OSError: pass
            return s
        # Descriptors for two more clients, and no third.
        held = set(map(int, os.listdir("/proc/%d/fd" % p.pid))); free = [n for n in range(1024) if n not in held][:3]
        resource.prlimit(p.pid, resource.RLIMIT_NOFILE, (free[2], 4096))
        first = one(); second = one(); third = one(); time.sleep(.3)
        for name, s in (("first", first), ("second", second), ("third", third)):
            try: got = s.recv(65536)
            except OSError: got = b"nothing"
            out.append(name + ": " + repr(got.decode() or "closed"))
        return out + w.log()
    finally: w.close()
def told(folder):
    """What the client prints when it is let go."""
    d = tempfile.mkdtemp(prefix="blood-apps3-tap"); out = []
    try:
        for name in ("scootbar", "scootnotify"):
            s = socket.socket(socket.AF_UNIX); s.bind(d + "/" + name + "-wayland-tap.sock"); s.listen()
            p = subprocess.Popen([folder + "/" + name, "msg", "subscribe"], env={"XDG_RUNTIME_DIR": d, "HOME": d, "WAYLAND_DISPLAY": "wayland-tap"}, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            s.settimeout(3); c, _ = s.accept(); c.recv(4096); c.sendall(b'{"type":"subscribed"}\n{"type":"dropped"}\n'); c.close()
            a, b = p.communicate(timeout=5); out.append("%s: %d %r %r" % (name, p.returncode, a, b)); s.close()
        return out
    finally: shutil.rmtree(d, ignore_errors=True)
def keyboard(folder):
    out = []
    for mute in ((("wl_keyboard", 1),), ()):
        w = World(folder, mute=mute)
        try:
            shutil.copytree(LOOKS + "/afterglow", w.dir + "/data/scoot/user-looks/afterglow")
            w.start([folder + "/scootlaunch", "--looks", "--font", FONT]); w.until(lambda: '"keyboard"' in w.ask("scootlaunch", "--looks-msg", "state")); time.sleep(.5)
            said = w.ask("scootlaunch", "--looks-msg", "state"); at = said.find('"keyboard"')
            out.append(("no enter yet: " if mute else "with it: ") + (said[at:at + 17] if at >= 0 else said[:200])); out += w.log()
        finally: w.close()
    return out

def font(folder):
    """A font file written over in place: a reload reads it again, as a new start would."""
    other, out, shots = os.environ["SCOOT_TEST_FONTS"] + "/jetbrains-mono/JetBrainsMono-Regular.ttf", [], []
    def shot(w): time.sleep(.4); w.ask("../" * 9 + rust + "/scoot", "msg", "screenshot", "--no-cursor", "--out", w.dir + "/s.png"); shots.append(open(w.dir + "/s.png", "rb").read())
    for first in (FONT, other):
        w = World(folder)
        try:
            shutil.copyfile(first, w.dir + "/font.ttf")
            w.bar('left = []\ncenter = []\nright = ["clock"]\n[bar]\nfont = "%s/font.ttf"\n[clock]\nformat = "Zebra will"\n' % w.dir); shot(w)
            if first == FONT:
                with open(other, "rb") as f, open(w.dir + "/font.ttf", "r+b") as t: t.truncate(0); t.write(f.read())
                out.append("reload: " + w.ask("scootbar", "msg", "reload")); shot(w)
        finally: w.close()
    return out + ["another picture: %s, that of a new start: %s" % (shots[0] != shots[1], shots[1] == shots[2])]

def hoards(folder):
    """No buffer ever comes back. A program may stand still then, but not end, spin, or take more with each picture."""
    out = []
    def cpu(p): return sum(map(int, open("/proc/%d/stat" % p.pid).read().rsplit(")", 1)[1].split()[11:13]))
    def files(p): return len(os.listdir("/proc/%d/fd" % p.pid))
    def memory(p): return sum(int(l.split()[1]) for l in open("/proc/%d/smaps_rollup" % p.pid) if l.startswith("Pss:"))
    def play(name, w, p, act):
        if p.poll() is not None: out.append(name + ": does not start"); return
        for i in range(12): act(i); time.sleep(.05)
        # Of who hands in no picture the rest would be true as well.
        if not w.until(lambda: w.tap.pictures): raise RuntimeError(name + " never draws")
        time.sleep(.5); fds, kept = files(p), memory(p)
        for i in range(12, 60):
            if p.poll() is not None: break
            act(i); time.sleep(.05)
        time.sleep(.7)
        if p.poll() is not None: out.append("%s: ended with %s" % (name, p.returncode)); return
        was = cpu(p); time.sleep(2); busy = (cpu(p) - was) * 100 // (2 * os.sysconf("SC_CLK_TCK")); more, grown = files(p) - fds, memory(p) - kept
        print("   (%s, %s: %d descriptors and %d KB more after 48 more, %d of 100 of a processor at rest)" % (folder, name, more, grown, busy), flush=True)
        out.append("%s: lives, %s, %s, %s" % (name, "at rest" if busy < 5 else "SPINS", "no more descriptors" if more < 8 else "MORE DESCRIPTORS", "no more memory" if grown < 8192 else "MORE MEMORY"))
    def scoot(w, *words): w.ask("../" * 9 + rust + "/scoot", "msg", *words)
    never = (("wl_buffer", 0),)
    w = World(folder, mute=never)
    try:
        text = 'left = []\ncenter = []\nright = ["clock"]' + LETTERS + '[clock]\nformat = "%%H:%%M:%%S %d"\n'
        p = w.bar(text % 0)
        def again(i): open(w.dir + "/bar.toml", "w").write((text % i).replace("[bar]", "[bar]\nheight = %d" % (24 + i % 9))); w.ask("scootbar", "msg", "reload")
        play("bar", w, p, again)
    finally: w.close()
    w = World(folder, mute=never)
    try:
        open(w.dir + "/bus.conf", "w").write('<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' % w.dir)
        w.start([shutil.which("dbus-daemon"), "--nofork", "--config-file", w.dir + "/bus.conf"]); w.until(lambda: os.path.exists(w.dir + "/bus"))
        w.env["DBUS_SESSION_BUS_ADDRESS"] = "unix:path=" + w.dir + "/bus"; n = "org.freedesktop.Notifications"
        p = w.start([folder + "/scootnotify", "daemon", "--font", FONT]); w.until(lambda: p.poll() is not None or '"' in w.ask("scootnotify", "msg", "version")); time.sleep(.3)
        play("notifier", w, p, lambda i: subprocess.run([shutil.which("busctl"), "--address=" + w.env["DBUS_SESSION_BUS_ADDRESS"], "call", n, "/org/freedesktop/Notifications", n, "Notify", "susssasa{sv}i", "--", "app", str(i % 3), "", "Summary %d" % i, "line\n" * (i % 4), "0", "0", "0"], env=w.env, capture_output=True, timeout=5))
    finally: w.close()
    for name, words, keys in (("launcher", [], ("a", "BackSpace")), ("gallery", ["--looks"], ("Right", "Left"))):
        w = World(folder, mute=never)
        try:
            os.makedirs(w.dir + "/data/applications")
            for i in range(9): open(w.dir + "/data/applications/a%d.desktop" % i, "w").write("[Desktop Entry]\nType=Application\nName=%s %d\nExec=true\n" % (("Ab", "Cd")[i % 2], i))
            if words: shutil.copytree(LOOKS, w.dir + "/data/scoot/user-looks")
            p = w.start([folder + "/scootlaunch", *words, "--font", FONT]); w.until(lambda: p.poll() is not None or w.tap.surfaces); time.sleep(1)
            play(name, w, p, lambda i: scoot(w, "key", keys[i % 2]))
        finally: w.close()
    w = World(folder, mute=never)
    try:
        p = w.start([folder + "/scootbg", "daemon"]); w.until(lambda: p.poll() is not None or glob.glob(w.dir + "/scootbg-*.sock")); time.sleep(.3)
        play("background", w, p, lambda i: w.ask("scootbg", "set", "#%02x4060" % (i * 4)))
    finally: w.close()
    return out

SCENES = dict(hoards=hoards, font=font, lacks=lacks, fractions=fractions, closed=closed, burst=burst, bare=bare, dropped=dropped, told=told, keyboard=keyboard)
if len(sys.argv) < 3: sys.exit(__doc__)
rust, blood = map(os.path.realpath, sys.argv[1:3])
bad = 0
for name in sys.argv[3:] or SCENES:
    said = []
    for folder in (rust, blood):
        try: said.append(SCENES[name](folder))
        except Exception as e: said.append(["%s: %s" % (type(e).__name__, e)]); bad += 1  # Two that fail alike are not the same.
    far = verdict.apart(name, *said)
    print("== %s: %s" % (name, "same" if said[0] == said[1] else "differs" if far else "differs as wanted.txt has it"), flush=True)
    bad += bool(far)
    if any(l.endswith(": {}") for l in said[0]): bad += 1; print("WRONG: Rust's answers nothing at all: proves nothing")
    if said[0] == said[1]: print("\n".join("   " + l for l in said[0]), flush=True)
    else:
        for who, lines in zip(("Rust ", "Blood"), said): print("\n".join(who + " | " + l for l in lines), flush=True)
sys.exit(bad > 0)
