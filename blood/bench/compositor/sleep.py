#!/usr/bin/env python3
"""sleep.py SCOOT [LOCKER [ARGUMENT...]]: is the session locked before the
machine sleeps, whatever logind, the locker and the bus do?

A headless scoot of its own against a pretended logind on a private
dbus-daemon: nothing here can reach the machine's own bus, and nothing sleeps.
LOCKER, if given, is tried as well; nothing is typed at it."""
import os, select, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time
sys.path.append(os.path.dirname(os.path.abspath(__file__)) + "/.."); import stopped
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from fakebus import BUS, Conn, V

NAME, PATH = "org.freedesktop.login1", "/org/freedesktop/login1"
MANAGER, SESSION = NAME + ".Manager", NAME + ".Session"
HERE = os.path.abspath(__file__)


def until(what, seconds=5):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(0.005)
    return False


def running(pid):
    # It may go between two looks, also while it is read.
    try:
        with open(f"/proc/{pid}/stat") as f:
            return f.read().rsplit(")", 1)[1].split()[0] != "Z"
    except (FileNotFoundError, ProcessLookupError):
        return False


class Logind(Conn):
    """Gives delays out and says when the machine falls asleep."""

    def __init__(self, bus, most=5.0, neighbours=()):
        self.most, self.neighbours, self.pipes = most, list(neighbours), []
        super().__init__(bus, self.answer, files=True)
        self.own(NAME)

    def answer(self, path, interface, member, args, sender):
        if member == "Get":
            return "v", (V("t", int(self.most * 1e6)),)
        if member == "Inhibit":
            ours, theirs = os.pipe()
            self.pipes.append(ours)
            pid = self.pid(sender)
            self.row = (*args, os.getuid(), pid)
            return "h", (0,), (theirs,)
        if member == "ListInhibitors":
            return "a(ssssuu)", ([self.row, *self.neighbours],)
        if member == "GetSession":
            return NAME + ".NoSuchSession"
        if member == "GetSessionByPID":
            return "o", ("/org/freedesktop/login1/session/_31",)
        return "org.freedesktop.DBus.Error.UnknownMethod"

    def pid(self, sender):
        # From the reader's own thread nothing can be waited for: any but ours.
        return next((c.pid for c in Desk.all if c.poll() is None), 1)

    def held(self):
        """How many delays are held; those let go of are forgotten."""
        for p in self.pipes[:]:
            if select.select([p], [], [], 0)[0]:
                os.close(p)
                self.pipes.remove(p)
        return len(self.pipes)

    def falls(self, falling=True):
        self.signal(PATH, MANAGER, "PrepareForSleep", "b", (falling,))

    def sleep(self):
        """Falls asleep as logind does: seconds until nobody delays it."""
        start = time.monotonic()
        self.falls()
        until(lambda: self.held() == 0, self.most)
        return time.monotonic() - start


