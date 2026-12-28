#!/usr/bin/env python3
"""lock-start.py ROUNDS SCOOT NAME=LOCKER...: how long after its start a locker has the session
locked, and shows its field. By the clock, ms, in turns, each against the first with a sign test.

Each start is in a headless scoot of its own, behind a relay that hands every message on and
notes when these pass: the locker asks for the lock (from there on nothing of the session
shows); scoot says that it is locked; the locker commits its first picture. "ready" is the line
of --ready-fd, which says that the field is on every screen: it is read, and a locker
that ends without it fails the run. Every locker must have a pretended checker (probes/lock-probe,
lock-probe-rust), or STAND_IN and SHIPPED say how the shipped ones run without PAM (../shipped.py);
whatever it starts to check passwords is in the time, as it is for the user.

  OUTPUTS=2   screens (1)         PRELOAD_name=FILE  a library that this one loads too
                                  SCOOT_name=SCOOT   a compositor of its own for this one
  SHOTS=DIR   a picture of each once it is ready, in the first round
  SAVE=FILE   the rounds as JSON, and when each began in FILE.when"""
import array, glob, json, math, os, random, select, shutil, socket, statistics, struct, subprocess, sys, tempfile, threading, time
HERE = os.path.dirname(os.path.realpath(__file__)); sys.path.insert(0, HERE + "/.."); import shipped
if len(sys.argv) < 4: sys.exit(__doc__)
ROUNDS, SCOOT = int(sys.argv[1]), os.path.realpath(sys.argv[2]); WHO = {a.split("=", 1)[0]: os.path.realpath(a.split("=", 1)[1]) for a in sys.argv[3:]}
# STAND_IN: the shipped lockers with a stand-in for libpam, as in ../shipped.py. Else each has a pretended checker.
shipped.start({"scoot": SCOOT, **WHO, **{"scoot of " + w: os.environ["SCOOT_" + w] for w in WHO if "SCOOT_" + w in os.environ}})
SAFE = shipped.guard(*WHO.values())
FONT = os.environ.get("FONT") or subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"], capture_output=True, text=True).stdout
if not os.path.exists(FONT): sys.exit("no font: name one as FONT")
POINTS = ("asked for the lock", "locked", "the first picture", "ready")


class Relay(threading.Thread):
    """One client's connection, handed on both ways; when each point passed is in `at`."""
    def __init__(self, path, to):
        super().__init__(daemon=True); self.to = to; self.at = {}; self.manager = self.lock = None; self.attached = set()
        self.door = socket.socket(socket.AF_UNIX); self.door.bind(path); self.door.listen(1)
    def run(self):
        a, _ = self.door.accept(); b = socket.socket(socket.AF_UNIX); b.connect(self.to)
        threading.Thread(target=self.hand, args=(b, a, self.told), daemon=True).start(); self.hand(a, b, self.said)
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
            now = time.perf_counter(); fds = array.array("i")
            for level, kind, d in extra: fds.frombytes(d[:len(d) - len(d) % 4])
            # Noted before it is handed on: else the answer may come while the other thread does not
            # know the lock's number yet.
            rest += data
            while len(rest) >= 8:
                who, word = struct.unpack("=II", rest[:8]); size = word >> 16
                if size < 8 or len(rest) < size: break
                see(who, word & 0xffff, rest[8:size], now); rest = rest[size:]
            try: sent = b.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, fds)] if fds else []); b.sendall(data[sent:])
            except OSError: pass
            for f in fds: os.close(f)
    def said(self, who, op, args, now):
        if op == 0 and b"ext_session_lock_manager_v1\0" in args: self.manager = struct.unpack("=I", args[-4:])[0]
        elif who == self.manager and op == 1: self.lock = struct.unpack("=I", args[:4])[0]; self.at["asked for the lock"] = now
        # wl_surface: attach(buffer, 0, 0), commit().
        elif op == 1 and len(args) == 12 and args[4:] == bytes(8) and args[:4] != bytes(4): self.attached.add(who)
        elif op == 6 and not args and who in self.attached: self.at.setdefault("the first picture", now)
    def told(self, who, op, args, now):
        if self.lock is not None and who == self.lock and op == 0: self.at.setdefault("locked", now)


