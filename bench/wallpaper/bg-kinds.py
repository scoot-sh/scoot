"""bg-kinds.py [--rounds N] [--seconds N] [--log FILE] [KIND:CONTENT...]: every kind of picture that the
wallpaper reads, set by the Rust scootbg and by Blood's, by turns, on a screen of its own without a window.

Needs RUST and BLOOD, folders with a scootbg each, SCOOT, a compositor, and magick. With JPEGTRAN also JPEGs
with marks between their blocks and in passes. REAL is a picture for the content "real"; without it that is
left out. Pictures and screen are 1920x1080, or PICTURE_SIZE; SCREEN is another size for the screen alone. ROOM is where files go.

A line for each: the middle of the times in ms, Rust first, how many rounds Blood won, processor time and
memory, and by how much the two screens differ at most (magick compare -metric PAE). With --log, what is
in FILE is not played again, and --seconds stops in between; run it again to go on. ROWS=FILE keeps every
round, a line for each kind: ms, processor time in ms and memory at most in MB, and of what that is made up,
as seen every ms: own memory, pages of files, shared memory.

  png-COLORS-BITS-FILTER-p|l   g, rgb, pal, ga, rgba; filter 0 to 4, or 5 for the encoder's choice; l: interlaced
  jpeg-SAMPLES[-rst][-prog]    gray, 444, 422, 440, 420, 411, cmyk
  webp-lossy|lossless[-clear]  gif, gif-laced, gif-clear"""
import argparse, json, os, shutil, subprocess, tempfile, time

ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("kinds", nargs="*"), ap.add_argument("--rounds", type=int, default=3)
ap.add_argument("--seconds", type=float, default=1e9), ap.add_argument("--log")
arg = ap.parse_args()
WHO = (("rust", os.environ["RUST"]), ("blood", os.environ["BLOOD"]))
SCOOT, JPEGTRAN, REAL = os.environ["SCOOT"], os.environ.get("JPEGTRAN"), os.environ.get("REAL")
SIZE, ROWS = os.environ.get("PICTURE_SIZE", "1920x1080"), os.environ.get("ROWS")
base = tempfile.mkdtemp(prefix="bg-kinds-", dir=os.environ.get("ROOM"))
os.environ["MAGICK_TEMPORARY_PATH"] = base
CONTENTS = ["noisy", "smooth"] + (["real"] if REAL else [])
KINDS = [f"png-{c}-{b}-{f}-{l}" for c, bits in (("g", (1, 2, 4, 8, 16)), ("ga", (8, 16)), ("rgb", (8, 16)), ("rgba", (8, 16)), ("pal", (1, 2, 4, 8))) for b in bits for l in "pl" for f in range(6)]
KINDS += [f"jpeg-{s}{r}{p}" for s in ("gray", "444", "422", "440", "420", "411", "cmyk") for r in (("", "-rst") if JPEGTRAN else ("",)) for p in (("", "-prog") if JPEGTRAN else ("",))]
KINDS += ["webp-lossy", "webp-lossless", "webp-lossy-clear", "webp-lossless-clear", "gif", "gif-laced", "gif-clear"]
SAMPLES = {"gray": ["-colorspace", "gray"], "444": ["-sampling-factor", "4:4:4"], "422": ["-sampling-factor", "4:2:2"], "440": ["-sampling-factor", "1x2"],
           "420": ["-sampling-factor", "4:2:0"], "411": ["-sampling-factor", "4:1:1"], "cmyk": ["-colorspace", "CMYK"]}