class Desk:
    """A scoot with a bus of its own."""

    all = []

    def __init__(self, scoot, locker, more="", bus=True, sets=True):
        self.dir = tempfile.mkdtemp(prefix="blood-sleep.")
        self.bus, self.daemon = self.dir + "/bus", None
        config = self.dir + "/config.toml"
        with open(config, "w") as f:
            f.write(f"[lock]\ncommand = [{', '.join(repr(x) for x in locker)}]\n{more}")
        if bus:
            self.bus_up()
        self.env = dict(PATH=os.environ["PATH"], HOME=self.dir, XDG_RUNTIME_DIR=self.dir, LANG="C.UTF-8", DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + self.bus, DBUS_SESSION_BUS_ADDRESS="unix:path=" + self.bus)
        if "LOCK_CHECK_PAM" in os.environ:  # bench/probes/lock-check as LOCKER
            self.env["LOCK_CHECK_PAM"] = os.environ["LOCK_CHECK_PAM"]
        if sets:
            self.env["SCOOT_TEST_LOGIND"] = "1"
        self.log = open(self.dir + "/log", "w+")
        self.p = subprocess.Popen([scoot, "--headless", "--width", "640", "--height", "400", "--config", config, "--socket", self.dir + "/ipc"], env=self.env, stderr=self.log, stdout=self.log, preexec_fn=stopped.tied())
        Desk.all.append(self.p)
        assert until(lambda: "scoot is up" in self.said()), self.said()
        self.env["WAYLAND_DISPLAY"] = next(x for x in os.listdir(self.dir) if x.startswith("wayland-") and not x.endswith(".lock"))

    def said(self):
        with open(self.dir + "/log") as f:
            return f.read()

    def bus_up(self):
        self.daemon = subprocess.Popen(["dbus-daemon", "--config-file=" + os.path.dirname(os.path.abspath(__file__)) + "/../bus.conf", "--nofork", "--nopidfile", "--address=unix:path=" + self.bus], stderr=subprocess.DEVNULL, preexec_fn=stopped.tied())
        # Its file is there before it listens.
        def listens():
            with socket.socket(socket.AF_UNIX) as s:
                return s.connect_ex(self.bus) == 0
        assert until(listens), "no bus"

    def bus_down(self):
        self.daemon.kill()
        self.daemon.wait()
        if os.path.exists(self.bus):
            os.unlink(self.bus)

    def ask(self, what):
        s = socket.socket(socket.AF_UNIX)
        s.connect(self.dir + "/ipc")
        s.sendall(what.encode() + b"\n")
        d = b""
        while not d.endswith(b"\n"):
            d += s.recv(4096)
        s.close()
        return d

    def locked(self):
        return b"true" in self.ask('{"type":"locked"}')

    def is_kept(self):
        """Whether a locker of ours has the session: it says so itself."""
        return self.locked() and any(os.path.exists(f"{self.dir}/kept.{x}") for x in self.children())

    def children(self):
        with open(f"/proc/{self.p.pid}/task/{self.p.pid}/children") as f:
            return [int(x) for x in f.read().split() if running(x)]

    def lock(self):
        """A locker that somebody else starts."""
        return subprocess.Popen(LOCKER, env=self.env)

    def spent(self):
        with open(f"/proc/{self.p.pid}/stat") as f:
            ticks = sum(int(x) for x in f.read().rsplit(")", 1)[1].split()[11:13])
        with open(f"/proc/{self.p.pid}/status") as f:
            return ticks, sum(int(x.split()[1]) for x in f if "ctxt_switches" in x)

    def settles(self):
        """What it had to do is done: it slept for half a second."""
        for _ in range(20):
            before = self.spent()
            time.sleep(0.5)
            if self.spent() == before:
                return

    def close(self):
        for pid in self.children():
            os.kill(pid, signal.SIGTERM)
        self.p.terminate()
        code = self.p.wait(5)
        if self.daemon:
            self.bus_down()
        shutil.rmtree(self.dir)
        return code


LOCKER = [sys.executable, HERE, "--locker"]


def locker():
    """Locks without a picture, and opens on SIGUSR1."""
    s = socket.socket(socket.AF_UNIX)
    s.connect(os.environ["XDG_RUNTIME_DIR"] + "/" + os.environ["WAYLAND_DISPLAY"])
    signal.signal(signal.SIGUSR1, lambda *_: (s.sendall(struct.pack("<IHH", 4, 2, 8)), os._exit(0)))
    s.sendall(struct.pack("<IHHI", 1, 1, 12, 2))
    d = b""
    while True:
        while len(d) >= 8 and len(d) >= struct.unpack_from("<H", d, 6)[0]:
            who, what, size = struct.unpack_from("<IHH", d)
            if who == 2 and what == 0:
                number, n = struct.unpack_from("<II", d, 8)
                word = d[16 : 16 + n]
                if word == b"ext_session_lock_manager_v1\0":
                    s.sendall(struct.pack("<IHHII", 2, 0, 24 + len(word), number, n) + word + struct.pack("<II", 1, 3) + struct.pack("<IHHI", 3, 1, 12, 4))
            if who == 4 and what == 0:
                open(f"{os.environ['XDG_RUNTIME_DIR']}/kept.{os.getpid()}", "w").close()
            if who == 4 and what == 1:
                return 3
            d = d[size:]
        more = s.recv(65536)
        if not more:
            return 1
        d += more


