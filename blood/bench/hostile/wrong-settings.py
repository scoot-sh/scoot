#!/usr/bin/env python3
"""wrong-settings.py RUST_TREE RUST_PROGRAMS BLOOD_PROGRAMS [FILE...] [-v]: a wrong value for every
setting there is, in Rust's programs and in Blood's: another type, no word it knows, a number out of
range, a key that nothing has. Each stands beside a setting that is right. Nobody may lose more to
such a line than with Rust: where Rust uses the rest of the file, so must Blood, and whatever is not
used is said, with its line. FILE is one or more of config.toml bar.toml notify.toml
launch.toml. Prints what differs and stops with 1 if Blood takes more away or says nothing; -v also
prints where Blood takes what Rust does not. RUST_PROGRAMS come from rust-now.sh. Everything is
headless, and no setting of yours is read."""
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
import collections, json, os, pathlib, re, shutil, signal, socket, stopped, subprocess, sys, tempfile, time

args = [a for a in sys.argv[1:] if a != "-v"]
if len(args) < 3: sys.exit(__doc__)
tree, *sides = [pathlib.Path(os.path.realpath(a)) for a in args[:3]]
loud = "-v" in sys.argv
CHECKS = {
    "bar.toml": (["scootbar", "daemon", "--check", "--config"], ""),
    "notify.toml": (["scootnotify", "daemon", "--check", "--config"], ""),
    "launch.toml": (["scootlaunch", "--check", "--config"], ""),
}
files = args[3:] or ["config.toml", *CHECKS]
stopped.on_term(); top = tempfile.mkdtemp(prefix="wrong-settings"); running = []
VALUES = ['"zz"', '""', "-1", "0", "1", "99999999999", "9223372036854775807", "-0.5", "0.3", "1e300", "nan", "inf", "-inf", "true", "[]", "[1]", "[0.5]", '["zz"]', "[[1]]", "[true, 1]", "{}", "{ zz = 1 }", "[{}]", "[{ zz = 1 }]", "[[{ zz = 1 }]]", "1979-05-27", '"#ggg"', '"1"']

def environment(n):
    home = f"{top}/{n}"
    for d in ("run", "c/scoot", "s", "d", "x"): os.makedirs(f"{home}/{d}", mode=0o700, exist_ok=True)
    env = {"PATH": os.environ["PATH"], "HOME": home, "XDG_RUNTIME_DIR": home + "/run", "XDG_CONFIG_HOME": home + "/c", "XDG_STATE_HOME": home + "/s", "XDG_DATA_HOME": home + "/d", "XDG_CACHE_HOME": home + "/x", "LANG": "C.UTF-8", "DBUS_SESSION_BUS_ADDRESS": f"unix:path={home}/none", "DBUS_SYSTEM_BUS_ADDRESS": f"unix:path={home}/none"}
    for k in ("SCOOT_TEST_FONTS", "FONTCONFIG_FILE"):
        if k in os.environ: env[k] = os.environ[k]
    return env
envs = [environment(n) for n in (0, 1)]

def written(key, value):
    """The line that sets KEY, in a table of its own."""
    parts = ["zz" if p in ("*", "**") else p for p in key.split(".")]
    if parts[0] in ("outputs", "window_rule", "rule") and len(parts) > 1: return f"[[{parts[0]}]]\n{'.'.join(parts[1:])} = {value}\n"
    return f"{'.'.join(parts)} = {value}\n"

def keys(name): return ["zz-not-there"] + (tree / "site/config-keys" / (name + ".txt")).read_text().split()

worse, lax, count = collections.OrderedDict(), collections.OrderedDict(), 0
def by_place(key, value):
    """Rust fills a table from a list, by the order of the fields in its source: nobody writes that."""
    return value.startswith("[") and value != "[]" and "." not in key.replace(".*", "")

def differ(where, name, key, value, rust, blood):
    if where is not worse or not by_place(key, value): where.setdefault((name, key, rust[:170], blood[:170]), []).append(value)

