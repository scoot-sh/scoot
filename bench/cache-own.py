#!/usr/bin/env python3
"""cache-own.py DIR WHAT [--steps N] [--seed N] [--seconds N] [--kinds TEXT]: whether Blood takes old
code for new on our own sources. WHAT is where a program starts, such as scootbar.main,
or a package, such as scoot-look, whose tests are then asked. In a copy of src/ at DIR,
which it makes, it swaps two things of a kind at a place drawn by chance (arguments, sides
of an if, operands, two statements), or takes a swap back, over and over. After each the
program built with what Blood kept must have the same bytes as one built from nothing, or
the same tests must fail. DIR stays, so another call goes on from there with what Blood
kept. Stops with 1 if an answer was old. cache-edits.py does so quicker, with small code."""
import argparse, hashlib, os, random, re, shutil, subprocess, sys, tempfile, time
a = argparse.ArgumentParser(); a.add_argument("dir"); a.add_argument("what"); a.add_argument("--steps", type=int, default=10)
a.add_argument("--seed", type=int, default=1); a.add_argument("--seconds", type=int, default=100000); a.add_argument("--kinds", default=""); a = a.parse_args()
here = os.path.dirname(os.path.dirname(os.path.realpath(__file__))); root = os.path.realpath(a.dir) + "/t"; top = root + "/src"
pkgs = os.environ.get("BLOOD_PKG_CACHE") or (os.environ.get("BLOOD_CACHE_DIR") or os.path.expanduser("~/.cache/blood")) + "/v1/pkgs"
if not os.path.exists(root):
    for d in ["src", "bench", *open(here + "/bench/beside.txt").read().split()]: shutil.copytree(f"{here}/{d}", f"{root}/{d}", ignore=shutil.ignore_patterns(".blood"))
    for f in "workspace.blood", "package.lock": shutil.copy2(f"{here}/{f}", root)
program = a.what.endswith(".main"); folder = a.what.split(".")[0].replace("_", "-") if program else a.what
draw = random.Random(a.seed); began = time.time()
ONE = r"[\w.]+(?:\(\))?"
KINDS = {
    "arguments": (re.compile(r"(?<![\w.] )(\b[\w.]+\()(%s), (%s)(\))" % (ONE, ONE)), r"\1\3, \2\4"),
    "if": (re.compile(r"(\{ )([^{}\n]+)( \} else \{ )([^{}\n]+)( \})"), r"\1\4\3\2\5"),
    "operands": (re.compile(r"(\b)(%s) (-|<|>|<=|>=) (%s)\b" % (ONE, ONE)), r"\1\4 \3 \2"),
    "constants": (re.compile(r"([(\[])([A-Z][A-Z_0-9]+), ([A-Z][A-Z_0-9]+)([)\]])"), r"\1\3, \2\4"),
    "statements": (re.compile(r"^( +)([a-z][\w.]*\([^\n{}]*\))\n\1([a-z][\w.]*\([^\n{}]*\))$", re.M), r"\1\3\n\1\2"),
}
def ask(store, cache):
    """What the program is, by its bytes, or which tests fail; None if it is refused."""
    env = dict(os.environ, HOME=cache, BLOOD_DB=store, BLOOD_CACHE_DIR=cache, BLOOD_PKG_CACHE=pkgs, TMPDIR="/tmp")
    if program:
        out = os.path.dirname(root) + "/out"
        r = subprocess.run(["blood", "build", a.what, "--release", "-o", out], cwd=top, env=env, capture_output=True, text=True)
        return (hashlib.sha256(open(out, "rb").read()).hexdigest()[:16] if r.returncode == 0 else None), r.stdout + r.stderr
    r = subprocess.run(["blood", "test", a.what, "--timeout", "60"], cwd=top, env=env, capture_output=True, text=True); said = r.stdout + r.stderr
    count = re.search(r"passed=(\d+)", said)
    return (None if "rejected" in said or not count else (count[1], tuple(sorted(re.findall(r"^  rerun: blood test (.*?)(?: --engine.*)?$", said, re.M))))), said
kept = (os.path.dirname(root) + "/kept", os.path.dirname(root) + "/cache")
def both():
    warm, said = ask(*kept)
    if warm is None: return None, None, said
    with tempfile.TemporaryDirectory(dir=os.path.dirname(root)) as d: return warm, ask(d + "/s", d + "/c")[0], said
files = sorted(os.path.join(at, f) for at, _, names in os.walk(top + "/" + folder) for f in names if f.endswith(".blood") and not f.endswith("_tests.blood"))
last, fresh, said = both()
if last is None: sys.exit("it does not compile:\n" + said[-1500:])
old = int(last != fresh); print("as it is:", "the same" if not old else "OLD OR NOT REPEATABLE", flush=True)
done = refused = same = back = 0; made = []
while done < a.steps and time.time() - began < a.seconds:
    if made and draw.random() < 0.35:
        path, new, was = made.pop(draw.randrange(len(made))); kind = "taken back"
    else:
        path = draw.choice(files); text = open(path).read(); kind = draw.choice([k for k in KINDS if k in a.kinds or not a.kinds]); find, put = KINDS[kind]
        places = [m for m in find.finditer(text) if m[2] != m[3 if kind != "if" else 4] and "fn " not in text[text.rfind("\n", 0, m.start()) + 1:m.start() + 3]]
        if not places: continue
        m = draw.choice(places); new, was = m.group(0), m.expand(put)
    text = open(path).read()
    if new == was or text.count(new) != 1: continue
    open(path, "w").write(text.replace(new, was))
    warm, fresh, said = both()
    if warm is None:
        refused += 1; open(path, "w").write(text)
        if kind == "taken back": made.append((path, new, was))
        continue
    done += 1
    if kind == "taken back": back += 1
    else: made.append((path, was, new))
    if warm == last: same += 1
    last = warm
    if warm != fresh: old += 1; print("OLD after %s in %s: %r for %r" % (kind, os.path.relpath(path, top), was[:90], new[:90]), flush=True)
for path, new, was in reversed(made):
    text = open(path).read(); open(path, "w").write(text.replace(new, was, 1))
print("%s: %d edits (%d of them taken back, %d changed nothing that shows), %d refused by the compiler, %d old answers" % (a.what, done, back, same, refused, old))
sys.exit(old > 0)
