#!/usr/bin/env python3
"""shots.py RUST_SCOOT BLOOD_SCOOT ROUNDS [SHOTS]: 200 screenshots in a row over one connection, as
an agent takes them that looks at the screen after each step, of two terminals full of text, at
1920x1080 and at 3840x2160. Rust and Blood take turns, each time in a new headless scoot. By the
clock: from the question until the whole answer is there. A refusal ("try again") is counted and
asked again, which is part of the wait. SAVE keeps the rounds. Sign test on the pairs."""
import base64, json, math, os, shutil, socket, statistics, struct, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import shipped, stopped
if len(sys.argv) < 4: sys.exit(__doc__)
WHO = {"rust": os.path.realpath(sys.argv[1]), "blood": os.path.realpath(sys.argv[2])}; ROUNDS = int(sys.argv[3]); SHOTS = int((sys.argv + ["200"])[4])
shipped.start(*WHO.values())
SIZES = ((1920, 1080), (3840, 2160)); SAVE = os.environ.get("SAVE"); stopped.on_term()


def spent(pid): return time.clock_gettime((~pid << 3) | 2) * 1e3
def held(pid):
    """KB with its own text counted whole; the peak is the kernel's."""
    exe, t, own = os.readlink("/proc/%d/exe" % pid), 0, False
    for l in open("/proc/%d/smaps" % pid):
        w = l.split()
        if "-" in w[0] and not w[0].endswith(":"): own = len(w) > 5 and w[5] == exe
        elif w[0] == ("Rss:" if own else "Pss:"): t += int(w[1])
    return t
def peak(pid): return next(int(l.split()[1]) for l in open("/proc/%d/status" % pid) if l.startswith("VmHWM"))


def play(scoot, wide, high):
    d = tempfile.mkdtemp(prefix="blood-shots-"); os.chmod(d, 0o700); kids = []
    env = {"PATH": "/nowhere", "HOME": d, "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d, "XDG_STATE_HOME": d, "XDG_CACHE_HOME": d, "XDG_DATA_DIRS": d + "/none", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + d + "/no", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + d + "/no"}
    def start(*argv): kids.append(subprocess.Popen(argv, env=env, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(d + "/log", "a"), preexec_fn=stopped.tied())); return kids[-1]
    def until(ready, what):
        end = time.time() + 15
        while not ready():
            if time.time() > end or any(k.poll() is not None for k in kids): sys.exit("%s does not come up: %s" % (what, open(d + "/log").read()[-600:]))
            time.sleep(.01)
    try:
        p = start(scoot, "--headless", "--width", str(wide), "--height", str(high), "--socket", d + "/s").pid
        until(lambda: os.path.exists(d + "/s") and any(f.startswith("wayland-") for f in os.listdir(d)), "scoot")
        env["WAYLAND_DISPLAY"] = next(f for f in os.listdir(d) if f.startswith("wayland-") and not f.endswith(".lock"))
        c = socket.socket(socket.AF_UNIX); c.settimeout(20); c.connect(d + "/s")
        def ask(what):
            c.sendall(json.dumps(what).encode() + b"\n"); parts = []
            while not parts or not parts[-1].endswith(b"\n"):
                parts.append(c.recv(1 << 20))
                if not parts[-1]: sys.exit("cut off")
            return b"".join(parts)
        for n in (1, 2):
            start(shutil.which("foot"), "-f", "monospace:size=11", "/bin/sh", "-c", "PATH=/run/current-system/sw/bin:/usr/bin:/bin; seq -s ' ' 1 6000; exec sleep 600")
            until(lambda: ask({"type": "windows"}).count(b'"app_id"') >= n, "foot")
        time.sleep(1.5); before = held(p); waits, refused, cpu = [], 0, spent(p)
        for _ in range(SHOTS):
            t = time.perf_counter()
            while True:
                got = ask({"type": "screenshot"})
                if got[:200].count(b'"error"') == 0: break
                refused += 1; time.sleep(.002)
            waits.append((time.perf_counter() - t) * 1e3)
        cpu = (spent(p) - cpu) / SHOTS; most = peak(p); said = json.loads(got)
        shot = base64.b64decode(next(v for v in said.values() if isinstance(v, str) and len(v) > 1000))
        if struct.unpack(">II", shot[16:24]) != (wide, high): sys.exit("a picture of another size")
        time.sleep(2.5); waits.sort()
        return {"ms until it is there": statistics.median(waits), "ms, the slowest of 20": waits[SHOTS * 19 // 20], "ms of work": cpu, "KB, the picture": len(shot) / 1024, "refused": refused, "KB held before": before, "KB held at most": most, "KB held 2.5 s after": held(p)}
    finally:
        for k in reversed(kids): k.terminate()
        for k in kids: k.wait()
        shutil.rmtree(d, ignore_errors=True)


rows = json.load(open(SAVE)) if SAVE and os.path.exists(SAVE) else []
for i in range(ROUNDS):
    for wide, high in SIZES:
        got = {who: play(WHO[who], wide, high) for who in (list(WHO) if len(rows) // 2 % 2 == 0 else list(WHO)[::-1])}
        rows.append(["%dx%d" % (wide, high), got])
    if SAVE: json.dump(rows, open(SAVE, "w"))
for size in dict.fromkeys(r[0] for r in rows):
    these = [r[1] for r in rows if r[0] == size]; print("%s, %d in a row, %d rounds" % (size, SHOTS, len(these)))
    for what in these[0]["rust"]:
        r, b = ([x[w][what] for x in these] for w in ("rust", "blood")); pairs = [(x, y) for x, y in zip(r, b) if x != y]; n, k = len(pairs), sum(y < x for x, y in pairs)
        chance = min(1, 2 * sum(math.comb(n, i) for i in range(min(k, n - k) + 1)) / 2 ** n) if n else 1
        print("  %-24s rust %10.2f  blood %10.2f  less in %d of %d, %s" % (what, statistics.median(r), statistics.median(b), k, n, "level" if chance >= .05 else "won" if 2 * k > n else "LOST"))
