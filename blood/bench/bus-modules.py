"""bus-modules.py DIR RUST_BAR BLOOD_BAR SCOOT [SCENE...]: both bars' media,
bluetooth and tray modules through the same scenes, on buses of their own: a
session bus and a "system" bus that only this script starts. Compares what each
shows (pixels), says (msg query), tells (events) and calls. The Rust bar runs
twice, the second time as the control. SCALES and BARS narrow it."""
import atexit, json, os, re, shutil, signal, subprocess, sys, tempfile, time
from fakebus import Conn, Thing
from bus_scenes import SCENES

DIR, RUST, BLOOD, SCOOT = sys.argv[1:5]
ONLY = sys.argv[5:]
SCRATCH = "/tmp/blood-dbusbar"
# bench/fonts.sh says what that is.
FONT = os.environ.get("SCOOT_TEST_FONTS", "") + "/dejavu/DejaVuSans.ttf"
if not os.path.isfile(FONT):
    sys.exit("no " + FONT + ": run this inside `nix develop .#blood-ci`, which sets SCOOT_TEST_FONTS")

CONFIG = """
left = ["workspaces"]
right = ["media", "bluetooth", "tray"]
[bar]
height = 32
margin = "gap"
radius = 12
opacity = 0.9
padding = 10
spacing = 2
[bluetooth]
menu-command = ["sh", "-c", "cat > @RUN/menu; sleep 0.3"]
icon-off = "x"
"""

STARTED = []


def spawn(*a, **k):
    """Starts a program that ends with this one, whatever happens."""
    STARTED.append(subprocess.Popen(*a, **k))
    return STARTED[-1]


@atexit.register
def stop_all():
    for p in STARTED:
        if p.poll() is None:
            p.kill()
            p.wait()


signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))


