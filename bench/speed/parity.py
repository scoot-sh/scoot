#!/usr/bin/env python3
"""parity.py RUST_TREE RUST_PROGRAMS BLOOD_PROGRAMS [-v]: what Rust's scoot takes and
offers, asked of both. The lists are Rust's own: site/cli-help and site/config-keys,
which its tests hold to the programs, and its sources. Prints a line for each thing
that Blood lacks or does otherwise, and a count of each kind; -v prints all, with the
tests and scripts of src/ that name it. Stops with 1 if something is missing.
RUST_PROGRAMS come from rust-now.sh. No screen, bus or setting of yours is touched."""
import os, pathlib, re, shutil, socket, struct, subprocess, sys, tempfile, time

if len(sys.argv) < 4: sys.exit(__doc__)
rust_tree, rust, blood = [pathlib.Path(os.path.realpath(a)) for a in sys.argv[1:4]]
loud = "-v" in sys.argv
here = pathlib.Path(__file__).resolve().parent.parent.parent
top = tempfile.mkdtemp(prefix="parity")
env = {"PATH": os.environ["PATH"], "HOME": top, "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/c", "XDG_STATE_HOME": top + "/s", "XDG_DATA_HOME": top + "/d", "XDG_CACHE_HOME": top + "/x", "LANG": "C.UTF-8"}
for k in ["SCOOT_TEST_FONTS", "FONTCONFIG_FILE"]:
    if k in os.environ: env[k] = os.environ[k]
os.mkdir(top + "/run", 0o700)
# Blood's folder and program names, where they differ from Rust's.
OTHER = {"scootgreet": "scoot-greet", "scoot-globalshortcuts-portal": "scoot-portal"}
folder = pathlib.Path(top) / "blood"; folder.mkdir()
for p in rust.iterdir():
    b = blood / OTHER.get(p.name, p.name)
    if not b.exists(): b = blood / p.name
    if b.exists(): (folder / p.name).symlink_to(b)

texts = {}
for p in [*(here / "src").rglob("*"), *(here / "bench").rglob("*")]:
    if p.is_file() and p.suffix in (".blood", ".sh", ".py", ".pl", ".txt", ".steps", ".toml", ".md") and ".blood/" not in str(p):
        texts[str(p.relative_to(here)).removeprefix("src/")] = p.read_text(errors="replace")
def proof(word):
    whole = re.compile(r"(?<![\w-])" + re.escape(word) + r"(?![\w-])")
    return [n for n, t in texts.items() if ("_tests.blood" in n or n.startswith("bench/")) and n != "bench/speed/parity.py" and word in t and whole.search(t)]
def named(word):
    whole = re.compile(r"(?<![\w-])" + re.escape(word) + r"(?![\w-])")
    return [n for n, t in texts.items() if n.endswith(".blood") and "_tests.blood" not in n and not n.startswith("bench/") and word in t and whole.search(t)]

tally, bad = {}, 0
def row(kind, item, fault, word=None):
    global bad
    n = tally.setdefault(kind, [0, 0]); n[0] += 1
    if fault: n[1] += 1; bad += 1
    if fault or loud: print("%s | %s | %s | %s" % (kind, item, fault or "there", " ".join(proof(word)[:4]) if word else ""), flush=True)

def ask(where, argv, data=b""):
    try: r = subprocess.run([str(where / argv[0])] + argv[1:], env=env, input=data, capture_output=True, timeout=10, cwd=top)
    except subprocess.TimeoutExpired: return ("hangs", "", "")
    except FileNotFoundError: return ("no program", "", "")
    return (r.returncode, r.stdout.decode(errors="replace"), r.stderr.decode(errors="replace"))

# 1. Every command and its help, word for word.
version = re.compile(r"\d+\.\d+\.\d+[-+\w.]*")
def lines_apart(a, b):
    a, b = version.sub("V", a).splitlines(), version.sub("V", b).splitlines()
    return [l for l in a if l not in b] + [l for l in b if l not in a]
