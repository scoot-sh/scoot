#!/usr/bin/env python3
"""launch-looks.py RUST BLOOD [CASE...]: opens both galleries of looks (scootlaunch
--looks) in a headless scoot of its own, with the shipped looks and some made
up, works them by key, pointer and socket, and compares every picture, every
answer, what is printed, how it ends and which look applies were run. Rust
against itself is the control. SCOOT, SCOOTBG and LOOKS name the compositor, the
wallpaper daemon and the folder of shipped looks; KEEP a folder for pictures
that differ."""
import json, os, re, shutil, socket, subprocess, sys, tempfile, time, signal
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from verdict import judge, there
rust, blood, only = sys.argv[1], sys.argv[2], sys.argv[3:]
there(rust, blood)
H = os.path.expanduser
S = H(os.environ.get("SCOOT", "~/bar-rust-target/release/scoot")); BG = H(os.environ.get("SCOOTBG", "~/bar-rust-target/release/scootbg")); SHIPPED = H(os.environ.get("LOOKS", "~/bar-rust/looks"))
KEEP = os.environ.get("KEEP"); SCALES = os.environ.get("SCALES", "1 1.5").split(); SIZE = os.environ.get("SCREEN_SIZE", "1280x800").split("x")  # Not SIZE: that is a program in `nix develop`.
top = tempfile.mkdtemp(prefix="blood-looks-try-")
FONT = os.environ.get("PANEL_FONT") or subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"], capture_output=True, text=True).stdout
SH = shutil.which("sh")
def write(path, text, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True); open(path, "w").write(text); os.chmod(path, mode)
base = {"HOME": top + "/home", "USER": "nobody", "PATH": top + "/pkg/bin:" + os.path.dirname(SH), "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/cfg", "XDG_DATA_HOME": top + "/data",
        "XDG_DATA_DIRS": top + "/shared", "XDG_STATE_HOME": top + "/state", "XDG_CACHE_HOME": top + "/cache", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + top + "/nobus", "LANG": "C.UTF-8", "FONTCONFIG_FILE": top + "/fonts.conf"}
