#!/usr/bin/env python3
"""wrong-start.py SCOOT PROGRAMS [PICTURES]: whether scootbar, scootlaunch and
scootnotify of the folder PROGRAMS are there although their own file has a wrong
line: they start, name the file and the line on stderr, once, and say so on screen
(PICTURES is a folder for what that looks like); --check still ends with 1; the bar
takes the file when it is mended and told to reload, and keeps what it has when it
is broken again; a file that was named and is not there ends each. In a headless
SCOOT and on a bus of its own. Stops with 1 if one does not."""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import json, os, shutil, signal, stopped, subprocess, sys, tempfile, time

if len(sys.argv) not in (3, 4): sys.exit(__doc__)
SCOOT, PROGRAMS = map(os.path.realpath, sys.argv[1:3])
PICTURES = len(sys.argv) > 3 and os.path.realpath(sys.argv[3])
FONT = os.environ.get("FONT") or os.environ.get("SCOOT_TEST_FONTS", "") + "/dejavu/DejaVuSans.ttf"
if not os.path.exists(FONT): sys.exit("FONT must name a .ttf file, such as DejaVuSans.ttf")
stopped.on_term(); top = tempfile.mkdtemp(prefix="wrong-start-"); kids, faults = [], 0
os.makedirs(top + "/c/scoot"); os.mkdir(top + "/run", 0o700); os.mkdir(top + "/fonts")
shutil.copy(FONT, top + "/fonts/DejaVuSans.ttf")
open(top + "/fonts.conf", "w").write(f"<fontconfig><dir>{top}/fonts</dir></fontconfig>")
env = {k: v for k, v in os.environ.items() if not k.startswith(("SCOOT", "XDG", "WAYLAND", "DISPLAY", "DBUS"))}
env |= {"HOME": top, "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/c", "XDG_DATA_HOME": top, "XDG_STATE_HOME": top + "/state", "XDG_DATA_DIRS": top + "/none",
        "FONTCONFIG_FILE": top + "/fonts.conf", "SCOOT_SOCKET": top + "/s", "DBUS_SESSION_BUS_ADDRESS": f"unix:path={top}/bus", "DBUS_SYSTEM_BUS_ADDRESS": f"unix:path={top}/none", "PULSE_SERVER": f"unix:{top}/none"}

def begin(*a, log="/dev/null"):
    kids.append(subprocess.Popen(a, env=env, stdin=subprocess.DEVNULL, stdout=open(log, "w"), stderr=subprocess.STDOUT)); return kids[-1]
def end(p):
    if p.poll() is None: p.send_signal(signal.SIGTERM)
    try: p.wait(5)
    except subprocess.TimeoutExpired: p.kill(); p.wait()
def run(*a): return subprocess.run(a, env=env, capture_output=True, text=True, timeout=20)
def until(true, seconds=10):
    last = time.time() + seconds
    while time.time() < last:
        if true(): return True
        time.sleep(.05)
    return False
def judge(what, good, more=""):
    global faults
    faults += not good
    print(f"{'ok ' if good else 'BAD'} {what}{'' if good else ': ' + str(more).strip().replace(top, 'DIR')[:400]}", flush=True)
def shot(name=""):
    """What is on screen below a bar."""
    path = f"{PICTURES}/{name}.png" if PICTURES and name else top + "/shot.png"
    run(SCOOT, "msg", "screenshot", "--no-cursor", "--out", path)
    seen = subprocess.run(["magick", path, "-crop", "+0+60", "+repage", "-depth", "8", "rgb:-"], capture_output=True).stdout
    if not seen: sys.exit("no picture of the screen (it takes ImageMagick's magick)")
    return seen

WRONG = {
    "scootbar": ("bar.toml", {"a wrong type": ("left = ['clock']\n[bar]\nheight = 'tall'\n", 3), "an unknown key": ("[bar]\nhight = 30\n", 2), "a wrong word": ("[bar]\nshape = 'round'\n", 2), "a number out of range": ("[bar]\nheight = 0\n", 2),
        "an unknown module": ("left = ['clok']\n", 1), "a torn line": ("[bar\n", 1), "a font that is not there": ("left = ['clock']\n[bar]\nfont = '/nowhere/a.ttf'\n", 3)}),
    "scootlaunch": ("launch.toml", {"a wrong type": ("width_em = 'wide'\n", 1), "an unknown key": ("\nwidth = 5\n", 2), "a number out of range": ("rows = 0\n", 1), "a torn line": ("rows =\n", 1), "a font that is not there": ("rows = 5\nfont = '/nowhere/a.ttf'\n", 0)}),
    "scootnotify": ("notify.toml", {"a wrong type": ("max_live = 'x'\n", 1), "an unknown key": ("\nnothing = 5\n", 2), "a wrong word": ("stack = 'middle'\n", 1), "a number out of range": ("radius = 65\n", 1), "a torn line": ("max_live =\n", 1)}),
}

