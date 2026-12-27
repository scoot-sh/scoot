#!/usr/bin/env python3
"""launch-start.py RUST BLOOD: lets both launchers start the same things with
--run-id, against a bus played here that answers, refuses, is silent, or hangs up, and
a real dbus-daemon of its own. Compares the answer, the calls, the program's
words, folder, environment, session and descriptors, and the history. Rust against
itself is the control. Then many launchers at once, and launchers killed while they
write: what is left of the history."""
import json, os, re, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time
rust, blood = sys.argv[1:3]
top = tempfile.mkdtemp(prefix="blood-start-")
SEE = top + "/see"
open(SEE, "w").write('''#!%s
import os, sys, json
out = sys.argv[1]
fds = sorted(int(f) for f in os.listdir("/proc/self/fd"))[:-1]
d = dict(argv=sys.argv, cwd=os.getcwd(), env={k: v for k, v in os.environ.items() if k not in ("_", "LC_CTYPE")}, stdin=os.readlink("/proc/self/fd/0"), fds=fds, alone=os.getsid(0) != %d,
         mask=[l for l in open("/proc/self/status") if l.startswith(("SigBlk", "SigIgn"))])
open(out + ".new", "w").write(json.dumps(d)); os.rename(out + ".new", out)
''' % (sys.executable, os.getsid(0)))
os.chmod(SEE, 0o755)

def pad(b, n): return b + bytes(-len(b) % n)
class Bus:
    """Takes any client, answers Hello, and does `how` with the rest."""
    def __init__(self, path, how):
        self.how, self.calls = how, []
        self.s = socket.socket(socket.AF_UNIX); self.s.bind(path); self.s.listen(16)
        threading.Thread(target=self.serve, daemon=True).start()
    def serve(self):
        while True:
            try: c, _ = self.s.accept()
            except OSError: return
            threading.Thread(target=self.talk, args=(c,), daemon=True).start()
    def talk(self, c):
        f = c.makefile("rb")
        try:
            if f.read(1) != b"\0": return
            while True:
                l = f.readline()
                if not l: return
                if l.startswith(b"AUTH EXTERNAL\r"): c.sendall(b"DATA\r\n")
                elif l.startswith((b"AUTH EXTERNAL", b"DATA")): c.sendall(b"OK 00000000000000000000000000000000\r\n")
                elif l.startswith(b"BEGIN"): break
                else: c.sendall(b"ERROR\r\n")
            while True:
                h = f.read(16)
                if len(h) < 16: return
                n, serial, m = struct.unpack("<III", h[4:16]); m += -m % 8
                fields, body = f.read(m), f.read(n)
                got = self.fields(fields); got["body"] = body
                if got.get(3) == "Hello": self.reply(c, serial, "s", struct.pack("<I", 4) + b":1.1\0"); continue
                self.calls.append(got)
                how = self.how.get(got.get(3), "refuse")
                if how == "hang up": c.close(); return
                if how == "answer": self.reply(c, serial, *(("o", struct.pack("<I", 4) + b"/job\0") if got[3] == "StartTransientUnit" else ("", b"")))
                elif how == "odd": self.reply(c, serial, "u", b"\1\0\0\0")
                elif how == "refuse": self.reply(c, serial, None, b"")
        except (OSError, ValueError): pass
    def fields(self, d):
        at, out = 0, {}
        while at < len(d):
            at += -at % 8
            if at >= len(d): break
            code, sig = d[at], chr(d[at + 2]); at += 4
            if sig == "g": n = d[at]; out[code] = d[at + 1:at + 1 + n].decode(); at += n + 2
            elif sig == "u": out[code] = struct.unpack_from("<I", d, at)[0]; at += 4
            else: n = struct.unpack_from("<I", d, at)[0]; out[code] = d[at + 4:at + 4 + n].decode(); at += n + 5
        return out
    def reply(self, c, to, sig, body):
        err = sig is None
        f = b"\5\1u\0" + struct.pack("<I", to)
        if err: n = b"org.x.Refused"; f = pad(f, 8) + b"\4\1s\0" + struct.pack("<I", len(n)) + n + b"\0"
        elif sig: f = pad(f, 8) + b"\x08\1g\0" + bytes([len(sig)]) + sig.encode() + b"\0"
        c.sendall(pad(b"l" + bytes([3 if err else 2, 1, 1]) + struct.pack("<III", len(body), 7, len(f)) + f, 8) + body)

def entry(root, name, lines):
    os.makedirs(root + "/data/applications", exist_ok=True)
    open(root + "/data/applications/" + name + ".desktop", "w").write("[Desktop Entry]\nType=Application\nName=X\n" + lines)
def base(root):
    os.makedirs(root + "/home", exist_ok=True); os.makedirs(root + "/run", exist_ok=True)
    return {"PATH": os.environ["PATH"], "HOME": root + "/home", "XDG_DATA_HOME": root + "/data", "XDG_DATA_DIRS": "/none", "XDG_STATE_HOME": root + "/state", "XDG_CACHE_HOME": root + "/cache", "XDG_RUNTIME_DIR": root + "/run", "XDG_ACTIVATION_TOKEN": "spent", "DESKTOP_STARTUP_ID": "spent", "KEEP": "a b"}
