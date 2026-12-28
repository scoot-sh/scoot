#!/usr/bin/env python3
"""shipped-test.py [FOLDER]: shipped.py (FOLDER's) refuses programs that are not the shipped ones, and a locker that
could reach a PAM other than the stand-in. The lockers, their checkers and the "real" libpam here
are small C programs made for it: none asks anybody anything. Needs a C compiler (CC)."""
import glob, os, shutil, subprocess, sys, tempfile, time
HERE = os.path.dirname(os.path.realpath(__file__)); IT = os.path.abspath((sys.argv + [HERE])[1]); CC = os.environ.get("CC") or shutil.which("cc") or shutil.which("clang")
if not CC: print("needs a C compiler: not run", file=sys.stderr); sys.exit(9)
T = os.path.realpath(tempfile.mkdtemp(prefix="blood-shipped-")); os.environ["XDG_RUNTIME_DIR"] = T; bad = 0; kids = []
ENV = {k: v for k, v in os.environ.items() if k not in ("SHIPPED", "STAND_IN", "SAVE", "LD_LIBRARY_PATH")}

PROGRAM = r"""
int pam_start(void), fork(void), execve(const char *, char *const *, char *const *);
unsigned sleep(unsigned);
void *dlopen(const char *, int), _exit(int);
extern char **environ;
const char name[] = NAME;
int main(int n, char **a) {
#ifdef PAM
    if (n > 9) pam_start();
#endif
#ifdef MORE
    if (!dlopen(MORE, 2)) return 3;
#endif
#ifdef CHECKER
    char *with[] = {CHECKER, 0}, *none[] = {0};
    if (!fork()) { execve(CHECKER, with, CLEAN ? none : environ); _exit(4); }
#endif
    sleep(60);
    return 0;
}
"""
def cc(out, source, *more):
    os.makedirs(os.path.dirname(out), exist_ok=True)
    more += ('-DNAME="%s"' % out,)  # No two of them are the same bytes.
    r = subprocess.run([CC, "-x", "c", "-", "-x", "none", "-o", out, "-w", *more], input=source, text=True, capture_output=True)
    if r.returncode: sys.exit(r.stderr[:2000])
    return out
def runpath(folder, kind="new"): return ["-Wl,--%s-dtags" % ("enable-new" if kind == "new" else "disable-new"), "-Wl,-rpath," + folder]
REAL = T + "/real"; cc(REAL + "/libpam.so.0", "int pam_start(void) { return 0; }", "-shared", "-fPIC", "-Wl,-soname,libpam.so.0"); LIB = REAL + "/libpam.so.0"
MODULE = cc(T + "/module/pam_unix.so", "int module;", "-shared", "-fPIC", "-Wl,-soname,pam_unix.so")
subprocess.run(["bash", HERE + "/lock/no-pam.sh", T + "/ours"], env={**ENV, "CC": CC}, check=True); OURS = T + "/ours/libpam.so.0"

def pair(name, how="new", checker=("-DPAM", LIB), clean=0, more=()):
    """A locker and its checker, as Blood has them."""
    c = cc("%s/%s/scootlock-check" % (T, name), PROGRAM, *checker, *runpath(REAL, how))
    return cc("%s/%s/scootlock" % (T, name), PROGRAM, '-DCHECKER="%s"' % c, "-DCLEAN=%d" % clean, *more)
def one(name, how="new", more=()): return cc("%s/%s/scootlock" % (T, name), PROGRAM, "-DPAM", LIB, *more, *runpath(REAL, how))
def pairs(locker):
    c = os.path.dirname(locker) + "/scootlock-check"
    return listed("of-" + os.path.basename(os.path.dirname(locker)), *([("blood", locker), ("blood", c)] if os.path.exists(c) else [("rust", locker)]))
def listed(name, *of):
    """The list that shipped.py would write; the programs here are in no package of Nix."""
    with open(T + "/" + name, "w") as f:
        for whose, p in of: f.write("%s %s %s %d %s\n" % (subprocess.run(["sha256sum", p], capture_output=True, text=True).stdout.split()[0], whose, os.path.basename(p), os.path.getsize(p), p))
    return T + "/" + name
def said(want, what, r, why=""):
    global bad
    good = r.returncode == want and why in r.stderr
    print("%s %s%s" % ("ok  " if good else "BAD ", what, "" if good else ": %d, %s" % (r.returncode, r.stderr[-300:]))); bad |= not good