seen = set()
def same_help(argv):
    if tuple(argv) in seen: return
    seen.add(tuple(argv))
    r, b = ask(rust, argv), ask(folder, argv)
    fault = ""
    if r[0] != b[0]: fault = "exit %s, Rust %s: %s" % (b[0], r[0], (b[1] + b[2]).strip()[:90])
    elif d := lines_apart(r[1] + r[2], b[1] + b[2]): fault = "%d lines differ: %s" % (len(d), " <> ".join(l.strip()[:100] for l in d[:4]))
    row("command line", " ".join(argv), fault)
for f in sorted((rust_tree / "site/cli-help").glob("*.txt")):
    for line in f.read_text().splitlines():
        if not line.startswith("@@ commands: "): continue
        head, words = line[13:].split(":", 1); head = head.split()
        for tail in [[], ["--help"], ["--version"], ["--help", "--json"], ["zz"], ["--zz"]]: same_help(head + tail)
        for w in words.split():
            same_help(head + [w] if head[-1] == "help" else head + [w, "--help"])
            if head[-1] != "help" and w != "lock": same_help(head + [w, "--zz"])

# 2. Every setting: known to both, or to neither. The value is one nothing takes.
def toml(path):
    parts = ["zz" if p in ("*", "**") else p for p in path.split(".")]
    if parts[0] in ("outputs", "window_rule", "rule") and len(parts) > 1: return "[[%s]]\n%s = [[{ zz = 1 }]]\n" % (parts[0], ".".join(parts[1:]))
    return "%s = [[{ zz = 1 }]]\n" % ".".join(parts)
CHECKS = {
    "bar.toml": lambda f: ["scootbar", "daemon", "--check", "--config", f],
    "notify.toml": lambda f: ["scootnotify", "daemon", "--check", "--config", f],
    "launch.toml": lambda f: ["scootlaunch", "--check", "--config", f],
}
def verdict(where, argv): # Unknown, refused or taken.
    code, out, err = ask(where, argv); said = (out + err).lower()
    return "unknown" if re.search(r"there is no setting|has no key|unknown (key|field|section|setting|table|option)|no such (key|setting)|not a (key|setting)", said) else "refused" if code else "taken", (out + err).strip().replace("\n", " ")[:140]
for name, argv in CHECKS.items():
    f = top + "/" + name
    for key in ["zz-not-there"] + (rust_tree / "site/config-keys" / (name + ".txt")).read_text().split():
        pathlib.Path(f).write_text(toml(key))
        r, b = verdict(rust, argv(f)), verdict(folder, argv(f))
        row("setting of " + name, key, "" if r[0] == b[0] else "%s, Rust %s: %s <> %s" % (b[0], r[0], b[1], r[1]), key.replace(".**", "").replace(".*", "").split(".")[-1])
# scoot says on its log what it does not know, and starts all the same.
def scoot(where, config, act):
    shutil.rmtree(top + "/run"); os.mkdir(top + "/run", 0o700)
    p = subprocess.Popen([str(where / "scoot"), "--headless", "--renderer", "cpu", "--socket", top + "/run/s.sock", "--config", config], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=top)
    try:
        until = time.time() + 10
        while time.time() < until and p.poll() is None:
            if os.path.exists(top + "/run/s.sock") and any(n.startswith("wayland-") and not n.endswith(".lock") for n in os.listdir(top + "/run")): break
            time.sleep(.01)
        got = act() if p.poll() is None else None
    finally: p.terminate(); out = p.communicate()[0].decode(errors="replace")
    return got, out
def about(where, key):
    f = top + "/config.toml"; pathlib.Path(f).write_text(toml(key))
    _, out = scoot(where, f, lambda: time.sleep(.02))
    lines = [l for l in out.splitlines() if "config" in l.lower() or key.split(".")[0] in l]
    said = " ".join(lines).lower()
    return "the file is not used" if "could not" in said else "unknown" if "unknown" in said else "refused" if re.search(r"invalid|expected|refus|must|takes|ignor|wrong", said) else "taken", " ".join(lines)[:140]
