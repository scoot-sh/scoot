#!/usr/bin/env python3
"""launch-cost.py ROUNDS NAME=PROGRAM...: what launchers take to show themselves and for a
key, in turns, each against the first with a sign test on the rounds. The first is Rust's.

Each talks to a headless scoot of its own through a relay that hands every message on and
sees when the first picture is committed; from there on it is up to the compositor, which
is the same for all. At that moment the processor time that the program has used is read,
and the clock since it was started. "rest" is all it used until a second later: what it
did before the picture and after it. Then 24 keys: "the first key", and "a key", the mean of the 23 others.

  FRESH=1   a new scoot for every start, as when nothing has run for long
  AGE=3     how many seconds the programs' files are there before the first start
  KEYS=0    only the start
  EACH=1    also each key by itself
  SAVE=FILE keeps the rounds, so that several short runs make one table
  FONT      the font file; else fc-match's DejaVu Sans"""
import array, glob, json, math, os, shutil, socket, statistics, struct, subprocess, sys, tempfile, threading, time
if len(sys.argv) < 3: sys.exit(__doc__)
ROUNDS = int(sys.argv[1]); WHO = dict(a.split("=", 1) for a in sys.argv[2:]); FIRST = next(iter(WHO))
FONT = os.environ.get("FONT") or subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"], capture_output=True, text=True).stdout
SCOOT = os.path.join(os.path.dirname(os.path.realpath(WHO[FIRST])), "scoot")
FRESH, KEYS = os.environ.get("FRESH") == "1", os.environ.get("KEYS") != "0"
TYPED = list("program1") + ["BackSpace"] * 8 + list("program1")


def cpu(pid): return time.clock_gettime((~pid << 3) | 2) * 1e6


class Relay(threading.Thread):
    """One client's connection, handed on both ways."""
    def __init__(self, path, to):
        super().__init__(daemon=True); self.to = to; self.pid = None; self.drawn = None; self.attached = set()
        self.door = socket.socket(socket.AF_UNIX); self.door.bind(path); self.door.listen(1); self.path = path
    def run(self):
        a, _ = self.door.accept(); self.pid = struct.unpack("iII", a.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))[0]; b = socket.socket(socket.AF_UNIX); b.connect(self.to)
        t = threading.Thread(target=self.hand, args=(b, a, None), daemon=True); t.start(); self.hand(a, b, self.asked)
    def hand(self, a, b, see):
        rest = b""
        while True:
            try: data, extra, _, _ = a.recvmsg(65536, socket.CMSG_SPACE(4 * 28))
            except OSError: data, extra = b"", []
            if not data:
                for s in (a, b):
                    try: s.shutdown(socket.SHUT_RDWR)
                    except OSError: pass
                return
            now = (time.perf_counter(), cpu(self.pid)) if see and self.drawn is None else None
            fds = array.array("i")
            for level, kind, d in extra: fds.frombytes(d[:len(d) - len(d) % 4])
            try: sent = b.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, fds)] if fds else []); b.sendall(data[sent:])
            except OSError: pass
            for f in fds: os.close(f)
            if now is None: continue
            rest += data
            while len(rest) >= 8:
                who, word = struct.unpack("=II", rest[:8]); size = word >> 16
                if size < 8 or len(rest) < size: break
                see(who, word & 0xffff, rest[8:size], now); rest = rest[size:]
    def asked(self, who, op, args, now):
        # wl_surface: attach(buffer, 0, 0), commit().
        if op == 1 and len(args) == 12 and args[4:] == bytes(8) and args[:4] != bytes(4): self.attached.add(who)
        elif op == 6 and not args and who in self.attached and self.drawn is None: self.drawn = now


