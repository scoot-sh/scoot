#!/usr/bin/env python3
"""github.py: the rows of SPEED.md on GitHub's machines (.github/workflows/blood-speed.yml).

  github.py parts [WORD...]            the parts, as the workflow's matrices. WORD: a group (1, 2, 3, builds) or a part
  github.py lay FOLDER BLOOD RUST...   puts the programs of Nix's packages into FOLDER/real and FOLDER/same
  github.py play PART ROUNDS FOLDER OUT      one part of the programs, into OUT/PART.json
  github.py build PART ROUNDS RUST_SOURCES BLOOD_SOURCES OUT     one part of the build rows
  github.py table FOLDER [PART...]     the table of all parts found there, as Markdown. Ends with 1 when a row is
                                       lost, a part has failed, or one that is named is not there
  github.py mark FOLDER VERSION RUN DATE     what a release had, for marks/VERSION.json, from the parts of its run
                                       against Rust, or against the first mark
  github.py marked [first]             the commit of the newest mark, or of the first

Both programs of a pair always run on the same machine, by turns. Before a part Blood is played against a copy of
itself, with a fifth of the rounds: the rows that come out won or lost there say how often chance alone does it.
A row is won or lost when a two-sided sign test on its pairs says so (p < 0.05), else level, as in SPEED.md.

With AGAINST=blood the other side is an older Blood, that of a mark, by the same scripts: "rust" is then the name of the
older one, in folders and in what is kept, as the scripts tell their sides by it. Two Bloods are nearly the same, and of 300 level rows chance
calls some lost every time. So what comes out slower by more than 2 % is played once more, and judged by the pairs of both times together
(p < 0.01, and more than 2 %). What is slower by less than that has a heading of its own, as many small steps make a large one; so the first
mark stays an opponent: a later version gets a mark only from a run against it.
What a mark had is told beside it and decides nothing: a figure from another day's machine proves nothing.
OLD_SHELL is the profile of the dev shell of the other side, for the build rows: each is built by its own compiler, and only Rust's shell has cargo.
ROUNDS is what the rows of a program's use get; what takes long gets a part of it. FONT and LOOKS as in speed.py."""
import glob, json, math, os, platform, re, shutil, statistics, subprocess, sys, tempfile, threading, time
HERE = os.path.dirname(os.path.realpath(__file__)); BENCH = os.path.dirname(HERE); PY = sys.executable
sys.path.insert(0, BENCH); import shipped
OLD_BLOOD = os.environ.get("AGAINST") == "blood"

