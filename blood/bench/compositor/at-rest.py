#!/usr/bin/env python3
"""at-rest.py SCOOT SCOOTBAR SCOOTNOTIFY SCOOTLAUNCH: what comes to a pointer that rests is not
pointed at. A bar lights nothing and tells no tip, a popup lights no row, cards have
their time and go; but all of them take a press at once, and light up, wait or tell
once the pointer moves. A stack that gets shorter under a hand does not lose it, at
the top and at the bottom. The launcher's keys choose, wherever the pointer is. In a
headless scoot, folders and a bus of its own; FONT is a .ttf file. ONLY=bar, cards or
list for one of them. Stops with 1 if something is not so."""
import atexit, json, os, re, shutil, subprocess, sys, tempfile, time
SCOOT, BAR, NOTIFY, LAUNCH = sys.argv[1:5]
HERE = os.path.dirname(os.path.abspath(__file__)); FONT = os.environ["FONT"]; ONLY = os.environ.get("ONLY", "bar cards list")
top = tempfile.mkdtemp(prefix="blood-rest-"); kids, bad = [], []
@atexit.register
def end():
    for k in reversed(kids): k.kill(); k.wait()
    shutil.rmtree(top, True)
for d in ("run", "cfg/scoot", "data"): os.makedirs(top + "/" + d)
os.chmod(top + "/run", 0o700)
sock = top + "/run/ipc.sock"; bus = "unix:path=" + top + "/bus"
env = dict(PATH=os.environ["PATH"], HOME=top, LANG="C.UTF-8", XDG_RUNTIME_DIR=top + "/run", XDG_CONFIG_HOME=top + "/cfg", XDG_DATA_HOME=top + "/data", XDG_DATA_DIRS=top, XDG_STATE_HOME=top + "/state", XDG_CACHE_HOME=top + "/cache", SCOOT_SOCKET=sock,
           DBUS_SESSION_BUS_ADDRESS=bus, DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + top + "/none", PULSE_SERVER="unix:" + top + "/pulse")
log = open(os.environ.get("LOG", top + "/log"), "w")
def spawn(*a): kids.append(subprocess.Popen(a, env=env, stdout=log, stderr=log)); return kids[-1]
def stop(p): p.terminate(); p.wait(); kids.remove(p)
def until(what, true, seconds=10):
    end = time.time() + seconds
    while not true():
        if time.time() > end: sys.exit("never came: " + what)
        time.sleep(.03)
def run(*a): return subprocess.run([str(x) for x in a], env=env, capture_output=True, text=True, timeout=20)
def msg(*a): return run(SCOOT, "msg", *a).stdout
def shot(): msg("screenshot", "--no-cursor", "--out", top + "/p.png"); return open(top + "/p.png", "rb").read()
def move(x, y): msg("pointer", "move", x, y)
def press(button="left"): msg("pointer", "button", button, "press"); msg("pointer", "button", button, "release")
def check(what, so):
    if not so: bad.append(what)
    print("%s %s" % ("ok " if so else "BAD", what), flush=True)

open(top + "/bus.conf", "w").write('<busconfig><type>session</type><auth>EXTERNAL</auth><listen>%s</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' % bus)
spawn("dbus-daemon", "--nofork", "--config-file", top + "/bus.conf"); until("the bus", lambda: os.path.exists(top + "/bus"))
open(top + "/cfg/scoot/config.toml", "w").close()
spawn(SCOOT, "--headless", "--width", "1000", "--height", "700", "--socket", sock); until("scoot", lambda: '"version"' in msg("version") or os.path.exists(sock)); time.sleep(.5)
env["WAYLAND_DISPLAY"] = [f for f in os.listdir(top + "/run") if re.match(r"wayland-\d+$", f)][0]

def bar():
    p = spawn(BAR, "daemon", "--font", FONT); until("the bar", lambda: '"volume"' in run(BAR, "msg", "layout").stdout); time.sleep(.4)
    m = next(m for o in json.loads(run(BAR, "msg", "layout").stdout)["outputs"] for m in o["modules"] if m["id"] == "volume")
    return p, m["x"] + m["width"] // 2, m["y"] + m["height"] // 2, m["y"] + m["height"]

