#!/usr/bin/env python3
"""idle.py SCOOT KIND=PROGRAM...: whether a bar with a clock of minutes, or a locked
screen, sleeps between two minutes. KIND is `bar` or `lock`. A new minute and a
clock that is set wake them, as they should, so a window with either in it is
measured again: a timer of our own hears of both kinds of set. A bar with seconds
must be seen to wake, or the count is worth nothing. In a scoot and folders of its
own; needs SCOOT_TEST_FONTS. Stops with 1 if one wakes."""
import os, shutil, subprocess, sys, tempfile, time

FONT = os.environ.get("SCOOT_TEST_FONTS", "") + "/dejavu/DejaVuSans.ttf"

class ClockWatch:
    """A timer that the kernel cancels when the wall clock is set."""
    def __init__(self):
        self.fd = os.timerfd_create(time.CLOCK_REALTIME, flags=os.TFD_NONBLOCK | os.TFD_CLOEXEC)
        os.timerfd_settime(self.fd, flags=os.TFD_TIMER_ABSTIME | os.TFD_TIMER_CANCEL_ON_SET, initial=2.0 ** 33)
    def was_set(self):
        try: os.read(self.fd, 8); return True
        except BlockingIOError: return False
        except OSError as e:
            if e.errno == 125: return True
            raise
        finally: os.close(self.fd)

def woken(pid):
    n = 0
    for task in os.listdir("/proc/%d/task" % pid):
        with open("/proc/%d/task/%s/status" % (pid, task)) as f: n += sum(int(l.split()[1]) for l in f if l.startswith("voluntary_ctxt"))
    return n

def at_rest(pid, seconds):
    """Wakeups in a window that has no new minute and no set of the clock."""
    for _ in range(4):
        if time.time() % 60 > 45: time.sleep(62 - time.time() % 60)
        minute, clock, last = time.time() // 60, ClockWatch(), woken(pid)
        until = time.time() + 6
        while time.time() < until:
            time.sleep(.5); now = woken(pid)
            if now == last: break
            last = now
        time.sleep(seconds); n = woken(pid) - last
        if not clock.was_set() and time.time() // 60 == minute: return n
    sys.exit("four windows in a row with a new minute or a set of the clock")

def tried(scoot, kind, program, form):
    top = tempfile.mkdtemp(prefix="idle"); kids = []
    env = dict(os.environ, XDG_RUNTIME_DIR=top, XDG_CONFIG_HOME=top + "/f", XDG_STATE_HOME=top + "/s", XDG_CACHE_HOME=top + "/c", HOME=top, SCOOT_SOCKET=top + "/ipc.sock", TZ="UTC",
               DBUS_SESSION_BUS_ADDRESS="unix:path=" + top + "/none", DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + top + "/none")
    for k in ("WAYLAND_DISPLAY", "DISPLAY", "SCOOT_LOOK_STATE"): env.pop(k, None)
    os.makedirs(top + "/f/scoot"); open(top + "/f/scoot/config.toml", "w").close()
    def start(*words, **more): kids.append(subprocess.Popen(words, env=dict(env, **more), stdout=subprocess.DEVNULL, stderr=open(top + "/said", "a"))); return kids[-1]
    try:
        start(scoot, "--headless", "--width", "800", "--height", "300", "--socket", env["SCOOT_SOCKET"])
        for _ in range(200):
            if os.path.exists(top + "/wayland-1") and os.path.exists(env["SCOOT_SOCKET"]): break
            time.sleep(.05)
        words = ["daemon", "--left", "", "--center", "clock", "--right", "", "--clock-format", form] if kind == "bar" else []
        p = start(program, *words, "--font", FONT, WAYLAND_DISPLAY="wayland-1")
        time.sleep(2)
        if p.poll() is not None: sys.exit("%s ended: %s" % (program, open(top + "/said").read()[-600:]))
        # A locker that never locked sleeps well.
        if kind == "lock" and "true" not in subprocess.run([scoot, "msg", "locked"], env=env, capture_output=True, text=True).stdout: sys.exit("%s: not locked, so it proves nothing" % program)
        return at_rest(p.pid, 5)
    finally:
        for k in reversed(kids): k.kill(); k.wait()
        shutil.rmtree(top)

if len(sys.argv) < 3: sys.exit(__doc__)
if not os.path.exists(FONT): sys.exit("SCOOT_TEST_FONTS has no " + FONT)
bad, scoot = False, os.path.realpath(sys.argv[1])
for word in sys.argv[2:]:
    kind, program = word.split("=", 1); program = os.path.realpath(program)
    if kind not in ("bar", "lock"): sys.exit(__doc__)
    n = tried(scoot, kind, program, "%H:%M"); bad |= n != 0
    print("%s: %d wakeups in 5 s at rest" % (word, n), flush=True)
    if kind == "bar":
        n = tried(scoot, kind, program, "%H:%M:%S"); bad |= n < 4
        print("%s with seconds: %d%s" % (word, n, "" if n >= 4 else ": the count is worth nothing"), flush=True)
sys.exit(bad)