# What a part plays, and how many of the ROUNDS. A word is a part of all-speed.py; "first NAME" is of order-cost.py;
# the others are functions here.
PLAYS = {
    "first": ("1", 1, ["first scoot", "first scootbar", "first scootbg", "first scootlaunch", "first scootnotify", "wallpaper", "notify"]),
    "starts": ("1", 1, ["wallpaper-start", "wallpaper-cold", "notify-start", "notify-cold", "launcher-start", "launcher-cold"]),
    "use": ("1", 1, ["use-launcher", "use-cards", "switcher", "reload", "shown"]),
    "launcher": ("2", 1, ["launcher", "launcher-old", "index", "index-cold"]),
    "bar": ("2", 1, ["popups", "crowd", "waits"]),
    "pictures": ("2", 1 / 5, ["pictures 1920x1080", "pictures 3840x2160"]),
    "large": ("2", 1 / 5, ["pictures 12000x9000"]),
    "screen": ("2", 1 / 5, ["frost", "shots"]),
    "programs": ("3", 1 / 2, ["scoot", "ctl", "bar", "portal", "gallery"]),
    "starts-3": ("3", 1 / 2, ["scoot-start", "scoot-cold", "bar-start", "bar-cold", "portal-start", "portal-cold", "gallery-start", "gallery-cold", "use-gallery"]),
    "login": ("3", 1, ["text-login", "use-login", "at-rest"]),
    "frames-1": ("3", 2 / 3, ["frames-%d" % i for i in range(1, 5)]),
    "frames-2": ("3", 2 / 3, ["frames-%d" % i for i in range(5, 9)]),
}
# What has to be there first, what is timed, and in how many of the rounds. The shortest come first. Two parts may have the same row: their pairs are put together.
BUILDS = {
    "build-again": (["fast-nothing", "programs-nothing"], ["fast-same", "programs-same"], 1),
    "build-bar": (["fast-nothing", "programs-nothing", "bar-leaf"], ["fast-leaf", "fast-leaf-cold", "programs-leaf", "bar-leaf"], 1),
    "build-compositor": (["fast-nothing", "programs-nothing"], ["fast-scoot", "fast-scoot-cold", "programs-scoot"], 1),
    "build-shared": (["fast-nothing", "programs-nothing"], ["fast-shared", "fast-shared-cold", "programs-shared"], 1),
    "build-apps": (["fast-nothing", "programs-nothing"], ["fast-apps", "fast-apps-cold", "programs-apps"], 1),
    "build-nothing": ([], ["fast-nothing", "programs-nothing"], 1),
    "suite-nothing-1": ([], ["suite-nothing"], 1 / 2),
    "suite-nothing-2": ([], ["suite-nothing"], 1 / 2),
    "suite-again": (["suite-nothing"], ["suite-same"], 1),
    "suite-bar": (["suite-nothing"], ["suite-leaf"], 1),
    "suite-shared": (["suite-nothing"], ["suite-shared"], 1),
}
ELSEWHERE = """Not played here, and measured on vm2 (SPEED.md): the lock, whose shipped program may meet a stand-in for PAM only there;
the bar's networks and the pretended cards, which need kernel modules; the switcher at other scales and memory after 10 s, whose
scripts are not in the repository; a real GPU, real DRM, and the rows of the Mac."""
TWICE = """What came out slower by more than 2 % was played once more, and is lost when the pairs of both times together say so (p < 0.01) and it is
still more than 2 %. "Slower, by little" is what a sign test calls slower by 2 % or less: it is not red, but many small steps make a large one.
A row needs 6 pairs to be lost: with fewer than 60 rounds the build rows, which get a tenth, are a trial and prove nothing.
"""
SUITE = """Rust's own tests, as they ended in the suite rows. Those of its compositor that draw with a GPU fail here within 0.1 s, as a
runner has none. That makes Rust's suite shorter, not longer, and so these rows favor Rust by it."""
DESK = """The build rows are those of a desk: the variable CI, which a runner sets, is taken out for both sides. With it `scripts/blood-build`
builds every program anew, whatever was edited, while Cargo builds only what changed."""
STEPS = {"fast": "built to try", "programs": "all programs as they ship", "bar": "the bar's tests, built and run", "suite": "all tests, built and run"}
AFTER = {"nothing": "nothing kept", "same": "nothing changed", "leaf": "after an edit in the bar", "scoot": "after an edit in the compositor",
         "shared": "after an edit in shared code", "apps": "after an edit in what the apps share"}
KINDS = "png-rgb-8-5-l png-rgb-8-5-p png-rgba-8-5-p png-g-8-5-p png-pal-8-5-p jpeg-420 jpeg-444 jpeg-gray jpeg-420-prog webp-lossy webp-lossless gif"


def parts(words):
    all = {**{k: v[0] for k, v in PLAYS.items()}, **{k: "builds" for k in BUILDS}}
    for w in words:
        if w not in all and w not in all.values(): sys.exit("github.py: no group or part: " + w)
    want = [k for k, group in all.items() if not words or k in words or group in words]
    return [k for k in want if k in PLAYS], [k for k in want if k in BUILDS]


class Machine:
    """What it was, how busy others kept it (steal), and its load while the part ran."""
    def __init__(self):
        info = open("/proc/cpuinfo").read(); model = re.search(r"model name\s*: (.*)", info); part = re.search(r"CPU part\s*: (.*)", info)
        self.told = {"cpu": model[1] if model else "%s, part %s" % (platform.machine(), part[1] if part else "?"), "cores": os.cpu_count(), "kernel": platform.release()}
        self.began, self.first, self.loads, self.over = time.time(), self.ticks(), [], threading.Event()
        threading.Thread(target=self.watch, daemon=True).start()
    def ticks(self): return [int(x) for x in open("/proc/stat").readline().split()[1:9]]
    def watch(self):
        while not self.over.wait(5): self.loads.append(os.getloadavg()[0])
    def end(self):
        self.over.set(); spent = [b - a for a, b in zip(self.first, self.ticks())]; loads = self.loads or [os.getloadavg()[0]]
        return {**self.told, "steal, %": round(100 * spent[7] / max(1, sum(spent)), 2), "load, middle": round(statistics.median(loads), 2), "load, most": max(loads), "minutes": round((time.time() - self.began) / 60, 1)}


