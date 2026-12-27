#!/usr/bin/env python3
"""memory-parts.py RUST_DIR BLOOD_DIR [ROUNDS [SCENE...]]: where the memory of the
quietest programs lies, by mapping, in KB: each as if no second copy of it ran (as
memory.sh), and the processor time to get there. Scenes: switcher (fresh, open, at
rest), login (a text login that waits for a password; greetd is greetd.pl) and
reader (the accessibility probe). FONT is a font file; ALL=1 names every mapping.
A text login hides its memory from its own user: run that under "unshare -r".
SAVE is a file that keeps the rounds, so that several short runs make one table."""
import collections, glob, json, os, re, shutil, signal, statistics, subprocess, sys, tempfile, time
if len(sys.argv) < 3: sys.exit(__doc__)
RUST, BLOOD = map(os.path.realpath, sys.argv[1:3]); ROUNDS = int((sys.argv + ["5"])[3]) if len(sys.argv) > 3 else 5
HERE = os.path.dirname(os.path.realpath(__file__)); sys.path.insert(0, HERE + "/.."); import shipped; shipped.start({"rust": RUST, "blood": BLOOD}); FONT = os.environ.get("FONT", ""); ALL = os.environ.get("ALL")
def cpu(pid): return int(open("/proc/%d/schedstat" % pid).read().split()[0]) / 1000
def parts(pid):
    exe = os.readlink("/proc/%d/exe" % pid); got = collections.Counter(); name = ""
    for l in open("/proc/%d/smaps" % pid):
        w = l.split()
        if "-" in w[0] and not w[0].endswith(":"):
            path = w[5] if len(w) > 5 else "anonymous"; own = path == exe
            if own: name = {"r-xp": "own text", "r--p": "own constants, relocated", "rw-p": "own data"}.get(w[1], "own other")
            elif path in ("[heap]", "[stack]", "anonymous"): name = path.strip("[]")
            elif ".so" in path: name = "libraries, written" if "w" in w[1] else "libraries"
            else: name = "other files"
            if ALL and not own: name = path + " " + w[1]
        elif w[0] == ("Rss:" if own else "Pss:"): got[name] += int(w[1]); got["TOTAL"] += int(w[1])
        elif w[0] == "Private_Dirty:": got["(written)"] += int(w[1])
    return got
class World:
    def __init__(self, desk):
        self.dir = d = tempfile.mkdtemp(prefix="blood-parts-"); self.kids = []; os.chmod(d, 0o700)
        for x in ("cfg/scoot", "state/scoot/look", "data/applications", "data/wayland-sessions"): os.makedirs(d + "/" + x)
        open(d + "/cfg/scoot/config.toml", "w").close()
        open(d + "/data/wayland-sessions/scoot.desktop", "w").write("[Desktop Entry]\nName=Scoot\nExec=scoot --session\n")
        self.env = {"PATH": "/nowhere", "HOME": d, "USER": "nobody", "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_CACHE_HOME": d + "/cache", "XDG_DATA_HOME": d + "/data", "XDG_DATA_DIRS": d + "/data", "SCOOT_SOCKET": d + "/ipc.sock", "GREETD_SOCK": d + "/greetd.sock"}
        if desk:
            self.start([RUST + "/scoot", "--headless", "--width", "1200", "--height", "700", "--socket", d + "/ipc.sock"]); self.until(lambda: glob.glob(d + "/wayland-?") and os.path.exists(d + "/ipc.sock"))
            self.env["WAYLAND_DISPLAY"] = os.path.basename(glob.glob(d + "/wayland-?")[0])
            for i in range(3): self.start([shutil.which("foot"), "-f", "monospace:size=11", "-a", "app%d" % i, "-T", "window %d" % i, shutil.which("cat")])
            self.until(lambda: self.msg("windows").count('"id"') >= 3)
    def start(self, argv, **k):
        p = subprocess.Popen(argv, env=self.env, cwd=self.dir, stdout=subprocess.DEVNULL, stderr=open(self.dir + "/log", "a"), **{"stdin": subprocess.DEVNULL, **k}); self.kids.append(p); return p
    def msg(self, *w): return subprocess.run([RUST + "/scoot", "msg", *w], env=self.env, capture_output=True, text=True).stdout
    def until(self, ready):
        end = time.time() + 15
        while not ready():
            if time.time() > end: raise SystemExit("not ready: " + open(self.dir + "/log").read()[-600:])
            time.sleep(.02)
    def end(self, p): p.poll() is None and p.terminate(); p.wait(); self.kids.remove(p)
    def close(self):
        for p in reversed(self.kids): p.poll() is None and p.terminate(); p.wait()
        shutil.rmtree(self.dir, ignore_errors=True)
