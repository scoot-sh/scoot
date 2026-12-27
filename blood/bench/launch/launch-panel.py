#!/usr/bin/env python3
"""launch-panel.py RUST BLOOD [CASE...]: opens both launchers in a headless scoot of its own
with the same programs, settings, keys and pointer, at scales 1, 1.5 and 2, and
compares every picture, the exit code, what they print and what they start.
Rust against itself is the control. Rust leaves old pixels outside the lower
corners of a panel that got shorter: a picture that differs only where Blood
shows the bare desktop is counted apart. SCOOT names the compositor; KEEP a folder
for the pictures that differ."""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import hashlib, json, os, re, shutil, signal, subprocess, sys, tempfile, time, verdict
rust, blood, only = sys.argv[1], sys.argv[2], sys.argv[3:]
S = os.path.expanduser(os.environ.get("SCOOT", "~/bar-rust-target/release/scoot"))
KEEP = os.environ.get("KEEP"); SCALES = os.environ.get("SCALES", "1 1.5 2").split()
top = tempfile.mkdtemp(prefix="blood-panel-try-")
FONT = os.environ.get("PANEL_FONT") or subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"], capture_output=True, text=True).stdout
def write(path, text, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True); open(path, "w").write(text); os.chmod(path, mode)
base = {"HOME": top + "/home", "USER": "nobody", "PATH": top + "/bin", "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/cfg", "XDG_DATA_HOME": top + "/data",
        "XDG_DATA_DIRS": top + "/shared", "XDG_STATE_HOME": top + "/state", "XDG_CACHE_HOME": top + "/cache", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + top + "/nobus", "LANG": "C.UTF-8",
        "FONTCONFIG_FILE": top + "/fonts.conf"}
for d in ("home", "run", "cfg/scoot", "data", "shared", "state", "cache", "bin"): os.makedirs(top + "/" + d, exist_ok=True)
os.chmod(top + "/run", 0o700)
FOLDERS = [f for f in os.environ.get("FONT_DIRS", "").split(":") if f]
write(top + "/fonts.conf", "<fontconfig>%s</fontconfig>" % "".join("<dir>%s</dir>" % d for d in [os.path.dirname(FONT)] + FOLDERS))
write(top + "/cfg/scoot/config.toml", "")
SH = shutil.which("sh")
for n in ("said", "zed", "alpha", "beta-tool", "Gamma"):
    write(top + "/bin/" + n, "#!%s\n{ echo \"$0 $*\"; echo \"token ${#XDG_ACTIVATION_TOKEN} ${#DESKTOP_STARTUP_ID}\"; } > %s/ran.new\n%s %s/ran.new %s/ran\n" % (SH, top, shutil.which("mv"), top, top), 0o755)