bad = 0


def check(what, good, more=""):
    global bad
    bad += not good
    print(("ok    " if good else "WRONG ") + what + (f"  ({more})" if more != "" else ""), flush=True)


def ready(l):
    return until(lambda: l.held() == 1)


def nights(scoot, own):
    d = Desk(scoot, own)
    l = Logind(d.bus)
    check("a delay is held while awake", ready(l))
    for n in range(3):
        took = l.sleep()
        check(f"night {n + 1}: locked, then asleep", d.locked() and took < 2 and len(d.children()) == 1, f"{took * 1000:.0f} ms, locked {d.locked()}, lockers {d.children()}")
        l.falls(False)
        check("awake: locked still, and the next night is waited for", ready(l) and d.locked())
        if own == LOCKER and n < 1:
            os.kill(d.children()[0], signal.SIGUSR1)
            until(lambda: not d.locked() and not d.children())
    took = l.sleep()
    check("locked already: asleep at once", took < 0.2 and len(d.children()) == 1, f"{took * 1000:.0f} ms")
    l.close()
    if bad:
        print(d.said())
    check("scoot ends well", d.close() == 0)


def failing(scoot):
    for name, own, most, low, high in [("fails", ["/bin/sh", "-c", "sleep .1; exit 3"], 5, 0.05, 1.5), ("hangs", ["sleep", "60"], 2, 1.0, 1.95), ("leaves it to nobody", ["true"], 2, 1.0, 1.95)]:
        d = Desk(scoot, own)
        l = Logind(d.bus, most)
        ready(l)
        took = l.sleep()
        check(f"a locker that {name}: locked without it", d.locked() and low < took < high, f"{took * 1000:.0f} ms of {most} s")
        check("... and it is said", "locked without it" in d.said())
        l.falls(False)
        check("... and the next night is waited for", ready(l) and d.locked())
        other = d.lock()
        kept = until(lambda: os.path.exists(f"{d.dir}/kept.{other.pid}"), 10)
        check("... and another locker can take it over and open it", kept and other.poll() is None)
        other.send_signal(signal.SIGUSR1)
        other.wait()
        check("... open", until(lambda: not d.locked(), 10))
        l.close()
        d.close()


def unwanted(scoot):
    for name, own, more in [("no such locker", ["no-such-locker"], ""), ("no locker", [], ""), ("switched off", LOCKER, "before_sleep = false\n")]:
        d = Desk(scoot, own, more)
        l = Logind(d.bus)
        time.sleep(0.4)
        took = l.sleep()
        check(f"{name}: nothing is held", not l.pipes and not d.locked() and took < 0.1)
        l.close()
        d.close()
    d = Desk(scoot, LOCKER, sets=False)
    l = Logind(d.bus)
    time.sleep(0.4)
    check("a headless scoot that is not told to leaves logind alone", not l.calls)
    l.close()
    d.close()


def neighbour(scoot):
    row = ("sleep", "swayidle", "x", "delay", os.getuid(), 1)
    d = Desk(scoot, LOCKER)
    l = Logind(d.bus, neighbours=[row])
    ready(l)
    timer = threading.Timer(0.3, lambda: setattr(d, "other", d.lock()))
    timer.start()
    took = l.sleep()
    check("swayidle locks: no second locker", d.locked() and not d.children() and 0.3 < took < 1, f"{took * 1000:.0f} ms")
    d.other.send_signal(signal.SIGUSR1)
    d.other.wait()
    l.falls(False)
    check("... opened before it woke: locked again", until(d.locked) and ready(l))
    l.close()
    d.close()
    d = Desk(scoot, LOCKER)
    l = Logind(d.bus, neighbours=[row])
    ready(l)
    took = l.sleep()
    check("somebody who delays and does not lock: ours does", d.locked() and 1 < took < 2, f"{took * 1000:.0f} ms")
    l.close()
    d.close()