for key in ["zz-not-there"] + (rust_tree / "site/config-keys/config.toml.txt").read_text().split():
    r, b = about(rust, key), about(folder, key)
    # A table that is none costs Rust the whole file, and Blood that table alone: see PARITY.md.
    if (r[0], b[0]) == ("the file is not used", "refused") and "." not in key: b = r
    row("setting of config.toml", key, "" if r[0] == b[0] else "%s, Rust %s: %s <> %s" % (b[0], r[0], b[1], r[1]), key.replace(".**", "").replace(".*", "").split(".")[-1])
for key in ["zz-not-there"] + (rust_tree / "site/config-keys/look.toml.txt").read_text().split():
    d = pathlib.Path(top) / "alook"; shutil.rmtree(d, ignore_errors=True); shutil.copytree(rust_tree / "looks/afterglow", d)
    whole = (d / "look.toml").read_text(); parts = ["zz" if p in ("*", "**") else p for p in key.split(".")]
    # In its own table, and not beside a value that is there.
    table, leaf = ".".join(parts[:-1]), parts[-1]
    out, now, put = [], "", False
    for l in whole.splitlines():
        m = re.match(r"\[([^\[\]]+)\]", l.strip())
        if m: now = m.group(1)
        if now == table and re.match(re.escape(leaf) + r"\s*=", l.strip()): l = leaf + " = [[{ zz = 1 }]]"; put = True
        out.append(l)
        if m and now == table and not re.search(r"(?ms)^\[%s\].*?^%s\s*=" % (re.escape(table), re.escape(leaf)), whole): out.append(leaf + " = [[{ zz = 1 }]]"); put = True
    if not put:
        if not table: out.insert(0, leaf + " = [[{ zz = 1 }]]")
        else: out += ["[" + table + "]", leaf + " = [[{ zz = 1 }]]"]
    (d / "look.toml").write_text("\n".join(out) + "\n")
    r, b = verdict(rust, ["scoot-look", "validate", str(d)]), verdict(folder, ["scoot-look", "validate", str(d)])
    row("setting of look.toml", key, "" if r[0] == b[0] else "%s, Rust %s: %s <> %s" % (b[0], r[0], b[1], r[1]), leaf)

# 3. What the compositor offers its clients.
def offers():
    name = [n for n in os.listdir(top + "/run") if n.startswith("wayland-") and not n.endswith(".lock")][0]
    s = socket.socket(socket.AF_UNIX); s.connect(top + "/run/" + name); s.settimeout(5)
    s.sendall(struct.pack("<IIIIII", 1, 12 << 16 | 1, 2, 1, 12 << 16 | 0, 3)); d, found = b"", {}
    while True:
        d += s.recv(65536)
        while len(d) >= 8:
            who, w = struct.unpack("<II", d[:8]); n = w >> 16
            if len(d) < n: break
            body, d = d[8:n], d[n:]
            if who == 3: return found
            if who == 2: k = struct.unpack("<I", body[4:8])[0]; found[body[8:8 + k - 1].decode()] = struct.unpack("<I", body[-4:])[0]
for title, config in [("", ""), (" with virtual_input and client_gestures", "[virtual_input]\nenabled = true\n[gestures]\nclient_gestures = true\n")]:
    f = top + "/config.toml"; pathlib.Path(f).write_text(config)
    r, b = scoot(rust, f, offers)[0], scoot(folder, f, offers)[0]
    for n in sorted(set(r) | set(b)): row("Wayland global" + title, "%s %s" % (n, r.get(n, "")), "" if r.get(n) == b.get(n) else "Blood %s, Rust %s" % (b.get(n), r.get(n)), n)

