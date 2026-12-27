#!/usr/bin/env python3
"""shipped.py: whether what is measured is what is shipped. SPEED.md once had rows of a locker
that was linked in another way than the package's.

  shipped.py note PACKAGE RUST [RUST...] >LIST   the hashes of the programs in Nix's package of
                                       Blood's, and in folders of Rust's
  shipped.py only LIST PROGRAM...      ends with 9 if one of them is not in LIST
  shipped.py lockers LIST STAND_IN LOCKER...     may these be locked with, though they are the
                                       shipped ones? STAND_IN is lock/no-pam.sh's libpam.so.0

A script calls start() with all it is to measure before it does. SHIPPED names the list; without
it the script says that its figures are not for SPEED.md. record() keeps the hashes beside the
rounds, and refuses to add to rounds of other bytes.

A shipped locker asks libpam. LD_LIBRARY_PATH puts the stand-in before the machine's, which only
the loader and the running processes can confirm: lockers() asks the loader about each program,
and mapped() looks at each process once it is ready. Whatever is not plainly right is refused."""
import glob, hashlib, json, os, re, subprocess, sys
MARK = b"scoot's bench: a stand-in for libpam that refuses every password"
PAM = re.compile(r"(^|/)(libpam[^/]*\.so|pam_[^/]*\.so)[^/]*$")


def no(why): print("shipped.py: %s: not run" % why, file=sys.stderr); sys.exit(9)
def digest(path): return hashlib.sha256(open(path, "rb").read()).hexdigest()
def behind(path):
    """What Nix's wrapper starts, which only sets PATH, or the program itself."""
    path = os.path.realpath(path); inner = "%s/.%s-wrapped" % os.path.split(path)
    return inner if os.path.exists(inner) else path
def is_program(path): return os.path.isfile(path) and os.access(path, os.X_OK) and open(path, "rb").read(4) == b"\x7fELF"


def note(package, *rusts):
    if not os.path.realpath(package).startswith("/nix/store/"): no("%s is no package of Nix" % package)
    for kind, folder in [("blood", package + "/bin")] + [("rust", r) for r in rusts]:
        found = [(n, behind(folder + "/" + n)) for n in sorted(os.listdir(folder)) if not n.startswith(".")]
        found = [(n, p) for n, p in found if is_program(p)]
        if not found: no("no program in " + folder)
        for n, p in found: print(digest(p), kind, n, os.path.getsize(p), p)
def noted(file):
    """{hash: {(whose, name)}}"""
    out = {}
    for l in open(file):
        w = l.split()
        if len(w) != 5 or len(w[0]) != 64 or w[1] not in ("blood", "rust"): no("%s is no list of shipped.py note" % file)
        out.setdefault(w[0], set()).add((w[1], w[2]))
    return out


def only(*programs, list=None):
    """The hashes of these programs, each of which has to be in the list."""
    list = list or os.environ.get("SHIPPED"); got = {}
    if not list: print("SHIPPED is not set, so nobody knows what is measured: no figure of this is for SPEED.md", file=sys.stderr); return {}
    known = noted(list)
    for p in programs:
        real = os.path.realpath(p)
        if not os.path.isfile(real): no("there is no " + p)
        h = digest(real)
        if h not in known: no("%s (%s) is not a program of %s" % (p, h[:12], list))
        got[" ".join(min(known[h]))] = h
    return got
def start(*places, save=None):
    """Before a script measures: all programs of these folders, and these programs, are the shipped ones."""
    all = []
    for p in places: all += [f for f in sorted(glob.glob(p + "/*")) if is_program(f)] if os.path.isdir(p) else [p]
    if not all: no("no program in %s" % (places,))
    got = only(*all); record(save or os.environ.get("SAVE"), got); return got
def record(save, hashes):
    """Rounds in the file `save` are of these programs and of no others."""
    if not hashes or not save: return
    beside = save + ".programs"
    if os.path.exists(save) and not os.path.exists(beside): no("%s has rounds of nobody knows what" % save)
    if os.path.exists(save) and json.load(open(beside)) != hashes: no("%s has rounds of other programs" % save)
    json.dump(hashes, open(beside, "w"), indent=1)