def ask(want, what, list, stand_in, *lockers, why=""): said(want, what, subprocess.run(["bash", IT + "/pretended.sh", "--shipped", list, stand_in, *lockers], capture_output=True, text=True, env=ENV), why)
def py(want, what, code, why="", **env): said(want, what, subprocess.run([sys.executable, "-c", "import sys; sys.path.insert(0, %r); import shipped; " % IT + code], capture_output=True, text=True, env={**ENV, **env}), why)
def runs(want, what, locker, why="", with_ours=True, list=None, named=None):
    p = subprocess.Popen([locker], env={"LD_LIBRARY_PATH": T + "/ours"} if with_ours else {}); kids.append(p)
    # Until all it starts is there, and has loaded what it will.
    time.sleep(.3); py(want, what, "shipped.mapped(%d, %r, %r)" % (p.pid, OURS, named or locker), why, SHIPPED=list or pairs(locker))
    for c in open("/proc/%d/task/%d/children" % (p.pid, p.pid)).read().split(): os.kill(int(c), 9)
    p.kill(); p.wait(); kids.remove(p)

try:
    blood, rust = pair("blood"), one("rust"); check = os.path.dirname(blood) + "/scootlock-check"; ALL = listed("all", ("blood", blood), ("blood", check), ("rust", rust))
    ask(0, "taken: both shipped lockers with the stand-in", ALL, OURS, blood, rust)
    ask(9, "refused: no locker", ALL, OURS)
    ask(9, "refused: a locker of other bytes", listed("l1", ("blood", check), ("rust", rust)), OURS, blood, rust, why="not the shipped locker")
    ask(9, "refused: a checker of other bytes", listed("l2", ("blood", blood), ("rust", rust)), OURS, blood, rust, why="not the shipped checker")
    ask(9, "refused: Rust's of other bytes, after a good one", listed("l3", ("blood", blood), ("blood", check)), OURS, blood, rust, why="not the shipped locker")
    alone = T + "/alone/scootlock"; os.makedirs(T + "/alone"); shutil.copy(blood, alone); ask(9, "refused: no checker beside it", ALL, OURS, alone, why="not the shipped checker")
    ask(9, "refused: a checker given as the locker", ALL, OURS, check, why="not the shipped locker")
    ask(9, "refused: a real libpam for the stand-in", ALL, LIB, blood, why="not the stand-in")
    ask(9, "refused: no stand-in", ALL, T + "/none/libpam.so.0", blood, why="not the stand-in")
    os.makedirs(T + "/full"); shutil.copy(OURS, T + "/full"); shutil.copy(MODULE, T + "/full"); ask(9, "refused: a module beside the stand-in", ALL, T + "/full/libpam.so.0", blood, why="more in it")
    # RPATH goes before LD_LIBRARY_PATH.
    old = pair("rpath", "old"); ask(9, "refused: a checker that finds the real one first", listed("l4", ("blood", old), ("blood", T + "/rpath/scootlock-check")), OURS, old, why="would load")
    old = one("rpath-one", "old"); ask(9, "refused: a locker that finds the real one first", listed("l5", ("rust", old)), OURS, old, why="would load")
    two = one("two", more=["-Wl,--no-as-needed", MODULE, "-Wl,-rpath," + T + "/module"]); ask(9, "refused: a locker that loads a module too", listed("l6", ("rust", two)), OURS, two, why="would load")
    none = pair("none", checker=()); ask(9, "refused: a checker that asks no libpam", listed("l7", ("blood", none), ("blood", T + "/none/scootlock-check")), OURS, none, why="no libpam")
    # Asked the way of ldd, a program without glibc's loader would simply run; these note that they did.
    static = T + "/static/scootlock"; cc(static, "extern int main(void); int main(void) { return 0; }", "-DPAM"); raw = bytearray(open(static, "rb").read())
    at = raw.index(b"/ld-linux-"); raw[at:at + 10] = b"/xx-linux-"; open(static, "wb").write(raw); ask(9, "refused: a locker with another loader", listed("l8", ("rust", static)), OURS, static, why="another loader")
    head = open(rust, "rb").read(); first, count = int.from_bytes(head[32:40], "little"), int.from_bytes(head[56:58], "little"); raw = bytearray(head)
    for i in range(count):
        if raw[first + 56 * i] == 3: raw[first + 56 * i] = 0
    open(static, "wb").write(raw); ask(9, "refused: a locker with no loader", listed("l9", ("rust", static)), OURS, static, why="no loader")
    whole = cc(T + "/whole/libpam.so.0", "int pam_start(void) { return 0; }", "-shared", "-fPIC"); named = one("named", more=["-Wl,--no-as-needed", whole]); ask(9, "refused: a locker that needs a libpam by its whole path", listed("l10", ("rust", named)), OURS, named, why="nobody knows what the loader means")
    os.chmod(check, 0o4755); ask(9, "refused: a checker with rights of its own", ALL, OURS, blood, why="rights of its own"); os.chmod(check, 0o755)
    open(T + "/junk", "w").write("something else\n"); ask(9, "refused: no list", T + "/junk", OURS, blood, why="no list")
    for p in blood, rust: said(9, "refused: %s without --shipped" % p[len(T) + 1:], subprocess.run(["bash", IT + "/pretended.sh", p], capture_output=True, text=True, env=ENV))

    runs(0, "taken: the running locker and checker have the stand-in", blood); runs(0, "taken: a running locker that asks itself", rust)
    runs(9, "refused: another locker than the one that was looked at", rust, "is not", list=ALL, named=blood)
    runs(9, "refused: a running checker of other bytes", blood, "is not", list=T + "/l2"); runs(9, "refused: a running locker of other bytes", blood, "is not", list=T + "/l1")
    runs(9, "refused: neither has it", blood, "has loaded", with_ours=False)
    runs(9, "refused: a checker started with a clean environment", pair("clean", clean=1), "has loaded")
    runs(9, "refused: a module loaded later", pair("later", more=['-DMORE="%s"' % MODULE]), "has loaded")
    runs(9, "refused: nobody has a libpam", none, "no libpam")
    py(9, "refused: a process that hides what it has loaded", "shipped.mapped(1, %r, %r)" % (OURS, blood), "nobody can say", SHIPPED=ALL)
    py(9, "refused: a locker that has ended", "shipped.mapped(%d, %r, %r)" % (2 ** 22 - 1, OURS, blood), "no process of the locker", SHIPPED=ALL)

    start = lambda *who: "shipped.start(%r)" % dict(zip(("rust", "blood", "third"), who)); here = os.path.dirname(blood); keep = T + "/rounds.json"
    py(0, "taken: a folder of shipped programs", start(here), SHIPPED=ALL); py(0, "but it says when nobody named the list", start(here), "SHIPPED is not set")
    py(9, "refused: a folder with no program in it", start(T), "no program in", SHIPPED=ALL)
    shutil.copy(rust, here + "/lock-check"); py(9, "refused: a program that the package has not", start(here), "is not a program of", SHIPPED=T + "/l3"); os.remove(here + "/lock-check")
    py(9, "refused: the stand-in for programs nobody named", "shipped.guard(%r)" % blood, "SHIPPED", STAND_IN=OURS); py(0, "taken: with their list", "sys.exit(shipped.guard(%r) != %r)" % (blood, OURS), SHIPPED=ALL, STAND_IN=OURS)
    py(9, "refused: a shipped locker and no stand-in", "shipped.guard(%r)" % blood, "could ask the real PAM", SHIPPED=ALL)
    py(0, "a script with the stand-in runs where it sees what a locker hides", start(here) + "; import os; sys.exit(os.geteuid())", SHIPPED=ALL, STAND_IN=OURS)

    both = start(rust, blood); py(0, "the first rounds", both, SHIPPED=ALL, SAVE=keep); open(keep, "w").write("[]"); py(0, "more of the same programs", both, SHIPPED=ALL, SAVE=keep)
    py(9, "refused: rounds of others", start(rust, check), "rounds of other programs", SHIPPED=ALL, SAVE=keep); py(9, "refused: their names exchanged", start(blood, rust), "rounds of other programs", SHIPPED=ALL, SAVE=keep)
    py(9, "refused: more rounds of who knows what", both, "SHIPPED is not set", SAVE=keep)
    os.remove(keep + ".programs"); os.remove(keep); two = T + "/of-two"; os.makedirs(two); shutil.copy(rust, two); three = start(os.path.dirname(rust), here, two)
    py(0, "rounds of two folders of Rust's", three, SHIPPED=ALL, SAVE=keep); open(keep, "w").write("[]"); listed("more", ("blood", blood), ("blood", check), ("rust", rust), ("rust", old))
    shutil.copy(old, two + "/scootlock"); py(9, "refused: one of the two is another", three, "rounds of other programs", SHIPPED=T + "/more", SAVE=keep); shutil.copy(rust, two + "/scootlock")
    shutil.copy(rust, T + "/kept"); shutil.copy(old, os.path.dirname(rust) + "/scootlock"); py(9, "refused: the other of the two is", three, "rounds of other programs", SHIPPED=T + "/more", SAVE=keep); shutil.copy(T + "/kept", rust)
    os.remove(keep + ".programs"); py(9, "refused: rounds of nobody knows what", both, "nobody knows what", SHIPPED=ALL, SAVE=keep)

    # What order.sh builds: a locker of ours, beside whose checker is a script that asks no PAM.
    ours, asks = pair("ours", checker=()), T + "/ours-too/lock-check"; os.makedirs(T + "/ours-too"); beside = os.path.dirname(ours) + "/scootlock-check"
    def script(path, text): os.path.lexists(path) and os.remove(path); open(path, "w").write(text); os.chmod(path, 0o755)
    script(asks, '#!/bin/sh\necho "pretended checker"\n'); script(beside, '#!/bin/sh\nexec "%s" check\n' % asks); py(0, "taken: a locker as order.sh builds it", "shipped.made_up(%r)" % ours)
    script(asks, '#!/bin/sh\nexit 0\n'); py(9, "refused: its checker does not say that it is pretended", "shipped.made_up(%r)" % ours, "could ask the real PAM")
    script(beside, '#!/bin/sh\nexec "%s" check; %s\n' % (asks, check)); py(9, "refused: its checker is another script", "shipped.made_up(%r)" % ours, "no checker with a made-up PAM"); py(9, "refused: a shipped one there", "shipped.made_up(%r)" % blood, "no checker with a made-up PAM")
    script(asks, '#!/bin/sh\necho "pretended checker"\n'); script(os.path.dirname(rust) + "/scootlock-check", '#!/bin/sh\nexec "%s" check\n' % asks); py(9, "refused: one that asks libpam itself", "shipped.made_up(%r)" % rust, "asks libpam itself"); os.remove(os.path.dirname(rust) + "/scootlock-check")

    # The scripts that start lockers, with the list and without the stand-in: nothing of the locker runs.
    noted = T + "/started"; os.makedirs(T + "/sets"); TRUE = shutil.which("true")
    for who, p in ("rust", rust), ("blood", blood):
        os.makedirs(T + "/sets/" + who); shutil.copy(p, T + "/sets/" + who + "/scootlock"); shutil.copy(p, T + "/sets/" + who + "/lock-check"); shutil.copy(p, T + "/sets/" + who + "/lock-probe"); shutil.copy(TRUE, T + "/sets/" + who + "/scoot")
    everything = listed("sets-all", ("blood", blood), ("rust", rust), ("rust", TRUE)); A, B = T + "/sets/rust", T + "/sets/blood"
    for name, words in ("speed/speed.py", [A, B, "1", "scootlock"]), ("speed/app-cost.py", ["lock", "1", "rust=" + A, "blood=" + B]), ("lock/lock-start.py", ["1", A + "/scoot", "rust=" + A + "/scootlock", "blood=" + B + "/scootlock"]):
        said(9, "refused: %s without the stand-in" % name, subprocess.run([sys.executable, HERE + "/" + name, *words], capture_output=True, text=True, env={**ENV, "SHIPPED": everything}), "could ask the real PAM")
    # Two folders for speed.py, three for order-cost.py: rounds of nothing, twice into the same file.
    keep = T + "/order.json"; cost = [sys.executable, HERE + "/package/order-cost.py", A, B, B, "1"]
    for how in "first", "more": said(0, "taken: the %s rounds of order-cost.py" % how, subprocess.run(cost, capture_output=True, text=True, env={**ENV, "SHIPPED": everything, "SAVE": keep})); open(keep, "w").write("[]")
    os.remove(keep); os.remove(keep + ".programs"); said(0, "taken: order-cost.py with the stand-in", subprocess.run(cost, capture_output=True, text=True, env={**ENV, "SHIPPED": everything, "SAVE": keep, "STAND_IN": OURS}))
    there = os.path.exists(keep + ".programs"); print("%s and it still knows where its rounds are kept" % ("ok  " if there else "BAD ")); bad |= not there
finally:
    for p in kids: p.kill()
    shutil.rmtree(T, ignore_errors=True)
sys.exit(bad)