def tried(name):
    program = f"{PROGRAMS}/{name}"
    file, texts = WRONG[name]; path = f"{top}/c/scoot/{file}"
    start = [program] if name == "scootlaunch" else [program, "daemon"]
    check = [*start, "--check"]
    asked = (lambda: run(program, "msg", "query" if name == "scootbar" else "version").returncode == 0) if name != "scootlaunch" else (lambda: os.path.getsize(log) > 0)
    # What it looks like when nothing is wrong: the bar has nothing below it, the launcher its usual hint.
    usual = None
    if name != "scootnotify":
        log = f"{top}/{name}.log"; open(path, "w").write("")
        p = begin(*start, log=log)
        if name == "scootbar": until(asked)
        time.sleep(1.5); usual = shot(); time.sleep(.7)
        judge(f"{name}, nothing wrong: it is there and says nothing", p.poll() is None and shot() == usual and (usual == empty) == (name == "scootbar"), open(log).read()); end(p)
    for what, (text, line) in texts.items():
        open(path, "w").write(text); log = f"{top}/{name}.log"
        p = begin(*start, log=log); up = until(lambda: p.poll() is not None or asked()) and p.poll() is None
        time.sleep(1.5); up = up and p.poll() is None; said = open(log).read()
        judge(f"{name}, {what}: it is there", up, f"it ended with {p.poll()}: {said}")
        if up:
            seen = shot(f"{name}-{what.replace(' ', '-')}")
            if usual: judge(f"{name}, {what}: it is told on screen", seen not in (usual, empty))
            named = [l for l in said.splitlines() if path in l]
            judge(f"{name}, {what}: said once, with the line", len(named) == 1 and (line == 0 or f"line {line}" in named[0]), said)
        # A font is looked for by the launcher when it opens, not before.
        if line:
            c = run(*check); judge(f"{name}, {what}: --check ends with 1", c.returncode == 1 and (f"line {line}" in c.stderr or "font" in what), f"{c.returncode} {c.stderr}")
        if up and name == "scootbar":
            open(path, "w").write("left = ['clock']\n"); r = run(program, "msg", "reload")
            places = lambda: [m["id"] for m in json.loads(run(program, "msg", "query").stdout).get("modules", [])]
            judge(f"{name}, {what}: mended, it is taken", r.returncode == 0 and places() == ["clock"], f"{r.stdout}{r.stderr}{places()}")
            open(path, "w").write(text); r = run(program, "msg", "reload")
            judge(f"{name}, {what}: broken again, what runs stays", r.returncode != 0 and places() == ["clock"], f"{r.stdout}{r.stderr}{places()}")
        end(p)
    os.unlink(path)
    p = begin(*start, "--config", top + "/gone.toml"); ended = until(lambda: p.poll() is not None, 5)
    # The notifier goes on without: whoever writes to it must be heard.
    judge(f"{name}, a named file that is not there: {'it is there' if name == 'scootnotify' else 'it ends'}", ended != (name == "scootnotify"), p.poll()); end(p)

try:
    open(top + "/bus.conf", "w").write(f'<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path={top}/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
    begin("dbus-daemon", "--nofork", "--config-file", top + "/bus.conf")
    open(top + "/c/scoot/config.toml", "w").write('[tty]\ngpu = "/dev/dri/card9"\n')
    desk = begin(SCOOT, "--headless", "--renderer", "cpu", "--socket", top + "/s", log=top + "/scoot.log")
    if not until(lambda: os.path.exists(top + "/bus") and run(SCOOT, "msg", "outputs").returncode == 0): sys.exit("no compositor: " + open(top + "/scoot.log").read())
    judge("scoot, a card named where none is used: it is there and says so once", open(top + "/scoot.log").read().count("[tty] gpu") == 1)
    env["WAYLAND_DISPLAY"] = next(f for f in sorted(os.listdir(top + "/run")) if f.startswith("wayland-") and not f.endswith(".lock"))
    empty = shot()
    for name in WRONG: tried(name)
finally:
    for k in reversed(kids): end(k)
    shutil.rmtree(top, ignore_errors=True)
print("all are there" if not faults else f"{faults} faults"); sys.exit(faults > 0)
