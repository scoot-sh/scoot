#!/usr/bin/env python3
"""launch-switcher.py RUST BLOOD: the window switcher by both launchers, in a
headless scoot of its own with nine windows: the same steps, then every picture,
which window has the focus, what is printed, and how it ends. Rust against
itself is the control. Then what an opening and a step cost each, and the memory
they hold in between. SCOOT names the compositor, PANEL_FONT a font, KEEP a
folder for the pictures that differ."""
import hashlib, json, os, re, shutil, statistics, subprocess, sys, tempfile, time
rust, blood = sys.argv[1:3]
S = os.path.expanduser(os.environ.get("SCOOT", "~/bar-rust-target/release/scoot")); KEEP = os.environ.get("KEEP")
top = tempfile.mkdtemp(prefix="blood-panel-switch-")
def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True); open(path, "w").write(text)
for d in ("run", "cfg/scoot", "data/applications", "state/scoot/look", "cache", "bin"): os.makedirs(top + "/" + d)
os.chmod(top + "/run", 0o700); write(top + "/cfg/scoot/config.toml", "")
FONT = os.environ["PANEL_FONT"]
write(top + "/fonts.conf", "<fontconfig><dir>%s</dir></fontconfig>" % os.path.dirname(FONT))
subprocess.run(["magick", "-size", "64x64", "xc:none", "-fill", "gold", "-draw", "circle 32,32 32,3", top + "/gold.png"], check=True)
for id, name, icon in (("firefox", "Firefox", top + "/gold.png"), ("org.gnome.Nautilus", "Files", "none")): write(top + "/data/applications/%s.desktop" % id, "[Desktop Entry]\nType=Application\nName=%s\nExec=true\nIcon=%s\n" % (name, icon))
base = {"HOME": top, "USER": "nobody", "PATH": top + "/bin", "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/cfg", "XDG_DATA_HOME": top + "/data", "XDG_DATA_DIRS": top + "/none", "XDG_STATE_HOME": top + "/state", "XDG_CACHE_HOME": top + "/cache", "LANG": "C.UTF-8", "FONTCONFIG_FILE": top + "/fonts.conf"}
sock = top + "/run/ipc.sock"; log = open(top + "/log", "w"); SH, FOOT = shutil.which("sh"), shutil.which("foot")
def msg(*a): return subprocess.run([S, "msg"] + [str(x) for x in a], env=dict(base, SCOOT_SOCKET=sock), capture_output=True, text=True).stdout
def shot(path): msg("wait-idle", "--quiet-ms", "80", "--timeout-ms", "3000"); msg("screenshot", "--no-cursor", "--out", path); return hashlib.sha1(open(path, "rb").read()).hexdigest()
def act(*a): return ("action",) + a
STEP = act("switcher", "next"); BACK = act("switcher", "prev"); STOP = act("switcher", "cancel")
SCENES = {
    "walk": [STEP, STEP, STEP, STEP, STEP, STEP, STEP, STEP, STEP, BACK, STOP, STEP, STOP],
    "commit": [STEP, STEP, act("switcher", "commit"), STEP, act("switcher", "commit")],
    "click": [STEP, ("press", 140, 0)], "click-gap": [STEP, ("press", -100, -80), STOP],
    "close": [STEP, STEP, ("shut",), STOP], "opened": [STEP, ("more",), STEP, STOP],
}
LIGHT = 'font-size = 16\nradius = 20\nopacity = 0.8\nfill = "gradient"\n[colors]\nbackground = "#fafafa"\nsurface = "#ffffff"\nforeground = "#202020"\ndim = "#777777"\naccent = "#0055cc"\nfocus = "#0055cc"\n'
WHO = [("one", "foot"), ("two and a title that is far too long for a card", "firefox"), ("three", "org.gnome.Nautilus"), ("", "nobody.knows"), ("Ünïcode Ελλ", "x"), ("six", "Firefox"), ("7", "code"), ("eight", "foot"), ("nine", "slack")]
feet = []
def foot(title, id):
    feet.append(subprocess.Popen([FOOT, "-c", "/dev/null", "-o", "locked-title=yes", "-a", id, "-T", title, SH, "-c", "sleep 3000"], env={**base, "PATH": os.environ["PATH"], "WAYLAND_DISPLAY": display}, stdout=log, stderr=log))
    time.sleep(.5)
def settle():
    """The same windows with the same past, whatever went before."""
    all = sorted((w["id"], w["title"]) for w in json.loads(msg("windows"))["windows"])
    for id, _ in all: msg("action", "focus-window-id", id)
def start(prog, look, extra=()):
    path = top + "/state/scoot/look/launch.toml"
    if look: write(path, look)
    elif os.path.exists(path): os.unlink(path)
    p = subprocess.Popen([prog, "--switcher"] + list(extra), env={**base, "WAYLAND_DISPLAY": display, "SCOOT_SOCKET": sock}, stdout=subprocess.PIPE, stderr=subprocess.PIPE); time.sleep(.35)
    return p