class Scootlock:
    """A `scootlock` of our own making, which does what `does` says when it is
    started and what `check` says when it is tried."""

    def __init__(self):
        self.dir = tempfile.mkdtemp(prefix="blood-locker.")
        self.path = self.dir + "/scootlock"
        self.does, self.check = "", ""
        with open(self.path, "w") as f:
            f.write(f"""#!/bin/sh
echo "$1" >> {self.dir}/ran
[ "$1" = --check ] && {{ . {self.dir}/check; exit 0; }}
. {self.dir}/does
exec {" ".join(LOCKER)}
""")
        os.chmod(self.path, 0o755)
        self.set("", "")

    def set(self, does=None, check=None):
        for name, text in (("does", does), ("check", check)):
            if text is not None:
                with open(self.dir + "/" + name + ".new", "w") as f:
                    f.write(text + "\n")
                os.rename(self.dir + "/" + name + ".new", self.dir + "/" + name)

    def ran(self):
        """How often it was started to lock."""
        if not os.path.exists(self.dir + "/ran"):
            return 0
        with open(self.dir + "/ran") as f:
            return sum(x != "--check\n" for x in f)

    def close(self):
        shutil.rmtree(self.dir)


def broken(scoot):
    """A locker that does not work is found out while the user is there."""
    s = Scootlock()
    s.set("exit 1", "echo 'scootlock: the password checker does not work'; exit 1")
    d = Desk(scoot, [s.path])
    notes = []
    n = Conn(d.bus, lambda path, interface, member, args, sender: (notes.append(args), ("u", (1,)))[1])
    n.own("org.freedesktop.Notifications")
    l = Logind(d.bus)
    check("a locker that does not work: it is said, once", until(lambda: "the password checker does not work" in d.said()) and d.said().count("cannot lock the session") == 1)
    check("... and the user hears why", until(lambda: notes) and "the password checker does not work" in notes[0][4], notes and notes[0][3])
    until(lambda: l.held() == 0)
    took = l.sleep()
    check("... nothing is held any more, and the session stays open", l.held() == 0 and not d.locked() and took < 0.1 and s.ran() == 0)
    l.falls(False)
    s.set("", "")
    d.p.send_signal(signal.SIGHUP)
    check("put right and read again: a delay is held", ready(l))
    took = l.sleep()
    check("... and the session is locked before it sleeps", d.locked() and s.ran() == 1 and took < 2, f"{took * 1000:.0f} ms")
    n.close()
    l.close()
    d.close()
    s.close()


def outdated(scoot):
    """It is put right while it is still being tried as it was."""
    s = Scootlock()
    s.set("", "echo 'scootlock: it does not work'; exit 1")
    d = Desk(scoot, [s.path])
    l = Logind(d.bus)
    # Once it calls logind it hears of the night, too.
    until(lambda: l.calls and "it does not work" in d.said() and l.held() == 0)
    s.set("", f"> {s.dir}/trying; while [ ! -e {s.dir}/go ]; do sleep .01; done; echo 'scootlock: outdated'; exit 1")
    l.falls(False)
    check("it wakes: the locker is tried again", until(lambda: os.path.exists(s.dir + "/trying")))
    s.set("", "")
    d.ask('{"type":"reload"}')
    time.sleep(0.1)  # It looks at the locker a turn later.
    open(s.dir + "/go", "w").close()
    check("put right and read again during that: a delay is held", ready(l))
    took = l.sleep()
    check("... the session is locked before it sleeps", d.locked() and s.ran() == 1 and took < 2, f"{took * 1000:.0f} ms")
    check("... and nothing is said of how it was", "outdated" not in d.said())
    l.close()
    d.close()
    s.close()


