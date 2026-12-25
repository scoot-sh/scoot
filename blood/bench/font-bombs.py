#!/usr/bin/env python3
"""font-bombs.py PROBE [LOCK SCOOT]: fonts made by hand to be too much work. PROBE
(bench/font-probe) opens each and draws from it: under 20 ms of its own time and 8 MB
more than for a plain font, besides the file. LOCK (bench/lock-check, or scootlock beside a
scootlock-check that asks no real PAM and takes the word "right") then locks a private
headless SCOOT with each as the look's font: it must come up, say so in at most one
line, and take the password. FONT is the one to fall back on. Nothing of the person's
session is touched."""
import glob, os, re, resource, shutil, struct, subprocess, sys, tempfile, time

if len(sys.argv) not in (2, 4): sys.exit(__doc__)
PROBE = os.path.realpath(sys.argv[1]); LOCK, SCOOT = [os.path.realpath(p) for p in sys.argv[2:]] or (None, None)

def simple(points=3, reach=900):
    # On the curve, to and fro.
    return struct.pack(">hhhhhHH", 1, 0, 0, 1000, 1000, points - 1, 0) + b"\x01" * points + b"".join(struct.pack(">h", 0 if not i else reach if i % 2 else -reach) for i in range(points)) + b"".join(struct.pack(">h", 700 if i % 3 else -1400) for i in range(points))
def compound(parts):
    return struct.pack(">hhhhh", -1, 0, 0, 1000, 1000) + b"".join(struct.pack(">HHbb", 2 | (32 if i < len(parts) - 1 else 0), g, i % 100, 0) for i, g in enumerate(parts))
def font(glyphs, extra={}, maps=1, chars=(97, 97)):
    glyf = b""; loca = [0]
    for g in glyphs: glyf += g + b"\0" * (-len(g) % 4); loca.append(len(glyf))
    n = len(glyphs)
    head = bytearray(54); struct.pack_into(">H", head, 18, 1000); struct.pack_into(">H", head, 50, 1)
    hhea = bytearray(36); struct.pack_into(">hh", hhea, 4, 800, -200); struct.pack_into(">H", hhea, 34, 1)
    t = {b"head": bytes(head), b"hhea": bytes(hhea), b"maxp": struct.pack(">IH", 0x10000, n), b"hmtx": struct.pack(">HH", 600, 0) + b"\0\0" * n, b"loca": b"".join(struct.pack(">I", x) for x in loca), b"glyf": glyf,
         b"cmap": struct.pack(">HH", 0, maps) + struct.pack(">HHI", 3, 10, 4 + 8 * maps) * maps + struct.pack(">HHIIIIII", 12, 0, 28, 0, 1, chars[0], chars[1], 1)}
    t.update(extra); out = struct.pack(">IHHHH", 0x10000, len(t), 0, 0, 0); at = 12 + 16 * len(t); body = b""
    for k in sorted(t): out += k + struct.pack(">III", 0, at + len(body), len(t[k])); body += t[k] + b"\0" * (-len(t[k]) % 4)
    return out + body
FVAR = struct.pack(">HHHHHHHH", 1, 0, 16, 2, 1, 20, 0, 8) + b"wght" + struct.pack(">iii", 100 << 16, 300 << 16, 900 << 16) + struct.pack(">HH", 0, 256)
def varied(count):
    heads = struct.pack(">HHh", 1, 0x8000, 16384) * count
    data = struct.pack(">HH", count & 0xfff, 4 + len(heads)) + heads + b"\0" * 4
    return {b"fvar": FVAR, b"gvar": struct.pack(">HHHHIHHI", 1, 0, 1, 0, 32, 2, 1, 32) + struct.pack(">III", 0, 0, len(data)) + data}
def advances(regions):
    # One advance that hangs on every region there can be.
    store = struct.pack(">HIHI", 1, 12, 1, 12 + 4 + 6 * regions) + struct.pack(">HH", 1, regions) + struct.pack(">hhh", 0, 16384, 16384) * regions
    return {b"fvar": FVAR, b"HVAR": struct.pack(">HHIIII", 1, 0, 20, 0, 0, 0) + store + struct.pack(">HHH", 4, 0, regions) + struct.pack(">H", 0) * regions + b"\1" * regions * 4}
def laughs(deep, wide, last=None): return [b""] + [compound([i + 2] * wide) for i in range(deep)] + [last or simple()]
CASES = {
    "plain": lambda: font([b"", simple()]),
    "864 bytes": lambda: font(laughs(7, 10)),
    "4 KB of nothing": lambda: font(laughs(6, 100, compound([0]))),
    "100 to the 7th": lambda: font(laughs(7, 100)),
    "a chain of 65000": lambda: font(laughs(65000, 1)),
    "65000 points moved 4095 times": lambda: font([b"", simple(65000)], varied(4095)),
    "3 points moved 4095 times": lambda: font([b"", simple()], varied(4095)),
    "the most points": lambda: font([b"", simple(16383)]),
    "the most moves": lambda: font([b"", simple(1000)], varied(246)),
    "the most parts": lambda: font([b"", compound([2] * 256), simple(62)]),
    "as large as letters go": lambda: font([b"", simple(400, 32000)]),
    "the most ink": lambda: font([b"", simple(16000, 9000)]),
    "8000 character maps": lambda: font([b"", simple()], maps=8000),
    "65000 regions": lambda: font([b"", simple()], advances(65000)),
    "every letter": lambda: font([b""] + [simple(16000)] * 60, chars=(65, 122)),
}
top = tempfile.mkdtemp(prefix="blood-fonts-"); bad = 0
# Outlines stay in a file only if nobody can write it. As root of a namespace of its own
# (`unshare -rm`) this makes such a place; else "lean" reads them all as well.
kept = top
if os.geteuid() == 0:
    if open("/proc/self/uid_map").read().split() == ["0", "0", "4294967295"]: sys.exit("root of the machine itself: not going on")
    kept = top + "/kept"; os.mkdir(kept); os.mkdir(top + "/fonts")
    subprocess.run(["mount", "--bind", top + "/fonts", kept], check=True); subprocess.run(["mount", "-o", "remount,bind,ro", kept], check=True)
