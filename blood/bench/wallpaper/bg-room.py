#!/usr/bin/env python3
"""bg-room.py SCOOT SCOOTBG...: a wallpaper too long to scale and one that there is
no memory for: what each daemon says, what its query tells, and that it lives on."""
import glob, os, resource, shutil, struct, subprocess, sys, tempfile, time, zlib

def png(path, w, h):
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    z, row = zlib.compressobj(9), b"\0" + b"\x40\x80\xc0" * w
    data = b"".join(z.compress(row) for _ in range(h)) + z.flush()
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", data) + part(b"IEND", b""))

if len(sys.argv) < 3: sys.exit(__doc__)
bad = 0
scoot, programs = os.path.realpath(sys.argv[1]), [os.path.realpath(p) for p in sys.argv[2:]]
pics = tempfile.mkdtemp(prefix="blood-apps3-pics")
png(pics + "/wide.png", 70000, 4); png(pics + "/big.png", 12000, 12000); png(pics + "/good.png", 64, 36)
# Every second row of an interlaced one is kept, 288 MB; of the others only some rows are.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + "/../hostile"); from pictures import inter
open(pics + "/laced.png", "wb").write(inter(12000, 12000))
for program in programs:
    print("== " + "/".join(program.split("/")[-2:]))
    for limit, picture, mode in ((0, "wide.png", "stretch"), (0, "wide.png", "fill"), (0, "wide.png", "center"), (400 << 20, "big.png", "fill"), (200 << 20, "laced.png", "fill")):
        d = tempfile.mkdtemp(prefix="blood-apps3-bg"); kids = []
        env = {"PATH": os.environ["PATH"], "HOME": d, "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/c", "XDG_STATE_HOME": d + "/s", "XDG_CACHE_HOME": d + "/x", "XDG_DATA_HOME": d + "/d", "XDG_DATA_DIRS": d + "/d", "SCOOT_SOCKET": d + "/ipc.sock"}
        def start(argv, **more):
            kids.append(subprocess.Popen(argv, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(d + "/log", "a"), **more)); return kids[-1]
        def msg(*words):
            try: r = subprocess.run([program, *words], env=env, capture_output=True, text=True, timeout=20)
            except subprocess.TimeoutExpired: return "no answer"
            return (r.stdout + r.stderr).strip().replace(pics, "P")
        try:
            start([scoot, "--headless", "--width", "640", "--height", "360", "--socket", d + "/ipc.sock"])
            end = time.time() + 5
            while not glob.glob(d + "/wayland-?") and time.time() < end: time.sleep(.02)
            env["WAYLAND_DISPLAY"] = os.path.basename(glob.glob(d + "/wayland-?")[0]); os.truncate(d + "/log", 0)
            p = start([program, "daemon"], preexec_fn=(lambda: resource.setrlimit(resource.RLIMIT_AS, (limit, limit))) if limit else None)
            while "outputs" not in msg("query") and time.time() < end + 5: time.sleep(.05)
            print("-- %s, %s%s" % (picture, mode, ", %d MB" % (limit >> 20) if limit else "")); print("set: " + msg("set", pics + "/" + picture, "--mode", mode)); time.sleep(3 if limit else 1)
            print("query: " + msg("query")); then = msg("set", pics + "/good.png"); print("then: " + then); time.sleep(.5); shows = "good.png" in msg("query")
            print("lives: %s" % (p.poll() is None))
            if then or not shows or p.poll() is not None: bad += 1; print("WRONG: it does not show the next picture")
            print("log: " + open(d + "/log").read().replace(pics, "P").strip(), flush=True)
        finally:
            for k in reversed(kids):
                if k.poll() is None: k.kill()
                k.wait()
            shutil.rmtree(d, ignore_errors=True)
shutil.rmtree(pics)
sys.exit(1 if bad else 0)
