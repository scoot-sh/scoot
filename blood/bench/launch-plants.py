#!/usr/bin/env python3
"""launch-plants.py RUST DIR [LIST]: puts each bug of launch-plants.txt, or of
LIST, into the one copy of the launcher in DIR, which it makes, and sees whether
the tests notice, or else the comparison with Rust: launch.py, or for
launch-panel-plants.txt those of the panels (PANEL_FONT as they want it). Run
with blood on PATH."""
import json, os, shutil, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__)); rust, top = sys.argv[1:3]; plants = (sys.argv[3:] or ["launch-plants.txt"])[0]; panels = "panel" in plants
if os.path.exists(top): sys.exit(top + " is there already")
def room():
    if shutil.disk_usage("/").free < 1500 << 20: shutil.rmtree(top, ignore_errors=True); sys.exit("under 1500 MB free: stopped")
room()
os.mkdir(top)
PACKAGES = ["scootkit", "scootlaunch", "scoot-dbus", "scoot-ipc", "scootui"]
for p in PACKAGES: shutil.copytree(here + "/../" + p, top + "/" + p, ignore=shutil.ignore_patterns(".blood"))
open(top + "/workspace.blood", "w").write('Workspace { members: %s }\n' % json.dumps(PACKAGES))
# A store of its own: thirty broken builds are no use to anyone else's.
os.environ["XDG_CACHE_HOME"] = top + "/cache"
# And one for all packages of the copy, not one in each.
os.environ["BLOOD_DB"] = top + "/.blood"
sh = lambda c, d="scootlaunch", t=300: subprocess.run(c, cwd=top + "/" + d, capture_output=True, text=True, timeout=t)
def tests(path=""):
    out = []
    for d, more in [("scootlaunch", [])] + ([("scootui", [])] if panels and not path.startswith("scootlaunch") else []) + ([] if panels else [("scootkit", ["-k", "desktop"])]):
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
    if panels:
        for c in (["launch-ends.py"], ["launch-switcher.py"], ["launch-panel.py"]):
            try: r = subprocess.run([sys.executable, here + "/" + c[0], rust, top + "/out"], capture_output=True, text=True, env=dict(os.environ, SCALES="1 1.5" if "switcher" in c[0] else "1", ROUNDS="0"), timeout=900)
            except subprocess.TimeoutExpired: return c[0] + " hung"
            key = (lambda l: l) if "ends" in c[0] else (lambda l: l.split(":")[0]); said = r.stdout.splitlines(); base = BASE.setdefault(c[0], said[:-1]) if first is None else BASE[c[0]]
            wrong = [l for l in said if "lood" in l[:9] and key(l) not in {key(b) for b in base}]
            if first is not None and (wrong or not said): return c[0] + ": " + (wrong or [r.stderr[-200:]])[0][:120]
        return ""
    try: r = subprocess.run([sys.executable, here + "/launch.py", rust, top + "/out", os.environ.get("ROUNDS", "60"), "5"], capture_output=True, text=True, env=dict(os.environ, SHOW="0"), timeout=600)
    except subprocess.TimeoutExpired: return "hung"
    return "" if r.returncode == 0 else (r.stdout or r.stderr[-200:]).strip()
shutil.copy(here + "/../package.lock", top)
for c in ("fetch", "lock"):
    r = sh(["blood", "pkg", c], "."); print(c, (r.stdout + r.stderr)[-300:].strip())
BASE = {}; first = None
first = tests() or compared()
if first: shutil.rmtree(top); sys.exit("not fit to plant in as it is: " + str(first))
print("as it is: tests pass, same as Rust", flush=True)
said = {"tests": 0, "comparison": 0, "missed": 0, "unfit": 0}
only = os.environ.get("ONLY")
for n, line in enumerate(open(here + "/" + plants), 1):
    if only and str(n) not in only.split(","): continue
    room()
    path, old, new = [f.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\") for f in line.rstrip("\n").split("\t")]
    whole = open(top + "/" + path).read()
    if whole.count(old) != 1: print(n, path, "NOT PLANTED: found", whole.count(old)); said["unfit"] += 1; continue
    open(top + "/" + path, "w").write(whole.replace(old, new))
    got = tests(path)
    if isinstance(got, str): how = "unfit"
    elif got: how = "tests"
    else: got = compared(); how = "comparison" if got and not got.startswith("unfit") else "unfit" if got else "missed"
    open(top + "/" + path, "w").write(whole); said[how] += 1
    print(n, path, how, "|", got if isinstance(got, str) else "; ".join(got)[:160], flush=True)
print(said); shutil.rmtree(top)
