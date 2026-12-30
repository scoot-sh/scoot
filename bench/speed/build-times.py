#!/usr/bin/env python3
"""build-times.py RUST_SOURCES BLOOD_SOURCES SAVE STEP... | show SAVE: how long it takes to build
and test all of scoot, in Rust and in Blood: on the clock, and in processor time, which other work
on the machine moves less. A step is WHAT-AFTER, each for "rust" and then "blood":

  tests     Rust only BUILDS its tests; Blood builds and runs its own
  programs  every program, released as it is shipped
  fast      the same, both set to build quickly. Rust: less optimized, in 256 parts, keeping what helps
            an edit. Blood: `blood-build --quick`, not optimized
  desk      the bar's tests alone, with all that makes an edit quick; Blood runs them too
  bar       the same, and Rust runs its own as well, far from the buses and the session of this machine
  suite     as tests, and Rust runs all of its own, as far away. The suites are not of the same size:
            it is how long one waits for "all is well"

  nothing   with nothing kept but what was downloaded
  same      again, without a change
  leaf      after an edit in a function of the bar's clock
  scoot     after an edit in the compositor's clock for frames
  shared    after an edit in the fade that the compositor shares with the bar and the wallpaper (scoot-rt, scootkit)
  apps      after an edit in the motion that only the shell apps share (scootui)

A step with -cold behind it, as "fast-leaf-cold", first takes what that side reads out of the memory, as after a
night: its sources, what it keeps, and its compiler and linker with all they need. Such a row has a name of its own.

An edit is code that cannot be left out, another one each time. "nothing" comes first. After
LIMIT seconds (185) it ends with 75: given again it goes on, and the parts are added up. A part of Rust that
takes longer than that alone, as its compositor for release does, never ends: raise LIMIT. What was
half done is done twice, which adds a little to whom it takes longer. Rust's sources and TARGET (its
folder) are changed: 3 GB, as Rust's CI does it, without the files for faster edits, which make it
6.7 GB. "desk" and "bar" have them; their first run builds all and is kept as "bar-first". build-rounds.sh runs all rows. Run it in Rust's dev shell with blood on PATH; BLOOD_CC, the linker."""
import ctypes, json, os, re, resource, shutil, statistics, subprocess, sys, tempfile, time
if len(sys.argv) < 3: sys.exit(__doc__)
def show(save):
    kept = json.load(open(save))
    for step in sorted({k.split(" ")[1] for k in kept}):
        cell = lambda who: "%8.1f s, processor %8.1f s (%d)" % (*(statistics.median(x[i] for x in kept[who + " " + step]) for i in (0, 1)), len(kept[who + " " + step])) if who + " " + step in kept else "-"
        print("%-18s rust %-42s blood %s" % (step, cell("rust"), cell("blood")))
if sys.argv[1] == "show": show(sys.argv[2]); sys.exit()
RUST, BLOOD, SAVE = map(os.path.realpath, sys.argv[1:4]); LIMIT = int(os.environ.get("LIMIT", 185))
TARGET = os.environ.get("TARGET", RUST + "/target"); STORES = BLOOD + "-times"  # Blood takes no store inside a workspace.
# Until December 2026 the workspace was blood/, and the packages lay in it.
CODE = BLOOD + ("/src" if os.path.exists(BLOOD + "/workspace.blood") else "/blood")
# What is built quickly has a folder of its own, so that neither finds what the other built.
def store(what): return STORES + ("/fast" if what == "fast" else "/whole")
# What a command that is ended leaves behind comes to us, so that its time is counted too.
ctypes.CDLL(None).prctl(36, 1, 0, 0, 0)
def rest():
    try:
        while True: os.waitpid(-1, 0)
    except ChildProcessError: pass
# The rows are those of a desk. A runner sets CI, and by that blood-build builds every program anew, whatever was edited.
os.environ.pop("CI", None)
rust_env = dict(os.environ, CARGO_TARGET_DIR=TARGET, CARGO_NET_OFFLINE="true", RUSTC_WRAPPER="", CARGO_PROFILE_DEV_DEBUG="line-tables-only", CARGO_INCREMENTAL="0")
# Blood keeps things in its store and, for the whole machine, in a cache. Both are in a folder of
# ours that is empty at first but for the packages, which were downloaded; nobody else's is touched.
CACHE = os.environ.get("BLOOD_CACHE_DIR") or os.path.join(os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "blood")
def blood_env(what):
    fresh = store(what) + "/home"; os.makedirs(fresh, exist_ok=True)
    gone = ("BLOOD_CACHE_DIR", "XDG_CACHE_HOME", "BLOOD_PROGRAMS")
    return dict({k: v for k, v in os.environ.items() if k not in gone}, HOME=fresh, BLOOD_DB=store(what) + "/store",
        BLOOD_PKG_CACHE=os.environ.get("BLOOD_PKG_CACHE") or CACHE + "/v1/pkgs", TMPDIR="/tmp")
