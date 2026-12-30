#!/usr/bin/env python3
"""launch-kept.py RUST BLOOD [ROUNDS] [SEED]: whether what the launcher keeps between
starts is ever seen. 260 desktop files change at random between starts, also in ways
that hide it; now and then the kept file itself is damaged, or the language, the
desktop or --lenient is another. Each start of Blood that has something kept must
print what one without it prints, and what Rust prints without its index. With STALE=1 it
also counts the starts at which Rust's own kept index says something else."""
import contextlib, glob, importlib.util, io, os, random, shutil, subprocess, sys, tempfile, time
rust, blood = map(os.path.abspath, sys.argv[1:3]); rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 20; seed = sys.argv[4] if len(sys.argv) > 4 else "1"
# launch.py makes the files; asked for no rounds it does nothing else, and what it says of them is not ours.
sys.argv = ["launch.py", rust, blood, "0", seed]
spec = importlib.util.spec_from_file_location("launch", os.path.dirname(os.path.realpath(__file__)) + "/launch.py"); L = importlib.util.module_from_spec(spec)
try:
    with contextlib.redirect_stdout(io.StringIO()): spec.loader.exec_module(L)
except SystemExit: pass
R = random.Random(int(seed)); top = tempfile.mkdtemp(prefix="blood-launch-kept-"); apps = top + "/data/applications"; tool = top + "/tool"
os.makedirs(apps + "/sub"); sh = shutil.which("sh")
def put(p):
    # One file in twenty hangs on a program that comes and goes.
    open(p, "wb").write(L.desktop() if R.random() < .95 else b"[Desktop Entry]\nType=Application\nName=Hangs\nExec=x\nTryExec=%s\n" % tool.encode())
for i in range(260): put("%s/%s%d.desktop" % (apps, "sub/" if i % 9 == 0 else "", i))
def change():
    all = [p for p in glob.glob(apps + "/**/*.desktop", recursive=True) if os.path.isfile(p)]
    for _ in range(R.randint(0, 6)):
        p = R.choice(all); what = R.randrange(8)
        if not os.path.exists(p): continue
        if what == 0: os.remove(p)
        elif what == 1: put("%s/new%d.desktop" % (apps, R.randrange(10 ** 6)))
        elif what == 2: put(p)
        elif what in (3, 4):
            # The same length and the same time as before, in place or as another file.
            s = os.stat(p); b = bytearray(open(p, "rb").read()); at = b.find(b"Name=")
            if at < 0 or at + 5 >= len(b): continue
            b[at + 5] = R.choice(b"QXZ"); to = p if what == 3 else p + "~"; open(to, "r+b" if what == 3 else "wb").write(b); os.utime(to, ns=(s.st_atime_ns, s.st_mtime_ns)); os.replace(to, p)
        elif what == 5: q = R.choice(all); os.path.exists(q) and q != p and os.replace(q, p)
        elif what == 6: os.remove(p); os.symlink(R.choice(all), p)
        elif os.path.exists(tool): os.remove(tool)
        else: os.symlink(sh, tool)
def run(program, args, env, cache):
    r = subprocess.run([program] + args, env=dict(env, XDG_CACHE_HOME=cache), stdin=subprocess.DEVNULL, capture_output=True, timeout=20); return r.returncode, r.stdout, r.stderr
bad = starts = used = stale = 0; env = {"PATH": "", "HOME": top, "XDG_DATA_HOME": top + "/data", "XDG_DATA_DIRS": "/none", "XDG_STATE_HOME": top}; kept = top + "/kept/scootlaunch/entries"
try:
    for n in range(rounds):
        change(); more = {"LANG": R.choice(["C", "C", "C", "de_DE.UTF-8"]), "XDG_CURRENT_DESKTOP": R.choice(["scoot", "scoot", "scoot", "GNOME"])}; e = dict(env, **more)
        args = ["--list", "--all", "--json"] + (["--lenient"] if R.random() < .2 else [])
        # What is younger than two seconds is read again once it is older, so starts come before that and after it.
        time.sleep(2.2 if n == 0 or R.random() < .3 else R.choice((0, .01, .5)))
        if os.path.exists(kept) and R.random() < .15:
            b = bytearray(open(kept, "rb").read()); b[R.randrange(len(b))] ^= R.randint(1, 255); open(kept, "wb").write(b[:R.randint(0, len(b))] if R.random() < .5 else b)
        had = os.stat(kept).st_mtime_ns if os.path.exists(kept) else 0
        # Twice: the second start may find what the first one kept.
        for _ in range(2):
            a, b, c = run(blood, args, e, top + "/kept"), run(blood, args, e, tempfile.mkdtemp(dir=top)), run(rust, args, e, tempfile.mkdtemp(dir=top)); starts += 1
            if a != b or a != c: bad += 1; print("differs in round", n, args, more, "from itself" if a != b else "from Rust"); [print("  ", x[:300], "\n  ", y[:300]) for x, y in list(zip(a[1].splitlines(), (b if a != b else c)[1].splitlines())) if x != y][:2]
            if os.environ.get("STALE"): stale += run(rust, args, e, top + "/rust") != c
        used += had != 0
    print("%d starts, %d rounds began with something kept: %d differ%s" % (starts, used, bad, "; Rust's kept index was stale at %d" % stale if os.environ.get("STALE") else ""))
finally: shutil.rmtree(top, ignore_errors=True)
sys.exit(bad > 0 or used == 0)
