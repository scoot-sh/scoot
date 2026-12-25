#!/usr/bin/env python3
"""launch-ends.py RUST BLOOD: how both launchers end when something is missing,
when a second one comes and when the compositor goes: exit code and words.
SCOOT names the compositor, PANEL_FONT a font."""
import os, re, shutil, socket, subprocess, sys, tempfile, time
rust, blood = sys.argv[1:3]; S = os.path.expanduser(os.environ.get("SCOOT", "~/bar-rust-target/release/scoot"))
top = tempfile.mkdtemp(prefix="blood-panel-ends-"); FONT = os.environ["PANEL_FONT"]
for d in ("run", "cfg/scoot", "data/applications", "state", "cache"): os.makedirs(top + "/" + d)
os.chmod(top + "/run", 0o700); open(top + "/cfg/scoot/config.toml", "w").close(); open(top + "/bad.toml", "w").write("rows = 0\n"); open(top + "/no.ttf", "w").write("no")
open(top + "/data/applications/a.desktop", "w").write("[Desktop Entry]\nType=Application\nName=A\nExec=true\n")
open(top + "/fonts.conf", "w").write("<fontconfig><dir>%s</dir></fontconfig>" % os.path.dirname(FONT))
base = {"HOME": top, "PATH": os.environ["PATH"], "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/cfg", "XDG_DATA_HOME": top + "/data", "XDG_DATA_DIRS": top + "/none", "XDG_STATE_HOME": top + "/state", "XDG_CACHE_HOME": top + "/cache", "LANG": "C.UTF-8", "FONTCONFIG_FILE": top + "/fonts.conf"}
sock = top + "/run/ipc.sock"; log = open(top + "/log", "w")
def start():
    shutil.rmtree(top + "/run"); os.mkdir(top + "/run", 0o700)
    p = subprocess.Popen([S, "--headless", "--width", "800", "--height", "600", "--socket", sock], env=base, stdout=log, stderr=log)
    while not os.path.exists(sock): time.sleep(.05)
    time.sleep(.4); return p, [f for f in os.listdir(top + "/run") if re.match(r"wayland-\d+$", f)][0]
def end(p, t=6):
    try: out, err = p.communicate(timeout=t); return p.returncode, out.decode(), err.decode().replace(top, "")
    except subprocess.TimeoutExpired: p.kill(); p.communicate(); return "stays"
def go(prog, args, **env):
    e = {**base, "WAYLAND_DISPLAY": display, "SCOOT_SOCKET": sock, **env}
    return subprocess.Popen([prog] + args, env={k: v for k, v in e.items() if v is not None}, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
CASES = [(m, a, e) for m, a in (("panel", []), ("windows", ["--windows"]), ("run", ["--run"]), ("dmenu", ["--dmenu"]), ("switcher", ["--switcher"])) for e in (dict(WAYLAND_DISPLAY=None), dict(WAYLAND_DISPLAY="none-9"), dict(WAYLAND_DISPLAY="a b"), dict(XDG_RUNTIME_DIR=None), dict(XDG_RUNTIME_DIR="/nowhere"))]
CASES += [("switcher", ["--switcher"], e) for e in (dict(SCOOT_SOCKET=None, XDG_RUNTIME_DIR=None), dict(SCOOT_SOCKET="/nowhere/s"))]
CASES += [("switcher", ["--switcher"] + a, {}) for a in (["--config", top + "/none.toml"], ["--config", top + "/bad.toml"], ["--font", top + "/no.ttf"], ["--font", "/none"], ["--dmenu"], ["--windows"])]
def second(prog, args):
    a = go(prog, args); time.sleep(.5); b = end(go(prog, args)); r = (end(a, 2), b); return r
def gone(prog, args):
    global scoot, display
    a = go(prog, args); time.sleep(.5); scoot.terminate(); scoot.wait(); r = end(a, 3); scoot, display = start(); return r
# Said more exactly on purpose.
def same(r): return re.sub(r"Io error: Broken pipe \(os error 32\)(\nscootlaunch: the Wayland connection failed: Io error: Broken pipe \(os error 32\))?", "scootlaunch: the compositor closed the connection", re.sub(r"(?<=the Wayland display: )(no Wayland compositor at .*|XDG_RUNTIME_DIR is not set)", "Could not find wayland compositor", repr(r).replace("\\n", "\n")))
def feed(prog, open_):
    """Only scoot's socket goes, with the switcher in sight or not."""
    path = top + "/run/played"; s = socket.socket(socket.AF_UNIX); s.bind(path); s.listen(1); s.settimeout(5); p = go(prog, ["--switcher"], SCOOT_SOCKET=path)
    try: c, _ = s.accept()
    except TimeoutError: s.close(); os.unlink(path); p.kill(); p.wait(); return "never asks scoot"
    c.recv(4096)
    c.sendall(b'{"type":"subscribed","events":["switcher"]}\n'); time.sleep(.3)
    if open_: c.sendall(b'{"type":"switcher","cycle":1,"open":true,"visible":true,"selected":0,"windows":[{"id":1,"app_id":"a","title":"b","output":1,"workspace":0,"columns":1}]}\n'); time.sleep(.3)
    c.close(); s.close(); os.unlink(path); return end(p, 2)
bad = n = 0; ends = set(); scoot, display = start()
def compare(name, f):
    global bad, n
    n += 1; a, b, c = f(rust), f(rust), f(blood); ends.add(str(a))
    if a != b: print("Rust differs from itself:", name, a, b)
    if n == 5 and ends == {"stays"}: sys.exit("Rust's never ends: proves nothing")
    if same(a) != same(c): bad += 1; print("%s\n  rust  %r\n  blood %r" % (name, a, c))
    if bad > 9: sys.exit("ten differ: the rest was not run")
try:
    for m, a, e in CASES: compare("%s %s %s" % (m, a[1:], e), lambda p: end(go(p, a, **e), 2))
    for a in ([], ["--windows"], ["--run"]): compare("second %s" % a, lambda p: second(p, a))
    for o in (False, True): compare("feed goes %s" % o, lambda p: feed(p, o))
    for a in ([], ["--switcher"]): compare("compositor goes %s" % a, lambda p: gone(p, a))
finally: scoot.terminate(); scoot.wait(); shutil.rmtree(top, ignore_errors=True)
print("%d cases, %d differ" % (n, bad))
if not bad and len(ends) < 3: print("all of them end alike: proves nothing"); sys.exit(75)
sys.exit(bad > 0)
