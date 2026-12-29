#!/usr/bin/env python3
"""github-test.py [FOLDER]: the table of github.py (FOLDER's) says each lost row, each part that failed and each that is not there, and
ends with 1 for each of them; pairs of one row from two machines are put together; every part can be asked for; of two Bloods a row is lost
only when it is slower twice; and a mark has every row of its run, or is refused."""
import json, os, shutil, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.realpath(__file__)); IT = os.path.abspath((sys.argv + [HERE])[1])
T = tempfile.mkdtemp(prefix="blood-github-"); bad = 0
MACHINE = {"cpu": "x", "cores": 4, "kernel": "6", "steal, %": 0.1, "load, middle": 1.0, "load, most": 2.0, "minutes": 3}


def look(what, right):
    global bad
    print(("ok    " if right else "FAILED ") + what); bad += not right
def row(what, rust, blood, **more): return {"label": "A program", "what": what, "rust": rust, "blood": blood, **more}
def ask(*words): return subprocess.run([sys.executable, IT + "/github.py", *words], capture_output=True, text=True, timeout=60)
def table(*parts, want=()):
    d = tempfile.mkdtemp(dir=T)
    for i, p in enumerate(parts): os.makedirs("%s/%d" % (d, i)); json.dump({"part": "p%d" % i, "refs": {"RUST_SHA": "a" * 40, "BLOOD_SHA": "b" * 40}, "machine": MACHINE, "rows": [], "same": [], "failed": [], **p}, open("%s/%d/p%d.json" % (d, i, i), "w"))
    r = ask("table", d, *want); return r.returncode, r.stdout
def under(said, title): return said.partition("### " + title + "\n")[2].partition("\n### ")[0]