def probe(path, way):
    """Its words, milliseconds of its own time and the most memory, which it says itself, or None if it had to be stopped."""
    limit = lambda: resource.setrlimit(resource.RLIMIT_AS, (1 << 30, 1 << 30))
    out = open(top + "/said", "w+"); p = subprocess.Popen([PROBE], env=dict(os.environ, FONT=path, WAY=way), stdout=out, stderr=out, preexec_fn=limit)
    end = time.time() + 20
    while True:
        done, status, used = os.wait4(p.pid, os.WNOHANG)
        if done: break
        if time.time() > end: p.kill(); os.wait4(p.pid, 0); p.returncode = -9; return None
        time.sleep(.0005)
    p.returncode = status; out.seek(0); words = out.read().strip()
    return ("" if status == 0 else "ended with %d: " % status) + words[:110], (used.ru_utime + used.ru_stime) * 1000, int((re.search(r"(\d+) kB", words) or [0, 1 << 30])[1])
def lock(path):
    d = tempfile.mkdtemp(prefix="blood-fonts-run-"); os.chmod(d, 0o700); kids = []
    for x in ("cfg/scoot", "state/scoot/look"): os.makedirs(d + "/" + x)
    open(d + "/cfg/scoot/config.toml", "w").close()
    # The font to fall back on.
    if os.environ.get("FONT"): os.mkdir(d + "/fonts"); os.symlink(os.environ["FONT"], d + "/fonts/DejaVuSans.ttf")
    open(d + "/state/scoot/look/greet.toml", "w").write('font-file = "%s"\n' % path)
    env = {"PATH": "/nowhere", "HOME": d, "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_DATA_HOME": d, "XDG_DATA_DIRS": d, "SCOOT_SOCKET": d + "/ipc.sock"}
    if os.environ.get("LD_LIBRARY_PATH"): env["LD_LIBRARY_PATH"] = os.environ["LD_LIBRARY_PATH"]
    def start(argv, log): kids.append(subprocess.Popen(argv, env=env, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(d + "/" + log, "w"))); return kids[-1]
    def msg(*words): return subprocess.run([SCOOT, "msg", *words], env=env, capture_output=True, text=True, timeout=10).stdout
    def until(ready, most=8):
        end = time.time() + most
        while time.time() < end:
            if ready(): return True
            time.sleep(.005)
        return False
    try:
        start([SCOOT, "--headless", "--width", "1280", "--height", "800", "--socket", d + "/ipc.sock"], "scoot")
        if not until(lambda: os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?")): return "scoot did not come up"
        env["WAYLAND_DISPLAY"] = os.path.basename(glob.glob(d + "/wayland-?")[0])
        from_ = time.time(); p = start([LOCK], "lock")
        if not until(lambda: "true" in msg("locked") or p.poll() is not None) or p.poll() is not None: return "NOT LOCKED: " + open(d + "/lock").read()[-300:]
        came = time.time() - from_
        msg("type", "wrong"); msg("key", "Return"); time.sleep(.4)
        if p.poll() is not None or "true" not in msg("locked"): return "A WRONG PASSWORD OPENED IT"
        msg("type", "right"); msg("key", "Return")
        if not until(lambda: p.poll() is not None): return "THE PASSWORD WAS NOT TAKEN: " + open(d + "/lock").read()[-300:]
        if "false" not in msg("locked"): return "STILL LOCKED"
        said = [l for l in open(d + "/lock").read().splitlines() if "font" in l]
        return "%s in %d ms; %s" % ("ok" if len(said) < 2 else "TOO MANY LINES", came * 1000, "; ".join(said)[:170].replace(path, "FONT") or "nothing said")
    finally:
        for k in reversed(kids): k.poll() is None and k.terminate()
        for k in kids:
            try: k.wait(5)
            except subprocess.TimeoutExpired: k.kill(); k.wait()
        shutil.rmtree(d, ignore_errors=True)
try:
    least = {}
    for name, make in CASES.items():
        path = top + ("/fonts" if kept != top else "") + "/font.ttf"; data = make()
        if os.path.exists(path): os.remove(path)
        with open(path, "wb") as f: f.write(data)
        os.chmod(path, 0o444)
        for way in ("lean", "whole"):
            got = min((probe(kept + "/font.ttf" if way == "lean" else path, way) for _ in range(3)), key=lambda g: g[1] if g else 1e9)
            if not got: print("WRONG %-30s %8d bytes %-5s over 20 s" % (name, len(data), way)); bad += 1; continue
            said, ms, kb = got; least.setdefault(way, kb)
            # The file itself is held up to three times while it is read.
            wrong = ms >= 20 or kb - least[way] - 3 * len(data) // 1024 >= 8192 or "ended with" in said; bad += wrong
            print("%s %-30s %8d bytes %-5s %6.1f ms %6d KB more  %s" % ("WRONG" if wrong else "  ok ", name, len(data), way, ms, kb - least[way], said), flush=True)
        if LOCK: said = lock(path); wrong = not said.startswith("ok"); bad += wrong; print("%s %-30s the lock: %s" % ("WRONG" if wrong else "  ok ", name, said), flush=True)
    print("%d wrong" % bad)
finally:
    if kept != top: subprocess.run(["umount", kept])
    shutil.rmtree(top, ignore_errors=True)
sys.exit(bad > 0)