def switcher(w, dir):
    p = w.start([dir + "/scootlaunch", "--switcher"] + (["--font", FONT] if FONT else [])); time.sleep(.5); start = cpu(p.pid); yield "fresh", start, parts(p.pid)
    w.msg("action", "switcher", "next"); time.sleep(.3); yield "open", cpu(p.pid) - start, parts(p.pid)
    for _ in range(5): w.msg("action", "switcher", "next"); time.sleep(.03)
    w.msg("action", "switcher", "cancel"); time.sleep(.3); yield "at rest", cpu(p.pid) - start, parts(p.pid); w.end(p)
def login(w, dir):
    open(w.dir + "/script", "w").write("secret\tPassword: \tmade-up\n")
    g = w.start([shutil.which("perl"), HERE + "/../lock/greetd.pl", w.dir + "/greetd.sock", w.dir + "/script", w.dir + "/said"]); w.until(lambda: os.path.exists(w.dir + "/greetd.sock"))
    me = dir + "/scootgreet" if os.path.exists(dir + "/scootgreet") else dir + "/scoot-greet"
    p = w.start([me, "login", "--user", "ann"], stdin=subprocess.PIPE); time.sleep(.5); assert p.poll() is None, open(w.dir + "/log").read()
    yield "waits", cpu(p.pid), parts(p.pid); p.stdin.close(); w.end(p); w.end(g); os.unlink(w.dir + "/greetd.sock")
def reader(w, dir):
    p = w.start([dir + "/a11y-probe", "screen"], stdin=subprocess.PIPE); time.sleep(.4); yield "without a bus", cpu(p.pid), parts(p.pid); p.stdin.close(); w.end(p)
save = os.environ.get("SAVE"); seen = {tuple(k): v for k, v in json.load(open(save))} if save and os.path.exists(save) else {}
for scene in sys.argv[4:] or ["switcher", "login"]:
    w = World(scene == "switcher")
    try:
        for r in range(ROUNDS):
            for who, dir in (("rust", RUST), ("blood", BLOOD)) if r % 2 == 0 else (("blood", BLOOD), ("rust", RUST)):
                for state, us, got in globals()[scene](w, dir):
                    got["processor, us"] = us
                    for k, v in got.items(): seen.setdefault((scene, state), {}).setdefault(k, {}).setdefault(who, []).append(v)
            if save: json.dump([[k, v] for k, v in seen.items()], open(save, "w"))
    finally: w.close()
def less(v):
    pairs = [(r, b) for r, b in zip(v.get("rust", []), v.get("blood", [])) if r != b]; return sum(b < r for r, b in pairs), len(pairs)
print("load %s, medians of %d" % (open("/proc/loadavg").read().split()[0], max(len(x) for v in seen.values() for w in v.values() for x in w.values())))
for at, all in seen.items():
    print("%s, %s" % at)
    for k, v in sorted(all.items(), key=lambda x: -max(statistics.median(y) for y in x[1].values())): print("  %-30s rust %7.0f   blood %7.0f   less in %d of %d" % (k[-60:], *(statistics.median(v.get(x, [0])) for x in ("rust", "blood")), *less(v)))