# The edits: a number that no caller gives, in a function that is used.
EDITS = {
    ("rust", "leaf"): ("crates/scootbar/src/modules/clock/format.rs", "    pub fn at(t: i64, local: Local) -> Self {\n", "        if t == -%d { return Self::at(0, local); }\n"),
    ("rust", "shared"): ("crates/scoot-rt/src/fade.rs", "    pub fn progress(self, elapsed: Duration) -> f64 {\n", "        if elapsed == Duration::from_nanos(%d) { return 0.0; }\n"),
    ("rust", "apps"): ("crates/scootui/src/motion.rs", "    pub fn eased(&self, start: Instant, now: Instant) -> f32 {\n", "        if self.duration == Duration::from_nanos(%d) { return 0.0; }\n"),
    ("rust", "scoot"): ("crates/scoot/src/compositor/frame_grid.rs", "fn offset(index: u64) -> Duration {\n", "    if index == %d { return Duration::ZERO; }\n"),
    ("blood", "scoot"): ("scoot/pace.blood", "pub fn next_beat(now: u64) -> u64 {\n", "    if now == %d { return 0 }\n"),
    ("blood", "leaf"): ("scootbar/clock.blood", "pub fn Clock.at(now: i64, offset: i64, move letters: str, period: i64) -> Clock {\n", "    let now = if now == -%d { 0 } else { now }\n"),
    ("blood", "shared"): ("scootkit/ease.blood", "pub fn Fade.at(f: Fade, elapsed: u64) -> f64 {\n", "    if elapsed == %d { return 0.0 }\n"),
    ("blood", "apps"): ("scootui/draw/ease.blood", "pub fn Flip.level(f: Flip, now: u64, motion: scootui.draw.look.Motion) -> f32 {\n", "    if now == %d { return 0.0 }\n"),
}
def write(who, after, number):
    name, line, more = EDITS[who, after]; path = (RUST if who == "rust" else CODE) + "/" + name
    was = open(path).read(); text = re.sub(re.escape(line) + re.escape(more).replace("%d", r"\d+"), lambda _: line, was)
    if text.count(line) != 1: sys.exit("nowhere to edit in " + path)
    if number: text = text.replace(line, line + more % number)
    if text != was: open(path, "w").write(text)
def change(who, what, after):
    """An edit more. Blood's stores take turns with one set of sources: each finds again what it was
    built from, or it would pay for the edits that another one was timed with."""
    number = 3_000_000_000 + int(time.time() * 10) % 1_000_000_000 if (who, after) in EDITS else 0
    if who == "rust":
        if number: write(who, after, number)
        return
    path = store(what) + ("/desk" if what in ("desk", "bar") else "") + "/edits.json"
    made = json.load(open(path)) if os.path.exists(path) else {}
    if number: made[after] = number
    for w, a in EDITS:
        if w == who: write(w, a, made.get(a, 0))
    os.makedirs(os.path.dirname(path), exist_ok=True); json.dump(made, open(path, "w"))
RUST_PROGRAMS = ["scoot", "scootbar", "scootbg", "scootlaunch", "scootnotify", "scootlock", "scootgreet", "scoot-look", "scoot-globalshortcuts-portal"]
def commands(who, what):
    if what in ("desk", "bar", "suite") and (who, what) != ("blood", "suite"):
        if who == "rust":
            run = tempfile.mkdtemp(prefix="blood-times-"); far = {k: v for k, v in rust_env.items() if k not in ("WAYLAND_DISPLAY", "SCOOT_SOCKET", "DISPLAY")}
            if what != "suite": far.update(CARGO_INCREMENTAL="1", CARGO_TARGET_DIR=TARGET + "-desk")
            far.update({k: run for k in ("XDG_CONFIG_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME")}, XDG_RUNTIME_DIR=run, DBUS_SESSION_BUS_ADDRESS="unix:path=" + run + "/no", DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + run + "/no")
            return [(["cargo", "nextest", "run", *(["--workspace"] if what == "suite" else ["-p", "scootbar"]), "--no-fail-fast"] + (["--no-run"] if what == "desk" else []), RUST, far)]
        return [(["blood", "test", "scootbar", "--timeout", "60"], CODE, dict(blood_env(what), BLOOD_DB=store(what) + "/desk"))]
    if who == "rust":
        if what == "tests": return [(["cargo", "nextest", "run", "--workspace", "--no-run"], RUST, rust_env)]
        profile, env = ["--release"], rust_env
        if what == "fast":
            profile, env = ["--profile", "fast-release"], dict(rust_env, CARGO_INCREMENTAL="1")
            for word in ('inherits="release"', "opt-level=2", "codegen-units=256", "lto=false", "incremental=true"): profile += ["--config", "profile.fast-release." + word]
        return [(["cargo", "build"] + profile + [x for p in RUST_PROGRAMS for x in ("-p", p)], RUST, env)]
    if what in ("tests", "suite"): return [([BLOOD + "/scripts/blood-test", "--timeout", "60"], BLOOD, blood_env(what))]
    return [([BLOOD + "/scripts/blood-build"] + (["--quick"] if what == "fast" else []), BLOOD, blood_env(what))]