# What an agent asks of the keyboard, with a German one beside an American one.
def answers(asks):
    def go():
        out = []
        for a in asks:
            s = socket.socket(socket.AF_UNIX); s.connect(top + "/run/s.sock"); s.settimeout(5)
            s.sendall(a.encode() + b"\n"); d = b""
            while not d.endswith(b"\n"):
                try: more = s.recv(65536)
                except TimeoutError: d += b" and then nothing"; break
                if not more: break
                d += more
            out.append(d.decode(errors="replace").strip()); s.close()
        return out
    return go
KEYS = ['{"type":"keyboard"}'] + ['{"type":"type","text":"%s"}' % c for c in ["a", "A", "@", "€", "{", "é", "ê", "ñ", "中"]] + ['{"type":"key","keys":"%s"}' % k for k in ["shift+1", "at", "z", "Caps_Lock", "ISO_Next_Group"]] + ['{"type":"keyboard"}', '{"type":"type","text":"zü"}', '{"type":"type","text":"@é"}', '{"type":"type","text":"жЁ"}', '{"type":"key","keys":"udiaeresis"}', '{"type":"key","keys":"ctrl+z"}', '{"type":"key","keys":"Cyrillic_zhe"}']
for layout in ["us", "de", "us,de", "us,ru"]:
    env.update(XKB_DEFAULT_LAYOUT=layout, XKB_DEFAULT_OPTIONS="grp:caps_toggle"); f = top + "/config.toml"; pathlib.Path(f).write_text("")
    r, b = scoot(rust, f, answers(KEYS))[0], scoot(folder, f, answers(KEYS))[0]
    for ask_, x, y in zip(KEYS, r, b): row("keyboard request", layout + " " + ask_, "" if x == y else "%s, Rust %s" % (y[:150], x[:150]))
for k in ["XKB_DEFAULT_LAYOUT", "XKB_DEFAULT_OPTIONS"]: env.pop(k)

# 4. By name only: is it in the code of src/ at all?
def sources(*where):
    for w in where:
        for p in sorted((rust_tree / "crates" / w).rglob("*.rs")):
            if not re.search("test|fuzz|fake", str(p.relative_to(rust_tree))): yield p, re.sub(r"(?ms)^#\[cfg\(test\)\]\s*mod \w+ \{.*", "", p.read_text())
def snake(s): return re.sub(r"(?<!^)(?=[A-Z])", "_", s).lower()
ipc = "\n".join(t for _, t in sources("scoot-ipc/src"))
for kind in ["Request", "Action", "EventKind", "Response"]:
    m = re.search(r"pub enum %s \{(.*?)^\}" % kind, ipc, re.S | re.M)
    for v in re.findall(r"^    ([A-Z]\w+)", m.group(1), re.M):
        row("IPC " + kind, snake(v), "" if any(n.startswith("scoot-ipc/") for n in named(snake(v)) + named(v)) else "not named in scoot-ipc", snake(v))
found = {}
for p, t in sources(""):
    for v in re.findall(r'(?:var|var_os|env)\w*\(\s*"([A-Z][A-Z0-9_]+)"', t) + re.findall(r'const \w+: &str = "([A-Z][A-Z0-9]*_[A-Z0-9_]+)"', t): found.setdefault(v, str(p.relative_to(rust_tree)))
for v, p in sorted(found.items()):
    # What only Rust's own tests, benches and helper processes set.
    if not re.search("CARGO|DEBUG|BENCH|BLESS|PREVIEW|PROBE|_CHILD|_DETACH|UPDATE_SITE", v): row("environment", v, "" if named(v) else "not named (Rust: %s)" % p, v)
found = {}
for p, t in sources(""):
    for v in re.findall(r'"((?:org|com|net)\.[A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)+)"', t): found.setdefault(v, str(p.relative_to(rust_tree)))
for v, p in sorted(found.items()): row("D-Bus and app names", v, "" if any(v in t for n, t in texts.items() if n.endswith(".blood") and "_tests" not in n) else "not named (Rust: %s)" % p, v)

print()
for k, (n, m) in tally.items(): print("%-60s %4d, %d missing or otherwise" % (k, n, m))
shutil.rmtree(top, ignore_errors=True)
sys.exit(bad > 0)