def start(name, shot):
    d = tempfile.mkdtemp(prefix="blood-lock-start-"); os.chmod(d, 0o700); kids = []; log = open(d + "/log", "a")
    said = lambda: open(d + "/log").read()[-800:]
    try:
        for x in ("home", "cfg/scoot", "state/scoot/look", "cache"): os.makedirs(d + "/" + x)
        open(d + "/cfg/scoot/config.toml", "w").close()
        env = {"PATH": "/nowhere", "HOME": d + "/home", "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/cfg", "XDG_STATE_HOME": d + "/state", "XDG_CACHE_HOME": d + "/cache", "SCOOT_SOCKET": d + "/ipc.sock",
               "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + d + "/nobus", "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + d + "/nobus"}
        run = lambda argv, more={}, **k: kids.append(subprocess.Popen(argv, env={**env, **more}, cwd=d, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=log, **k)) or kids[-1]
        scoot = os.path.realpath(os.environ.get("SCOOT_" + name, SCOOT))
        run([scoot, "--headless", "--width", "1920", "--height", "1080", "--outputs", os.environ.get("OUTPUTS", "1"), "--socket", d + "/ipc.sock"])
        end = time.time() + 15
        while not (os.path.exists(d + "/ipc.sock") and glob.glob(d + "/wayland-?")):
            if time.time() > end or kids[0].poll() is not None: sys.exit("scoot does not come up: " + said())
            time.sleep(.01)
        # Blood's headless scoot draws on the beats of the clock, and a round ends on one: without
        # this the next would meet the beat at the same place each time, and "ready" with it.
        time.sleep(.1 + random.random() / 60)
        r = Relay(d + "/relay", glob.glob(d + "/wayland-?")[0]); r.start(); mine, theirs = os.pipe()
        more = {"WAYLAND_DISPLAY": "relay"}; load = os.environ.get("PRELOAD_" + name)
        if load: more["LD_PRELOAD"] = load
        more.update(shipped.with_(SAFE))
        t = time.perf_counter(); p = run([WHO[name], "--font", FONT, "--ready-fd", str(theirs)], more, pass_fds=[theirs]); os.close(theirs)
        came = select.select([mine], [], [], 10)[0]; now = time.perf_counter(); line = os.read(mine, 64) if came else b""; os.close(mine)
        if not line: sys.exit("%s is never ready (%s): %s" % (name, "ended with %s" % p.poll() if p.poll() is not None else "still runs", said()))
        r.at["ready"] = now
        if SAFE: shipped.mapped(p.pid, SAFE, WHO[name])
        if set(r.at) != set(POINTS): sys.exit("%s: not all was seen: %s" % (name, sorted(r.at)))
        ask = lambda *words: subprocess.run([SCOOT, "msg", *words], env=env, cwd=d, check=True, capture_output=True, text=True, timeout=30).stdout
        if "true" not in ask("locked"): sys.exit(name + " did not lock: " + said())
        if shot: time.sleep(.5); ask("screenshot", "--no-cursor", "--out", os.path.realpath(shot) + "/" + name + ".png")
        return {k: (r.at[k] - t) * 1e3 for k in POINTS}
    finally:
        for k in reversed(kids):
            if k.poll() is None: k.kill()
            k.wait(5)
        log.close(); shutil.rmtree(d, ignore_errors=True)


def sign(wins, n): return min(1, 2 * sum(math.comb(n, i) for i in range(max(wins, n - wins), n + 1)) / 2 ** n) if n else 1


rows = []; names = list(WHO); first = names[0]
for r in range(ROUNDS):
    turn = names[r % len(names):] + names[:r % len(names)]
    if os.environ.get("SAVE"): print(time.time(), file=open(os.environ["SAVE"] + ".when", "a"))
    rows.append({w: start(w, os.environ.get("SHOTS") if r == 0 else None) for w in turn})
print("%d rounds, ms: the median (the best)" % ROUNDS)
for k in POINTS:
    print("%-20s" % k + "  ".join("%s %.2f (%.2f)" % (w, statistics.median(x[w][k] for x in rows), min(x[w][k] for x in rows)) for w in names))
    for w in names[1:]:
        d = [x[first][k] - x[w][k] for x in rows]; wins = sum(v > 0 for v in d)
        print("%20s%s is sooner than %s in %d of %d, median difference %.2f ms, p = %.3g" % ("", w, first, wins, len(d), statistics.median(d), sign(wins, len(d))))
if os.environ.get("SAVE"): json.dump(rows, open(os.environ["SAVE"], "w"))