try:
    up, down = [1.0, 2, 3, 4, 5, 6], [2.0, 3, 4, 5, 6, 7]
    code, said = table({"rows": [row("start", down, up), row("memory", up, up)]}, want=["p0"])
    look("a won and a level row are green", code == 0 and "start" in under(said, "Won") and "memory" in under(said, "Level") and "**0 lost, 1 level, 1 won.**" in said)
    code, said = table({"rows": [row("start", down, up), row("a key", up, down)]})
    look("a lost row is red, and named", code == 1 and "| a key |" in under(said, "Lost") and "0 of 6" in under(said, "Lost"))
    code, said = table({"rows": [row("a key", up[:5], down[:5])]})
    look("five of five are too few to say lost", code == 0 and "a key" in under(said, "Level"))
    code, said = table({"rows": [row("a key", up[:3], down[:3])]}, {"rows": [row("a key", up[3:], down[3:])]})
    look("the pairs of two machines are put together", code == 1 and "0 of 6" in under(said, "Lost") and said.count("| a key |") == 1)
    code, said = table({"rows": [row("a reload", [1.0], [2.0], less=20, of=60)]})
    look("a row that was only counted is judged by its count", code == 1 and "20 of 60" in under(said, "Lost"))
    code, said = table({"rows": [row("size", [100.0], [101.0], middle=True)]})
    look("a size that is larger is lost", code == 1 and "size" in under(said, "Lost"))
    code, said = table({"rows": [row("start", down, up)], "failed": ["start: exit 1"]})
    look("a part that failed is red, and says why", code == 1 and "Failed in `p0`" in said and "start: exit 1" in said)
    code, said = table({"rows": [row("start", down, up)]}, want=["p0", "p7"])
    look("a part that is not there is red, and named", code == 1 and "Not there: `p7`" in said)
    code, said = table({"rows": [row("suite", down, up)], "tests": ["9 tests run: 7 passed, 2 failed"]})
    look("how Rust's tests ended is told", code == 0 and "- 9 tests run: 7 passed, 2 failed" in said and "shorter, not longer" in said)
    code, said = table(); look("nothing at all is red", code == 1 and "**0 lost, 0 level, 0 won.**" in said)
    code, said = table({"rows": [row("as it ships", up, down, aside=True), row("start", down, up)]})
    look("what is not like for like stands aside", code == 0 and "as it ships" in under(said, "Not like for like, and not counted"))
    code, said = table({"rows": [row("start", down, up)], "same": [row("start", up, down), row("memory", up, up), row("a key", down, up)]})
    look("what chance does is counted, and is not red", code == 0 and "of 3 rows 1 came out as lost and 1 as won" in said)
    # Two Bloods.
    a, b, c = [100.0 + i for i in range(6)], [110.0 + i for i in range(6)], [101.0 + i for i in range(6)]
    two = lambda **more: table({"against": "blood", **more})
    code, said = two(rows=[row("a key", a, b)], again=[row("a key", a, b)])
    look("a new Blood that is slower twice is red", code == 1 and "0 of 6, then 0 of 6" in under(said, "Lost") and "| Old | New |" in said)
    code, said = two(rows=[row("a key", a, b)], again=[row("a key", b, a)])
    look("one that is slower once is green, and both are told", code == 0 and "0 of 6, then 6 of 6" in under(said, "Level"))
    code, said = two(rows=[row("a key", a, c)])
    look("one that is slower by 1 % is green, under a heading of its own", code == 0 and "a key" in under(said, "Slower, by little") and "1 slower by little, 0 level" in said)
    stray = [100.0 + i for i in range(5)] + [120.0]
    code, said = two(rows=[row("a key", a, b)], again=[row("a key", stray, b)])
    look("one stray round when it is played again does not make it green", code == 1 and "0 of 6, then 1 of 6" in under(said, "Lost"))
    code, said = table({"against": "blood", "rows": [row("a key", a[:3], b[:3])], "again": [row("a key", a[:3], b[:3])]}, {"against": "blood", "rows": [row("a key", a[3:], b[3:])], "again": [row("a key", a[3:], b[3:])]})
    look("a row that two parts share is judged with the pairs of both, and both times", code == 1 and "0 of 6, then 0 of 6" in under(said, "Lost"))
    look("the table says how many pairs it takes", "needs 6 pairs to be lost" in said)
    said = subprocess.run([sys.executable, "-c", "import sys; sys.dont_write_bytecode = True; sys.path.insert(0, sys.argv[1]); import github as g; print(g.number([.052]), g.number([1.203, 1.198, 1.2]), g.number([1.7, 1.7]), g.number([0.0]), g.number([2194.0]))", IT], capture_output=True, text=True, timeout=60).stdout
    look("a zero at the end is told only where it was measured", said == "0.052 1.20 1.7 0 2,194\n")
    code, said = two(rows=[row("a key", a, b)])
    look("one that was not played again is red", code == 1 and "a key" in under(said, "Lost"))
    code, said = two(rows=[row("a size, KB", [700.0], [701.0], middle=True), row("another, KB", [700.0], [800.0], middle=True)])
    look("a size that grew is red, and one that grew by little is told", code == 1 and "another" in under(said, "Lost") and "a size" in under(said, "Slower, by little"))
    seven, eight = [7.0 + i / 100 for i in range(6)], [8.0 + i / 100 for i in range(6)]
    code, said = two(rows=[row("picture, MB", seven, eight)], again=[row("picture, MB", seven, eight)])
    look("a picture that takes 8 MB and not 7 is red", code == 1 and "picture" in under(said, "Lost"))
    code, said = table({"rows": [row("a key", a, c)]}); look("beside Rust 1 % is lost", code == 1)
    def marks(**more):
        d = tempfile.mkdtemp(dir=T); json.dump({"part": "p", "refs": {"RUST_SHA": "a" * 40, "BLOOD_SHA": "b" * 40}, "machine": MACHINE, "same": [], "failed": [], "rows": [row("a key, us", a, b), row("a reload, ms", [1.0], [2.0], less=20, of=60)], **more}, open(d + "/p.json", "w"))
        return ask("mark", d, "0.1", "7", "2026-01-01")
    r = marks(); got = json.loads(r.stdout or '{"rows": []}'); rows = got["rows"]
    look("a mark has each row, its unit, its tenths and Rust's", len(rows) == 2 and [rows[0][k] for k in ("unit", "blood", "tenth", "nine_tenths", "rounds", "rust")] == ["us", 112.5, 110.5, 114.5, 6, 102.5])
    look("a row that was only counted has no tenths there", len(rows) == 2 and rows[1]["tenth"] is None and rows[1]["rounds"] == 60 and rows[1]["verdict"] == "lost")
    look("a part that failed makes no mark", marks(failed=["x"]).returncode != 0 and not marks(failed=["x"]).stdout)
    look("a run against any other Blood than the first mark's makes no mark", marks(against="blood").returncode != 0)
    first = ask("marked", "first").stdout.strip(); r = marks(against="blood", refs={"RUST_SHA": first, "BLOOD_SHA": "b" * 40}); got = json.loads(r.stdout or "{}")
    look("a run against the first mark does, and names it", len(first) == 40 and got.get("0.10.0_commit") == first and got["rows"][0]["0.10.0"] == 102.5)
    look("a row without a unit makes no mark", marks(rows=[row("a key", a, b)]).returncode != 0)
    d = tempfile.mkdtemp(dir=T)
    for v in ("0.9.0", "0.10.0", "0.2"): json.dump({"version": v}, open("%s/%s.json" % (d, v), "w"))
    late = "import sys; sys.dont_write_bytecode = True; sys.path.insert(0, sys.argv[1]); import github; github.MARKS = sys.argv[2]; print(github.newest()['version'], github.newest(min)['version'])"
    look("0.10.0 is later than 0.9.0, and 0.2 the first", subprocess.run([sys.executable, "-c", late, IT, d], capture_output=True, text=True, timeout=60).stdout == "0.10.0 0.2\n")
    r = ask("marked"); look("the newest mark names its commit", r.returncode == 0 and len(r.stdout.strip()) == 40)
    # What it has inside, by a Python of its own: whatever stands there does not run in this one.
    inside = "import json, sys; sys.dont_write_bytecode = True; sys.path.insert(0, sys.argv[1]); import github; print(json.dumps([github.PLAYS, list(github.BUILDS), [n[5:] for n in dir(github.Play) if n.startswith('play_')]]))"
    try: plays, builds, own = json.loads(subprocess.run([sys.executable, "-c", inside, IT], capture_output=True, text=True, timeout=60).stdout)
    except (ValueError, subprocess.TimeoutExpired): plays, builds, own = {}, [], []; look("it can be asked for its parts", False)
    told = lambda programs, builds: "programs=%s\nbuilds=%s\n" % (json.dumps(programs), json.dumps(builds))
    # Whether what a part needs is known before a part is asked for: suspect() decides it.
    ask_in = "import json, sys; sys.dont_write_bytecode = True; sys.path.insert(0, sys.argv[1]); import github; print(json.dumps([github.suspect(r) for r in json.loads(sys.argv[2])]))"
    some = [row("x", a[:3], b[:3]), row("x", a[:3], [110.0, 90.0, 112.0]), row("x", a[:3], c[:3]), row("x", a, b), row("x", a, c)]
    r = subprocess.run([sys.executable, "-c", ask_in, IT, json.dumps(some)], capture_output=True, text=True, timeout=60)
    look("three of three that are slower are played again, two of three and 1 % are not", r.stdout.strip() == "[true, false, false, true, false]")
    # Each side of a build row in the shell of its own commit: that of a Blood after Rust is gone has no cargo.
    calls = """import json, os, sys; sys.dont_write_bytecode = True; sys.path.insert(0, sys.argv[1]); import github; got = []
class Machine:
    def end(self): return {}
class Done: returncode, stdout = 0, ""
def run(words, env, **_): got.append([env["WHO"], words[:4] == ["nix", "develop", "/its-shell", "--command"], words[-4:-2]]); return Done
github.Machine, github.subprocess.run = Machine, run; github.build("build-bar", 10, *sys.argv[2:]); print("\\n" + json.dumps(got))"""
    for against in ("rust", "blood"):
        d = tempfile.mkdtemp(dir=T); sides = [d + "/old", d + "/new"]; [os.mkdir(s) for s in sides]
        r = subprocess.run([sys.executable, "-c", calls, IT, *sides, d + "/out"], capture_output=True, text=True, timeout=60, env={**os.environ, "AGAINST": against, "OLD_SHELL": "/its-shell"})
        got = json.loads((r.stdout.splitlines() or ["[]"])[-1]); old = [g for g in got if g[1]]; new = [g for g in got if not g[1]]; real = os.path.realpath(d)
        look("beside %s each side is built in its own shell, and where its sources are" % against, bool(old and new) and all(who == against and at[0].startswith(real + "/old") for who, _, at in old) and all(who == "blood" and at[1] == real + "/new" for who, _, at in new))
    look("no word asks for every part", bool(plays) and ask("parts").stdout == told(list(plays), builds))
    look("a group and a part can be asked for", ask("parts", "3", "build-bar").stdout == told([k for k, v in plays.items() if v[0] == "3"], ["build-bar"]))
    r = ask("parts", "4"); look("a word that is neither is refused", r.returncode != 0 and "no group or part: 4" in r.stderr)
    known = subprocess.run([sys.executable, HERE + "/all-speed.py", T, T, T + "/none", "show", "?"], capture_output=True, text=True).stderr.partition("parts: ")[2].split()
    words = [w for _, _, words in plays.values() for w in words]
    look("every word is a part of all-speed.py or a function", bool(known) and all(w in known or w.split(" ")[0].replace("-", "_") in own for w in words))
    # The lock is not played there, for its stand-in.
    look("every part of all-speed.py is played, but the lock's", set(known) - set(words) == {"lock", "lock-start", "lock-cold", "use-lock"})
finally: shutil.rmtree(T)
sys.exit(bad > 0)
