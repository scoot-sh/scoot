"""popups.py DIR RUST_BAR BLOOD_BAR SCOOT [SCENE...]: both bars' popups, tooltips
and toasts through the same steps, by pointer, keys and control socket, beside a
played sound server, logind and tray on buses only this script starts. Compares
what is seen (pixels), said (msg), logged, and asked of the played programs. The
Rust bar runs twice, the second time as the control. SCALES and BARS narrow it;
SCREEN has more options for the compositor, such as "--height 200". LOOK=afterglow
puts a look of the folder LOOKS on both bars, by WEAR, a `scoot` that knows `look`."""
import atexit, json, os, re, shutil, signal, subprocess, sys, tempfile, time
from fakebus import Conn, Thing
from popup_odd_scenes import ODD
from popup_scenes import SCENES as USUAL

SCENES = USUAL | ODD
if "WEAR" in os.environ:
    from popup_look_scene import LOOKS_SCENES
    SCENES |= LOOKS_SCENES

DIR, RUST, BLOOD, SCOOT = sys.argv[1:5]
ONLY = sys.argv[5:]
HERE = os.path.dirname(os.path.abspath(__file__))
SCRATCH = tempfile.mkdtemp(prefix="blood-popups-try-")
atexit.register(shutil.rmtree, SCRATCH, True)
FONT = os.environ.get("FONT") or sys.exit("FONT must name a .ttf file, such as DejaVuSans.ttf")
STARTED = []


