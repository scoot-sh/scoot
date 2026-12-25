#!/usr/bin/env python3
"""build-times.py RUST_SOURCES BLOOD_SOURCES SAVE STEP... | show SAVE: how long it takes to build
and test all of scoot, in Rust and in Blood: on the clock, and in processor time, which other work
on the machine moves less. A step is WHAT-AFTER, each for "rust" and then "blood":

  tests     Rust only BUILDS its tests; Blood builds and runs its own. The two suites are not of
            the same size, so a run of both would not be the same work
  programs  every program, released as it is shipped

  nothing   with nothing kept but what was downloaded
  same      again, without a change
  leaf      after an edit in a function of the bar's clock
  shared    after an edit in the easing curves that programs share (scootui, scootkit)

An edit is code that cannot be left out, another one each time. "nothing" comes first. After
LIMIT seconds (185) it ends with 75: given again it goes on, and the parts are added up. What was
half done is done twice, which adds a little to whom it takes longer. Rust's sources and TARGET (its
folder) are changed: 3 GB, for "nothing" is built as Rust's CI does it, without the files for faster
edits, which make it 6.7 GB; the edits have them, from the first of each on, which is not counted. Run it in Rust's dev shell with blood on PATH; BLOOD_CC, the linker."""
import ctypes, json, os, re, resource, shutil, statistics, subprocess, sys, tempfile, time
if len(sys.argv) < 3: sys.exit(__doc__)
def show(save):
    kept = json.load(open(save))
    for step in sorted({k.split(" ")[1] for k in kept}):
        cell = lambda who: "%8.1f s, processor %8.1f s (%d)" % (*(statistics.median(x[i] for x in kept[who + " " + step]) for i in (0, 1)), len(kept[who + " " + step])) if who + " " + step in kept else "-"
        print("%-18s rust %-42s blood %s" % (step, cell("rust"), cell("blood")))
if sys.argv[1] == "show": show(sys.argv[2]); sys.exit()
RUST, BLOOD, SAVE = map(os.path.realpath, sys.argv[1:4]); LIMIT = int(os.environ.get("LIMIT", 185))
TARGET = os.environ.get("TARGET", RUST + "/target"); STORE = BLOOD + "/blood/.blood-times"
# What a command that is ended leaves behind comes to us, so that its time is counted too.
ctypes.CDLL(None).prctl(36, 1, 0, 0, 0)
def rest():
    try:
        while True: os.waitpid(-1, 0)
    except ChildProcessError: pass
rust_env = dict(os.environ, CARGO_TARGET_DIR=TARGET, CARGO_NET_OFFLINE="true", RUSTC_WRAPPER="", CARGO_PROFILE_DEV_DEBUG="line-tables-only")
fresh = STORE + "/home"
def blood_env():
    os.makedirs(fresh + "/.cache/blood", exist_ok=True)
    if not os.path.exists(fresh + "/.cache/blood/pkgs"): shutil.copytree(os.path.expanduser("~/.cache/blood/pkgs"), fresh + "/.cache/blood/pkgs")
    return dict(os.environ, HOME=fresh, BLOOD_DB=STORE + "/store", TMPDIR="/tmp")
# The edits: a number that no caller gives, in a function that is used.
EDITS = {
    ("rust", "leaf"): ("crates/scootbar/src/modules/clock/format.rs", "    pub fn at(t: i64, local: Local) -> Self {\n", "        if t == -%d { return Self::at(0, local); }\n"),
    ("rust", "shared"): ("crates/scootui/src/motion.rs", "    pub fn new(curve: Curve, duration_ms: u32, bounce: f32) -> Self {\n", "        if duration_ms == %d { return Self::NONE; }\n"),
    ("blood", "leaf"): ("blood/scootbar/clock.blood", "pub fn Clock.at(now: i64, offset: i64, move letters: str, period: i64) -> Clock {\n", "    let now = if now == -%d { 0 } else { now }\n"),
    ("blood", "shared"): ("blood/scootkit/ease.blood", "pub fn Fade.new(ms: u32, curve: Curve) -> Option<Fade> {\n", "    if ms == %d { return .None }\n"),
}
def change(who, after):
    name, line, more = EDITS[who, after]; path = (RUST if who == "rust" else BLOOD) + "/" + name
    text = open(path).read(); text = re.sub(re.escape(line) + re.escape(more).replace("%d", r"\d+"), lambda _: line, text)
    if text.count(line) != 1: sys.exit("nowhere to edit in " + path)
    open(path, "w").write(text.replace(line, line + more % (3_000_000_000 + int(time.time() * 10) % 1_000_000_000)))