class Play:
    """One series: RUST against BLOOD, or BLOOD's copy against BLOOD, with files of its own."""
    def __init__(self, programs, out, rounds):
        self.r, self.b, self.out, self.n, self.rows, self.failed = programs + "/rust", programs + "/blood", out, max(2, rounds), [], []; os.makedirs(out, exist_ok=True)
        self.env = dict(os.environ, SHIPPED=os.path.dirname(programs) + "/shipped.txt", SCOOT=programs + "/rust/scoot")
        for k in ("SAVE", "STAND_IN", "TURN"): self.env.pop(k, None)
    def run(self, name, *words, limit=1800, fine=(0,), **env):
        """What it said, which is kept; None when it failed. The rest of the part goes on."""
        try: r = subprocess.run([str(w) for w in words], cwd=BENCH, env={**self.env, **{k: str(v) for k, v in env.items()}}, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=limit); said, code = r.stdout, r.returncode
        except subprocess.TimeoutExpired as e: said, code = (e.stdout or b"").decode(errors="replace"), "none after %d s" % limit
        open("%s/%s.txt" % (self.out, name), "a").write(said)
        if code in fine: return said
        self.failed.append("%s: exit %s: %s" % (name, code, said.strip()[-600:])); print("FAILED", self.failed[-1], flush=True)
    def pairs(self, label, what, r, b):
        n = min(len(r), len(b))
        if n and any(r[:n] + b[:n]): self.rows.append({"label": label, "what": what, "rust": r[:n], "blood": b[:n]})
    def kept(self, name, label, what=lambda case: case):
        """The rounds that a script kept: {case: {"rust": [...], "blood": [...]}}."""
        f = "%s/%s.rows" % (self.out, name)
        for case, v in json.load(open(f)).items() if os.path.exists(f) else (): self.pairs(label, what(case), v["rust"], v["blood"])
    def play(self, word):
        began, had = time.time(), len(self.rows); key, _, more = word.partition(" ")
        own = getattr(self, "play_" + key.replace("-", "_"), None)
        if own: own(*([more] if more else []))
        else: self.table(key)
        if len(self.rows) == had and not self.failed: self.failed.append(word + ": no row came of it")
        print("%s: %d rows, %.0f s" % (word, len(self.rows) - had, time.time() - began), flush=True)
    def table(self, key):
        words = [PY, HERE + "/all-speed.py", self.r, self.b, self.out + "/table"]
        self.run(key, *words, "run", key, limit=5400, EVERY=self.n); said = self.run("rows", *words, "rows", key)
        for label, what, r, b in json.loads(said.splitlines()[-1]) if said else (): self.pairs(label, what, r, b)
    def play_first(self, name):
        save = "%s/first-%s.json" % (self.out, name)
        if self.run("first-" + name, "unshare", "-rm", PY, BENCH + "/package/order-cost.py", self.r, self.r, self.b, self.n, name + ", first", SAVE=save) is None: return
        for (scene, what), v in json.load(open(save)): self.pairs("From the start, by the clock", "%s: %s" % (name, what), v["old"], v["new"])
    def play_reload(self):
        self.run("reload", PY, "compositor/reload.py", self.n, "rust=%s/scoot" % self.r, "blood=%s/scoot" % self.b, ROWS=self.out + "/reload.rows"); self.kept("reload", "Reload, ms by the clock")
    def play_shown(self):
        self.run("shown", PY, "compositor/look-shown.py", self.n, "rust=%s/scoot" % self.r, "blood=%s/scoot" % self.b, SAVE=self.out + "/shown.rows"); self.kept("shown", "A new look, headless, us")
    def play_index(self, cold={}):
        # It ends with 143 when its compositor was still there to be ended.
        name = "index" + "-cold" * bool(cold); f = "%s/%s.rows" % (self.out, name)
        if self.run(name, "bash", "launch/launch-index.sh", self.n, self.r + "/scootlaunch", self.b + "/scootlaunch", fine=(0, 143), ROWS=f, **cold) is None or not os.path.exists(f): return
        said = [l.split() for l in open(f)]; self.pairs("Launcher with 2,000 programs", "until its first picture, us" + ", no index kept" * bool(cold), *([int(us) for p, us in said if p == who + "/scootlaunch"] for who in (self.r, self.b)))
    def play_index_cold(self): self.play_index({"COLD": 1})
    def play_popups(self):
        d = self.out + "/popups"; os.makedirs(d, exist_ok=True); self.run("popups", PY, "bar/popup-kinds.py", d, self.r + "/scootbar", self.b + "/scootbar", self.r + "/scoot", limit=3600, ROUNDS=self.n)
        if os.path.exists(d + "/kinds.json"):
            for what, v in json.load(open(d + "/kinds.json")).items(): self.pairs("Popups", what + ", us", v["rust"], v["blood"])
    def play_crowd(self):
        raw = self.out + "/crowd.raw"; self.run("crowd", PY, HERE + "/crowd-cost.py", self.b + "/scoot", 5, 50, VS=self.r + "/scoot", PAIRS=self.n, RAW=raw)
        rows = [json.loads(l) for l in open(raw)] if os.path.exists(raw) else []
        for held in dict.fromkeys(r[0] for r in rows):
            for i, what in enumerate(("work for an answer, us", "an answer by the clock, us", "the slowest hundredth, us", "a window that draws, ms a second", "a question on a new connection, us")):
                self.pairs("Compositor beside %d connections" % held, what, *([r[k][i] for r in rows if r[0] == held] for k in (2, 1)))
    def play_waits(self):
        self.run("waits", PY, HERE + "/others-wait.py", max(2, self.n // 4), "rust=%s/scoot" % self.r, "blood=%s/scoot" % self.b, ROWS=self.out + "/waits.rows"); self.kept("waits", "Another program waits, mean ms")
    def play_frost(self):
        d = self.out + "/frost"; self.run("frost", "bash", "notify/notify-frost-cost.sh", self.r + "/scootnotify", self.b + "/scootnotify", self.n, limit=3600, OUT=d, HOW="frosted", TELL=self.b + "/scootctl", BG=self.r + "/scootbg")
        try: r, b = ([[float(x) for x in l.split()] for l in open("%s/%s-frosted" % (d, who))] for who in ("rust", "blood"))
        except FileNotFoundError: return
        for i, what in enumerate(("the pointer goes to another card, us", "a new wallpaper, us", "a card comes and goes, us")): self.pairs("Cards over a frosted wallpaper", what, [x[i] for x in r], [x[i] for x in b])
    def play_shots(self):
        save = self.out + "/shots.json"; self.run("shots", PY, HERE + "/shots.py", self.r + "/scoot", self.b + "/scoot", self.n, 60, limit=3600, SAVE=save); got = {}
        for size, x in json.load(open(save)) if os.path.exists(save) else ():
            for what in x["rust"]: a = got.setdefault((size, what), ([], [])); a[0].append(x["rust"][what]); a[1].append(x["blood"][what])
        for (size, what), (r, b) in got.items(): self.pairs("Screenshots in a row, " + size, what, r, b)
    def play_pictures(self, size):
        # Sockets lie in the room too, and a socket's path has 107 bytes at most.
        log, room = "%s/pictures-%s.log" % (self.out, size), tempfile.mkdtemp(prefix="blood-pictures-", dir="/tmp")
        # A GIF that large is refused by Rust.
        kinds = [k + ":noisy" for k in KINDS.split() if k != "gif" or size != "12000x9000"]
        self.run("pictures-" + size, PY, "wallpaper/bg-kinds.py", "--rounds", self.n, "--log", log, *kinds, limit=5400, PICTURE_SIZE=size, SCREEN="1920x1080", RUST=self.r, BLOOD=self.b, SCOOT=self.r + "/scoot", ROOM=room, ROWS=log + ".rows"); shutil.rmtree(room, ignore_errors=True)
        for l in open(log) if os.path.exists(log) else ():
            m = re.match(r"(\S+):noisy .*? time (\S+) (\S+) won (\d+)/(\d+) cpu \S+ \S+ mem (\S+) (\S+) exit (\S+ \S+) differs", l)
            if not m or m[8] != "0 0": self.failed.append("a picture: " + l.strip()[:300])
        for v in map(json.loads, open(log + ".rows")) if os.path.exists(log + ".rows") else ():
            for i, what in ((0, ", ms"), (2, ", memory at most, MB")): self.pairs("Wallpaper of " + size, v["kind"].partition(":")[0] + what, [x[i] for x in v["rust"]], [x[i] for x in v["blood"]])
    def play_at_rest(self):
        self.run("at-rest", PY, "compositor/rest-cost.py", max(2, self.n // 2), "rust=%s/scoot" % self.r, "blood=%s/scoot" % self.b, ROWS=self.out + "/at-rest.rows"); self.kept("at-rest", "Compositor at rest")


def sizes(real, old_blood):
    size = lambda who, names: sum(map(os.path.getsize, {os.path.realpath("%s/%s/%s" % (real, who, n)) for n in names})) / 1024
    for name, more in (("scoot", ["scootctl"]), ("scootbar", []), ("scootbg", []), ("scootlaunch", []), ("scootlock", ["scootlock-check"]), ("scootnotify", []), ("scootgreet", []), ("scoot-look", []), ("scoot-globalshortcuts-portal", [])):
        yield {"label": "Size, KB", "what": name, "rust": [size("rust", [name] + more * old_blood)], "blood": [size("blood", [name] + more)], "middle": True}
def lay(folder, blood, *rusts):
    """Folders called rust and blood, by whose names the scripts tell their sides: once as they are, and once with Blood as both."""
    also = {"scootctl": "scoot", "scoot-greet": "scootgreet", "scoot-portal": "scoot-globalshortcuts-portal"}
    for kind in ("real", "same"):
        for who in ("rust", "blood"):
            at = "%s/%s/%s" % (folder, kind, who); os.makedirs(at)
            for package in rusts if (kind, who) == ("real", "rust") else [blood]:
                for name in sorted(os.listdir(package + "/bin")):
                    p = shipped.behind(package + "/bin/" + name)
                    if not name.startswith(".") and shipped.is_program(p): shutil.copy(p, at + "/" + name)
            for name, of in also.items():
                if (OLD_BLOOD or (kind, who) != ("real", "rust")) and not os.path.exists(at + "/" + name): os.symlink(of, at + "/" + name)
    with open(folder + "/shipped.txt", "w") as f: subprocess.run([PY, BENCH + "/shipped.py", "note", blood, folder + "/real/rust"], stdout=f, check=True)


def keep(out, name, told): os.makedirs(out, exist_ok=True); json.dump({"part": name, "against": "blood" if OLD_BLOOD else "rust", "refs": {k: os.environ.get(k, "") for k in ("RUST_SHA", "BLOOD_SHA")}, **told}, open("%s/%s.json" % (out, name), "w"))
def play(name, rounds, folder, out):
    machine, folder, out = Machine(), os.path.realpath(folder), os.path.realpath(out); _, share, words = PLAYS[name]; n = max(2, round(int(rounds) * share)); got = {}
    for kind, count in (("same", max(2, n // 5)), ("real", n)):
        p = got[kind] = Play("%s/%s" % (folder, kind), "%s/%s-%s" % (out, name, kind), count); print("== %s, %d rounds" % (kind, count), flush=True)
        slow = []
        for w in words: had = len(p.rows); p.play(w); slow += [w] * any(map(suspect, p.rows[had:]))
    if OLD_BLOOD and slow:
        got["again"] = p = Play(folder + "/real", "%s/%s-again" % (out, name), n); print("== once more, %d rounds" % n, flush=True)
        for w in slow: p.play(w)
    if name == "programs": got["real"].rows += sizes(folder + "/real", OLD_BLOOD)
    failed = [said + f for kind, said in (("same", "against its copy, "), ("real", ""), ("again", "once more, ")) if kind in got for f in got[kind].failed]
    keep(out, name, {"machine": machine.end(), "rows": got["real"].rows, "same": got["same"].rows, "again": got["again"].rows if "again" in got else [], "failed": failed})


def build(name, rounds, rust, blood, out):
    machine, rust, blood, out = Machine(), *map(os.path.realpath, (rust, blood, out)); before, timed, share = BUILDS[name]; n = max(1, round(int(rounds) * share)); os.makedirs(out, exist_ok=True); failed, tests = [], []
    # Cargo goes by the dates of files: what ships has sources and a folder of its own (build-rounds.sh).
    ship, target = rust + "-ship", rust + "-target"
    if not OLD_BLOOD and not os.path.exists(ship): shutil.copytree(rust, ship, symlinks=True, ignore=shutil.ignore_patterns(".git", "target"))
    def step(who, what, save):
        own = who == "rust" and what.startswith("programs-"); shell, sides, side, more = [], [ship if own else rust, blood], who, ""
        if who == "rust" and "OLD_SHELL" in os.environ: shell = ["nix", "develop", os.environ["OLD_SHELL"], "--command"]
        if OLD_BLOOD and who == "rust": sides, side, more = [rust, rust], "blood", "-old"
        r = subprocess.run([*shell, PY, HERE + "/build-times.py", *sides, "%s/%s-%s%s.json" % (out, name, save, more), what], env=dict(os.environ, WHO=side, TARGET=target + "-ship" * own, LIMIT="3000"), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        print(r.stdout.strip(), flush=True); tests.extend(re.findall(r"Summary \[.*?\] *(.*)", r.stdout))
        if r.returncode: failed.append("%s %s: exit %d: %s" % (who, what, r.returncode, r.stdout.strip()[-600:]))
        return not r.returncode
    def steps(save):
        got = {}
        for f, old in (("%s/%s-%s%s.json" % (out, name, save, more), more) for more in ("", "-old")):
            if os.path.exists(f): got.update({k.replace("blood ", "rust ") if old else k: [x[0] for x in v] for k, v in json.load(open(f)).items()})
        return got
    def turns(some, save):
        for i in range(n):
            for what in some:
                for who in ("rust", "blood")[::-1 if i % 2 else 1]: step(who, what, save)
    ready = all(step(who, what, "before") for what in before for who in ("rust", "blood")); same = []
    if ready:
        # The copy of a build is the same build once more.
        for what in timed:
            for _ in range(2 * max(1, n // 2)): step("blood", what, "same")
        turns(timed, "real")
    def told(what): kind, after, *cold = what.split("-"); return {"label": "Build, s: " + STEPS[kind], "what": AFTER[after] + ", files out of memory" * bool(cold)}
    for k, v in steps("same").items(): same.append({**told(k.split(" ")[1]), "rust": v[::2][:len(v) // 2], "blood": v[1::2]})
    def rows_of(got): return [{**told(what), "rust": got["rust " + what], "blood": got["blood " + what]} for what in timed if "rust " + what in got and "blood " + what in got]
    got = steps("real"); rows = rows_of(got); slow = [what for what in timed if OLD_BLOOD and any(map(suspect, rows_of({k: v for k, v in got.items() if k.endswith(" " + what)})))]
    if slow: print("== once more, %d rounds" % n, flush=True); turns(slow, "again")
    if not OLD_BLOOD and "rust fast-leaf" in got and "blood programs-leaf" in got: rows.append({"label": "Not like for like, s", "what": "an edit in the bar: Rust built to try, Blood as it ships", "rust": got["rust fast-leaf"], "blood": got["blood programs-leaf"], "aside": True})
    keep(out, name, {"machine": machine.end(), "rows": rows, "same": same, "again": rows_of(steps("again")), "failed": failed, "tests": sorted(set(tests))})


def verdict(row, chance=.05):
    """(lost, level or won, in how many Blood took less)"""
    if row.get("middle"): r, b = row["rust"][0], row["blood"][0]; return ("won" if b < r else "lost" if b > r else "level"), "one number"
    if "of" in row: k, n = row["less"], row["of"]
    else: some = [(x, y) for x, y in zip(row["rust"], row["blood"]) if x != y]; k, n = sum(y < x for x, y in some), len(some)
    if not n: return "level", "the same"
    p = min(1, 2 * sum(math.comb(n, i) for i in range(min(k, n - k) + 1)) / 2 ** n)
    return ("level" if p >= chance else "won" if 2 * k > n else "lost"), "%d of %d" % (k, n)
def much(row): return statistics.median(row["blood"]) > 1.02 * statistics.median(row["rust"])
def suspect(row):
    """Is it to be played once more? Lost, and by more than 2 %. Fewer than 6 pairs, as in a part that shares its row with another, are never lost: there all of them have to be slower."""
    pairs = list(zip(row["rust"], row["blood"]))
    return much(row) and (verdict(row)[0] == "lost" or len(pairs) < 6 and all(r < b for r, b in pairs))
def twice(row, again):
    """The verdict on two Bloods. One stray round decides nothing: the pairs of both times are judged together, and more strictly, as the first time chose the row."""
    v, less = verdict(row)
    if again:
        both = {**row, "rust": row["rust"] + again["rust"], "blood": row["blood"] + again["blood"]}
        less += ", then " + verdict(again)[1]; v = verdict(both, .01)[0]; row = both
        if v == "won": v = "level"
    # A size has one number, the same each time.
    return ("little" if v == "lost" and not much(row) else v), less
def number(v):
    """Three digits, but no zero at the end that no round has: a script that said 0.052 did not measure 0.0520."""
    known = max(len(repr(round(float(x), 9)).partition(".")[2]) if x != int(x) else 0 for x in v); v = statistics.median(v)
    if v >= 100 or v == int(v): return "{:,.0f}".format(v)
    least = "%.3g" % v; full = "%#.3g" % v
    return full if len(full.partition(".")[2]) <= known else least
def together(rows):
    """A row that several parts have, from different machines, with the pairs of all. What has no pairs stays as it is."""
    out = {}
    for row in rows:
        at = out.setdefault((row["label"], row["what"]), {**row, "rust": [], "blood": []}) if not {"of", "middle"} & set(row) else None
        if at is None: out[row["label"], row["what"], len(out)] = row; continue
        for who in ("rust", "blood"): at[who] = at[who] + row[who]
    return list(out.values())
def table(folder, want):
    """The Markdown, and whether all is there and nothing is lost."""
    parts = {p["part"]: p for p in (json.load(open(f)) for f in sorted(glob.glob(folder + "/**/*.json", recursive=True))) if isinstance(p, dict) and "machine" in p}
    old = {p.get("against", "rust") for p in parts.values()} == {"blood"}; again = {(r["label"], r["what"]): r for r in together([r for p in parts.values() for r in p.get("again", [])])}
    had = {(r["label"], r["what"]): r["blood"] for r in newest()["rows"]} if old and newest() else {}
    A, B = ("Old", "New") if old else ("Rust", "Blood"); more = " %s had |" % newest()["version"] if had else ""
    out, missing = [], [w for w in want if w not in parts]; refs = sorted({(p["refs"]["RUST_SHA"], p["refs"]["BLOOD_SHA"]) for p in parts.values()})
    rows = together([r for p in parts.values() for r in p["rows"]]); told = [(*(twice(r, again.get((r["label"], r["what"]))) if old else verdict(r)), r) for r in rows]; like = [t for t in told if not t[2].get("aside")]; same = [verdict(r)[0] for p in parts.values() for r in p["same"]]
    count = {v: sum(t[0] == v for t in like) for v in ("lost", "level", "won")}; little = sum(t[0] == "little" for t in like); failed = [(k, f) for k, p in parts.items() for f in p["failed"]]
    out.append("## %s on GitHub's machines\n\n**%d lost, %s%d level, %d won.** %s\n" % ("Blood and an older one" if old else "Rust and Blood", count["lost"], "%d slower by little, " % little if old else "", count["level"], count["won"], "; ".join("%s `%s`, %s `%s`" % (A, r[:9], B, b[:9]) for r, b in refs)))
    if old: out.append(TWICE)
    if had: out.append("What %s had was measured on another day, on another machine: it is to read, and decides nothing.\n" % newest()["version"])
    out.append("Blood against a copy of itself: of %d rows %d came out as lost and %d as won, by chance alone.\n" % (len(same), same.count("lost"), same.count("won")))
    for k in missing: out.append("**Not there: `%s`.** Nothing is known of its rows." % k)
    for k, f in failed: out.append("**Failed in `%s`:**\n\n```\n%s\n```\n" % (k, f.replace("```", "'''")))
    for title, some in (("Lost", [t for t in like if t[0] == "lost"]), ("Slower, by little", [t for t in like if t[0] == "little"]), ("Level", [t for t in like if t[0] == "level"]), ("Won", [t for t in like if t[0] == "won"]), ("Not like for like, and not counted", [t for t in told if t[2].get("aside")])):
        if not some: continue
        out.append("\n### %s\n\n| | | %s | %s | Less in |%s\n|---|---|---|---|---|%s" % (title, A, B, more, "---|" * bool(more))); last = None
        for v, less, r in some: out.append("| %s | %s | %s | %s | %s |" % ("" if r["label"] == last else r["label"], r["what"].replace("|", "/"), number(r["rust"]), number(r["blood"]), less) + (" %s |" % (number([had[r["label"], r["what"]]]) if (r["label"], r["what"]) in had else "") if more else "")); last = r["label"]
    out.append("\n### The machines\n\n| Part | Processor | Kernel | Steal, % | Load, middle and most | Minutes |\n|---|---|---|---|---|---|")
    for k, p in parts.items(): m = p["machine"]; out.append("| %s | %d of %s | %s | %s | %s, %.1f | %s |" % (k, m["cores"], m["cpu"], m["kernel"], m["steal, %"], m["load, middle"], m["load, most"], m["minutes"]))
    tests = sorted({t for p in parts.values() for t in p.get("tests", [])})
    if tests: out.append("\n" + SUITE + "\n\n" + "\n".join("- " + t for t in tests))
    if any(k in BUILDS for k in parts): out.append("\n" + DESK)
    out.append("\n" + ELSEWHERE)
    return "\n".join(out), not (count["lost"] or missing or failed or not parts)


MARKS = HERE + "/marks"
def newest(pick=max):
    """The mark of the latest version, or with min of the first, or None."""
    found = [(tuple(map(int, m[1].split("."))), f) for f in glob.glob(MARKS + "/*.json") for m in [re.match(r"(\d+(?:\.\d+)*)\.json$", os.path.basename(f))] if m]
    return json.load(open(pick(found)[1])) if found else None
def unit(row):
    m = re.search(r"\b(KB|MB|ns|us|ms)\b", row["what"]) or re.search(r", (KB|MB|ns|us|ms|mean ms|s)\b", row["label"])
    if not m: sys.exit("github.py: in what is this row? %(label)s: %(what)s" % row)
    return m[1].replace("mean ", "")
def mark(folder, version, run, date):
    """Every row of a run, with one row on a line. A row whose script told only its median has no tenths. The first mark is of a run
    against Rust; each later one has to be of a run against the first, so that small losses are seen where they add up."""
    parts = [p for p in (json.load(open(f)) for f in sorted(glob.glob(folder + "/**/*.json", recursive=True))) if isinstance(p, dict) and "machine" in p]
    refs = {tuple(p["refs"].values()) for p in parts}; failed = [p["part"] for p in parts if p["failed"]]
    if len(refs) != 1 or failed: sys.exit("github.py: no mark: %d pairs of commits, failed: %s" % (len(refs), failed))
    against, = {p.get("against", "rust") for p in parts}; first = newest(min)
    if against == "blood" and (not first or first["version"] == version or parts[0]["refs"]["RUST_SHA"] != first["blood_commit"]): sys.exit("github.py: no mark: it has to be of a run against the first one, old=%s" % (first and first["blood_commit"]))
    again = {(r["label"], r["what"]): r for r in together([r for p in parts for r in p.get("again", [])])}; beside = "rust" if against == "rust" else first["version"]
    of = {}
    for p in parts:
        for r in p["rows"]: of.setdefault((r["label"], r["what"]), []).append(p["part"])
    rows = []; all = together([r for p in parts for r in p["rows"]]); count = {(r["label"], r["what"]): r["of"] for r in all if "of" in r}
    if len(all) != len(of): sys.exit("github.py: no mark: two rows have one name")
    short = lambda v: float("%.4g" % v)
    for r in all:
        v, less = verdict(r) if against == "rust" else twice(r, again.get((r["label"], r["what"]))); b = r["blood"]; tenths = statistics.quantiles(b, n=10, method="inclusive") if len(b) > 1 else [None] * 9
        # The memory of a picture is one number of the rounds that its time has.
        n = r["of"] if "of" in r else count.get((r["label"], r["what"].replace(", memory at most, MB", ", ms")), 1) if r.get("middle") else len(b)
        rows.append({"label": r["label"], "what": r["what"], "unit": unit(r), "blood": short(statistics.median(b)), "tenth": tenths[0] and short(tenths[0]), "nine_tenths": tenths[8] and short(tenths[8]), "rounds": n,
                     beside: short(statistics.median(r["rust"])), "verdict": "aside" if r.get("aside") else v, "less_in": less, "parts": of[r["label"], r["what"]]})
    (rust, blood), = refs; lines = lambda some: ",\n".join("    " + json.dumps(x) for x in some)
    print('{\n  "version": %s, "date": %s, "run": %s,\n  "blood_commit": "%s", "%s_commit": "%s",\n  "machines": [\n%s\n  ],\n  "rows": [\n%s\n  ]\n}' % (*map(json.dumps, (version, date, int(run))), blood, beside, rust, lines({"part": p["part"], **p["machine"]} for p in parts), lines(rows)))


if __name__ == "__main__":
    # The workflow's own words: crowd-cost.py and others read ROUNDS too, as how often they ask in one round.
    for k in ("PART", "ROUNDS", "FEW"): os.environ.pop(k, None)
    do, words = (sys.argv + [""])[1], sys.argv[2:]
    if do == "parts": print("programs=%s\nbuilds=%s" % tuple(map(json.dumps, parts(words))))
    elif do == "lay" and len(words) > 2: lay(*words)
    elif do == "play" and len(words) == 4 and words[0] in PLAYS: play(*words)
    elif do == "build" and len(words) == 5 and words[0] in BUILDS: build(*words)
    elif do == "mark" and len(words) == 4: mark(*words)
    elif do == "marked" and words in ([], ["first"]) and newest(): print(newest(min if words else max)["blood_commit"])
    elif do == "table" and words: said, fine = table(words[0], words[1:]); print(said); sys.exit(not fine)
    else: sys.exit(__doc__)
