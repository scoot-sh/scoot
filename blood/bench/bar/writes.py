"""writes.py SCOOT DIR...: how often each program writes to the compositor for what
people commonly do. Each DIR holds programs of one build (scootbar, scootlaunch,
scootnotify, scootbg, scootlock; what is not there is left out). Counts with strace,
on a compositor, a bus and folders of its own. The lock is typed into, never asked
to check. FONT names a font. Prints one row for each action, one column for each DIR."""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import atexit, os, re, shutil, signal, stopped, subprocess, sys, tempfile, time

SCOOT, DIRS = os.path.realpath(sys.argv[1]), [os.path.abspath(d) for d in sys.argv[2:]]
FONT = os.environ["FONT"]
TOP = tempfile.mkdtemp(prefix="blood-writes-")
RUN = TOP + "/run"
started, seen = [], {}

BAR = """left = ["workspaces"]
center = ["volume"]
right = ["clock"]
[clock]
format = "x"
[volume]
on-right-click = "popup"
"""


@atexit.register
def clean():
    for p in reversed(started):
        if p.poll() is None:
            p.terminate()
            try:
                p.wait(3)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
    shutil.rmtree(TOP, ignore_errors=True)


stopped.on_term()


def spawn(*a, **k):
    started.append(subprocess.Popen(a, stdout=subprocess.DEVNULL, stderr=open(TOP + "/log", "a"), **k))
    return started[-1]


def run(*a):
    return subprocess.run([str(x) for x in a], capture_output=True, text=True).stdout


def scoot(*a):
    return run(SCOOT, "msg", *a)


def key(*names):
    for n in names:
        scoot("key", n)
        time.sleep(0.12)


class Traced:
    """A program whose writes are noted."""

    def __init__(self, column, name, *args):
        self.column, self.name, self.trace = column, name, f"{TOP}/{name}.trace"
        self.exe, self.last = f"{DIRS[column]}/{name}", 0
        self.tracer = spawn("strace", "-f", "-qq", "-e", "trace=connect,sendmsg,sendto", "-o", self.trace, self.exe, *args)
        time.sleep(1.5)
        self.note("starts")

    def writes(self):
        fds, n = set(), 0
        for line in open(self.trace):
            m = re.match(r"(\d+) +(connect|sendmsg|sendto)\((\d+)", line)
            if not m or " = -1" in line:
                continue
            # A child has numbers of its own.
            fd = (m[1], m[3])
            if m[2] == "connect":
                # The lock hides its memory: only the length of the path is seen.
                ours = "/wayland-" in line or re.search(rf"\(\d+, 0x[0-9a-f]+, {len(RUN) + len('/' + os.environ['WAYLAND_DISPLAY']) + 3}\)", line)
                fds.add(fd) if ours else fds.discard(fd)
            elif fd in fds:
                n += 1
        return n

    def note(self, what, times=1):
        time.sleep(0.4)
        # A launcher that Escape closed ends with 1.
        if self.tracer.poll() is not None and what != "closed":
            sys.exit(f"{self.exe} ended with {self.tracer.returncode} before {what!r}: " + open(TOP + "/log").read()[-400:])
        n = self.writes()
        seen.setdefault((self.name, what), {})[self.column] = (n - self.last) / times
        self.last = n

    def end(self):
        """Ends the program, by the number it was started under."""
        if self.tracer.poll() is None:
            for k in open(f"/proc/{self.tracer.pid}/task/{self.tracer.pid}/children").read().split():
                os.kill(int(k), signal.SIGTERM)
            self.tracer.wait(5)


def bar(c):
    open(RUN + "/cfg/scoot/bar.toml", "w").write(BAR)
    sound = spawn("perl", os.path.dirname(os.path.abspath(__file__)) + "/pulse.pl", RUN + "/pulse/native", TOP + "/asked")
    time.sleep(0.3)
    b = Traced(c, "scootbar", "daemon", "--font", FONT)
    for _ in range(10):
        # Opens it, and the next time closes it.
        run(b.exe, "msg", "invoke", "volume", "popup")
        time.sleep(0.2)
    b.note("a popup opened and closed", 5)
    for i in range(10):
        run(b.exe, "msg", "invoke", "volume", "set", 20 + i)
        time.sleep(0.15)
    b.note("the volume changed", 10)
    b.end()
    sound.terminate()
    sound.wait()


