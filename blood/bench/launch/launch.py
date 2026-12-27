#!/usr/bin/env python3
"""launch.py RUST BLOOD [ROUNDS|fold] [SEED]: gives both launchers the same desktop
files, histories, texts, arguments and configs, whole and damaged at random, and
compares what they print, on both streams, and how they exit. Rust against
itself is the control. All in a folder of its own, and nothing is started:
--run-id is only asked for what is not there."""
import os, random, re, shutil, subprocess, sys, tempfile, time

rust, blood = sys.argv[1:3]
rounds = int(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3] != "fold" else 200
R = random.Random(int(sys.argv[4]) if len(sys.argv) > 4 else 1)
top = tempfile.mkdtemp(prefix="blood-launch-cmp-")
B = chr(92)

WORDS = ["Fire", "fox", "Image", "Viewer", "Straße", "ſet", "Éditeur", "İstanbul", "ΑΒΓ", "ΟΔΟΣ", "Web-Browser", "a", "GIMP", "K", "Vim", "x_y", "Foo.Bar", "日本", "don't", "C++", "(beta)", chr(0x200b), chr(1), chr(0x7f), chr(0x85), "Ǆ", "ẞ"]
def text(n=4): return R.choice([" ", " ", "", "-"]).join(R.choice(WORDS) for _ in range(R.randint(0, n)))
EXEC = ["true", "/usr/bin/foo", "foo", "%f", "%U", "%i", "%c", "%k", "%%", "%x", "%", '"a b"', '"a' + B * 4 + '"b"', '"' + B * 2 + '$x"', '"%%"', '"%f"', "'a b'", "'", '"', "a=b", "--x=y", B * 2 + " ", B + "s", B + "q", B, "é", '"' + B + 'é"', "$HOME", ";", "%é", "a%ib", B + "t", '""', B * 4]
def exe(): return R.choice([" ", " ", "", "  "]).join(R.choice(EXEC if R.random() < .5 else EXEC[:11]) for _ in range(R.randint(0, 5)))
def items(): return R.choice([";", ";", B + ";", B * 2 + ";", ";;"]).join(R.choice(["a", "scoot", "GNOME", "new", "win dow", "b" + B + "sc", B + "q", "é"]) for _ in range(R.randint(0, 4))) + R.choice([";", "", ";;"])
LOC = ["", "[de]", "[de_DE]", "[de@euro]", "[de_DE@euro]", "[fr]", "[]", "[de", "[d=e]", "[d[e]"]
KEYS = ["Name", "GenericName", "Comment", "Keywords", "Icon", "Path", "StartupWMClass", "TryExec", "Terminal", "DBusActivatable", "NoDisplay", "Hidden", "OnlyShowIn", "NotShowIn", "Actions", "Bad_Key", "Type", ""]
def value(k):
    if k in ("Keywords", "OnlyShowIn", "NotShowIn", "Actions"): return items()
    if k == "TryExec": return R.choice(["sh", "nope", "/bin/sh", "/nope", "", " ", "sh -c", "/bin"])
    if k in ("Terminal", "DBusActivatable", "NoDisplay", "Hidden"): return R.choice(["true", "false", "True"])
    return text()
def group(name, main):
    out = ["[%s]" % name]
    if main and R.random() < .95: out.append("Type=Application")
    if R.random() < .95: out.append("Name=" + (text() or "App"))
    if R.random() < .9: out.append("Exec=" + (exe() if R.random() < .6 else "foo %U"))
    for _ in range(R.randint(0, 8)):
        k = R.choice(KEYS)
        out.append(k + R.choice(LOC if R.random() < .4 else [""]) + R.choice(["=", " = ", "=\t"]) + value(k))
    return out
def desktop():
    out = [] if R.random() < .9 else [R.choice(["# note", "", "stray=1", "nothing"])]
    out += group("Desktop Entry", True)
    for _ in range(R.randint(0, 3)): out += group("Desktop Action " + R.choice(["a", "new", "win dow", "GNOME"]), False)
    if R.random() < .05: out += group("Desktop Entry", True)
    if R.random() < .02: out += ["[g%d]" % i for i in range(R.randint(28, 34))]
    if R.random() < .03: out.append("Comment=" + "é" * R.choice([500, 511, 512, 513, 2043, 2044, 2100]))
    b = bytearray(R.choice(["\n", "\n", "\r\n"]).join(out).encode() + R.choice([b"\n", b"", b"\r"]))
    if R.random() < .15:
        for _ in range(R.randint(1, 4)): b[R.randrange(len(b))] = R.choice(b"\n[]=;%# \r\t" + bytes([92, 34, 0, 255]) if R.random() < .7 else bytes(range(256)))
    return bytes(b)