def run(*a):
    r = subprocess.run(a, capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(" ".join(a) + r.stderr[-400:])


def content(c):
    f = f"{base}/{c}.png"
    if not os.path.exists(f):
        if c == "noisy":
            run("magick", "-seed", "7", "-size", "1024x1024", "plasma:navy-orange", "-attenuate", ".25", "+noise", "Gaussian", "-filter", "Mitchell", "-resize", SIZE + "!", "-attenuate", ".15", "+noise", "Gaussian", "-depth", "16", f)
        elif c == "smooth":
            run("magick", "-size", SIZE, "gradient:navy-orange", "-swirl", "60", "-depth", "16", f)
        else:
            run("magick", REAL, "-resize", SIZE + "!", "-depth", "16", f)
    return f


def make(line):
    kind, c = line.split(":")
    p = kind.split("-")
    f = f"{base}/now." + {"png": "png", "jpeg": "jpg", "webp": "webp", "gif": "gif"}[p[0]]
    a = ["magick", content(c)]
    if p[1:2] in (["ga"], ["rgba"]) or "clear" in p:
        a += ["(", "+clone", "-colorspace", "gray", "-negate", ")", "-alpha", "off", "-compose", "CopyOpacity", "-composite"]
    if p[0] == "png":
        _, colors, bits, how, laced = p
        t = {"g": "0", "rgb": "2", "pal": "3", "ga": "4", "rgba": "6"}[colors]
        a += ["-colorspace", "gray"] if colors in ("g", "ga") else ["-colors", str(2 ** int(bits))] if colors == "pal" else []
        a += ["-depth", bits, "-interlace", "PNG" if laced == "l" else "none"]
        for what in ("color-type=" + t, "bit-depth=" + bits, "compression-filter=" + how, "compression-level=6", "compression-strategy=0"):
            a += ["-define", "png:" + what]
        run(*a, f)
        h = open(f, "rb").read(29)
        assert (h[24], h[25], h[28]) == (int(bits), int(t), laced == "l"), line
    elif p[0] == "jpeg":
        first = base + "/first.jpg"
        run(*a, "-quality", "88", *SAMPLES[p[1]], "-interlace", "none", first if JPEGTRAN else f)
        if JPEGTRAN:
            run(JPEGTRAN, "-copy", "all", *(["-restart", "1"] if "rst" in p else []), *(["-progressive"] if "prog" in p else []), "-outfile", f, first)
    elif p[0] == "webp":
        run(*a, *(["-define", "webp:lossless=true", "-define", "webp:method=1"] if p[1] == "lossless" else ["-quality", "80"]), f)
    else:
        run(*a, *(["-interlace", "GIF"] if "laced" in p else []), f)
    return f


def peak(pid):
    try:
        return next(int(l.split()[1]) for l in open(f"/proc/{pid}/status") if l.startswith("VmHWM")) / 1024
    except (OSError, StopIteration):
        return 0


def made_up(pid):
    """What is resident now: own memory, pages of files, shared, in MB."""
    try:
        said = {l.split()[0]: int(l.split()[1]) / 1024 for l in open(f"/proc/{pid}/status") if l.startswith("Rss")}
    except OSError:
        said = {}
    return [said.get(k, 0) for k in ("RssAnon:", "RssFile:", "RssShmem:")]


def used(pid):
    a = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return sum(int(x) for x in a[11:15]) / os.sysconf("SC_CLK_TCK")


env, running, screens = {}, {}, []


def start():
    w, h = os.environ.get("SCREEN", SIZE).split("x")
    for who, where in WHO:
        r = f"{base}/{who}"
        os.makedirs(r, mode=0o700)
        e = env[who] = {"HOME": r, "XDG_RUNTIME_DIR": r, "PATH": os.environ["PATH"], "XDG_CONFIG_HOME": r + "/c", "XDG_STATE_HOME": r + "/s", "XDG_CACHE_HOME": r + "/k", "DBUS_SESSION_BUS_ADDRESS": "unix:path=/none"}
        quiet = {"stdin": subprocess.DEVNULL, "stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
        screens.append(subprocess.Popen([SCOOT, "--headless", "--width", w, "--height", h], env=e, **quiet))
        for _ in range(200):
            found = [x for x in os.listdir(r) if x.startswith("wayland-") and not x.endswith(".lock")]
            if found:
                break
            time.sleep(0.05)
        time.sleep(0.3)
        e["WAYLAND_DISPLAY"] = found[0]
        running[who] = subprocess.Popen([where + "/scootbg", "daemon"], env=e, **quiet)
    time.sleep(0.5)


def show(who, where, f):
    pid, e, most, parts = running[who].pid, env[who], 0, [0, 0, 0]
    subprocess.run([where + "/scootbg", "set", "--color", "#102030"], env=e, capture_output=True)
    time.sleep(0.04)
    open(f"/proc/{pid}/clear_refs", "w").write("5")
    c, t = used(pid), time.perf_counter()
    a = subprocess.Popen([where + "/scootbg", "set", f], env=e, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    while a.poll() is None:
        # Blood's draws in a program of its own. Both are asked, as Blood may stand on either side.
        for k in open(f"/proc/{pid}/task/{pid}/children").read().split():
            most = max(most, peak(k))
            parts = max(parts, made_up(k), key=sum) if ROWS else parts
        parts = max(parts, made_up(pid), key=sum) if ROWS else parts
        time.sleep(0.001)
    t = time.perf_counter() - t
    said = a.stderr.read().strip().replace("\n", " ")
    time.sleep(0.04)
    return t * 1000, (used(pid) - c) * 1000, max(most, peak(pid)), a.returncode, said, parts


try:
    done = {l.split()[0] for l in open(arg.log)} if arg.log and os.path.exists(arg.log) else set()
    until = time.time() + arg.seconds
    start()
    for line in arg.kinds or [f"{k}:{c}" for c in CONTENTS for k in KINDS]:
        if line in done:
            continue
        if time.time() > until:
            print("there are more")
            break
        f, got = make(line), {"rust": [], "blood": []}
        # The first round is for the files to be in memory.
        for i in range(arg.rounds + 1):
            for who, where in WHO if i % 2 else WHO[::-1]:
                x = show(who, where, f)
                if i:
                    got[who].append(x)
        r, b = got["rust"], got["blood"]
        middle = lambda g, i: sorted(x[i] for x in g)[len(g) // 2]
        for who, _ in WHO:
            subprocess.run([SCOOT, "msg", "screenshot", "--no-cursor", "--out", f"{base}/{who}-screen.png"], env=env[who], capture_output=True)
        q = subprocess.run(["magick", "compare", "-metric", "PAE", base + "/rust-screen.png", base + "/blood-screen.png", "null:"], capture_output=True, text=True).stderr.split()[0]
        told = "%s %.2fMB time %.1f %.1f won %d/%d cpu %.0f %.0f mem %.0f %.0f exit %d %d differs %s %s" % (line, os.path.getsize(f) / 1e6, middle(r, 0), middle(b, 0), sum(x[0] < y[0] for x, y in zip(b, r)), arg.rounds,
            sum(x[1] for x in r) / arg.rounds, sum(x[1] for x in b) / arg.rounds, middle(r, 2), middle(b, 2), r[-1][3], b[-1][3], q, (r[-1][4] + b[-1][4])[:160])
        print(told, flush=True)
        if ROWS:
            open(ROWS, "a").write(json.dumps({"kind": line, **{who: [[*x[:3], *x[5]] for x in got[who]] for who in got}}) + "\n")
        if arg.log:
            open(arg.log, "a").write(told + "\n")
finally:
    for k in list(running.values()) + screens:
        k.kill(), k.wait()
    shutil.rmtree(base, ignore_errors=True)