def loaded(program, folder):
    """What the loader would take, by its own word: {name: file}. It starts nothing of the program."""
    r = subprocess.run([program], env={"LD_TRACE_LOADED_OBJECTS": "1", "LD_LIBRARY_PATH": folder}, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=10)
    if r.returncode or "not found" in r.stdout or "=>" not in r.stdout: no("the loader says nothing good of %s: %s" % (program, (r.stdout + r.stderr)[-300:]))
    return dict(re.findall(r"^\s*(\S+) => (\S+)", r.stdout, re.M))
def is_stand_in(path):
    path = os.path.realpath(path); folder = os.path.dirname(path)
    if os.path.basename(path) != "libpam.so.0" or not os.path.isfile(path) or MARK not in open(path, "rb").read(): no("%s is not the stand-in for libpam" % path)
    if os.listdir(folder) != ["libpam.so.0"]: no("%s has more in it than the stand-in" % folder)
    return path
def lockers(list, stand_in, *programs):
    stand_in = is_stand_in(stand_in); known = noted(list)
    if not programs: no("no locker to ask")
    for p in programs:
        p = os.path.realpath(p)
        if not os.path.isfile(p): no("there is no " + p)
        whose = {w for w, n in known.get(digest(p), ()) if n == "scootlock"}
        if len(whose) != 1: no("%s is not the shipped locker" % p)
        checker = os.path.dirname(p) + "/scootlock-check"; both = [(p, whose == {"rust"})]
        if whose == {"blood"}:
            if not os.path.isfile(checker) or ("blood", "scootlock-check") not in known.get(digest(checker), ()): no("%s is not the shipped checker" % checker)
            both.append((os.path.realpath(checker), True))
        for q, asks in both:
            # With more rights than its user a program does not get LD_LIBRARY_PATH.
            if os.stat(q).st_mode & 0o6000 or "security.capability" in os.listxattr(q): no("%s has rights of its own" % q)
            pams = [(n, os.path.realpath(f)) for n, f in loaded(q, os.path.dirname(stand_in)).items() if PAM.search(n) or PAM.search(f)]
            if pams != ([("libpam.so.0", stand_in)] if asks else []): no("%s would load %s" % (q, pams or "no libpam"))
def tree(pid):
    out = [pid]
    for f in glob.glob("/proc/%d/task/*/children" % pid):
        for c in open(f).read().split(): out += tree(int(c))
    return out
def over(pid):
    try: return open("/proc/%d/stat" % pid).read().rsplit(")", 1)[1].split()[0] in "ZX"
    except (FileNotFoundError, ProcessLookupError): return True
def maps(pid):
    try: return open("/proc/%d/maps" % pid).read()
    except OSError: pass
    # A locker hides its memory from its own user.
    r = subprocess.run(["sudo", "-n", "cat", "/proc/%d/maps" % pid], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ""
def mapped(pid, stand_in):
    """Ends the run unless this locker and what it started have the stand-in, and nothing else of PAM."""
    stand_in = os.path.realpath(stand_in); asks = []; seen = tree(pid)
    for p in seen:
        text = maps(p)
        if not text and over(p): continue
        if not text: no("nobody can say what process %d has loaded" % p)
        files = {l.split(None, 5)[5] for l in text.splitlines() if len(l.split(None, 5)) == 6}
        pams = {f for f in files if PAM.search(f.removesuffix(" (deleted)"))}
        if pams - {stand_in}: no("process %d has loaded %s" % (p, sorted(pams)))
        if pams: asks.append(p)
    if len(asks) != 1: no("%d of the %d processes of the locker have the stand-in for libpam" % (len(asks), len(seen)))


def stand_in(*programs):
    """The stand-in when STAND_IN names one, and these lockers may have it."""
    path = os.environ.get("STAND_IN")
    if not path: return None
    if not os.environ.get("SHIPPED"): no("STAND_IN is for the shipped lockers, and SHIPPED does not name them")
    if subprocess.run(["bash", os.path.dirname(os.path.realpath(__file__)) + "/pretended.sh", "--shipped", os.environ["SHIPPED"], path, *programs]).returncode: sys.exit(9)
    return os.path.realpath(path)


if __name__ == "__main__":
    what = {"note": note, "only": lambda list, *p: only(*p, list=list), "lockers": lockers}.get((sys.argv + [""])[1])
    if not what or len(sys.argv) < 4: sys.exit(__doc__)
    what(*sys.argv[2:])
