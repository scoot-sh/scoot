#!/usr/bin/env python3
"""launch-plants.py RUST DIR: puts each bug of launch-plants.txt into the one
copy of the launcher in DIR, which it makes, and sees whether the tests notice,
or else the comparison with Rust (launch.py). Run with blood on PATH."""
import os, shutil, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__)); rust, top = sys.argv[1:3]
if os.path.exists(top): sys.exit(top + " is there already")
def room():
    if shutil.disk_usage("/").free < 1500 << 20: shutil.rmtree(top, ignore_errors=True); sys.exit("under 1500 MB free: stopped")
room()
os.mkdir(top)
for p in ("scootkit", "scootlaunch"): shutil.copytree(here + "/../" + p, top + "/" + p, ignore=shutil.ignore_patterns(".blood"))
open(top + "/workspace.blood", "w").write('Workspace { members: ["scootkit", "scootlaunch"] }\n')
# A store of its own: thirty broken builds are no use to anyone else's.
os.environ["XDG_CACHE_HOME"] = top + "/cache"
# And one for all packages of the copy, not one in each.
os.environ["BLOOD_DB"] = top + "/.blood"
sh = lambda c, d="scootlaunch", t=300: subprocess.run(c, cwd=top + "/" + d, capture_output=True, text=True, timeout=t)
def tests():
    out = []
    for d, more in (("scootlaunch", []), ("scootkit", ["-k", "desktop"])):
        r = sh(["blood", "test", "."] + more + ["--timeout", "60"], d)
        said = (r.stdout + r.stderr).splitlines()
        if any("timed out" in l for l in said): return ["hangs, and is stopped"]
        if not any("refused=0" in l for l in said): return "unfit: " + "\n".join(said)[:600]
        out += [l.split("(")[0].strip() for l, n in zip(said, said[1:]) if n.startswith("  fail")]
        if r.returncode and not out: return "unfit: " + "\n".join(said)[:600]
    return out
def compared():
    b = sh(["blood", "build", ".", "--release", "-o", top + "/out"])
    if b.returncode: return "unfit: " + b.stdout[:400]
    try: r = subprocess.run([sys.executable, here + "/launch.py", rust, top + "/out", os.environ.get("ROUNDS", "60"), "5"], capture_output=True, text=True, env=dict(os.environ, SHOW="0"), timeout=600)
    except subprocess.TimeoutExpired: return "hung"
    return "" if r.returncode == 0 else (r.stdout or r.stderr[-200:]).strip()
shutil.copy(here + "/../package.lock", top)
for c in ("fetch", "lock"):
    r = sh(["blood", "pkg", c], "."); print(c, (r.stdout + r.stderr)[-300:].strip())
first = tests() or compared()
if first: shutil.rmtree(top); sys.exit("not fit to plant in as it is: " + str(first))
print("as it is: tests pass, same as Rust", flush=True)
said = {"tests": 0, "comparison": 0, "missed": 0, "unfit": 0}
only = os.environ.get("ONLY")
for n, line in enumerate(open(here + "/launch-plants.txt"), 1):
    if only and str(n) not in only.split(","): continue
    room()
    path, old, new = [f.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\") for f in line.rstrip("\n").split("\t")]
    whole = open(top + "/" + path).read()
    if whole.count(old) != 1: print(n, path, "NOT PLANTED: found", whole.count(old)); said["unfit"] += 1; continue
    open(top + "/" + path, "w").write(whole.replace(old, new))
    got = tests()
    if isinstance(got, str): how = "unfit"
    elif got: how = "tests"
    else: got = compared(); how = "comparison" if got and not got.startswith("unfit") else "unfit" if got else "missed"
    open(top + "/" + path, "w").write(whole); said[how] += 1
    print(n, path, how, "|", got if isinstance(got, str) else "; ".join(got)[:160], flush=True)
print(said); shutil.rmtree(top)