def programs():
    """What the package builds, from nix/blood-apps.nix."""
    text = open(BLOOD + "/nix/blood-apps.nix").read(); out = []
    for part in re.split(r"\n    (?=[a-z]+ = \{)", text.split("binaryOf")[0])[1:]:
        entry = re.search(r'entry = "([^"]+)"', part)
        if entry: opt = re.search(r'\bopt = "(\w)"', part); out.append((entry[1], opt[1] if opt else "3"))
    return out
RUST_PROGRAMS = ["scoot", "scootbar", "scootbg", "scootlaunch", "scootnotify", "scootlock", "scootgreet", "scoot-look", "scoot-globalshortcuts-portal"]
def commands(who, what):
    if who == "rust":
        if what == "tests": return [(["cargo", "nextest", "run", "--workspace", "--no-run"], RUST, rust_env)]
        return [(["cargo", "build", "--release"] + [x for p in RUST_PROGRAMS for x in ("-p", p)], RUST, rust_env)]
    if what == "tests": return [([BLOOD + "/scripts/blood-test", "--timeout", "60"], BLOOD, blood_env())]
    return [(["blood", "build", entry, "--release", "--opt", opt, "-o", STORE + "/built-" + entry], BLOOD + "/blood", blood_env()) for entry, opt in programs()]
def used(): u = resource.getrusage(resource.RUSAGE_CHILDREN); return u.ru_utime + u.ru_stime
def step(who, what, after):
    name = "%s %s-%s" % (who, what, after); half = SAVE + ".half"; began = time.time()
    wall, cpu, parts, left = 0, 0, 0, None
    if os.path.exists(half):
        was_name, wall, cpu, parts, left = json.load(open(half)); os.remove(half)
        if was_name != name: sys.exit("%s was only half done: go on with that, or delete %s" % (was_name, half))
    elif after == "nothing": shutil.rmtree(TARGET if who == "rust" else STORE, ignore_errors=True)
    elif after != "same": change(who, after)
    todo = commands(who, what)
    if who == "rust":
        rust_env["CARGO_INCREMENTAL"] = "0" if after == "nothing" or what == "programs" else "1"
        warm = TARGET + "/warm-" + name.split(" ")[1]
        if after in ("leaf", "shared") and what == "tests" and left is None and not os.path.exists(warm):
            if subprocess.run(["timeout", str(LIMIT), *commands(who, what)[0][0]], cwd=RUST, env=rust_env, capture_output=True).returncode == 0: open(warm, "w").close()
            print("%s: the first edit is not counted; give the same command again" % name); sys.exit(75)
    if left is not None: todo = [c for c in todo if c[0] in left]
    # Blood's programs do not wait for one another: three side by side, as the package builds them.
    while todo:
        some, todo = todo[:3], todo[3:]; at, was = time.time(), used(); running, ended = [], []
        for argv, where, env in some:
            log = tempfile.TemporaryFile("w+"); running.append((subprocess.Popen(["timeout", str(max(1, int(LIMIT + began - at))), *argv], cwd=where, env=env, stdout=log, stderr=log), log, argv))
        for p, log, argv in running:
            if p.wait() == 124: ended.append(argv)
            elif p.returncode: log.seek(0); sys.exit("%s: exit %d\n%s" % (name, p.returncode, log.read()[-1500:]))
        if ended: rest()
        wall += time.time() - at; cpu += used() - was
        if ended:
            json.dump([name, wall, cpu, parts + 1, ended + [c[0] for c in todo]], open(half, "w"))
            print("%s: not done after %.0f s; give the same command again" % (name, wall)); sys.exit(75)
    disk = int(subprocess.run(["du", "-sm", TARGET if who == "rust" else STORE], capture_output=True, text=True).stdout.split()[0]) if after == "nothing" else 0
    kept = json.load(open(SAVE)) if os.path.exists(SAVE) else {}
    kept.setdefault(name, []).append([wall, cpu, parts, disk]); json.dump(kept, open(SAVE, "w"))
    print("%s: %.1f s, processor %.1f s%s%s" % (name, wall, cpu, ", in %d parts" % (parts + 1) if parts else "", ", %d MB on disk" % disk if disk else ""), flush=True)
for name in sys.argv[4:]:
    for who in os.environ.get("WHO", "rust blood").split(): step(who, *name.split("-"))