def cold(who, what):
    """The kernel forgets the files of one side. What is not written yet is written first, or it would stay."""
    names = ("blood",) if who == "blood" else ("rustc", "cargo", "cc", "ld", "clang", "mold")
    tools = {"/".join(os.path.realpath(p).split("/")[:4]) for p in map(shutil.which, names) if p and os.path.realpath(p).startswith("/nix/store/")}
    if not tools: sys.exit("cold: only a compiler in Nix's store can be told apart from the rest of the machine")
    needs = subprocess.run(["nix-store", "-qR", *sorted(tools)], capture_output=True, text=True, check=True).stdout.split()
    for top in [store(what), CODE] if who == "blood" else [TARGET, RUST + "/crates"]: needs.append(top)
    for top in needs:
        for at, _, names in os.walk(top) if os.path.isdir(top) else [(os.path.dirname(top), [], [os.path.basename(top)])]:
            for name in names:
                try: f = os.open(os.path.join(at, name), os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
                except OSError: continue
                try:
                    if not at.startswith("/nix/store/"): os.fsync(f)
                    os.posix_fadvise(f, 0, 0, os.POSIX_FADV_DONTNEED)
                except OSError: pass
                finally: os.close(f)
def used(): u = resource.getrusage(resource.RUSAGE_CHILDREN); return u.ru_utime + u.ru_stime
def step(who, what, after, first=None):
    if first not in (None, "cold"): sys.exit("a step is WHAT-AFTER or WHAT-AFTER-cold")
    whole = (TARGET + "-desk" if who == "rust" else store(what) + "/desk") + "/.whole"
    # The first builds all, whatever was edited.
    if what in ("desk", "bar") and not os.path.exists(whole): change(who, what, after); after = "first"
    name = "%s %s-%s" % (who, what, after) + ("-cold" if first else ""); half = SAVE + ".half"; began = time.time()
    wall, cpu, parts, left = 0, 0, 0, None
    if os.path.exists(half):
        was_name, wall, cpu, parts, left = json.load(open(half)); os.remove(half)
        if was_name != name: sys.exit("%s was only half done: go on with that, or delete %s" % (was_name, half))
    elif after == "nothing": shutil.rmtree(TARGET if who == "rust" else store(what), ignore_errors=True)
    if after != "first" and left is None: change(who, what, after)
    if first and left is None: cold(who, what)
    todo = commands(who, what)
    if left is not None: todo = [c for c in todo if c[0] in left]
    while todo:
        some, todo = todo[:1], todo[1:]; at, was = time.time(), used(); running, ended = [], []
        for argv, where, env in some:
            log = tempfile.TemporaryFile("w+"); running.append((subprocess.Popen(["timeout", str(max(1, int(LIMIT + began - at))), *argv], cwd=where, env=env, stdout=log, stderr=log), log, argv))
        for p, log, argv in running:
            if p.wait() == 124: ended.append(argv)
            # Tests that need more than this machine has are told of; their time counts.
            elif p.returncode == 100 and "nextest" in argv: log.seek(0); print("\n".join(l for l in log.read().split("\n") if "Summary" in l or re.match(r"\s+(FAIL|TIMEOUT|SIG)", l)))
            elif p.returncode: log.seek(0); sys.exit("%s: exit %d\n%s" % (name, p.returncode, log.read()[-1500:]))
        if ended: rest()
        wall += time.time() - at; cpu += used() - was
        if ended:
            json.dump([name, wall, cpu, parts + 1, ended + [c[0] for c in todo]], open(half, "w"))
            print("%s: not done after %.0f s; give the same command again" % (name, wall)); sys.exit(75)
    disk = int(subprocess.run(["du", "-sm", TARGET if who == "rust" else store(what)], capture_output=True, text=True).stdout.split()[0]) if after == "nothing" else 0
    if after == "first": open(whole, "w").close()
    kept = json.load(open(SAVE)) if os.path.exists(SAVE) else {}
    kept.setdefault(name, []).append([wall, cpu, parts, disk]); json.dump(kept, open(SAVE, "w"))
    print("%s: %.1f s, processor %.1f s%s%s" % (name, wall, cpu, ", in %d parts" % (parts + 1) if parts else "", ", %d MB on disk" % disk if disk else ""), flush=True)
for name in sys.argv[4:]:
    for who in os.environ.get("WHO", "rust blood").split(): step(who, *name.split("-"))