def told(said):
    """Whether SAID leads to the wrong line."""
    return bool(re.search(r"line \d+|:\d+:\d+", said))

def check(name):
    global count
    argv, right = CHECKS[name]
    for key in keys(name):
        for value in VALUES:
            text = right + written(key, value); count += 1; got = []
            for n in (0, 1):
                f = f"{top}/{n}/{name}"; pathlib.Path(f).write_text(text)
                try: r = subprocess.run([str(sides[n] / argv[0]), *argv[1:], f], env=envs[n], capture_output=True, text=True, errors="replace", timeout=10); got.append((r.returncode, (r.stdout + r.stderr).replace(f"{top}/{n}", "DIR").strip().replace("\n", " | ")))
                except subprocess.TimeoutExpired: got.append((-99, "hangs"))
            (a, said_a), (b, said_b) = got
            if b not in (0, 1, 2): differ(worse, name, key, value, f"{a} {said_a}", f"ends with {b}: {said_b}")
            elif a == 0 and b != 0: differ(worse, name, key, value, "takes it: " + said_a, "refuses: " + said_b)
            # Whoever takes a key that nothing has does not look at the file at all. An empty table is nothing lost.
            elif key == "zz-not-there" and value not in ("[]", "{}") and 0 in (a, b): differ(worse, name, key, value, f"ends with {a}: {said_a}", f"ends with {b}: {said_b}")
            elif a != 0 and b == 0: differ(lax, name, key, value, "refuses: " + said_a, "takes it: " + said_b)
            elif b != 0 and told(said_a) and not told(said_b): differ(worse, name, key, value, "refuses: " + said_a, "refuses, and does not say where: " + said_b)
            elif a == 0 and said_a.count(" | ") > said_b.count(" | "): differ(worse, name, key, value, "warns: " + said_a, "warns less: " + said_b)

class Scoot:
    def __init__(self, n, config):
        self.n, self.config, self.path = n, config, f"{top}/{n}/run/s.sock"
        if os.path.exists(self.path): os.unlink(self.path)
        self.log = open(f"{top}/{n}/log", "w+", errors="replace")
        self.p = subprocess.Popen([str(sides[n] / "scoot"), "--headless", "--renderer", "cpu", "--socket", self.path, "--config", config], env=envs[n], stdout=self.log, stderr=subprocess.STDOUT)
        running.append(self.p)
        until = time.time() + 10
        while time.time() < until and self.p.poll() is None:
            try: self.ask({"type": "outputs"}); return
            except OSError: time.sleep(.01)
    def ask(self, what):
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(10); s.connect(self.path); s.sendall(json.dumps(what).encode() + b"\n"); got = b""
            while not got.endswith(b"\n"):
                more = s.recv(65536)
                if not more: break
                got += more
        return json.loads(got) if got else {"type": "hung up"}
    def end(self):
        if self.p.poll() is None: self.p.send_signal(signal.SIGTERM)
        try: self.p.wait(5)
        except subprocess.TimeoutExpired: self.p.kill(); self.p.wait()
        running.remove(self.p); self.log.seek(0); return self.log.read()
    def said(self):
        """Ended; what it warned of, without the time of day."""
        lines = [re.sub(r"\x1b\[[0-9;]*m", "", l) for l in self.end().splitlines()]
        return [re.sub(r"^\S*\d\d:\d\d:\d\d\S*\s+", "", l) for l in lines if re.search(r"WARN|ERROR|^scoot: ", l)]