for d in ("home", "run", "cfg/scoot", "data", "shared", "state", "cache", "pkg/bin", "pkg/share/scoot"): os.makedirs(top + "/" + d, exist_ok=True)
os.chmod(top + "/run", 0o700)
write(top + "/fonts.conf", "<fontconfig><dir>%s</dir></fontconfig>" % os.path.dirname(FONT))
write(top + "/cfg/scoot/config.toml", "")
os.symlink(SHIPPED, top + "/pkg/share/scoot/looks"); os.symlink(BG, top + "/pkg/bin/scootbg")
write(top + "/pkg/bin/scoot", "#!%s\n[ -e %s/broken ] && { echo 'scoot: warning' >&2; echo 'error: it is broken' >&2; exit 1; }\necho \"$*\" >> %s/ran\nexec %s/pkg/bin/real \"$@\"\n" % (SH, top, top, top), 0o755)
shutil.copy(S, top + "/pkg/bin/real")
def picture(path, w, h, a, b):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(["magick", "-size", "%dx%d" % (w, h), "gradient:%s-%s" % (a, b), "-fill", "white", "-draw", "circle %d,%d %d,%d" % (w // 3, h // 3, w // 3, h // 5), path], check=True)
U = top + "/data/scoot/user-looks/"
def look(name, text): write(U + name + "/look.toml", 'schema = 1\nname = "%s"\n' % name + text)
for i, (a, b) in enumerate([("#204060", "#e08040"), ("#0a2a12", "#30c060"), ("#e0e0ff", "#8080c0"), ("#401020", "#ffd0c0")]):
    look("made-%d" % i, 'title = "Made %d"\ndescription = "One of several made for this test, whose words take more than the two lines there are for them, by far"\nextends = "%s"\n[palette]\naccent = "%s"\n[shape]\nradius = %d\nring-width = %d\n[wallpaper]\nimage = "w.png"\n' % (i, ["afterglow", "linen"][i % 2], b, i * 8, i + 1))
    picture(U + "made-%d/w.png" % i, *[(1600, 900), (400, 1000), (900, 300), (60, 40)][i], a, b)
look("plain", 'extends = "afterglow"\n[wallpaper]\nimage = ""\ncolor = "#336699"\n'); look("wrong", 'extends = "nowhere"\n'); look("worse", "a = = 1\n")
look("borrows", 'extends = "made-1"\ntitle = "Ünï böröws, with a very long title that has no room"\n'); look("away", 'extends = "linen"\n[wallpaper]\nimage = "../made-0/w.png"\n'); look("gone", 'extends = "linen"\ntitle = "Gone"\n[wallpaper]\nimage = "none.png"\n')
C = []
def case(name, steps, start="afterglow", args=(), end="cancel"): C.append((name, steps, start, list(args), end))
K = lambda *k: [("key", x) for x in k]; T = lambda t: [("type", t)]; A = lambda *a: [("ask", x) for x in a]; P = lambda *a: [("pointer",) + a]
case("open", []); case("bare", K("Right") + K("Down"), start=None); case("bare-keep", K("Right"), start=None, end="keep")
case("walk", K("Right", "Right", "Left", "Down", "Down", "Tab", "shift+Tab", "Up")); case("letters", K("ctrl+l", "ctrl+l", "ctrl+j", "ctrl+k", "ctrl+h")); case("ends", K("Left", "Left") + A("focus plain") + K("Right", "Right", "Right"))
case("filter", T("made") + K("Right", "Down", "BackSpace") + T("qq") + K("BackSpace", "BackSpace", "Escape")); case("nothing", T("zz zz") + K("Down", "Right", "Return") + A("keep")); case("unicode", T("nï ") + A("query BÖR"))
case("keep", K("Right"), end="keep"); case("keep-worn", K("Right", "Down"), end="keep"); case("return", K("Right", "Down", "Return"), end=None); case("escape", K("Right", "Escape"), end=None); case("close", K("Right"), end="close")
# Each of these rests until the preview has come: apart they fit in a turn.
case("asks-wallpaper", A("focus linen", "wallpaper made-0", "wallpaper own", "wallpaper nope"))
case("asks-focus", A("wallpaper made-0", "focus nope", "focus BAD", "focus linen"))
case("asks-move", A("focus linen", "move left", "move down", "move sideways"))
case("asks-query", A("query made", "focus linen", "query ", "state"))
case("asks-odd", A("query made", "wat now", "", "keep it", "state"))
case("wheel", P("move", "640", "300") + P("scroll", "0", "15") + P("scroll", "0", "15") + P("scroll", "0", "-15")); case("click", P("click", "400", "200") + P("click", "640", "430"))
case("click-keep", A("focus linen", "click-focus"), end=None); case("click-out", P("click", "640", "780"), end=None); case("click-edge", P("click", "4", "300"), end=None)
case("light", K("Right"), start="linen"); case("font", K("Right"), args=("--font", FONT)); case("no-font", [], args=("--font", "/nope.ttf"), end=None); case("fails", [("break",)] + K("Right"), end="cancel"); case("fails-keep", [("break",)], end="keep")
if only: C = [c for c in C if any(c[0] == o or o.endswith("*") and c[0].startswith(o[:-1]) for o in only)]
if os.environ.get("PART"): k, m = map(int, os.environ["PART"].split("/")); C = C[k - 1::m]
env = dict(os.environ); env.update(base); sock = top + "/run/ipc.sock"; log = open(top + "/scoot.log", "w")
scoot = subprocess.Popen([S, "--headless", "--width", SIZE[0], "--height", SIZE[1], "--socket", sock], env=env, stdout=log, stderr=log)
def msg(*a): return subprocess.run([S, "msg"] + list(a), env=dict(env, SCOOT_SOCKET=sock), capture_output=True, text=True)
def shot(path):
    msg("wait-idle", "--quiet-ms", "80", "--timeout-ms", "4000"); msg("screenshot", "--no-cursor", "--out", path)
    return subprocess.run(["magick", path, "-depth", "8", "rgb:-"], capture_output=True).stdout
def ask(line):
    try:
        s = socket.socket(socket.AF_UNIX); s.settimeout(6); s.connect(top + "/run/scootlaunch-looks-" + display + ".sock"); s.sendall((line + "\n").encode()); got = b""
        while not got.endswith(b"\n"):
            x = s.recv(65536)
            if not x: break
            got += x
        s.close(); return got.decode()
    except OSError: return ""
def settled(p, end=12):
    end = time.time() + end; mute = time.time() + 3; got = ""
    while time.time() < end and p.poll() is None:
        got = ask("state")
        if '"previewing":false' in got and '"thumbs_pending":0' in got and '"thumbs_drawn":true' in got: return got
        # One that never says a word is not waited for.
        if got: mute = end
        if time.time() > mute: break
        time.sleep(.05)
    return got
def mine(): return subprocess.run([BG, "kill"], env={**base, "WAYLAND_DISPLAY": display}, capture_output=True)
def record():
    try: r = json.load(open(base["SCOOT_LOOK_STATE"] + "/look.json"))
    except (OSError, ValueError): return None
    return [r.get(k) for k in ("name", "look", "wallpaper", "generation")]
def run(who, prog, c):
    name, steps, start, args, end = c
    mine(); time.sleep(.1)
    for d in ("home", "cache"): shutil.rmtree(top + "/" + d, ignore_errors=True); os.makedirs(top + "/" + d)
    for f in os.listdir(base["SCOOT_LOOK_STATE"]):
        p = base["SCOOT_LOOK_STATE"] + "/" + f; shutil.rmtree(p) if os.path.isdir(p) and not os.path.islink(p) else os.unlink(p)
    for f in ("ran", "broken"):
        if os.path.exists(top + "/" + f): os.unlink(top + "/" + f)
    e = {**base, "WAYLAND_DISPLAY": display, "SCOOT_SOCKET": sock}
    if start: q = subprocess.run([top + "/pkg/bin/real", "look", "apply", start, "--wallpaper", "own", "--no-toolkit", "--no-helix", "--no-btop", "--no-leaves"], env=e, capture_output=True, text=True); time.sleep(3.0); assert q.returncode == 0, q.stderr
    msg("pointer", "move", "5", "795"); shot(top + "/none.png")
    p = subprocess.Popen([prog, "--looks"] + args, env=e, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    w = None; pics = []; said = []
    for _ in range(100):
        if os.path.exists(top + "/run/scootlaunch-looks-" + display + ".sock") or p.poll() is not None: break
        time.sleep(.03)
    def look_at(): said.append(settled(p)); time.sleep(SLOW if start else .1); pics.append(shot(top + "/%s-%d.png" % (who, len(pics))))
    if p.poll() is None: w = subprocess.Popen([prog, "--looks-msg", "watch"], env=e, stdout=subprocess.PIPE, stderr=subprocess.PIPE); look_at()
    for s in steps:
        if p.poll() is not None: said.append("gone"); break
        if s[0] == "break": write(top + "/broken", ""); continue
        if s == ("ask", "click-focus"):
            v = json.loads(ask("state")); r = [l for l in v["looks"] if l["focused"]][0]["rect"]; m = v["margin"][0]; msg("pointer", "click", str(r[0] + r[2] // 2), str(m + r[1] + 20))
        elif s[0] == "ask": said.append(ask(s[1]))
        else: msg(*s)
        time.sleep(.05); look_at()
    if end == "close" and p.poll() is None: b = subprocess.run([prog, "--looks"], env=e, capture_output=True, text=True, timeout=8); said.append([b.stdout, b.returncode])
    elif end and p.poll() is None: b = subprocess.run([prog, "--looks-msg", end], env=e, capture_output=True, text=True); said.append([b.stdout, b.stderr, b.returncode])
    try: code = p.wait(15)
    except subprocess.TimeoutExpired: p.kill(); p.wait(); code = "stuck"
    last = None
    if w:
        try: o = w.communicate(timeout=3)[0].decode()
        except subprocess.TimeoutExpired: w.kill(); o = "stuck"; w.communicate()
        last = [o.strip().split("\n")[-1], w.returncode]
    late = subprocess.run([prog, "--looks-msg", "state"], env=e, capture_output=True, text=True)
    return dict(code=code, out=p.stdout.read().decode(), err=p.stderr.read().decode().replace(top, "TOP"), said=said, last=last, late=[late.stdout, late.stderr, late.returncode], record=record(),
        ran=open(top + "/ran").read() if os.path.exists(top + "/ran") else None, left=[f for f in os.listdir(top + "/run") if "looks" in f], pics=pics)
def differs(a, b):
    if a == b: return ""
    if len(a) != len(b): return "size"
    off = [i for i in range(0, len(a)) if a[i] != b[i]]
    xs = [i // 3 % W for i in off]; ys = [i // 3 // W for i in off]
    return "%d values by up to %d in %d..%d x %d..%d" % (len(off), max(abs(a[i] - b[i]) for i in off), min(xs), max(xs), min(ys), max(ys))
bad = {"again": [], "blood": []}; n = shots = 0; kinds = set(); display = None; W = int(SIZE[0]); SLOW = float(os.environ.get("SLOW", "3.2"))
try:
    # Either socket may be the first.
    end = time.time() + 20
    while not (display and os.path.exists(sock)):
        if scoot.poll() is not None or time.time() > end: print("scoot shows no display, so nothing was compared. It ended with %s and said:\n%s" % (scoot.poll(), open(top + "/scoot.log", errors="replace").read()[-3000:])); sys.exit(75)
        time.sleep(.05); display = next((f for f in os.listdir(top + "/run") if re.match(r"wayland-\d+$", f)), None)
    time.sleep(.5)
    # A headless scoot has a state of its own for looks.
    base["SCOOT_LOOK_STATE"] = top + "/run/scoot-look-" + display; os.makedirs(base["SCOOT_LOOK_STATE"], exist_ok=True)
    for scale in SCALES:
        msg("output-scale", "1", scale); time.sleep(.4)
        for c in C:
            n += 1; a = run("rust", rust, c); shots += len(a["pics"]); kinds.update(map(hash, a["pics"]))
            if os.environ.get("TELL"): print(c[0], json.dumps({k: v for k, v in a.items() if k != "pics"}, indent=1)[:6000])
            for who, prog in (("again", rust), ("blood", blood)):
                if who == "again" and os.environ.get("ONCE"): continue
                x = run(who, prog, c); told = []
                for k in a:
                    if a[k] == x[k]: continue
                    if k == "pics":
                        for i in range(max(len(a[k]), len(x[k]))):
                            d = differs(a[k][i], x[k][i]) if i < len(a[k]) and i < len(x[k]) else "missing"
                            if d: told.append("picture %d: %s" % (i, d))
                            if d and KEEP:
                                os.makedirs(KEEP, exist_ok=True)
                                for w in ("rust", who):
                                    if os.path.exists(top + "/%s-%d.png" % (w, i)): shutil.copy(top + "/%s-%d.png" % (w, i), KEEP + "/%s-%s-%d-%s.png" % (c[0], scale, i, w))
                    elif k == "said":
                        for i, (l, r) in enumerate(zip(a[k], x[k])):
                            if l != r: j = next((j for j in range(min(len(l), len(r))) if l[j] != r[j]), min(len(l), len(r))) if isinstance(l, str) and isinstance(r, str) else 0; told.append("said %d: %r not %r" % (i, r[max(0, j - 60):j + 60], l[max(0, j - 60):j + 60]))
                        if len(a[k]) != len(x[k]): told.append("said %d not %d" % (len(x[k]), len(a[k])))
                    else: told.append("%s: %r not %r" % (k, x[k], a[k]))
                if told: bad[who].append(c[0] + " at " + scale); print("%s %s at %s\n    %s" % (who, c[0], scale, "\n    ".join(t[:700] for t in told)), flush=True)
finally:
    if display: mine()
    scoot.terminate(); scoot.wait(); shutil.rmtree(top, ignore_errors=True)
print("%d cases with %d pictures; Rust against itself differs in %d, Blood in %d" % (n, shots, len(bad["again"]), len(bad["blood"])))
sys.exit(judge(n, bad["again"], bad["blood"], len(kinds) > 1))
