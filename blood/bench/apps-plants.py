#!/usr/bin/env python3
"""apps-plants.py DIR [PACKAGE] [FIRST LAST]: puts each bug of apps-plants.txt into a
copy of blood/ at DIR, which it makes, and tells which of them no test sees. Run with
blood on PATH. DIR holds a store of its own."""
import os, shutil, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__)); top = sys.argv[1]
plants = [l.rstrip("\n").split("\t") for l in open(here + "/apps-plants.txt") if l.strip()]
if len(sys.argv) > 2: plants = [p for p in plants if p[0].startswith(sys.argv[2] + "/")]
if len(sys.argv) > 4: plants = plants[int(sys.argv[3]):int(sys.argv[4])]
if not os.path.exists(top): shutil.copytree(here + "/..", top, ignore=shutil.ignore_patterns(".blood"))
os.environ.update(XDG_CACHE_HOME=top + "/cache", BLOOD_DB=top + "/.blood")
subprocess.run(["blood", "pkg", "fetch"], cwd=top, capture_output=True)
missed = 0
for path, old, new in plants:
    # A line's end is written as ~~ there.
    old, new = old.replace("~~", "\n"), new.replace("~~", "\n")
    shutil.copy(here + "/../" + path, top + "/" + path); whole = open(top + "/" + path).read()
    if whole.count(old) != 1: missed += 1; print("UNFIT %s: %d places for %r" % (path, whole.count(old), old[:70]), flush=True); continue
    open(top + "/" + path, "w").write(whole.replace(old, new))
    try: r = subprocess.run(["timeout", "120", "blood", "test", ".", "--timeout", "30"], cwd=top + "/" + path.split("/")[0], capture_output=True, text=True)
    finally: shutil.copy(here + "/../" + path, top + "/" + path)
    said = (r.stdout + r.stderr).splitlines(); seen = [l.split(" (")[0] for l, n in zip(said, said[1:]) if n.startswith(("  fail", "  crash"))]
    fit = any("refused=0" in l for l in said)
    if not seen or not fit: missed += 1
    print("%s %s: %s\n    %s" % ("seen" if seen and fit else "MISSED" if fit else "UNFIT", path, old.strip()[:90], seen[0] if seen else "" if fit else " ".join(said)[:300]), flush=True)
print("%d of %d not seen" % (missed, len(plants))); sys.exit(missed > 0)
