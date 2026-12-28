#!/usr/bin/env python3
"""all-speed.py RUST_DIR BLOOD_DIR SAVE_DIR [run|show|rows] [PART...]: the whole table of SPEED.md.

"run" measures each part in short turns until it has its rounds, Rust and Blood by turns in
each; what SAVE_DIR has already counts, so the same command goes on where it stopped. TURN is
put before each turn (a queue of the machine, say). "show" prints the table, as Markdown: what
is lost first, then what a sign test on the pairs cannot decide, then what is won, and last
the frames and sizes. "rows" prints every round of each row, as JSON (github.py). TIMES is a file of build-times.py to add. MORE=2 asks for twice the rounds,
EVERY=60 for as many of each part. FONT and LOOKS as in speed.py."""
import json, math, os, shlex, statistics, subprocess, sys, time
if len(sys.argv) < 4: sys.exit(__doc__)
RUST, BLOOD, SAVED = map(os.path.realpath, sys.argv[1:4]); DO = (sys.argv + ["run"])[4]; WANT = sys.argv[5:]
HERE = os.path.dirname(os.path.realpath(__file__)); TURN = shlex.split(os.environ.get("TURN", "")); MORE = float(os.environ.get("MORE", 1)); EVERY = int(os.environ.get("EVERY", 0))
PROGRAMS = [("scoot", "Compositor", "scoot"), ("bar", "Bar", "scootbar"), ("wallpaper", "Wallpaper", "scootbg"), ("ctl", "scootctl", "scootctl"), ("launcher", "Launcher", "scootlaunch"), ("gallery", "Gallery", "scootlaunch --looks"), ("lock", "Lock", "scootlock"), ("notify", "Notifications", "scootnotify"), ("portal", "Portal", "portal")]
FILES = [("Compositor with scootctl", "scoot", ["scoot", "scootctl"]), ("Bar", "scootbar", ["scootbar"]), ("Wallpaper", "scootbg", ["scootbg"]), ("Launcher", "scootlaunch", ["scootlaunch"]), ("Lock with its checker", "scootlock", ["scootlock", "scootlock-check"]), ("Notifications", "scootnotify", ["scootnotify"]), ("Portal", "scoot-globalshortcuts-portal", ["scoot-portal"]), ("Login screen", "scootgreet", ["scoot-greet"])]


class Part:
    """Rounds of one script: how many a turn, how many in all, and what it is started with."""
    def __init__(self, label, script, words, turn, all, note="", before=(), **env): self.label, self.script, self.words, self.turn, self.all, self.note, self.before, self.env = label, script, words, turn, EVERY or math.ceil(all * MORE), note, before, env


PARTS = {}
for key, label, name in PROGRAMS:
    PARTS[key] = Part(label, "speed.py", [name], 2 if key == "gallery" else 4, 12)
    if key == "ctl": continue
    PARTS[key + "-start"] = Part(label, "speed.py", [name], 5 if key == "gallery" else 10, 40, ", files in memory", STARTS="1")
    PARTS[key + "-cold"] = Part(label, "speed.py", [name], 5 if key == "gallery" else 10, 40, ", files on disk", STARTS="1", COLD="1")
PARTS["launcher-old"] = Part("Launcher", "speed.py", ["scootlaunch"], 4, 60, ", programs installed before", OLD="1")
PARTS["switcher"] = Part("Switcher", "memory-parts.py", ["switcher"], 10, 40)
# It hides its memory from its own user.
PARTS["text-login"] = Part("Text login", "memory-parts.py", ["login"], 10, 40, before=("unshare", "-r"))
for key, label in (("launcher", "Launcher"), ("gallery", "Gallery"), ("cards", "Notifications"), ("lock", "Lock"), ("login", "Login screen")):
    PARTS["use-" + key] = Part(label, "app-cost.py", [key], 10, 40, EACH="1")
for i, scenes in enumerate(("one three rounded faded", "at_125 at_150 at_200 stretched", "turned_90 turned_180 turned_270", "film film_stretched many dragged", "layers_plain", "layers_stretched", "layers_turned", "one_on_paper three_on_paper")):
    PARTS["frames-%d" % (i + 1)] = Part("A frame, ms", "blend.py", scenes.split(), 10 if i < 4 else 8, 20 if i < 4 else 16)


