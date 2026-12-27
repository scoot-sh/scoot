#!/usr/bin/env python3
"""shipped-test.py [FOLDER]: shipped.py (FOLDER's) refuses programs that are not the shipped ones, and a locker that
could reach a PAM other than the stand-in. The lockers, their checkers and the "real" libpam here
are small C programs made for it: none asks anybody anything. Needs a C compiler (CC)."""
import os, shutil, subprocess, sys, tempfile, time
HERE = os.path.dirname(os.path.realpath(__file__)); IT = os.path.abspath((sys.argv + [HERE])[1]); CC = os.environ.get("CC") or shutil.which("cc") or shutil.which("clang")
if not CC: print("needs a C compiler: not run", file=sys.stderr); sys.exit(9)
T = os.path.realpath(tempfile.mkdtemp(prefix="blood-shipped-")); bad = 0; kids = []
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
def runs(want, what, locker, why="", with_ours=True):
    p = subprocess.Popen([locker], env={"LD_LIBRARY_PATH": T + "/ours"} if with_ours else {}); kids.append(p); end = time.time() + 5
    # Until all it starts is there, and has loaded what it will.
    time.sleep(.3); py(want, what, "shipped.mapped(%d, %r)" % (p.pid, OURS), why)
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
    os.chmod(check, 0o4755); ask(9, "refused: a checker with rights of its own", ALL, OURS, blood, why="rights of its own"); os.chmod(check, 0o755)
    open(T + "/junk", "w").write("something else\n"); ask(9, "refused: no list", T + "/junk", OURS, blood, why="no list")
    for p in blood, rust: said(9, "refused: %s without --shipped" % p[len(T) + 1:], subprocess.run(["bash", IT + "/pretended.sh", p], capture_output=True, text=True, env=ENV))

    runs(0, "taken: the running locker and checker have the stand-in", blood); runs(0, "taken: a running locker that asks itself", rust)
    runs(9, "refused: neither has it", blood, "has loaded", with_ours=False)
    runs(9, "refused: a checker started with a clean environment", pair("clean", clean=1), "has loaded")
    runs(9, "refused: a module loaded later", pair("later", more=['-DMORE="%s"' % MODULE]), "has loaded")
    runs(9, "refused: nobody has a libpam", none, "0 of the 2")
    py(9, "refused: a process that hides what it has loaded", "shipped.maps = lambda pid: ''; shipped.mapped(%d, %r)" % (os.getpid(), OURS), "nobody can say")
    py(9, "refused: a locker that has ended", "shipped.mapped(%d, %r)" % (2 ** 22 - 1, OURS))

    start = "shipped.start(%r)" % os.path.dirname(blood); keep = T + "/rounds.json"
    py(0, "taken: a folder of shipped programs", start, SHIPPED=ALL); py(0, "but it says when nobody named the list", start, "SHIPPED is not set")
    py(9, "refused: a folder with one more in it", "shipped.start(%r)" % T, "no program in", SHIPPED=ALL)
    shutil.copy(rust, os.path.dirname(blood) + "/lock-check"); py(9, "refused: a program that the package has not", start, "is not a program of", SHIPPED=T + "/l2")
    py(9, "refused: the stand-in for programs nobody named", "shipped.stand_in(%r)" % blood, "SHIPPED", STAND_IN=OURS); py(0, "taken: with their list", "print(shipped.stand_in(%r))" % blood, SHIPPED=ALL, STAND_IN=OURS)
    py(0, "the first rounds", "shipped.start(%r)" % rust, SHIPPED=ALL, SAVE=keep); open(keep, "w").write("[]"); py(0, "more of the same programs", "shipped.start(%r)" % rust, SHIPPED=ALL, SAVE=keep)
    py(9, "refused: rounds of others", "shipped.start(%r)" % blood, "rounds of other programs", SHIPPED=ALL, SAVE=keep); os.remove(keep + ".programs"); py(9, "refused: rounds of nobody knows what", "shipped.start(%r)" % rust, "nobody knows what", SHIPPED=ALL, SAVE=keep)
finally:
    for p in kids: p.kill()
    shutil.rmtree(T, ignore_errors=True)
sys.exit(bad)