class World:
    def __init__(self):
        self.dir = d = tempfile.mkdtemp(prefix="blood-launch-"); os.chmod(d, 0o700); self.n = 0
        for x in ("home", "cfg/scoot", "state/scoot/look", "cache", "data/applications"): os.makedirs(d + "/" + x)
        open(d + "/cfg/scoot/config.toml", "w").close()
        for i in range(200): open(d + "/data/applications/app%d.desktop" % i, "w").write("[Desktop Entry]\nType=Application\nName=Program %d\nComment=Does thing %d\nExec=app%d %%U\nKeywords=a;b%d;\n" % (i, i, i, i))
        # Files as new as these are read again at each start, by Blood's launcher.
        time.sleep(float(os.environ.get("AGE", "3")))
        self.env = {"PATH": "/nowhere", "HOME": d + "/home", "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_CACHE_HOME": d + "/cache", "XDG_DATA_HOME": d + "/data", "XDG_DATA_DIRS": d + "/none", "SCOOT_SOCKET": d + "/ipc.sock"}
        self.scoot = subprocess.Popen([SCOOT, "--headless", "--width", "1920", "--height", "1080", "--socket", d + "/ipc.sock"], env=self.env, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(d + "/log", "a"))
        end = time.time() + 15
        while not (os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?")):
            if time.time() > end or self.scoot.poll() is not None: sys.exit("scoot does not come up: " + open(d + "/log").read()[-800:])
            time.sleep(.01)
        self.display = glob.glob(d + "/wayland-?")[0]
    def key(self, name): subprocess.run([SCOOT, "msg", "key", name], env=self.env, cwd=self.dir, check=True, capture_output=True, timeout=30)
    def launch(self, program, keys):
        self.n += 1; r = Relay("%s/relay-%d" % (self.dir, self.n), self.display); r.start()
        t = time.perf_counter()
        p = subprocess.Popen([program, "--font", FONT], env={**self.env, "WAYLAND_DISPLAY": os.path.basename(r.path)}, cwd=self.dir, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.dir + "/log", "a"))
        try:
            while r.drawn is None:
                if time.perf_counter() - t > 10 or p.poll() is not None: sys.exit("%s shows nothing, and %s: %s" % (program, "ended with %s" % p.returncode if p.poll() is not None else "still runs", open(self.dir + "/log").read()[-800:]))
                time.sleep(.002)
            time.sleep(1.0); last = cpu(p.pid)
            got = {"until the first picture, us": r.drawn[1], "the same by the clock, us": (r.drawn[0] - t) * 1e6, "until rest, us": last}
            if keys:
                each = []
                for k in TYPED: self.key(k); time.sleep(.04); now = cpu(p.pid); each.append(now - last); last = now
                got["the first key, us"] = each[0]; got["a key, us"] = sum(each[1:]) / len(each[1:]); got["each"] = each
                got["private memory, KB"] = sum(int(l.split()[1]) for l in open("/proc/%d/smaps_rollup" % p.pid) if l.startswith(("Private_Clean", "Private_Dirty")))
            return got
        finally:
            if p.poll() is None: p.terminate()
            p.wait(5); r.door.close()
    def close(self):
        if self.scoot.poll() is None: self.scoot.terminate()
        self.scoot.wait(5); shutil.rmtree(self.dir, ignore_errors=True)


save = os.environ.get("SAVE"); seen = json.load(open(save)) if save and os.path.exists(save) else []
worlds = {}
try:
    for r in range(len(seen), len(seen) + ROUNDS):
        names = list(WHO); names = names[r % len(names):] + names[:r % len(names)]; row = {}
        for w in names:
            if w not in worlds: worlds[w] = World(); worlds[w].launch(WHO[w], False)  # It leaves its index.
            row[w] = worlds[w].launch(WHO[w], KEYS)
            if FRESH: worlds.pop(w).close()
        seen.append(row)
        if save: json.dump(seen, open(save, "w"))
finally:
    for w in worlds.values(): w.close()


def verdict(a, b):
    pairs = [(x, y) for x, y in zip(a, b) if x != y]; n = len(pairs); k = sum(y < x for x, y in pairs)
    p = min(1, 2 * sum(math.comb(n, i) for i in range(min(k, n - k) + 1)) / 2 ** n) if n else 1
    return "less in %d of %d, %s" % (k, n, ("win" if 2 * k > n else "LOSS") if p < .05 else "not to be told apart")


print("%d rounds, load %.1f; median (quarters)" % (len(seen), os.getloadavg()[0]))
for what in [k for k in seen[0][FIRST] if k != "each"]:
    print(what)
    for w in WHO:
        v = sorted(r[w][what] for r in seen); a = [r[FIRST][what] for r in seen]
        print("  %-8s %7.0f (%.0f to %.0f)  %s" % (w, statistics.median(v), v[len(v) // 4], v[3 * len(v) // 4], "" if w == FIRST else verdict(a, [r[w][what] for r in seen])))
if KEYS and os.environ.get("EACH"):
    for i, k in enumerate(TYPED): print("%-10s" % k + " ".join("%7.0f" % statistics.median(r[w]["each"][i] for r in seen) for w in WHO))