def tried(scoot):
    """The machine is to sleep while nobody knows yet if the locker works."""
    # The locker is started unasked at 40 % of logind's seconds: the first two end well before.
    for name, does, check_, most, low, high, locks in [("works", "", "sleep 1", 10, 0.4, 3.8, True), ("fails", "exit 1", "sleep 1; exit 1", 10, 0.4, 3.8, False), ("hangs", "", "exec sleep 60", 5, 1.8, 3.4, True)]:
        s = Scootlock()
        s.set(does, check_)
        d = Desk(scoot, [s.path])
        l = Logind(d.bus, most)
        check(f"a locker that is being tried, and {name}: a delay is held", ready(l))
        took = l.sleep()
        check("... " + ("locked, then asleep" if locks else "asleep once that is known, and open, as nobody could open it"), d.locked() == locks and s.ran() == locks and low < took < high, f"{took * 1000:.0f} ms, locked {d.locked()}")
        l.close()
        d.close()
        s.close()


def mute(scoot):
    """A locker without a font is used all the same, and that is said."""
    s = Scootlock()
    s.set("", "echo 'scootlock: ready to lock'; echo 'scootlock: warning: no font here'")
    d = Desk(scoot, [s.path])
    notes = []
    n = Conn(d.bus, lambda path, interface, member, args, sender: (notes.append(args), ("u", (1,)))[1])
    n.own("org.freedesktop.Notifications")
    l = Logind(d.bus)
    check("a locker without a font: the user hears of it", until(lambda: notes) and "no font here" in notes[0][4] and "still locks" in notes[0][4], notes and notes[0][3])
    check("... a delay is held all the same", ready(l))
    l.sleep()
    check("... and the session is locked before it sleeps", d.locked() and s.ran() == 1 and "cannot lock the session" not in d.said())
    l.falls(False)
    time.sleep(1)
    check("... and it is said once", len(notes) == 1 and d.said().count("no font here") == 1)
    n.close()
    l.close()
    d.close()
    s.close()


def red(scoot):
    """A locker that worked when it was tried, and then does not."""
    for name, does in [("fails", "exit 1"), ("hangs", "exec sleep 60"), ("locks and dies", f"{' '.join(LOCKER)} & sleep .3; kill -9 $!; exit 1")]:
        s = Scootlock()
        s.set(does)
        d = Desk(scoot, [s.path])
        l = Logind(d.bus, 2)
        ready(l)
        l.sleep()
        check(f"a locker that {name}: shut", d.locked())
        l.falls(False)
        time.sleep(4)
        n = s.ran()
        check("... it is tried again, but not all the time", (1 if name == "hangs" else 3) <= n <= 5 and d.locked(), f"{n} starts in 4 s")
        s.set("")
        start = time.monotonic()
        up = until(lambda: s.ran() > n and d.is_kept(), 13)
        check("... and one that works comes by itself", up and d.locked(), f"{time.monotonic() - start:.1f} s")
        if up:
            time.sleep(0.2)
            for pid in d.children():
                os.kill(pid, signal.SIGUSR1)
            check("... which opens it", until(lambda: not d.locked(), 1))
        l.close()
        d.close()
        s.close()
    s = Scootlock()
    d = Desk(scoot, [s.path])
    l = Logind(d.bus)
    ready(l)
    d.ask('{"type":"action","action":"lock"}')
    check("locked by hand", until(d.is_kept))
    os.kill(d.children()[0], signal.SIGKILL)
    start = time.monotonic()
    check("a locker that is killed: another comes at once, and it was never open", until(lambda: s.ran() == 2 and d.is_kept()) and d.locked(), f"{(time.monotonic() - start) * 1000:.0f} ms")
    # From here on only somebody who is there makes it sooner.
    s.set("exit 1")
    os.kill(d.children()[0], signal.SIGKILL)
    time.sleep(8)
    n, before = s.ran(), d.spent()
    time.sleep(3)
    after = d.spent()
    check("red: at rest", after[1] - before[1] <= 6 and after[0] - before[0] <= 1, f"{after[0] - before[0]} ticks, woken {after[1] - before[1]} times in 3 s, {n} starts so far")
    s.set("")
    start = time.monotonic()
    l.falls(False)
    check("it wakes: a locker comes at once", until(d.is_kept, 1), f"{(time.monotonic() - start) * 1000:.0f} ms")
    s.set("exit 1")
    os.kill(d.children()[0], signal.SIGKILL)
    time.sleep(8)
    s.set("")
    start = time.monotonic()
    d.ask('{"type":"key","keys":"a"}')
    check("a key is pressed: a locker comes at once", until(d.is_kept, 1), f"{(time.monotonic() - start) * 1000:.0f} ms")
    l.close()
    check("scoot ends well", d.close() == 0)
    s.close()


