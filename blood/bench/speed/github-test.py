#!/usr/bin/env python3
"""github-test.py [FOLDER]: the table of github.py (FOLDER's) says each lost row, each part that failed and each that is not there, and
ends with 1 for each of them; pairs of one row from two machines are put together; and every part can be asked for."""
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
    # What it has inside, by a Python of its own: whatever stands there does not run in this one.
    inside = "import json, sys; sys.dont_write_bytecode = True; sys.path.insert(0, sys.argv[1]); import github; print(json.dumps([github.PLAYS, list(github.BUILDS), [n[5:] for n in dir(github.Play) if n.startswith('play_')]]))"
    try: plays, builds, own = json.loads(subprocess.run([sys.executable, "-c", inside, IT], capture_output=True, text=True, timeout=60).stdout)
    except (ValueError, subprocess.TimeoutExpired): plays, builds, own = {}, [], []; look("it can be asked for its parts", False)
    told = lambda programs, builds: "programs=%s\nbuilds=%s\n" % (json.dumps(programs), json.dumps(builds))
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