def spawn(*a, **k):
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
    subprocess.run([SCOOT, "msg", *map(str, a)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


class Run:
    """One bar through one scene."""

    scoot = staticmethod(scoot)

    def __init__(self, bar, scale, scene):
        self.exe, self.scale = BLOOD if bar == "blood" else RUST, float(scale)
        self.out, self.n = f"{DIR}/{bar}-{scale}-{scene}", 0
        self.dir = tempfile.mkdtemp(prefix="run-", dir=SCRATCH)
        self.said = open(self.out + ".said", "w")
        self.names, self.fakes, self.daemon, self.sound = {}, [], None, None
        os.makedirs(self.dir + "/cfg/scoot")
        os.makedirs(self.dir + "/pulse")
        for kind in ("session", "system"):
            conf = f"{self.dir}/{kind}.conf"
            open(conf, "w").write(f'<busconfig><type>{kind}</type><auth>EXTERNAL</auth><listen>unix:path={self.dir}/{kind}</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
            spawn(["dbus-daemon", "--nofork", "--config-file", conf], stderr=subprocess.DEVNULL)
            while True:
                try:
                    Conn(f"{self.dir}/{kind}").close()
                    break
                except OSError:
                    time.sleep(0.02)
        self.env = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=f"unix:path={self.dir}/session", DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={self.dir}/system", PULSE_SERVER=f"unix:{self.dir}/pulse/native", XDG_CONFIG_HOME=self.dir + "/cfg", XDG_DATA_HOME=self.dir + "/data", XDG_DATA_DIRS=self.dir + "/more")
        self.away()

    def plain(self, text):
        return re.sub(r":1\.\d+", lambda m: self.names.get(m[0], ":bar"), text).replace(self.dir, "@RUN")

    def write(self, line):
        self.said.write(self.plain(line) + "\n")
        self.said.flush()

    def wear(self, look):
        """Puts a look where a config with a `look.layer` of @RUN/worn.toml reads it."""
        env = dict(self.env, SCOOT_LOOK_STATE=self.dir + "/state", SCOOT_LOOKS_DIR=os.path.abspath(os.environ["LOOKS"]), SCOOT_SOCKET=self.dir + "/none", HOME=self.dir)
        env.pop("WAYLAND_DISPLAY", None)
        p = subprocess.run([os.environ["WEAR"], "look", "apply", look, "--no-toolkit"], env=env, capture_output=True, text=True)
        layer = self.dir + "/state/look/bar.toml"
        if not os.path.exists(layer):
            sys.exit(f"no look {look}: {p.stdout}{p.stderr}")
        shutil.copyfile(layer, self.dir + "/worn.toml")

    def config(self, text, reload=False):
        if os.environ.get("LOOK"):
            self.wear(os.environ["LOOK"])
            text += '\n[look]\nlayer = "@RUN/worn.toml"\n'
        open(self.dir + "/cfg/scoot/bar.toml", "w").write(text.replace("@RUN", self.dir))
        if reload:
            self.write(f"- reload: {self.msg('reload')}")

    def start(self, wait=0.7):
        self.log = open(self.out + ".log", "w")
        self.daemon = spawn([self.exe, "daemon", "--font", FONT], env=self.env, stdout=self.log, stderr=self.log)
        time.sleep(wait)

    def play_sound(self):
        self.pulse = self.dir + "/pulse/native"
        self.sound = spawn(["perl", HERE + "/pulse.pl", self.pulse, self.out + ".asked"])
        time.sleep(0.2)

    def level(self, what):
        open(self.pulse + ".new", "w").write(what + "\n")
        os.rename(self.pulse + ".new", self.pulse + ".do")

    def fake(self, label, kind="session", objects=None, serve=None):
        f = Thing(f"{self.dir}/{kind}", objects or {})
        if serve:
            f.serve = serve
        f.label = label
        self.names[f.name] = label
        self.fakes.append(f)
        return f

    def msg(self, *a):
        p = subprocess.run([self.exe, "msg", *map(str, a)], capture_output=True, text=True, timeout=10, env=self.env)
        return (p.stdout + p.stderr).strip() + f" [{p.returncode}]"

    def ask(self, *a):
        self.write(f"- {' '.join(map(str, a))}: {self.msg(*a)}")

    def step(self, what, wait=0.3):
        """Waits, then notes all there is to see."""
        time.sleep(wait)
        if self.daemon.poll() is not None:
            sys.exit(f"{self.out}: no bar to be seen at {what!r}, it ended with {self.daemon.returncode}")
        self.n += 1
        self.write(f"== {self.n} {what}")
        got = self.msg("query").rsplit(" [", 1)[0]
        try:
            for m in json.loads(got)["modules"]:
                if m["id"] not in ("workspaces", "clock"):
                    self.write(json.dumps(m, ensure_ascii=False, sort_keys=True))
        except (ValueError, KeyError):
            self.write(f"no answer: {got}")
        for f in self.fakes:
            calls, f.calls = f.calls, []
            for path, interface, member, args, _ in calls:
                self.write(f"{f.label} called: {path} {interface}.{member} {json.dumps(args, default=repr)}")
        scoot("screenshot", "--no-cursor", "--out", f"{self.out}-{self.n:02}.png")

    def module(self, name):
        """The middle of a module, and the bar's lower and upper edge."""
        for o in json.loads(self.msg("layout").rsplit(" [", 1)[0])["outputs"]:
            for m in o["modules"]:
                if m["id"] == name:
                    return m["x"] + m["width"] // 2, m["y"] + m["height"], m["y"]
        return 640, 0, 0

    def on(self, name):
        x, low, top = self.module(name)
        scoot("pointer", "move", x, (low + top) // 2)

    def click(self, name, button="left"):
        x, low, top = self.module(name)
        scoot("pointer", "click", x, (low + top) // 2, button)

    def row(self, name, i, dx=0, edge=6, tall=27):
        """Moves onto row `i` of the popup under a module in the middle."""
        x, low, _ = self.module(name)
        scoot("pointer", "move", x + dx, int(low + edge + tall * (i + 0.5)))

    def button(self, how, which="left"):
        scoot("pointer", "button", which, how)
        time.sleep(0.08)

    def tap(self):
        self.button("press")
        self.button("release")

    def key(self, *names):
        for k in names:
            scoot("key", k)
            time.sleep(0.05)

    def wheel(self, by):
        scoot("pointer", "scroll", 0, by)

    def away(self):
        scoot("pointer", "move", 200, 420)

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
            self.log.close()
            text = self.plain(open(self.out + ".log").read())
            open(self.out + ".log", "w").write(text)
        for f in self.fakes:
            f.close()
        stop_some()
        self.said.close()
        shutil.rmtree(self.dir)


def stop_some():
    """Ends all but the compositor, which was started first."""
    while len(STARTED) > 1:
        p = STARTED.pop()
        if p.poll() is None:
            p.terminate()
            p.wait()


def main():
    shutil.rmtree(DIR, ignore_errors=True)
    os.makedirs(DIR)
    on_a_screen(every_scene)


def every_scene():
    for scale in os.environ.get("SCALES", "1 1.5 2").split():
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


def on_a_screen(what):
    """Does `what` beside a compositor of our own."""
    os.makedirs(SCRATCH, exist_ok=True)
    run = tempfile.mkdtemp(prefix="scoot-", dir=SCRATCH)
    os.environ.update(XDG_RUNTIME_DIR=run, XDG_CONFIG_HOME=run + "/none", SCOOT_SOCKET=run + "/ipc.sock")
    for k in ("DBUS_SESSION_BUS_ADDRESS", "DBUS_SYSTEM_BUS_ADDRESS", "WAYLAND_DISPLAY"):
        os.environ.pop(k, None)
    log = open(run + "/scoot.log", "w")
    screen = spawn([SCOOT, "--headless", "--width", "1280", "--height", "900", "--socket", run + "/ipc.sock", *os.environ.get("SCREEN", "").split()], stdout=log, stderr=log)
    time.sleep(1.5)
    os.environ["WAYLAND_DISPLAY"] = [f for f in os.listdir(run) if re.fullmatch(r"wayland-\d+", f)][0]
    try:
        what()
    finally:
        screen.terminate()
        screen.wait()
        shutil.rmtree(run)


def pixels(a, b):
    """How many pixels differ, by however little. (`compare -metric AE` weighs them.)"""
    p = subprocess.run(["magick", a, b, "-alpha", "off", "-compose", "difference", "-composite", "-separate", "-evaluate-sequence", "max", "-threshold", "0", "-format", "%[fx:mean*w*h]", "info:"], capture_output=True, text=True)
    return round(float(p.stdout or -1))


def compare():
    for other in ("again", "blood"):
        shots = bad = texts = odd = 0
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
            else:
                texts += 1
                if open(a).read() != open(b).read():
                    odd += 1
                    d = subprocess.run(["diff", "-U1", a, b], capture_output=True, text=True).stdout.splitlines()[2:]
                    print(f"{other}: {f[5:]} differs:")
                    print("\n".join("    " + l[:300] for l in d[:40]))
        print(f"{other}: {shots} screenshots, {bad} differ; {texts} texts, {odd} differ", flush=True)


if __name__ == "__main__":
    main()
    compare()