def once(prog, n, case):
    root = "%s/%s" % (top, "r"); shutil.rmtree(root, ignore_errors=True)
    env = base(root); seen = root + "/seen"
    entry(root, case.get("id", "org.x.Y"), case["entry"].replace("SEE", SEE + " " + seen).replace("ROOT", root))
    os.makedirs(root + "/work dir")
    env.update({k: v.replace("ROOT", root) for k, v in case.get("env", {}).items()})
    for k in case.get("unset", []): env.pop(k, None)
    bus = Bus(root + "/run/bus", case["bus"]) if "bus" in case else None
    t = time.time()
    r = subprocess.run([prog, "--run-id", case.get("id", "org.x.Y")] + case.get("args", []), env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=20, cwd="/")
    took = time.time() - t
    for _ in range(200 if case.get("runs", True) else 10):
        if os.path.exists(seen): break
        time.sleep(.01)
    saw = json.loads(open(seen).read()) if os.path.exists(seen) else None
    if saw: saw["env"].pop("SCOOTLAUNCH_DETACH", None)
    pids = re.findall(rb'"pid":(\d+)', r.stdout)
    def plain(b):
        b = re.sub(rb"-[0-9a-f]{8}\.scope", b"-RANDOM.scope", b)
        return re.sub(rb'"pid":\d+', b'"pid":N', b)
    calls = []
    for c in bus.calls if bus else []:
        b = plain(c.pop("body"))
        if pids: b = b.replace(struct.pack("<I", int(pids[0])), b"PID!")
        calls.append((sorted(c.items()), b))
    if bus: bus.s.close()
    try: past = re.sub(r"\d{9,}", "TIME", open(root + "/state/scootlaunch/history").read())
    except OSError: past = None
    return dict(code=r.returncode, out=plain(r.stdout), err=r.stderr, saw=saw, calls=calls, past=past, slow=took > .4)

RUN = "Exec=SEE a \"b  c\" %U\n"
ok = {"StartTransientUnit": "answer", "Activate": "answer", "ActivateAction": "answer"}
act = "Actions=new-win;\n[Desktop Action new-win]\nName=N\nExec=SEE action\n"
cases = {
    "in its scope": dict(entry=RUN, bus=ok), "no bus": dict(entry=RUN), "display set": dict(entry=RUN, bus=ok, env={"DISPLAY": ":0"}),
    "scope refused": dict(entry=RUN, bus={}), "scope never answered": dict(entry=RUN, bus={"StartTransientUnit": "silent"}),
    "bus hangs up": dict(entry=RUN, bus={"StartTransientUnit": "hang up"}), "scope odd": dict(entry=RUN, bus={"StartTransientUnit": "odd"}),
    "own folder": dict(entry=RUN + "Path=ROOT/work dir\n", bus=ok), "no such folder": dict(entry=RUN + "Path=/no/such\n", bus=ok), "relative folder": dict(entry=RUN + "Path=tmp\n", bus=ok),
    "home is no folder": dict(entry=RUN, bus=ok, env={"HOME": "/no/such"}), "home unset": dict(entry=RUN, bus=ok, unset=["HOME"]),
    "no such program": dict(entry="Exec=/no/such/program x\n", bus=ok, runs=False), "no such program, no bus": dict(entry="Exec=/no/such/program x\n", runs=False, differs=("err", "out")),
    "action": dict(entry=RUN + act, bus=ok, args=["--action", "new-win"]), "strange id": dict(id="a b-é_x", entry=RUN, bus=ok),
    "activated": dict(entry=RUN + "DBusActivatable=true\n", bus=ok, runs=False), "activated without Exec": dict(entry="DBusActivatable=true\n", bus=ok, runs=False),
    "action activated": dict(entry=RUN + "DBusActivatable=true\n" + act, bus=ok, args=["--action", "new-win"], runs=False),
    "activation refused": dict(entry=RUN + "DBusActivatable=true\n", bus={"StartTransientUnit": "answer"}),
    "activation odd": dict(entry=RUN + "DBusActivatable=true\n", bus=dict(ok, Activate="odd")),
    "activation silent": dict(entry=RUN + "DBusActivatable=true\n", bus=dict(ok, Activate="silent")),
    "activation refused, no Exec": dict(entry="DBusActivatable=true\n", bus={}, runs=False),
    "activation without a bus": dict(entry=RUN + "DBusActivatable=true\n"), "activation, no Exec, no bus": dict(entry="DBusActivatable=true\n", runs=False),
    "no bus name": dict(id="plain", entry=RUN + "DBusActivatable=true\n", bus=ok), "bus elsewhere": dict(entry=RUN, bus=ok, env={"DBUS_SESSION_BUS_ADDRESS": "tcp:host=x"}),
    "address named": dict(entry=RUN, bus=ok, env={"DBUS_SESSION_BUS_ADDRESS": "tcp:x;unix:path=ROOT/run/bus,guid=1"}), "nothing there": dict(entry=RUN, env={"DBUS_SESSION_BUS_ADDRESS": "unix:path=ROOT/nope"}),
    "terminal": dict(entry="Exec=x -c y\nTerminal=true\n", bus=ok, term=True),
}
def compare():
    bad = [0, 0]
    # A foot of our own, which only looks.
    os.mkdir(top + "/bin"); os.symlink(SEE, top + "/bin/foot")
    for name, case in cases.items():
        if case.get("term"):
            case = dict(case, entry="Exec=ROOT/seen -c y\nTerminal=true\n", env={"PATH": top + "/bin"})
        a, b, c = (once(p, name, case) for p in (rust, rust, blood))
        if not a["saw"] and name == "in its scope": sys.exit("Rust's starts nothing: proves nothing")
        for i, (x, y) in enumerate(((a, b), (a, c))):
            keys = [k for k in x if x[k] != y[k]]
            # Blood says why; that it failed, and how it ends, must be the same.
            if i and case.get("differs") and b'"code":"launch-failed"' in y["out"]: keys = [k for k in keys if k not in case["differs"]]
            if keys:
                bad[i] += 1; print("differs:" if i else "control differs:", name, *("\n   %s\n     rust  %s\n     other %s" % (k, x[k], y[k]) for k in keys))
    print("%d cases: rust differs from rust in %d, blood from rust in %d" % (len(cases), *bad))
    return bad[1]