def run(who, prog, scene, look):
    settle(); msg("pointer", "move", 5, 5); p = start(prog, look); pics = []
    for i, s in enumerate(SCENES[scene]):
        if s[0] == "shut": f = feet.pop(); f.terminate(); f.wait()
        elif s[0] == "more": foot("late", "late")
        elif s[0] == "press": msg("pointer", "click", int(600 / scaling) + s[1], int(350 / scaling) + s[2])
        else: msg(*s)
        pics.append(shot(top + "/%s-%d.png" % (who, i)))
    if scene == "close": foot(*WHO[len(feet)])
    if scene == "opened": f = feet.pop(); f.terminate(); f.wait(); time.sleep(.1)
    alive = p.poll() is None; focus = [w["title"] for w in json.loads(msg("windows"))["windows"] if w.get("focused")]
    second = subprocess.run([prog, "--switcher"], env={**base, "WAYLAND_DISPLAY": display, "SCOOT_SOCKET": sock}, capture_output=True, timeout=5).returncode
    p.terminate(); err = p.communicate()[1].decode()
    return dict(alive=alive, focus=focus, second=second, err=err, pics=pics)
def cpu(p): return int(open("/proc/%d/schedstat" % p.pid).read().split()[0]) / 1000
def pss(p): return int(re.search(r"^Pss:\s+(\d+)", open("/proc/%d/smaps_rollup" % p.pid).read(), re.M).group(1))
bad = {"again": 0, "blood": 0}; n = shots = 0; kinds = set()
scoot = subprocess.Popen([S, "--headless", "--width", "1200", "--height", "700", "--socket", sock], env={**base, "PATH": os.environ["PATH"]}, stdout=log, stderr=log)
try:
    while not os.path.exists(sock): time.sleep(.05)
    time.sleep(.5); display = [f for f in os.listdir(top + "/run") if re.match(r"wayland-\d+$", f)][0]
    for w in WHO: foot(*w)
    settle(); msg("action", "focus-window-id", min(w["id"] for w in json.loads(msg("windows"))["windows"])); msg("action", "toggle-floating")
    for scale in os.environ.get("SCALES", "1 1.5 2").split():
        msg("output-scale", "1", scale); scaling = float(scale); time.sleep(.5)
        for look in (None, LIGHT):
            for scene in SCENES:
                # Once unseen, so that each of the three comes after the same scene.
                n += 1; run("rust", rust, scene, look); a = run("rust", rust, scene, look); shots += len(a["pics"]); kinds.update(map(hash, a["pics"]))
                for who, prog in (("again", rust), ("blood", blood)):
                    b = run(who, prog, scene, look); diff = [k for k in a if a[k] != b[k]]
                    if not diff: continue
                    bad[who] += 1; off = [i for i in range(len(a["pics"])) if a["pics"][i] != b["pics"][i]]
                    print("%s %s%s at %s: %s" % (who, scene, " light" if look else "", scale, ", ".join("pictures %s" % off if k == "pics" else "%s %r not %r" % (k, b[k], a[k]) for k in diff))[:500], flush=True)
                    if KEEP:
                        os.makedirs(KEEP, exist_ok=True)
                        for i in off:
                            for w in ("rust", who): shutil.copy(top + "/%s-%d.png" % (w, i), KEEP + "/%s%s-%s-%d-%s.png" % (scene, "-light" if look else "", scale, i, w))
    msg("output-scale", "1", "1"); time.sleep(.5); settle(); cost = {}
    for r in range(int(os.environ.get("ROUNDS", 5))):
        for who, prog in (("rust", rust), ("blood", blood)):
            p = start(prog, None); m = [pss(p)]
            msg("action", "switcher", "next"); time.sleep(.2); msg("action", "switcher", "cancel"); time.sleep(.2)
            c0 = cpu(p); msg("action", "switcher", "next"); time.sleep(.2); c1 = cpu(p); m.append(pss(p))
            for _ in range(20): msg("action", "switcher", "next"); time.sleep(.03)
            c2 = cpu(p); msg("action", "switcher", "cancel"); time.sleep(.2); m.append(pss(p)); c3 = cpu(p); time.sleep(1); c4 = cpu(p); p.terminate(); p.communicate()
            cost.setdefault(who, []).append((c1 - c0, (c2 - c1) / 20, *m, c4 - c3))
finally:
    for f in feet: f.terminate(); f.wait()
    scoot.terminate(); scoot.wait(); shutil.rmtree(top, ignore_errors=True)
print("%d cases, %d pictures; Rust against itself differs in %d cases, Blood in %d" % (n, shots, bad["again"], bad["blood"]))
print("%-6s %8s %8s %9s %9s %9s %8s" % ("", "open us", "step us", "fresh KB", "open KB", "rest KB", "idle us"))
for who, v in cost.items(): print("%-6s %8.0f %8.0f %9.0f %9.0f %9.0f %8.0f" % ((who,) + tuple(statistics.median(x) for x in zip(*v))))
if not bad["blood"] and len(kinds) < 2: print("all pictures are one and the same: proves nothing"); sys.exit(75)
sys.exit(bad["blood"] > 0)