if "bar" in ONLY:
    open(top + "/cfg/scoot/bar.toml", "w").write('left = []\ncenter = ["volume"]\nright = []\n[bar]\nheight = 32\n[volume]\nmax-volume = 150\non-right-click = "popup"\n')
    spawn("perl", HERE + "/../bar/pulse.pl", top + "/pulse", top + "/asked"); until("the sound", lambda: os.path.exists(top + "/pulse"))
    move(500, 400); p, x, y, low = bar(); plain = shot()
    move(x, y); time.sleep(.2); lit = shot(); check("a module that is pointed at lights up", lit != plain)
    time.sleep(.8); tip = shot(); check("and tells its tip", tip != lit)
    move(500, 400); stop(p); move(x, y); p, *_ = bar(); time.sleep(.8)
    check("a bar that comes to the pointer lights nothing and tells no tip", shot() == plain)
    move(x, y); time.sleep(.2); check("until that is told to go where it is", shot() == lit)
    move(500, 400); stop(p); move(x, y); p, *_ = bar(); move(x + 1, y); time.sleep(.2); check("or a pixel on", shot() == lit)
    move(500, 400); stop(p); move(x, y); p, *_ = bar(); press("right"); time.sleep(.5)
    check("it can be pressed before that", shot() != plain)
    msg("key", "Escape"); time.sleep(.5); move(500, 400); time.sleep(.3); check("(all is as it was)", shot() == plain)
    stop(p); move(x, y); p, *_ = bar(); press("right"); time.sleep(.5); msg("key", "Escape"); time.sleep(.3); move(x + 1, y); time.sleep(.9)
    check("what was pressed tells no tip, though the pointer moves", shot() == lit)
    move(500, 400); time.sleep(.3); move(x, y); time.sleep(.9); check("until that has been away", shot() == tip); move(500, 400); time.sleep(.3)
    # Its third row is a button.
    row = low + 6 + 27 * 2 + 13
    run(BAR, "msg", "invoke", "volume", "popup"); time.sleep(.5); popup = shot(); move(x, row); time.sleep(.2); on = shot(); check("a row that is pointed at lights up", on != popup)
    move(500, 600); run(BAR, "msg", "invoke", "volume", "popup"); time.sleep(.5); move(x, row); time.sleep(.2)
    if shot() != plain: sys.exit("the popup did not close")
    run(BAR, "msg", "invoke", "volume", "popup"); time.sleep(.5); check("a popup that comes to the pointer lights no row", shot() == popup)
    press(); time.sleep(.3); check("and its row can be pressed", shot() not in (popup, plain))
    stop(p)

def note(ms=0, words="b"): return int(run("busctl", "--address=" + bus, "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "--", "a", "0", "", "s", words, "0", "0", str(ms)).stdout.split()[1])
def cards(): return [n["id"] for n in json.loads(run(NOTIFY, "msg", "list", "--json").stdout)["notifications"]]

if "cards" in ONLY:
    for place in ("top-right", "bottom-right"):
        open(top + "/cfg/scoot/notify.toml", "w").write('anchor = "%s"\n' % place)
        move(20, 350); p = spawn(NOTIFY, "daemon", "--font", FONT); until("scootnotify", lambda: run(NOTIFY, "msg", "version").returncode == 0)
        x, near = 850, (lambda d: d if place[0] == "t" else 699 - d)
        note(600); time.sleep(.3); check(place + ": a card is there", len(cards()) == 1); time.sleep(1.2); check(place + ": and goes when its time is over", cards() == [])
        move(x, near(40)); note(700); time.sleep(1.6); check(place + ": so does one that comes to the pointer", cards() == [])
        note(700); time.sleep(.3); move(x + 1, near(40)); time.sleep(1.2); check(place + ": one that is pointed at waits", len(cards()) == 1)
        move(20, 350); time.sleep(1.4); check(place + ": until the pointer goes", cards() == [])
        move(x, near(40)); note(5000); time.sleep(.5); press("right"); time.sleep(.5); check(place + ": one that came to the pointer can be pressed", cards() == [])
        # The far end of three, of which two go.
        move(20, 350); ids = [note(4000) for _ in range(3)]; time.sleep(.6)
        move(x, near(40)); time.sleep(.1); move(x, near(150)); time.sleep(.1)
        for i in ids[:2]: run(NOTIFY, "msg", "dismiss", i)
        time.sleep(4.6); check(place + ": a stack that gets shorter under a hand stays held", cards() == ids[2:])
        move(x + 1, near(150)); time.sleep(.6); move(20, 350); time.sleep(4.4); check(place + ": until that goes", cards() == [])
        stop(p)
if "list" in ONLY:
    def choose(at, *then):
        """What the launcher prints: it opens with the pointer at rest there."""
        move(*at); p = subprocess.Popen([LAUNCH, "--dmenu", "--font", FONT], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True); kids.append(p)
        p.stdin.write("alpha\nbeta\ngamma\n"); p.stdin.close(); time.sleep(.5)
        for t in then: t(); time.sleep(.1)
        until("a choice", lambda: p.poll() is not None); kids.remove(p); return p.stdout.read().strip()
    third = next(((500, y) for y in range(300, 460, 10) if choose((500, y), press, lambda: msg("key", "Escape")) == "gamma"), None)
    check("a click takes a line that came to the pointer", third is not None)
    if third:
        enter = lambda: msg("key", "Return")
        check("Enter does not", choose(third, enter) == "alpha")
        check("nor when others are listed there", choose(third, lambda: msg("type", "a"), enter) == "alpha")
        check("nor once the pointer moves", choose(third, lambda: move(501, third[1]), enter) == "alpha")
print("%d not so" % len(bad)); sys.exit(1 if bad else 0)