def scoot(*a):
    subprocess.run([SCOOT, "msg", *a], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


class Run:
    """One bar through one scene."""

    def __init__(self, bar, scale, scene):
        self.bar, self.exe = bar, BLOOD if bar == "blood" else RUST
        self.out = f"{DIR}/{bar}-{scale}-{scene}"
        self.names, self.fakes, self.n, self.said = {}, [], 0, open(self.out + ".said", "w")
        self.dir = tempfile.mkdtemp(prefix="bus-", dir=SCRATCH)
        self.buses, self.daemon, self.uneven = {}, None, False
        for kind in ("session", "system"):
            self.start_bus(kind)
        os.makedirs(self.dir + "/cfg/scoot")
        self.config(reload=False)
        self.env = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=f"unix:path={self.dir}/session", DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={self.dir}/system", XDG_CONFIG_HOME=self.dir + "/cfg", XDG_DATA_HOME=self.dir + "/data", XDG_DATA_DIRS=self.dir + "/more")
        self.away()

    def config(self, right='["media", "bluetooth", "tray"]', more="", reload=True):
        """Writes the config, and has the bar read it again."""
        text = CONFIG.replace('["media", "bluetooth", "tray"]', right)
        if "[bluetooth]" in more:
            text = text[: text.index("[bluetooth]")]
        open(self.dir + "/cfg/scoot/bar.toml", "w").write((text + more).replace("@RUN", self.dir))
        if reload:
            self.write(f"- reload: {self.msg('reload')}")

    def start_bus(self, kind):
        conf = f"{self.dir}/{kind}.conf"
        open(conf, "w").write(f'<busconfig><type>{kind}</type><auth>EXTERNAL</auth><listen>unix:path={self.dir}/{kind}</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
        self.buses[kind] = spawn(["dbus-daemon", "--nofork", "--config-file", conf], stderr=subprocess.DEVNULL)
        while not os.path.exists(f"{self.dir}/{kind}"):
            time.sleep(0.02)
        while True:
            try:
                Conn(f"{self.dir}/{kind}").close()
                break
            except ConnectionRefusedError:
                time.sleep(0.02)  # Bound, and not listening yet.
        # A bar that called between bind and listen may wait for the socket to
        # appear, for ever: let it appear again.
        os.rename(f"{self.dir}/{kind}", f"{self.dir}/{kind}.new")
        os.rename(f"{self.dir}/{kind}.new", f"{self.dir}/{kind}")
        # Unique names are sorted as text: let all that matter have three digits,
        # as one bar uses a connection more than the other.
        for _ in range(100):
            Conn(f"{self.dir}/{kind}").close()

    def stop_bus(self, kind):
        self.buses[kind].terminate()
        self.buses[kind].wait()
        if os.path.exists(f"{self.dir}/{kind}"):
            os.unlink(f"{self.dir}/{kind}")

    def start(self):
        self.log = open(self.out + ".log", "w")
        self.daemon = spawn([self.exe, "daemon", "--font", FONT], env=self.env, stdout=self.log, stderr=self.log)
        time.sleep(0.8)
        self.raw = open(self.out + ".raw", "w+")
        self.tail = spawn([self.exe, "msg", "subscribe", "module"], stdout=self.raw, stderr=self.raw)
        self.events, self.read = [], 0
        time.sleep(0.1)

    def hear(self):
        """Takes the events so far, while the names still mean who they did."""
        text = open(self.out + ".raw").read()
        self.events.append(self.plain(text[self.read:]))
        self.read = len(text)

    def fake(self, label, kind="session", objects=None):
        f = Thing(f"{self.dir}/{kind}", objects or {})
        f.label = label
        self.names[f.name] = label
        self.fakes.append(f)
        return f

    def plain(self, text):
        return re.sub(r":1\.\d+", lambda m: self.names.get(m[0], ":bar"), text).replace(self.dir, "@RUN")

    def msg(self, *a):
        p = subprocess.run([self.exe, "msg", *a], capture_output=True, text=True, timeout=10)
        return (p.stdout + p.stderr).strip()

    def write(self, line):
        self.said.write(self.plain(line) + "\n")

    def step(self, what, wait=0.3):
        """Waits, then notes all there is to see."""
        time.sleep(wait)
        self.n += 1
        self.write(f"== {self.n} {what}")
        self.hear()
        got = self.msg("query")
        try:
            for m in json.loads(got)["modules"]:
                if m["id"] != "workspaces":
                    self.write(json.dumps(m, ensure_ascii=False, sort_keys=True))
        except (ValueError, KeyError):
            self.write(f"no answer: {got}")
        for f in self.fakes:
            calls, f.calls = f.calls, []
            for path, interface, member, args, sender in calls:
                self.write(f"{f.label} called: {path} {interface}.{member} {json.dumps(args, default=repr)}")
        scoot("screenshot", "--no-cursor", "--out", f"{self.out}-{self.n:02}.png")

    def until(self, module, seconds=40):
        """Waits for the module to show something."""
        for _ in range(seconds * 5):
            for m in json.loads(self.msg("query"))["modules"]:
                if m["id"] == module and (m["text"] or "tooltip" in m):
                    return
            time.sleep(0.2)

    def act(self, *a):
        """Runs an action and notes what is said to it."""
        self.write(f"- {' '.join(a)}: {self.msg('invoke', *a)}")

    def where(self, module, x):
        for o in json.loads(self.msg("layout"))["outputs"]:
            for m in o["modules"]:
                if m["id"] == module:
                    return m["x"] + x
        return 640

    def click(self, module, button="left", x=12):
        at = str(self.where(module, x))
        scoot("pointer", "move", at, "25")
        scoot("pointer", "click", at, "25", "--button", button)
        self.write(f"- {button} click on {module} at {x}")

    def scroll(self, module, by, x=12):
        scoot("pointer", "move", str(self.where(module, x)), "25")
        scoot("pointer", "scroll", "0", str(by))
        self.write(f"- scroll {by} on {module} at {x}")

    def away(self):
        scoot("pointer", "move", "640", "110")

    def told(self):
        return open(self.out + ".raw").read().count("\n")

    def cost(self):
        """Processor time in milliseconds, and what memory is its own, in KB."""
        t = open(f"/proc/{self.daemon.pid}/stat").read().rsplit(")", 1)[1].split()
        kb = [int(l.split()[1]) for l in open(f"/proc/{self.daemon.pid}/status") if l.startswith("RssAnon")][0]
        return (int(t[11]) + int(t[12])) * 1000 // os.sysconf("SC_CLK_TCK"), kb

    def woken(self):
        return sum(int(l.split()[1]) for l in open(f"/proc/{self.daemon.pid}/status") if l.startswith("voluntary"))

    def sockets(self):
        d = f"/proc/{self.daemon.pid}/fd"
        return sum(os.readlink(f"{d}/{f}").startswith("socket") for f in os.listdir(d))

    def end(self):
        if self.daemon:
            alive = self.daemon.poll() is None
            if alive:
                self.msg("kill")
            try:
                code = self.daemon.wait(5)
            except subprocess.TimeoutExpired:
                self.daemon.kill()
                code = "had to be killed"
            self.write(f"== alive {alive}, exit {code}")
            self.tail.terminate()
            self.tail.wait()
            self.hear()
            text = "".join(self.events)
            self.raw.close()
            os.unlink(self.out + ".raw")
            if not self.uneven:
                open(self.out + ".events", "w").write(text)
        for f in self.fakes:
            f.close()
        for b in self.buses.values():
            b.terminate()
            b.wait()
        self.said.close()
        shutil.rmtree(self.dir)


def main():
    os.makedirs(SCRATCH, exist_ok=True)
    shutil.rmtree(DIR, ignore_errors=True)
    os.makedirs(DIR)
    run = tempfile.mkdtemp(prefix="run-", dir=SCRATCH)
    os.environ.update(XDG_RUNTIME_DIR=run, XDG_CONFIG_HOME=run + "/none", SCOOT_SOCKET=run + "/ipc.sock")
    for k in ("DBUS_SESSION_BUS_ADDRESS", "WAYLAND_DISPLAY"):
        os.environ.pop(k, None)
    log = open(run + "/scoot.log", "w")
    screen = spawn([SCOOT, "--headless", "--width", "1280", "--height", "120", "--socket", run + "/ipc.sock"], stdout=log, stderr=log)
    time.sleep(1.5)
    os.environ["WAYLAND_DISPLAY"] = [f for f in os.listdir(run) if re.fullmatch(r"wayland-\d+", f)][0]
    try:
        for scale in os.environ.get("SCALES", "1 1.5").split():
            scoot("output-scale", "1", scale)
            time.sleep(0.4)
            for name, scene in SCENES.items():
                if ONLY and name not in ONLY:
                    continue
                for bar in os.environ.get("BARS", "rust blood again").split():
                    r = Run(bar, scale, name)
                    try:
                        scene(r)
                    finally:
                        r.end()
    finally:
        screen.terminate()
        screen.wait()
        shutil.rmtree(run)


def pixels(a, b):
    p = subprocess.run(f"magick {a} {b} -compose difference -composite txt:- | grep -v '^#' | grep -vc '#000000'", shell=True, capture_output=True, text=True)
    return int(p.stdout or -1)


def compare():
    for other in ("again", "blood"):
        shots = bad = 0
        for f in sorted(os.listdir(DIR)):
            if not f.startswith("rust-"):
                continue
            a, b = f"{DIR}/{f}", f"{DIR}/{other}{f[4:]}"
            if not os.path.exists(b):
                print(f"{other}: {b} is missing")
            elif f.endswith(".png"):
                shots += 1
                if open(a, "rb").read() != open(b, "rb").read() and (n := pixels(a, b)):
                    bad += 1
                    print(f"{other}: {f[5:]}: {n} pixels differ")
            elif open(a).read() != open(b).read():
                d = subprocess.run(["diff", "-U1", a, b], capture_output=True, text=True).stdout.splitlines()[2:]
                print(f"{other}: {f[5:]} differs:")
                print("\n".join("    " + l[:400] for l in d[:60]))
        print(f"{other}: {shots} screenshots, {bad} differ from the Rust bar's", flush=True)


main()
compare()