write(top + "/bin/not-run", "no", 0o644)
def icon(path, w, h, draw):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(["magick", "-size", "%dx%d" % (w, h), "xc:none"] + draw + [path], check=True)
I = top + "/shared/icons/"
write(I + "hicolor/index.theme", "[Icon Theme]\nName=x\nDirectories=16x16/apps,48x48/apps,scalable/apps,no/apps\n[16x16/apps]\nSize=16\nType=Threshold\n[48x48/apps]\nSize=48\n[scalable/apps]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n[no/apps]\nSize=20\n")
write(I + "Adwaita/index.theme", "[Icon Theme]\nName=y\nInherits=other\nDirectories=22x22/apps\n[22x22/apps]\nSize=22\n")
write(I + "other/index.theme", "[Icon Theme]\nName=z\nDirectories=64x64/apps\n[64x64/apps]\nSize=64\n")
icon(I + "hicolor/16x16/apps/small.png", 16, 16, ["-fill", "red", "-draw", "circle 7.5,7.5 7.5,0"])
icon(I + "hicolor/48x48/apps/big.png", 48, 48, ["-fill", "rgba(0,200,80,0.6)", "-draw", "circle 23.5,23.5 23.5,2"])
icon(I + "hicolor/48x48/apps/small.png", 48, 48, ["-fill", "blue", "-draw", "circle 23.5,23.5 23.5,2"])
icon(I + "Adwaita/22x22/apps/adw.png", 22, 22, ["-fill", "gold", "-draw", "rectangle 2,2 19,19"])
icon(I + "other/64x64/apps/wide.png", 64, 32, ["-fill", "purple", "-draw", "rectangle 4,4 60,28"])
icon(I + "hicolor/48x48/apps/empty.png", 48, 48, [])
icon(top + "/pics/own.png", 200, 200, ["-fill", "teal", "-draw", "roundrectangle 10,10 190,190 30,30"])
write(I + "hicolor/48x48/apps/broken.png", "not a picture")
def app(id, name, more=""): write(top + "/data/applications/" + id + ".desktop", "[Desktop Entry]\nType=Application\nName=" + name + "\n" + (more if more.startswith("Exec=") else "Exec=said " + id + "\n" + more))
app("foot", "Foot", "Icon=big\nGenericName=Terminal\n"); app("firefox", "Firefox", "Icon=small\nKeywords=web;browser;\nActions=new;\n[Desktop Action new]\nName=New Window\nExec=said firefox-new\n")
app("org.gnome.Nautilus", "Files", "Icon=adw\n"); app("wide", "Wide Picture", "Icon=wide\n"); app("own", "Own Path", "Icon=" + top + "/pics/own.png\n"); app("broken", "Broken Icon", "Icon=broken\n")
app("empty", "Empty Icon", "Icon=empty\n"); app("none", "No Icon At All"); app("fails", "Fails to Start", "Exec=" + top + "/bin/nowhere\n"); app("uni", "Ünïcødé Näme – Ελληνικά", "Icon=nope\n")
app("long", "A Very Long Name That Does Not Fit Into the Panel However Wide It Is Made to Be by Anyone at All, Truly", "Icon=big\n"); app("odd", "(odd) name", "")
for i in range(14): app("prog%02d" % i, ["Image", "Text", "Music", "Video", "System", "Network", "Disk"][i % 7] + " " + ["Viewer", "Editor"][i // 7], "Icon=" + ["big", "small", "gone"][i % 3] + "\n")
LINES = "".join("line %d of many\n" % i for i in range(40)) + "tab\there\tand there\r\n" + "Ünï line\n" + "x" * 300 + "\n"
G = json.dumps
C = []
def case(name, args=(), steps=(), stdin=None, config="", look=None, env={}): C.append((name, list(args), list(steps), stdin, config, look, env))
K = lambda *k: [("key", x) for x in k]; T = lambda t: [("type", t)]
case("open"); case("walk", (), K("Down", "Down", "Up", "Tab", "shift+Tab", "Page_Down", "Page_Down", "Page_Up", "ctrl+End", "ctrl+Home", "ctrl+n", "ctrl+p"))
case("wrap", (), K("Up", "Down")); case("type", (), T("e") + T("d") + K("BackSpace", "BackSpace") + T("im ed") + K("ctrl+a") + T("fi") + K("Left", "Home", "Right", "End", "ctrl+u"))
case("nothing", (), T("qqqq") + K("Return", "BackSpace")); case("few", (), T("foot") + K("Down")); case("two", (), T("viewer m")); case("unicode", (), T("naeme") + K("ctrl+a") + T("nice"))
case("start", (), T("foot") + K("Return")); case("start-odd", (), T("odd") + K("Return")); case("action", (), T("new win") + K("Return")); case("typed", (), T("zed one 'two") + K("ctrl+Return")); case("typed-blank", (), T("  ") + K("ctrl+Return"))
case("fails", (), T("fails") + K("Return") + [("sleep", 2.6)] + K("Down")); case("typed-fails", (), T("nowhere-at-all") + K("ctrl+Return"))
case("wheel", (), [("pointer", "move", "500", "400")] + [("pointer", "scroll", "0", "15")] * 3 + [("pointer", "scroll", "0", "-15")])
case("click", (), [("pointer", "click", "500", "310")]); case("click-field", (), [("pointer", "click", "500", "270")] + K("Down")); case("click-below", (), T("files") + [("pointer", "click", "500", "450")] + K("Down")); case("click-right", (), [("pointer", "click", "500", "400", "right")])
case("click-error", (), T("fails") + K("Return") + [("pointer", "click", "500", "320")])
case("rows", (), K("Down"), config="rows = 3\nwidth_em = 25\n"); case("rows-one", (), K("Down"), config="rows = 1\n"); case("rows-many", (), K("End"), config="rows = 30\nwidth_em = 60\n")
case("bad-config", (), config="rows = 0\n"); case("no-config", ("--config", top + "/nope.toml")); case("bad-font", ("--font", top + "/cfg/scoot/config.toml")); case("font", ("--font", FONT))
case("colors", ("--background-color=102030cc", "--text-color=ffffffff", "--border-color=ff0000ff", "--selection-color=00ff00ff", "--selection-text-color=000000ff", "--match-color=0000ffff"), T("e"))
LIGHT = 'font-size = 16\nradius = 14\nopacity = 0.9\nfill = "gradient"\nfont = "DejaVu Sans"\n[colors]\nbackground = "#fafafa"\nsurface = "#ffffff"\nforeground = "#202020"\ndim = "#777777"\naccent = "#0055cc"\nfocus = "#0055cc"\nselection = "#cce0ff"\nmatch = "#cc5500"\n'
case("look-light", (), T("e") + K("Down"), look=LIGHT); case("look-square", (), T("e") + K("Down"), look='radius = 0\nfont-size = 11\napp-accent = false\nfill = "gradient"\n')
case("look-round", (), K("Down"), look='radius = 40\nfont-size = 20\n[icons]\ntheme = "other"\n'); case("look-nofont", (), look='font = "Nope Sans"\nfont-file = "/nope/x.ttf"\n')
BAD = 'font = 3\nfont-size = 0\nfont-weight = "x"\nradius = 99\nopacity = 2\nshadow = "big"\nfill = 1\nmotion = "fast"\nmotion-duration-ms = -1\nmotion-bounce = 3.0\napp-accent = 1\nfont-file = "rel"\nodd = 1\n[colors]\nbackground = "red"\nnope = "#ffffff"\naccent = 3\n[icons]\ntheme = "a b"\nx = 1\n'
for f in os.environ.get("FAMILIES", "").split(","):
    if f: case("font-" + f, (), T("e") + K("Down"), look='font = "%s"\nfont-weight = %s\n' % tuple(f.split(":")))
case("look-bad", (), look=BAD); case("look-worse", (), look="a = = 1\n"); case("effects", (), config='[effects]\nfill = "gradient"\nmotion-bounce = 7\n')
case("run", ("--run",), T("a") + K("Down", "BackSpace") + T("zed") + K("Return")); case("run-typed", ("--run",), T("said 1 2") + K("ctrl+Return")); case("run-none", ("--run",), env={"PATH": top + "/empty"})
D = ("--dmenu",)
case("dmenu", D, K("Down", "Page_Down") + T("1") + K("Down", "Return"), LINES); case("dmenu-tab", D, T("and") + K("Return"), LINES); case("dmenu-index", D + ("--index",), K("Down", "Return"), LINES)
case("dmenu-typed", D, T("nothing like it") + K("Return"), LINES); case("dmenu-only", D + ("--only-match",), T("nothing like it") + K("Return"), LINES); case("dmenu-ctrl", D, T("li") + K("ctrl+Return"), LINES)
case("dmenu-prompt", D + ("--prompt", "Pick: ", "--placeholder", "what now", "--prompt-color=ff00ffff"), T("x"), LINES); case("dmenu-empty", D, K("Return") + T("a") + K("Return"), ""); case("dmenu-none", D + ("--no-run-if-empty",), (), "")
case("dmenu-prompt-only", D + ("--prompt-only", "Name: "), T("me") + K("Left", "ctrl+a", "Return")); case("dmenu-password", D + ("--password",), T("sécret") + K("Left", "BackSpace", "ctrl+a", "Right") + K("Return"), "x\n")
case("dmenu-click", D, [("pointer", "click", "500", "400")], LINES); case("dmenu-past", D, [("pointer", "click", "500", "430")] + K("Escape"), "one\ntwo\n"); case("dmenu-wheel", D, T("line") + [("pointer", "move", "500", "400")] + [("pointer", "scroll", "0", "15")] * 3, LINES)
case("dmenu-look", D, T("e"), LINES, look=LIGHT); case("dmenu-colors", D + ("--selection-color=00ff00ff", "--background-color=00000080"), T("e"), LINES)
case("windows", ("--windows",), K("Down", "Up") + T("no") + K("BackSpace", "BackSpace") + T("tw") + K("Return")); case("windows-below", ("--windows",), T("no") + [("pointer", "click", "500", "450")]); case("windows-escape", ("--windows",)); case("windows-click", ("--windows",), [("pointer", "click", "500", "335")]); case("windows-typed", ("--windows",), T("one") + K("ctrl+Return", "Down"))
case("windows-app", ("--windows",), T("firefox") + K("Return")); case("windows-rows", ("--windows",), K("End"), config="rows = 2\n")
DEEP = 'shadow = "%s"\nradius = 20\nopacity = %s\nfill = "gradient"\n[colors]\nfocus = "#40ff80"\n'
MOVE = 'motion = "%s"\nmotion-duration-ms = %d\nmotion-bounce = 0.6\n'
for s in ("soft", "deep", "glow"): case("shadow-" + s, (), K("Down") + T("e"), look=DEEP % (s, "1"))
case("shadow-clear", (), T("foot"), look=DEEP % ("deep", "0.5")); case("shadow-round", (), T("foot"), look='shadow = "soft"\nradius = 64\nfont-size = 11\n'); case("shadow-square", (), T("foot"), look='shadow = "deep"\nradius = 0\n')
case("shadow-tight", (), T("e"), look=DEEP % ("deep", "1"), config="rows = 20\nwidth_em = 74\n"); case("shadow-click", (), T("viewer") + [("pointer", "click", "500", "310")], look=DEEP % ("deep", "1"))
case("shadow-past", (), [("pointer", "click", "225", "300")], look=DEEP % ("deep", "1")); case("shadow-below", (), T("foot") + [("pointer", "click", "500", "460")], look=DEEP % ("deep", "1")); case("shadow-dmenu", D, T("e") + K("Return"), LINES, look=DEEP % ("deep", "1"))
for m in ("ease-out", "spring"): case("move-" + m, (), K("Down", "Down", "Page_Down", "Up") + T("e") + K("Down"), look=MOVE % (m, 60))
case("move-start", (), T("foot") + K("Return"), look=MOVE % ("spring", 200)); case("move-shadow", (), K("Down") + T("foot"), look=MOVE % ("spring", 60) + DEEP % ("soft", "0.9")); case("move-dmenu", D, K("Down", "Return"), LINES, look=MOVE % ("ease-out", 80)); case("move-none", (), K("Down"), look=MOVE % ("ease-out", 0))
case("windows-move", ("--windows",), K("Down", "Return"), look=MOVE % ("spring", 80)); case("move-user", (), K("Down"), config='[effects]\nshadow = "deep"\nmotion = "ease-out"\nmotion-duration-ms = 50\n')
for f in os.environ.get("LOOKS", "").split(":"):
    if f:
        case("wears-" + f.split("/")[-2], (), K("Down") + T("e") + K("Down"), look=open(f).read()); case("wears-dmenu-" + f.split("/")[-2], D, T("e") + K("Down"), LINES, look=open(f).read())
if only: C = [c for c in C if any(c[0] == o or o.endswith("*") and c[0].startswith(o[:-1]) for o in only)]
if os.environ.get("PART"): k, m = map(int, os.environ["PART"].split("/")); C = C[k - 1::m]
C.sort(key=lambda c: c[0].startswith("windows"))
FOOT = shutil.which("foot"); feet = []
def windows():
    """Four windows, of two apps that have an entry, one that has none and one without a title."""
    for id, title in (("foot", "one"), ("Firefox", "two\tand more"), ("nobody.knows", "three"), ("org.gnome.Nautilus", "")):
        feet.append(subprocess.Popen([FOOT, "-c", "/dev/null", "-o", "locked-title=yes", "-a", id, "-T", title, SH, "-c", "sleep 3000"], env={**base, "PATH": os.environ["PATH"], "WAYLAND_DISPLAY": display}, stdout=log, stderr=log)); time.sleep(.6)
def focus(): return [(w.get("app_id"), w.get("title"), w.get("focused")) for w in json.loads(msg("windows").stdout).get("windows", [])]

env = dict(os.environ); env.update(base); sock = top + "/run/ipc.sock"
log = open(top + "/scoot.log", "w")
scoot = subprocess.Popen([S, "--headless", "--width", "1000", "--height", "700", "--socket", sock], env=env, stdout=log, stderr=log)
def msg(*a): return subprocess.run([S, "msg"] + list(a), env=dict(env, SCOOT_SOCKET=sock), capture_output=True, text=True)
def shot(path): msg("wait-idle", "--quiet-ms", "60", "--timeout-ms", "3000"); msg("screenshot", "--no-cursor", "--out", path); return hashlib.sha1(open(path, "rb").read()).hexdigest() if os.path.exists(path) else "none"
def run(who, prog, c, scale):
    name, args, steps, stdin, config, look, more = c
    shutil.rmtree(top + "/state", ignore_errors=True); shutil.rmtree(top + "/cache", ignore_errors=True); os.makedirs(top + "/state")
    for f in ("ran",):
        try: os.unlink(top + "/" + f)
        except OSError: pass
    path = top + "/cfg/scoot/launch.toml"
    if config: write(path, config)
    elif os.path.exists(path): os.unlink(path)
    if look is not None: write(top + "/state/scoot/look/launch.toml", look)
    msg("pointer", "move", "5", "5"); time.sleep(.03)
    if feet: msg("action", "focus-window-id", str(min(w["id"] for w in json.loads(msg("windows").stdout)["windows"]))); time.sleep(.3); shot(top + "/none.png")
    blank = shot(top + "/none.png")
    e = {**base, "WAYLAND_DISPLAY": display, "SCOOT_SOCKET": sock, **more}
    p = subprocess.Popen([prog] + args, env=e, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if stdin is not None: p.stdin.write(stdin.encode())
    p.stdin.close()
    pics = []
    end = time.time() + 5
    while time.time() < end and p.poll() is None:
        f = top + "/%s-0.png" % who
        if shot(f) != blank: break
    time.sleep(.05)
    pics.append(shot(top + "/%s-0.png" % who))
    for i, s in enumerate(steps):
        if p.poll() is not None: pics.append("gone"); break
        if s[0] == "sleep": time.sleep(s[1])
        else: msg(*s)
        time.sleep(.04)
        pics.append(shot(top + "/%s-%d.png" % (who, i + 1)))
    if p.poll() is None: msg("key", "Escape")
    try: code = p.wait(3)
    except subprocess.TimeoutExpired: p.kill(); code = "stuck"; p.wait()
    for _ in range(20 if "start" in name or name in ("action", "typed", "click", "run", "run-typed") else 0):
        if os.path.exists(top + "/ran"): break
        time.sleep(.05)
    ran = open(top + "/ran").read() if os.path.exists(top + "/ran") else None
    h = top + "/state/scootlaunch/history"
    kept = sorted(re.sub(r"\b1\d{9}\b", "NOW", l) for l in open(h)) if os.path.exists(h) else None
    left = [f for f in os.listdir(top + "/run") if f.startswith("scootlaunch") and f.endswith(".sock")]
    return dict(focus=focus() if feet else None, code=code, out=p.stdout.read().decode("utf8", "replace"), err=sorted(re.sub(r"(?s)does not parse \(.*?\): built-in", "does not parse: built-in", re.sub(r"^.*(cache).*$", "", p.stderr.read().decode("utf8", "replace"))).split("\n")), ran=ran, kept=kept, left=left, pics=pics)
def pixels(path): return subprocess.run(["magick", path, "-depth", "8", "rgb:-"], capture_output=True).stdout
def leftovers(i):
    """Whether Rust's picture i has only old corners more than Blood's."""
    a, b, d = (pixels(top + "/" + f + ".png") for f in ("rust-%d" % i, "blood-%d" % i, "none"))
    if len(a) != len(b) or a == b: return False
    off = [k // 3 for k in range(0, len(a), 3) if a[k:k+3] != b[k:k+3]]
    return len(off) < 400 and all(b[k*3:k*3+3] == d[k*3:k*3+3] for k in off)
bad = {"again": 0, "blood": 0}; n = shots = 0; corners = 0; kinds = set()
# The launcher's words for a program that is not there: Rust shows that a helper
# failed, Blood why.
WORDS = ("fails", "typed-fails", "click-error", "click-field")
try:
    while not os.path.exists(sock): time.sleep(.05)
    time.sleep(.5); display = [f for f in os.listdir(top + "/run") if re.match(r"wayland-\d+$", f)][0]
    for scale in SCALES:
        msg("output-scale", "1", scale); time.sleep(.4); msg("pointer", "move", "5", "5"); none = shot(top + "/none.png")
        for c in C:
            if c[0].startswith("windows") and not feet: windows()
            n += 1; a = run("rust", rust, c, scale); shots += len(a["pics"]); kinds.update(map(hash, a["pics"]))
            # Every case would wait for it.
            if n == 1 and c[0] not in ("bad-config", "dmenu-none") and set(a["pics"]) <= {none, "none", "gone"}: print("Rust's shows no panel: proves nothing"); sys.exit(75)
            b = run("again", rust, c, scale); d = run("blood", blood, c, scale)
            for who, x in (("again", b), ("blood", d)):
                diff = [k for k in a if a[k] != x[k]]
                if who == "blood" and c[0] == "bad-config":
                    # Rust's does not open (RUST-BUGS.md, L11): wanted.txt says how they differ.
                    lines = [[k + ": " + str(y[k]).replace(top, "T") for k in y if k not in ("err", "pics")] + [l.replace(top, "T") for l in y["err"]] + ["a panel" if q not in (none, "none", "gone") else "no panel" for q in y["pics"]] for y in (a, x)]
                    diff = []; far = verdict.apart(c[0], *lines)
                    if far: bad[who] += 1; print("blood", c[0], "at", scale + ":", " | ".join(far)[:900], flush=True)
                if diff == ["pics"] and who == "blood":
                    off = [i for i in range(max(len(a["pics"]), len(x["pics"]))) if a["pics"][i:i+1] != x["pics"][i:i+1]]
                    old = [i for i in off if leftovers(i)]; corners += len(old)
                    if old == off or c[0] in WORDS: diff = []
                if not diff: continue
                bad[who] += 1
                print("%s %s at %s: %s" % (who, c[0], scale, ", ".join("%s %r not %r" % (k, x[k], a[k]) if k != "pics" else "pictures " + " ".join(str(i) for i in range(max(len(a[k]), len(x[k]))) if a[k][i:i+1] != x[k][i:i+1]) for k in diff))[:900], flush=True)
                if KEEP and "pics" in diff:
                    os.makedirs(KEEP, exist_ok=True)
                    for i in range(len(x["pics"])):
                        if a["pics"][i:i+1] != x["pics"][i:i+1]:
                            for w in ("rust", who):
                                if os.path.exists(top + "/%s-%d.png" % (w, i)): shutil.copy(top + "/%s-%d.png" % (w, i), KEEP + "/%s-%s-%d-%s.png" % (c[0], scale, i, w))
finally:
    for f in feet: f.terminate(); f.wait()
    scoot.terminate(); scoot.wait(); shutil.rmtree(top, ignore_errors=True)
print("%d cases, %d pictures; Rust against itself differs in %d cases, Blood in %d; %d pictures with old corners in Rust's" % (n, shots, bad["again"], bad["blood"], corners))
if not bad["blood"] and len(kinds) < 2: print("all pictures are one and the same: proves nothing"); sys.exit(75)
sys.exit(bad["blood"] > 0)