def files(root):
    names = ["a", "b", "foo", "org.x.Y", "é", "A", ".hid"] + ["n%d" % i for i in range(10)]
    for d in ("home", "one", "two"):
        base = os.path.join(root, d, "applications")
        if R.random() < .1: continue
        os.makedirs(base)
        folders = [base]
        for s in ("kde", "foo", "x-y"):
            if R.random() < .4: folders.append(os.path.join(R.choice(folders), s)); os.makedirs(folders[-1], exist_ok=True)
        for _ in range(R.randint(0, 12)):
            p = os.path.join(R.choice(folders), R.choice(names) + R.choice([".desktop"] * 9 + [".txt", ""]))
            if os.path.lexists(p): continue
            r = R.random()
            if r < .06: os.symlink(R.choice([base, "/nope", "..", ".", p]), p)
            elif r < .08: os.mkfifo(p)
            elif r < .10: open(p, "wb").write(b"[Desktop Entry]\n" + b"#" * R.choice([4000, 65519, 65520, 65521]))
            else: open(p, "wb").write(desktop())
        if R.random() < .1: os.chmod(R.choice(folders), 0)
def history(root):
    if R.random() < .3: return
    os.makedirs(root + "/state/scootlaunch"); now = int(time.time()); out = []
    for _ in range(R.randint(0, 30)):
        out.append("%s\t%s\t%s" % (R.choice(["a.desktop", "b.desktop", "foo.desktop", "n%d.desktop" % R.randint(0, 9), "", "x\ty"]), R.choice(["1", "3", "+7", "40", "18446744073709551615", "18446744073709551616", "-1", "", "1_0"]), R.choice([now - 86400 * R.randint(0, 120) - 500, now + 999, 0, "x"])))
    open(root + "/state/scootlaunch/history", "wb").write("\n".join(out).encode() + R.choice([b"\n", b"", b"\xff\t1\t1"]))
CONFIG = ['font = "/x.ttf"', "font = 3", 'font = ""', 'font = "a' + B + 'u0001"', "width_em = 40", "width_em = 9", "width_em = 10", "width_em = 200", "width_em = 201", "width_em = -1", "width_em = 4.0", "rows = 0", "rows = 64", "rows = 65", "rows = 99999999999", "shade = 1", "[effects]", '[effects]\nshadow = "none"', "[effects]\nblur = 1", "effects = 1", "= 1", "rows = 1\nrows = 2", "# x", ""]
FLAGS = "--list --query --run-id --action --all --lenient --json --font --config --check --dmenu --run --windows --switcher --looks --looks-msg --prompt --prompt-only --password --no-run-if-empty --only-match --index --placeholder --layer --background-color --text-color --match-color --list-executables-in-path --help -h --version -V --bogus - x -x".split()
def odd():
    out = []
    for _ in range(R.randint(1, 4)):
        out.append(R.choice(FLAGS[:-8] if R.random() < .8 else FLAGS) + R.choice([""] * 6 + ["=", "=top", "=a=b", "=112233ff", "=11223344"]))
        if R.random() < .4: out.append(R.choice(["top", "overlay", "112233ff", "1122FF", "x", "--json", ""]))
    return out
