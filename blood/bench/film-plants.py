#!/usr/bin/env python3
"""film-plants.py [NAME...]: plants bugs in what a capture copies, what the recorder
asks for and what is said when no card can be had, one at a time in a copy, and runs
the tests beside it. Every one must make a test fail. PLANTS_DIR keeps the copy for
the next run. Run with blood on PATH."""
import os, shutil, subprocess, sys, tempfile
here = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
if shutil.which("blood") is None: sys.exit("no blood on PATH")
K = "scoot/"
BUGS = [
    ("trail-off-by-one", "trail", "for v in version + 1..t.last + 1", "for v in version + 2..t.last + 1", "trail_tests"),
    ("trail-over-a-gap", "trail", "if version == t.last + 1 {", "if version > t.last {", "trail_tests"),
    ("trail-too-old", "trail", "t.last - version > t.n", "t.last - version > t.n + 1", "trail_tests"),
    ("first-not-whole", "capture", "if since is .Some(d) { all = d } else { all.add(ALL) }", "if since is .Some(d) { all = d }", "capture_tests"),
    ("behind-unheard", "capture", "    all.append(news)\n", "", "capture_tests"),
    ("buffer-unheard", "capture", "let all = w.clients[c].films[f].behind", "let all = Damage {}", "capture_tests"),
    ("silence-is-nothing", "capture", "if all.n == 0 { all.add(ALL) }\n    all.append", "all.append", "capture_tests"),
    ("old-pointer-stays", "capture", "    all.add(l.tip)\n", "", "capture_tests"),
    ("rows-from-the-edge", "shoot", "let (at, to) = (((y * p.width + r.x0)", "let (at, to) = (((y * p.width)", "capture_tests"),
    ("not-solid", "shoot", "if solid { solidify(", "if solid && false { solidify(", "capture_tests"),
    ("cut-unnoticed", "shoot", "last == 0 || scoot.sys.still_has(fd, last - 1)", "last == 0 || true || scoot.sys.still_has(fd, last - 1)", "capture_tests"),
    ("other-buffer", "record/camera", "c.behind[1 - c.lent].append", "c.behind[c.lent].append", "record_tests"),
    ("silent-compositor", "record/camera", "if c.coming.n == 0 { whole() } else { c.coming }", "c.coming", "record_tests"),
    ("news-pile-up", "record/camera", "    c.coming.clear()\n", "", "record_tests"),
    ("seat-or-card", "refusal", "tried.all({ t => t.1 == .Seat })", "tried.any({ t => t.1 == .Seat })", "refusal_tests"),
    ("seat-never", "refusal", "tried.all({ t => t.1 == .Seat })", "tried.len() > 9", "refusal_tests"),
    ("named-by-whom", "refusal", "named by `[tty] gpu", "given by `[tty] gpu", "refusal_tests"),
]
top = os.environ.get("PLANTS_DIR") or tempfile.mkdtemp(prefix="blood-film-plants-"); missed = []
try:
    os.makedirs(top, exist_ok=True)
    subprocess.run(["rsync", "-a", "--delete", "--exclude", ".blood", here + "/", top + "/ws/"], check=True)
    env = dict(os.environ, BLOOD_DB=top + "/ws/.blood")
    def tests(names):
        r = subprocess.run(["timeout", "180", "blood", "test", *names, "--timeout", "60"], cwd=top + "/ws/scoot", env=env, capture_output=True, text=True)
        return r.returncode, r.stdout + r.stderr
    code, said = tests(sorted({b[4] + ".blood" for b in BUGS}))
    if code: sys.exit("the tests fail without a bug:\n" + said[-3000:])
    for name, path, old, new, by in BUGS:
        if sys.argv[1:] and name not in sys.argv[1:]: continue
        file = top + "/ws/" + K + path + ".blood"; good = open(file).read()
        if good.count(old) != 1: sys.exit("%s: its place is there %d times" % (name, good.count(old)))
        open(file, "w").write(good.replace(old, new)); code, said = tests([by + ".blood"]); open(file, "w").write(good)
        # One that does not compile proves nothing.
        how = "DOES NOT BUILD" if "rejected" in said else "ran out of time" if code == 124 else "caught" if code else "MISSED"
        if how != "caught": missed.append(name)
        print("%-20s %s" % (name, how), flush=True)
        if how == "DOES NOT BUILD": print(said[-700:])
finally:
    if not os.environ.get("PLANTS_DIR"): shutil.rmtree(top, ignore_errors=True)
print("all caught" if not missed else "NOT CAUGHT: " + " ".join(missed)); sys.exit(bool(missed))
