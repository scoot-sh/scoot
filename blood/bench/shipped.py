#!/usr/bin/env python3
"""shipped.py: whether what is measured is what is shipped. SPEED.md once had rows of a locker
that was linked in another way than the package's.

  shipped.py note PACKAGE RUST [RUST...] >LIST   the hashes of the programs in Nix's package of
                                       Blood's, and in folders of Rust's. Of a program that Nix
                                       wrapped it is the inner one: measure a folder of those, for
                                       PACKAGE/bin itself is refused
  shipped.py only LIST PROGRAM...      ends with 9 if one of them is not in LIST
  shipped.py lockers LIST STAND_IN LOCKER...     may these be locked with, though they are the
                                       shipped ones? STAND_IN is lock/no-pam.sh's libpam.so.0

A script calls start() with all it is to measure before it does. SHIPPED names the list; without
it the script says that its figures are not for SPEED.md. The hashes are kept beside the rounds,
each with whose it is, and rounds of other bytes are not added to.

Before a script starts a locker it calls guard(). Without STAND_IN that is pretended.sh. With it the
shipped ones run on a stand-in for libpam: LD_LIBRARY_PATH puts it before the machine's, which only
the loader and the running processes can confirm. lockers() asks the loader about each program, and
mapped() looks at each process once it is ready. Whatever is not plainly right is refused."""
import glob, hashlib, json, os, re, struct, subprocess, sys
MARK = b"scoot's bench: a stand-in for libpam that refuses every password"
PRETENDED = os.path.dirname(os.path.realpath(__file__)) + "/pretended.sh"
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
    """{program: hash}, and each has to be in the list."""
    list = list or os.environ.get("SHIPPED"); got = {}
    if not list: print("SHIPPED is not set, so nobody knows what is measured: no figure of this is for SPEED.md", file=sys.stderr); return {}
    known = noted(list)
    for p in programs:
        real = os.path.realpath(p)
        if not os.path.isfile(real): no("there is no " + p)
        h = digest(real)
        if h not in known: no("%s (%s) is not a program of %s" % (p, h[:12], list))
        got[p] = h
    return got
def start(who, save=None):
    """Before a script measures {whose: folder or program}: all of them are shipped ones, and the rounds kept so far are theirs."""
    if os.environ.get("STAND_IN") and os.geteuid(): apart()
    all = {}
    for name, p in who.items():
        if os.path.isdir(p): all.update({"%s: %s" % (name, os.path.basename(f)): f for f in sorted(glob.glob(p + "/*")) if is_program(f)})
        else: all[name] = p
    if not all: no("no program in %s" % ", ".join(who.values()))
    known = only(*all.values()); record(save or os.environ.get("SAVE"), {n: known[p] for n, p in all.items()} if known else {})
def record(save, hashes):
    """Rounds in the file `save` are of these programs and of no others."""
    if not save: return
    beside = save + ".programs"
    if not hashes:
        if os.path.exists(beside): no("%s has rounds of shipped programs, and SHIPPED is not set" % save)
        return
    if os.path.exists(save) and not os.path.exists(beside): no("%s has rounds of nobody knows what" % save)
    if os.path.exists(save) and json.load(open(beside)) != hashes: no("%s has rounds of other programs" % save)
    json.dump(hashes, open(beside, "w"), indent=1)
def apart():
    """This script once more, as the root of a user namespace: a locker hides what it has loaded, but not from there."""
    os.execvp("unshare", ["unshare", "-r", sys.executable, *sys.orig_argv[1:]])


def loader(program):
    """glibc's, as the program names it. Another one, or none, would run the program where it is only asked."""
    head = open(program, "rb").read(1 << 16)
    if head[:6] != b"\x7fELF\x02\x01": no("%s is no program of 64 bits" % program)
    at, size, count = *struct.unpack_from("<Q", head, 32), *struct.unpack_from("<HH", head, 54)
    for i in range(count):
        kind, _, offset, _, _, length = struct.unpack_from("<IIQQQQ", head, at + i * size)
        if kind == 3:
            path = head[offset:offset + length].rstrip(b"\0").decode()
            if re.fullmatch(r"/\S*/ld-linux-[a-z0-9-]+\.so\.[12]", path) and os.path.isfile(path): return path
            no("%s has another loader than glibc's: %s" % (program, path))
    no("%s has no loader that could be asked" % program)