def saved(key): return "%s/%s.json" % (SAVED, key)
def rounds(key):
    """[(what, Rust's, Blood's)] of a part, in the order measured."""
    try: got = json.load(open(saved(key)))
    except FileNotFoundError: return []
    script = PARTS[key].script
    if script == "memory-parts.py": return [("%s, %s" % (k[1], {"TOTAL": "KB"}.get(what, "us")), v["rust"], v["blood"]) for k, all in got for what, v in all.items() if what in ("TOTAL", "processor, us")]
    if script == "speed.py": return [(k[1], v.get("rust", []), v.get("blood", [])) for k, v in got]
    if script == "blend.py": return [(k.replace("_", " "), v["rust"], v["blood"]) for k, v in got.items()]
    out = [(k, [r["rust"][k] for r in got], [r["blood"][k] for r in got]) for k in got[0]["rust"] if k not in ("each", "those after, us")]
    each = len(got[0]["rust"].get("each", []))
    # The first two steps are rows already; those after them are told in thirds, for a loss hides in a mean.
    for a in range(2, each, max(1, (each - 2) // 3)):
        b = min(each, a + max(1, (each - 2) // 3)); mean = lambda who: [statistics.mean(r[who]["each"][a:b]) for r in got]
        out.append(("step %s, us" % (a + 1 if b - a == 1 else "%d to %d" % (a + 1, b)), mean("rust"), mean("blood")))
    return out
def done(key): return min([min(len(r), len(b)) for _, r, b in rounds(key)] or [0])


def run(key):
    p = PARTS[key]; turn = p.turn; stamp = saved(key) + ".began"
    while done(key) < p.all:
        before = done(key); n = min(turn, p.all - before)
        words = [RUST, BLOOD, str(n), *p.words] if p.script in ("speed.py", "memory-parts.py") else [RUST + "/scoot", BLOOD + "/scoot", str(n), *p.words] if p.script == "blend.py" else [*p.words, str(n), "rust=" + RUST, "blood=" + BLOOD]
        # When its turn came, for the next one is as long as fits into 150 s.
        e = subprocess.run([*TURN, "bash", "-c", 'touch "$0"; exec "$@"', stamp, "timeout", "190", *p.before, sys.executable, HERE + "/" + p.script, *words], env=dict(os.environ, SAVE=saved(key), **p.env), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        if done(key) == before: sys.exit("%s: no round came of it (exit %d)\n%s" % (key, e.returncode, e.stdout[-1500:]))
        turn = max(1, int((done(key) - before) * 150 / max(1, time.time() - os.path.getmtime(stamp)))); os.remove(stamp)
        print("%s: %d of %d" % (key, done(key), p.all), flush=True)


def sign(r, b):
    """What a two-sided sign test on the pairs says, and in how many of them Blood took less."""
    pairs = [(x, y) for x, y in zip(r, b) if x != y]; n = len(pairs); k = sum(y < x for x, y in pairs)
    if not n: return "level", "the same"
    if len(r) == 1: return ("win" if k else "loss"), ""
    p = min(1, 2 * sum(math.comb(n, i) for i in range(min(k, n - k) + 1)) / 2 ** n)
    return ("level" if p >= .05 else "win" if 2 * k > n else "loss"), "%d of %d" % (k, n)
def number(v):
    v = statistics.median(v); return "0" if not v else "{:,.0f}".format(v) if v >= 100 else "%.1f" % v if v >= 10 else "%.2f" % v
def show(keys):
    rows, frames = [], []
    for key in keys:
        for what, r, b in rounds(key):
            n = min(len(r), len(b)); r, b = r[:n], b[:n]
            if not n or not any(r + b): continue
            (frames if PARTS[key].script == "blend.py" else rows).append((PARTS[key].label, what + PARTS[key].note, number(r), number(b), *sign(r, b)))
    def table(title, some):
        if not some: return
        print("\n### %s\n\n| | | Rust | Blood | Less in |\n|---|---|---|---|---|" % title); last = None
        for label, what, r, b, _, count in some: print("| %s | %s | %s | %s | %s |" % ("" if label == last else label, what, r, b, count)); last = label
    for title, verdict in (("Lost", "loss"), ("Level", "level"), ("Won", "win")): table(title, [x for x in rows if x[4] == verdict])
    if frames:
        print("\n### Frames\n\n| ms a frame | Rust | Blood | Less in | |\n|---|---|---|---|---|")
        for _, what, r, b, v, count in frames: print("| %s | %s | %s | %s | %s |" % (what, r, b, count, v))
    size = lambda folder, names: sum(map(os.path.getsize, {os.path.realpath(folder + "/" + n) for n in names})) / 1024
    print("\n### Sizes\n\n| KB | Rust | Blood | |\n|---|---|---|---|")
    for label, one, others in FILES:
        try: r, b = size(RUST, [one]), size(BLOOD, others)
        except FileNotFoundError as e: print("| %s | not there: %s | | |" % (label, os.path.basename(e.filename))); continue
        print("| %s | %s | %s | %s |" % (label, number([r]), number([b]), "win" if b < r else "loss"))
    if os.environ.get("TIMES"): subprocess.run([sys.executable, HERE + "/build-times.py", "show", os.environ["TIMES"]])


if set(WANT) - set(PARTS) or DO not in ("run", "show", "rows"): sys.exit("parts: " + " ".join(PARTS))
os.makedirs(SAVED, exist_ok=True)
if DO == "rows": print(json.dumps([[PARTS[key].label, what + PARTS[key].note, r, b] for key in WANT or PARTS for what, r, b in rounds(key)])); sys.exit()
if DO == "run":
    for key in WANT or PARTS: run(key)
show(WANT or PARTS)