def real_bus():
    root = top + "/real"; env = base(root); entry(root, "org.x.Y", "Exec=true\nDBusActivatable=true\n")
    d = subprocess.Popen(["dbus-daemon", "--config-file=" + os.path.dirname(os.path.abspath(__file__)) + "/../bus.conf", "--nofork", "--nopidfile", "--address=unix:path=" + root + "/run/bus"], stderr=subprocess.DEVNULL, env=env)
    while not os.path.exists(root + "/run/bus"): time.sleep(.01)
    r = [subprocess.run([p, "--run-id", "org.x.Y"], env=env, capture_output=True) for p in (rust, blood)]
    d.terminate(); d.wait()
    same = r[0].stderr == r[1].stderr and r[0].returncode == r[1].returncode
    print("a real dbus-daemon without systemd: both the same" if same else "a real dbus-daemon: DIFFERS %s" % r)
    return not same
def many(prog, n=24):
    root = top + "/many"; shutil.rmtree(root, ignore_errors=True); env = base(root); entry(root, "a", "Exec=true\n")
    ps = [subprocess.Popen([prog, "--run-id", "a"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for _ in range(n)]
    for p in ps: p.wait()
    return int(open(root + "/state/scootlaunch/history").read().split("\t")[1])
def killed(prog, n=150):
    """Launchers ended at any moment: the history is always whole, and never less."""
    root = top + "/killed"; shutil.rmtree(root, ignore_errors=True); env = base(root); entry(root, "a", "Exec=true\n")
    p = root + "/state/scootlaunch/history"; os.makedirs(os.path.dirname(p)); now = int(time.time())
    open(p, "w").write("".join("b%d.desktop\t%d\t%d\n" % (i, i + 1, now - i) for i in range(400)))
    torn, last = 0, 0
    for i in range(n):
        q = subprocess.Popen([prog, "--run-id", "a"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep((i % 50) * .0004); q.send_signal(signal.SIGKILL); q.wait()
        lines = open(p).read().split("\n"); count = [int(l.split("\t")[1]) for l in lines if l.startswith("a.desktop\t")]
        if lines[-1] != "" or len(lines) != 401 + len(count) or (count or [0])[0] < last: torn += 1
        last = (count or [last])[0]
    subprocess.run([prog, "--run-id", "a"], env=env, stdout=subprocess.DEVNULL)
    after = [int(l.split("\t")[1]) for l in open(p) if l.startswith("a.desktop\t")][0]
    return torn, last, after, sorted(os.listdir(os.path.dirname(p)))
try:
    bad = compare() + real_bus()
    counts = [many(blood) for _ in range(3)]; print("24 launchers at once count: rust %s, blood %s" % ([many(rust) for _ in range(3)], counts)); bad += counts != [24] * 3
    left = {}
    for n, p in (("rust", rust), ("blood", blood)):
        torn, last, after, files = left[n] = killed(p); print("150 killed while they run, %s: torn %d, counted %d, one more makes %d, left %s" % (n, torn, last, after, files))
    # What a killed one leaves behind has a name of its own, and the next one clears it away.
    torn, last, after, files = left["blood"]
    if torn or after != last + 1: bad += 1; print("WRONG: the history was torn, or one was not counted")
finally: shutil.rmtree(top, ignore_errors=True)
sys.exit(bad > 0)
