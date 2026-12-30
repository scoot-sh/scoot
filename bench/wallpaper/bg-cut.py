#!/usr/bin/env python3
"""bg-cut.py SCOOT SCOOTBG [PICTURE...]: a picture's file that is cut short while it is read ends the process that
reads it and nothing else: `set` says so, the daemon lives on and shows the next picture. A PNG, an interlaced
one and copies of each PICTURE, each cut to nothing, to a third and by its last page, at a time of its own."""
import glob, os, random, shutil, signal, struct, subprocess, sys, tempfile, time, zlib

if len(sys.argv) < 3: sys.exit(__doc__)
scoot, program = (os.path.realpath(p) for p in sys.argv[1:3])
rnd = random.Random(int(os.environ.get("SEED", 1))); bad = 0
d = tempfile.mkdtemp(prefix="blood-bg-cut", dir=os.environ.get("ROOM")); kids = []

def png(w, h, laced):
    part = lambda k, x: struct.pack(">I", len(x)) + k + x + struct.pack(">I", zlib.crc32(k + x))
    raw = b""
    for x0, y0, dx, dy in ((0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)) if laced else ((0, 0, 1, 1),):
        for _ in range(y0, h, dy): raw += b"\0" + rnd.randbytes((w - x0 + dx - 1) // dx * 3)
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, laced)) + part(b"IDAT", zlib.compress(raw, 1)) + part(b"IEND", b"")

env = {"PATH": os.environ["PATH"], "HOME": d, "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/c", "XDG_STATE_HOME": d + "/s", "XDG_CACHE_HOME": d + "/x", "XDG_DATA_HOME": d + "/d", "XDG_DATA_DIRS": d + "/d", "SCOOT_SOCKET": d + "/ipc.sock", "DBUS_SESSION_BUS_ADDRESS": "unix:path=/none"}
def start(argv, **more):
    kids.append(subprocess.Popen(argv, env=env, stdin=subprocess.DEVNULL, **more)); return kids[-1]
def msg(*words): r = subprocess.run([program, *words], env=env, capture_output=True, text=True, timeout=20); return (r.stdout + r.stderr).strip()
def text(path):
    try: return open(path).read()
    except OSError: return ""

try:
    pictures = [("a PNG", png(2400, 1600, 0)), ("an interlaced PNG", png(2400, 1600, 1))] + [(os.path.basename(p), open(p, "rb").read()) for p in sys.argv[3:]]
    open(d + "/good.png", "wb").write(png(64, 36, 0)); quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
    start([scoot, "--headless", "--width", "640", "--height", "360", "--socket", d + "/ipc.sock"], **quiet); end = time.time() + 10
    while not glob.glob(d + "/wayland-?") and time.time() < end: time.sleep(.02)
    env["WAYLAND_DISPLAY"] = os.path.basename(glob.glob(d + "/wayland-?")[0])
    daemon = start([program, "daemon"], **quiet)
    while "outputs" not in msg("query") and time.time() < end: time.sleep(.05)
    for name, whole in pictures:
        ends = {}
        for i in range(9):
            open(d + "/picture", "wb").write(whole); cut = (0, len(whole) // 3, len(whole) - 4096)[i % 3]
            asked = start([program, "set", d + "/picture"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True); reader = ""
            # Whoever has the file open as its memory reads it.
            while not reader and asked.poll() is None:
                reader = next((k for k in text(f"/proc/{daemon.pid}/task/{daemon.pid}/children").split() if d + "/picture" in text(f"/proc/{k}/maps")), "")
            time.sleep(rnd.random() * .01)
            if reader:
                try: os.kill(int(reader), signal.SIGSTOP); os.truncate(d + "/picture", cut); os.kill(int(reader), signal.SIGCONT)
                except ProcessLookupError: pass
            said = asked.communicate(timeout=20)[0].strip(); how = "SIGBUS" if "SIGBUS" in said else "broken" if "truncated or corrupt" in said else "shown" if not said else "?"
            ends[how] = ends.get(how, 0) + 1; then = msg("set", d + "/good.png"); shows = "good.png" in msg("query")
            if how == "?" or then or not shows or daemon.poll() is not None: bad += 1; print("WRONG: %s cut to %d: %s; then: %s; lives: %s" % (name, cut, said, then, daemon.poll() is None))
        if "SIGBUS" not in ends: bad += 1; print("WRONG: %s was never cut while it was read" % name)
        print("%s, %.1f MB, cut 9 times: %s" % (name, len(whole) / 1e6, ", ".join("%s %d" % x for x in sorted(ends.items()))), flush=True)
finally:
    for k in reversed(kids):
        if k.poll() is None: k.kill()
        k.wait()
    shutil.rmtree(d, ignore_errors=True)
print("BAD" if bad else "ok"); sys.exit(1 if bad else 0)