def compositor():
    """At a reload every value; at the start one value of each kind of end."""
    global count
    conf = [f"{top}/{n}/c/scoot/config.toml" for n in (0, 1)]
    for f in conf: pathlib.Path(f).write_text("")
    live = [Scoot(n, conf[n]) for n in (0, 1)]
    turn, kinds = 0, {}
    for key in keys("config.toml"):
        for value in VALUES:
            turn += 1; count += 1
            # Another value each time, so that a reload names it if it uses the rest.
            right, name = (f"[appearance]\nfocus_ring_width = {turn % 7 + 1}\n", "appearance.focus_ring_width") if key.startswith("layout") else (f"[layout]\ngap = {turn % 40 + 5}\n", "layout.gap")
            text = written(key, value) + right if not key.startswith(name.split(".")[0]) else written(key, value)
            got = []
            for n in (0, 1):
                pathlib.Path(conf[n]).write_text(text)
                try: a = live[n].ask({"type": "reload_wait_wallpaper"})
                except (OSError, ValueError) as e: a = {"type": f"no answer: {e}"}
                if live[n].p.poll() is not None: a = {"type": f"ended with {live[n].p.returncode}"}; running.remove(live[n].p); live[n] = Scoot(n, conf[n])
                got.append(a)
            a, b = got
            words = [json.dumps({k: v for k, v in x.items() if v not in ([], None, "")}, ensure_ascii=False).replace(f"{top}/{n}", "DIR") for n, x in enumerate(got)]
            uses = [name in x.get("applied", []) for x in got]
            state = (key, a["type"], b["type"], bool(b.get("refused")))
            kinds.setdefault(state, (key, value, text))
            if b["type"] != a["type"] and b["type"] != "reloaded": differ(worse, "config.toml", key, value, words[0], words[1])
            elif b["type"] != a["type"]: differ(lax, "config.toml", key, value, words[0], words[1])
            elif uses[0] and not uses[1]: differ(worse, "config.toml", key, value, "uses the rest", "does not: " + words[1])
            elif b["type"] != "reloaded" and told(words[0]) and not told(words[1]): differ(worse, "config.toml", key, value, words[0], "does not say where: " + words[1])
            elif len(a.get("refused", [])) + len(a.get("invalid", [])) > len(b.get("refused", [])) + len(b.get("invalid", [])): differ(worse, "config.toml", key, value, words[0], "refuses less aloud: " + words[1])
            elif len(a.get("refused", [])) < len(b.get("refused", [])): differ(worse, "config.toml", key, value, words[0], "refuses more: " + words[1])
    for s in live: s.end()
    # What each says when nothing is wrong is no word on a wrong line.
    for f in conf: pathlib.Path(f).write_text("")
    usual = [Scoot(n, conf[n]).said() for n in (0, 1)]
    if loud: print("with an empty file they say:", usual)
    for key, value, text in kinds.values():
        count += 1; got = []
        for n in (0, 1):
            pathlib.Path(conf[n]).write_text(text); s = Scoot(n, conf[n])
            up = s.p.poll() is None
            said = " | ".join(l for l in s.said() if l not in usual[n])
            got.append((up, "defaults" if re.search(r"using (the )?defaults", said) else "file", said.replace(f"{top}/{n}", "DIR")))
        a, b = got
        if (a[0] and not b[0]) or (a[1] == "file" and b[1] == "defaults"): differ(worse, "config.toml at the start", key, value, f"up {a[0]}, {a[1]}: {a[2]}", f"up {b[0]}, {b[1]}: {b[2]}")
        elif a[2] and not b[2]: differ(worse, "config.toml at the start", key, value, a[2], "says nothing")

try:
    for name in files: compositor() if name == "config.toml" else check(name)
finally:
    for p in running: stopped.end(p)
    shutil.rmtree(top, ignore_errors=True)
for title, where in (("WORSE", worse), ("TAKES", lax if loud else {})):
    for (name, key, a, b), values in where.items(): print(f"{title} {name} {key} = {'  '.join(values[:8])}{' ...' if len(values) > 8 else ''}\n    Rust  {a}\n    Blood {b}")
print(f"{count} wrong values: {sum(map(len, worse.values()))} where Blood takes more away or says less, {sum(map(len, lax.values()))} that only Blood takes")
sys.exit(1 if worse else 0)