def refused(a):
    """Whether the arguments only get an answer: no window, nothing started."""
    if set(a) & {"--help", "-h", "--version", "-V"}: return True
    r = subprocess.run([rust] + a, env={"HOME": "/nope", "PATH": "", "XDG_DATA_DIRS": "/nope"}, stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
    return r.returncode == 2
def run(prog, args, env):
    e = dict(env); e["XDG_CACHE_HOME"] = tempfile.mkdtemp(dir=top)
    r = subprocess.run([prog] + args, env=e, stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
    shutil.rmtree(e["XDG_CACHE_HOME"])
    return r.returncode, r.stdout, r.stderr
def commands():
    q = lambda: R.choice(["", "a", "f", "ff", "web", "é", "ss", "SS", "k", "i", " ", "fire fox", "iv", "new", "zzzz", "日", "ος", "n", "-", "app", "a" * 60, text(2)])
    there = ["a", "a.desktop", "b", "foo", "kde-a", "org.x.Y", "é", "n1", "n2.desktop"]
    never = ["", "x\ny", "none", "zz" + "\"'" + B, "q" * 1025, "q" * 200, "é" * 200]
    return [["--list"], ["--list", "--all", "--json"], ["--list", "--all", "--lenient"]] + [["--query", q()] + R.choice([[], ["--all"], ["--json", "--all"]]) for _ in range(6)] + [["--run-id", R.choice(there + never), "--action", R.choice(["never", "", "b\x07"])], ["--run-id", R.choice(never)]]
def folding():
    """Every letter that has another case, looked for by itself and by its others."""
    root = top + "/fold"; base = root + "/own/applications"; os.makedirs(base)
    chars = [c for c in map(chr, range(0x80, 0x110000)) if not 0xd800 <= ord(c) < 0xe000 and (c.lower() != c or c.upper() != c or c.casefold() != c)]
    for c in chars: open("%s/%x.desktop" % (base, ord(c)), "w").write("[Desktop Entry]\nType=Application\nName=x%s\nExec=y\n" % c)
    env = {"PATH": "", "HOME": root, "XDG_DATA_HOME": root + "/own", "XDG_DATA_DIRS": "/none", "XDG_STATE_HOME": root}
    asked = sorted({q for c in chars for q in (c, c.lower(), c.upper())}); bad = []
    for q in asked:
        # The Rust one may keep its index: the files stay as they are.
        r = [subprocess.run([p, "--query", q], env=dict(env, XDG_CACHE_HOME=root + "/cache"), capture_output=True).stdout for p in (rust, blood)]
        if r[0] != r[1]: bad.append(q)
    print("%d letters, %d queries: %d differ %s" % (len(chars), len(asked), len(bad), ["%x" % ord(q[0]) for q in bad[:20]]))
    return bool(bad)
def main():
    bad = {"control": 0, "blood": 0}; runs = 0; kinds = {}; ends = set()
    for n in range(rounds):
        if shutil.disk_usage(top).free < 1500 << 20: sys.exit("under 1500 MB free: stopped")
        root = "%s/%d" % (top, n); os.makedirs(root); files(root); history(root)
        env = {"PATH": os.environ["PATH"], "HOME": root, "XDG_DATA_HOME": root + "/home", "XDG_DATA_DIRS": R.choice(["%s/one:%s/two/", "%s/two:relative::%s/one:%s/two//"]).replace("%s", root), "XDG_STATE_HOME": root + "/state", "XDG_CURRENT_DESKTOP": R.choice(["scoot", "scoot:GNOME", "GNOME:scoot", "", "KDE"])}
        env[R.choice(["LANG", "LC_ALL", "LC_MESSAGES"])] = R.choice(["C", "C.UTF-8", "de_DE.UTF-8@euro", "de_DE", "de@euro", "de", "", "_DE", "de_", "fr_FR.UTF-8", "@x"])
        if R.random() < .1: del env["XDG_DATA_HOME"]
        cases = commands() + [a for a in (odd() for _ in range(10)) if refused(a)]
        with open(root + "/c.toml", "w") as f: f.write("\n".join(R.sample(CONFIG, R.randint(0, 2))))
        cases += [["--check", "--config", R.choice([root + "/c.toml"] * 8 + ["/nope", "/"])]]
        for args in cases:
            a, b, c = run(rust, args, env), run(rust, args, env), run(blood, args, env)
            runs += 1; ends.add(a[0])
            # What is said of a bad config is each parser's own.
            cut = lambda r: (r[0], r[1], r[2].split(b"config refused")[0]) if args[0] == "--check" else (r[0], re.sub(rb"^scootlaunch \d+\.\d+\.\d+(\n?)\Z", rb"scootlaunch VERSION\1", r[1]), r[2])
            bad["control"] += a != b
            if cut(a) != cut(c):
                bad["blood"] += 1; kinds[args[0]] = kinds.get(args[0], 0) + 1
                if bad["blood"] <= int(os.environ.get("SHOW", 3)):
                    print("differs:", n, args, env.get("LANG"), a[0], c[0])
                    for x, y in ((a[1], c[1]), (a[2], c[2])):
                        X, Y = x.splitlines(), y.splitlines()
                        for l, m in zip(X + [b"-"] * 9, Y + [b"-"] * 9):
                            if l != m: print("  rust ", l[:400], "\n  blood", m[:400]); break
        subprocess.run(["chmod", "-R", "u+rwx", root]); shutil.rmtree(root)
    print("%d runs: rust differs from rust %d times, blood from rust %d %s" % (runs, bad["control"], bad["blood"], kinds))
    if len(ends) < 2: print("all of them end alike: proves nothing"); return 1 if bad["blood"] else 75
    return bad["blood"] > 0
try: code = folding() if sys.argv[3:4] == ["fold"] else main()
finally: subprocess.run(["chmod", "-R", "u+rwx", top]); shutil.rmtree(top, ignore_errors=True)
sys.exit(code)