def launcher(c):
    b = Traced(c, "scootlaunch", "--font", FONT)
    key(*"abcabc")
    b.note("a letter typed", 6)
    key("ctrl+u")
    b.note("the line emptied")
    key("Escape")
    b.note("closed")
    b.end()


def notify(c):
    b = Traced(c, "scootnotify", "daemon")
    for i in range(4):
        run("busctl", "--address=" + os.environ["DBUS_SESSION_BUS_ADDRESS"], "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "--", "app", 0, "", f"Summary {i}", "A body", 0, 0, 0)
        time.sleep(0.6)
    b.note("a card comes", 4)
    b.end()


def background(c):
    b = Traced(c, "scootbg", "daemon", "--no-restore")
    for i in range(6):
        run(b.exe, "set", "#224466" if i % 2 else "#664422")
        time.sleep(0.2)
    b.note("another color", 6)
    for i in range(4):
        run(b.exe, "set", f"{TOP}/{'ab'[i % 2]}.png")
        time.sleep(0.4)
    b.note("another picture", 4)
    b.end()


def lock(c):
    b = Traced(c, "scootlock", "--font", FONT)
    if "true" not in scoot("locked"):
        sys.exit(f"{b.exe} did not lock")
    key(*"abcdef")
    b.note("a letter typed", 6)
    key("Escape")
    b.note("the line emptied")
    b.end()


for d in ("cfg/scoot", "pulse", "state", "none"):
    os.makedirs(f"{RUN}/{d}")
os.chmod(RUN, 0o700)
for k in ("WAYLAND_DISPLAY", "DISPLAY"):
    os.environ.pop(k, None)
bus = f"unix:path={RUN}/bus"
os.environ.update(HOME=RUN, XDG_RUNTIME_DIR=RUN, XDG_CONFIG_HOME=RUN + "/cfg", XDG_STATE_HOME=RUN + "/state", XDG_CACHE_HOME=RUN + "/none", XDG_DATA_HOME=RUN + "/none", XDG_DATA_DIRS=RUN + "/none", SCOOT_SOCKET=RUN + "/ipc.sock", PULSE_SERVER=f"unix:{RUN}/pulse/native", DBUS_SESSION_BUS_ADDRESS=bus, DBUS_SYSTEM_BUS_ADDRESS=f"unix:path={RUN}/none/bus")
open(TOP + "/bus.conf", "w").write(f'<busconfig><type>session</type><auth>EXTERNAL</auth><listen>{bus}</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
for name, color in (("a", "red"), ("b", "blue")):
    subprocess.run(["magick", "-size", "1280x800", f"gradient:{color}-white", f"{TOP}/{name}.png"], check=True)
spawn("dbus-daemon", "--nofork", "--config-file", TOP + "/bus.conf")
spawn(SCOOT, "--headless", "--width", "1280", "--height", "800", "--socket", RUN + "/ipc.sock")
time.sleep(1.5)
os.environ["WAYLAND_DISPLAY"] = [f for f in os.listdir(RUN) if re.fullmatch(r"wayland-\d+", f)][0]
for name, what in (("scootbar", bar), ("scootlaunch", launcher), ("scootnotify", notify), ("scootbg", background), ("scootlock", lock)):
    for c, d in enumerate(DIRS):
        if os.path.exists(f"{d}/{name}"):
            what(c)
print(f"{'':42}" + "".join(f"{os.path.basename(d):>10}" for d in DIRS))
for (name, what), row in seen.items():
    print(f"{name:12}{what:30}" + "".join(f"{row[c]:10.1f}" if c in row else f"{'-':>10}" for c in range(len(DIRS))))