def loaded(program, folder):
    """What the loader would take, by its own word: {name: file}. Nothing of the program runs."""
    ld = loader(program)
    r = subprocess.run([ld, "--list", program], env={"LD_LIBRARY_PATH": folder, "XDG_RUNTIME_DIR": "/nonexistent"}, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=10); got = {}; itself = 0
    if r.returncode or not r.stdout.strip(): no("the loader says nothing good of %s: %s" % (program, (r.stdout + r.stderr)[-300:]))
    for l in r.stdout.splitlines():
        m = re.fullmatch(r"\s*([^\s/]+) => (/\S+) \(0x[0-9a-f]+\)", l)
        if m: got[m[1]] = m[2]
        # The program itself, which glibc lists now and then: only it has no name there.
        elif re.fullmatch(r"\s*\(0x[0-9a-f]+\)", l) and not itself: itself = 1
        # The kernel's own, and the loader itself, which may stand under the name in the program.
        elif not re.fullmatch(r"\s*(linux-vdso\.so\.1|%s|/\S*/ld-linux-[a-z0-9-]+\.so\.[12] => %s) \(0x[0-9a-f]+\)" % (re.escape(ld), re.escape(ld)), l): no("%s: nobody knows what the loader means by %r" % (program, l.strip()))
    return got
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
def maps(pid): return open("/proc/%d/maps" % pid).read()
def mapped(pid, stand_in, program):
    """Ends the run unless this process is the locker `program`, it and all it started are shipped ones, and those that
    ask libpam have the stand-in, and nobody has anything else of PAM."""
    stand_in = os.path.realpath(stand_in); known = noted(os.environ.get("SHIPPED") or no("SHIPPED does not name the lockers")); asking = 0
    for p in tree(pid):
        try: hash, text = digest("/proc/%d/exe" % p), maps(p)
        except OSError as e:
            if over(p): continue
            no("nobody can say what process %d is or has loaded: %s" % (p, e))
        whose = known.get(hash, set()) & {("rust", "scootlock"), ("blood", "scootlock"), ("blood", "scootlock-check")}
        if not whose or p == pid and hash != digest(program): no("process %d is not %s, nor its checker" % (p, program))
        files = {l.split(None, 5)[5] for l in text.splitlines() if len(l.split(None, 5)) == 6}
        pams = {f for f in files if PAM.search(f.removesuffix(" (deleted)"))}; asks = ("blood", "scootlock") not in whose; asking += asks
        if pams != ({stand_in} if asks else set()): no("process %d has loaded %s" % (p, sorted(pams) or "no libpam"))
    if not asking: no("no process of the locker asks libpam")


SAFE = {}
def guard(*programs):
    """The stand-in that these lockers have to be started with, or None if each has a pretended checker. Else it ends the run."""
    if programs not in SAFE:
        SAFE[programs] = stand_in(*programs)
        if not SAFE[programs] and subprocess.run(["bash", PRETENDED, *programs]).returncode: sys.exit(9)
    return SAFE[programs]
def made_up(locker):
    """For what package/order.sh builds: a locker of ours, beside whose checker is a script that starts one with a made-up PAM."""
    beside = os.path.dirname(locker) + "/scootlock-check"; said = open(beside).read(999) if os.path.isfile(beside) and not is_program(beside) else ""
    m = re.fullmatch(r'#!/bin/sh\nexec "(/[^"$`\\]+/lock-check)" check\n', said)
    if not m: no("%s has no checker with a made-up PAM beside it, as order.sh has it" % locker)
    if any(PAM.search(n) or PAM.search(p) for n, p in loaded(os.path.realpath(locker), "/nonexistent").items()): no("%s asks libpam itself" % locker)
    if subprocess.run(["bash", PRETENDED, m[1]]).returncode: sys.exit(9)
def with_(stand_in): return {"LD_LIBRARY_PATH": os.path.dirname(stand_in)} if stand_in else {}
def stand_in(*programs):
    """The stand-in when STAND_IN names one, and these lockers may have it."""
    path = os.environ.get("STAND_IN")
    if not path: return None
    if not os.environ.get("SHIPPED"): no("STAND_IN is for the shipped lockers, and SHIPPED does not name them")
    if subprocess.run(["bash", PRETENDED, "--shipped", os.environ["SHIPPED"], path, *programs]).returncode: sys.exit(9)
    return os.path.realpath(path)


if __name__ == "__main__":
    what = {"note": note, "only": lambda list, *p: only(*p, list=list), "lockers": lockers}.get((sys.argv + [""])[1])
    if not what or len(sys.argv) < 4: sys.exit(__doc__)
    what(*sys.argv[2:])