def losses(scoot):
    d = Desk(scoot, LOCKER, bus=False)
    d.settles()
    before = d.spent()
    time.sleep(3)
    after = d.spent()
    check("no bus: at rest", after[0] == before[0] and after[1] - before[1] <= 1, f"{after[0] - before[0]} ticks, woken {after[1] - before[1]} times in 3 s")
    d.bus_up()
    time.sleep(0.3)
    l = Logind(d.bus)
    check("the bus comes, then logind: a delay is held", ready(l))
    d.settles()  # It has yet to read the last answers.
    before = d.spent()
    time.sleep(5)
    after = d.spent()
    check("with one: at rest", after[0] == before[0] and after[1] - before[1] <= 1, f"{after[0] - before[0]} ticks, woken {after[1] - before[1]} times in 5 s")
    l.falls()
    time.sleep(0.02)
    d.bus_down()
    check("the bus goes in the night: locked all the same", until(d.locked, 2) and until(lambda: l.held() == 0, 2))
    l.close()
    d.bus_up()
    l = Logind(d.bus)
    check("... and back: the next night is waited for", ready(l))
    l.release(NAME)
    check("logind goes: its delay is let go of", until(lambda: l.held() == 0, 1))
    l.own(NAME)
    check("... and another comes", ready(l))
    l.close()
    d.close()


def strangers(scoot):
    d = Desk(scoot, LOCKER)
    l = Logind(d.bus)
    ready(l)
    x = Conn(d.bus)
    names = [n for n in x.call(BUS, "/org/freedesktop/DBus", BUS, "ListNames")[0] if n.startswith(":")]
    for name in names:
        for member, path, sig, args in [("PrepareForSleep", PATH, "b", (True,)), ("Lock", PATH + "/session/_31", "", ())]:
            x.send(4, [(1, V("o", path)), (2, V("s", MANAGER if args else SESSION)), (3, V("s", member)), (6, V("s", name))], sig, args)
    time.sleep(0.5)
    check("what others say of the night is not believed", not d.locked() and l.held() == 1 and not d.children())
    # A bus that passes on nonsense from logind itself.
    for sig, args in [("s", ("true",)), ("bb", (True, True)), ("", ()), ("ay", (b"x" * 100_000,))]:
        l.signal(PATH, MANAGER, "PrepareForSleep", sig, args)
    l.signal(PATH + "/x", MANAGER, "PrepareForSleep", "b", (True,))
    time.sleep(0.3)
    check("nor is nonsense", not d.locked() and l.held() == 1 and d.p.poll() is None)
    x.close()
    l.close()
    d.close()


if __name__ == "__main__":
    if sys.argv[1] == "--locker":
        sys.exit(locker())
    scoot = os.path.abspath(sys.argv[1])
    if not os.access(scoot, os.X_OK):
        sys.exit(f"sleep.py: no program {scoot}")
    nights(scoot, LOCKER)
    if sys.argv[2:]:
        nights(scoot, sys.argv[2:])
    for f in (failing, unwanted, broken, outdated, tried, mute, red, neighbour, losses, strangers):
        f(scoot)
    print("all as it should be" if not bad else f"{bad} WRONG")
    sys.exit(bad != 0)
