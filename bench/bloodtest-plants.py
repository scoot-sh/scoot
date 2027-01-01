#!/usr/bin/env python3
"""bloodtest-plants.py [LIST...]: does bloodtest pick the test that notices a bug? Each bug of
planted/*.txt is planted in a copy of src/, bloodtest is asked what it would run, and nothing
runs: the package of the test that caught the bug has to be among it, and where that test is not
known, the bug's own package, or all that use it if that has no tests. Which test it is comes
from --memory (the file of `plants`, as far as the sources are the same) and from --said FILE,
logs of `plants`, such as those of the night. Needs bloodtest, blood and git on PATH.

  --said F     a log with lines "LIST:LINE PATH (WHAT): caught by TEST"; may be given again
  --memory F   the verdicts that `plants` keeps (~/.cache/blood-plants.jsonl)
  --jobs N     so many copies at once (4)
  --part K/N   the Kth of N parts, as one turn on a shared machine is short
  --some N     only N of them, drawn by lot with --seed (1)
  --picks F    adds a line for each bug there: LIST:LINE, its file, and the packages picked
  --blind      a test of this script: what bloodtest says is of the sources without the bug

Each that was passed over is said, then how many were tried, how many of those only another
package's test sees, how much was picked, and how many no test could catch. Exit 1 if one was passed over."""
import sys; sys.path.pop(0)
import argparse, collections, concurrent.futures, glob, importlib.machinery, importlib.util, json, os, queue, random, re, shutil, statistics, subprocess, tempfile, threading, time

HERE = os.path.dirname(os.path.realpath(__file__)); ROOT = os.path.dirname(HERE); TOP = ROOT + "/src"
loader = importlib.machinery.SourceFileLoader("plants", HERE + "/plants"); sys.dont_write_bytecode = True
plants = importlib.util.module_from_spec(importlib.util.spec_from_loader("plants", loader)); loader.exec_module(plants)


def every():
    """The folder of each package, in src/ and in bench/."""
    return [os.path.dirname(f) for top in ("src", "bench") for f in glob.glob(f"{ROOT}/{top}/**/package.blood", recursive=True)]


def short(folder): return os.path.relpath(folder, ROOT).removeprefix("src/")


def folders():
    """The folder of each package, by the word that its tests' names begin with."""
    at = {}
    for d in every():
        for g in glob.glob(d + "/**/*.blood", recursive=True):
            for word in re.findall(r"^namespace (\w+)", open(g).read(), re.M): at[word] = short(d)
    return at


def tested():
    """The packages that have tests. Some, such as scootpam, are tested by another's alone."""
    return {short(d) for d in every() if any(re.search('^(@.* )?test "', open(f).read(), re.M) for f in glob.glob(d + "/**/*.blood", recursive=True))}


def reaching(tested):
    """Who has tests that use a package. What a package needs for its tests alone is not needed by those who use it."""
    needs = {False: {}, True: {}}
    for at in every():
        d = short(at); needs[False][d], needs[True][d] = set(), set()
        for line in open(f"{at}/package.blood"): needs[line.lstrip().startswith("test_deps")][d] |= {short(f"{at}/{x}") for x in re.findall(r'path: "([^"]+)"', line)}
    def wants(d, on): return on in needs[False].get(d, ()) or any(wants(x, on) for x in needs[False].get(d, ()))
    return lambda on: sorted(d for d in tested if d != on and (on in needs[True][d] or wants(d, on) or any(wants(x, on) for x in needs[True][d])))


def known(found, a):
    """The test that caught each bug."""
    by = {}; memory = plants.Memory(a.memory, TOP); users = plants.packages(); places = collections.defaultdict(list)
    for p in found: places[p.list, p.path, p.what].append(p)
    for p in found:
        own = [p.path.split("/")[0]]; everybody = own + users[own[0]]
        for which, more in (own, ""), (everybody, "all"), (everybody, "alone"):
            how, test = memory.known.get(memory.key(p, which, more), ("", ""))
            if how == "caught": by[p.list, p.line] = test; break
    for f in a.said:
        for line in open(f, errors="replace"):
            m = plants.Hints.SAID.search(line.rstrip("\n"))
            if not m: continue
            like = places[m[1], m[3], m[4] or ""]
            # Lines move; a name that is there once does not.
            like = like if len(like) == 1 else [p for p in like if p.line == int(m[2])]
            # Of "time: TEST" and "memory: TEST" the test; "time" alone names none.
            test = re.sub("^(time|memory)(: |$)", "", m[6])
            if like and test: by.setdefault((like[0].list, like[0].line), test)
    return by


class Copy:
    """A clone with the sources, for one bug at a time."""
    def __init__(self, top):
        self.at = tempfile.mkdtemp(prefix="c", dir=top)
        for f in "src", "bench": shutil.copytree(f"{ROOT}/{f}", f"{self.at}/{f}", symlinks=True, ignore=shutil.ignore_patterns(".blood", "__pycache__", ".bloodtest"))
        for f in *plants.BESIDE, "workspace.blood", "package.lock", "bloodtest.rules", "flake.nix", "flake.lock":
            if os.path.isdir(f"{ROOT}/{f}"): shutil.copytree(f"{ROOT}/{f}", f"{self.at}/{f}", symlinks=True)
            elif os.path.exists(f"{ROOT}/{f}"): shutil.copy2(f"{ROOT}/{f}", self.at)
        for words in ["init", "-q"], ["add", "-A"], ["-c", "user.name=x", "-c", "user.email=x@localhost", "commit", "-qm", "all"]: subprocess.run(["git", *words], cwd=self.at, check=True)

    def picked(self):
        # Outside of a shell of the flake it would start itself in one.
        r = subprocess.run(["bloodtest", "list", "--since", "HEAD", "--json", "src/", "bench/"], cwd=self.at, stdin=subprocess.DEVNULL, capture_output=True, text=True, env={**os.environ, "IN_NIX_SHELL": os.environ.get("IN_NIX_SHELL") or "impure"})
        if r.returncode: sys.exit("bloodtest list ended with %d: %s" % (r.returncode, r.stderr[-400:]))
        return {(x["path"].removeprefix("src/"), x["key"]): x["why"] for x in json.loads(r.stdout)["run"] if x["tool"] == "blood test"}


def main():
    a = argparse.ArgumentParser(usage=__doc__); a.add_argument("lists", nargs="*"); a.add_argument("--said", action="append", default=[]); a.add_argument("--memory", default=os.path.expanduser("~/.cache/blood-plants.jsonl"))
    a.add_argument("--jobs", type=int, default=4); a.add_argument("--some", type=int, default=0); a.add_argument("--seed", type=int, default=1); a.add_argument("--part", default="1/1"); a.add_argument("--picks", default=os.devnull); a.add_argument("--blind", action="store_true"); a = a.parse_args()
    files = [f"{HERE}/planted/{f}.txt" for f in a.lists] or sorted(glob.glob(HERE + "/planted/*.txt"))
    found = [p for f in files for p in plants.read(f) if not plants.misfit(p)]; by = known(found, a); at = folders(); tests = tested(); users = reaching(tests)
    k, n = map(int, a.part.split("/")); asked = found[k - 1::n] if 1 <= k <= n else []
    if not asked: sys.exit(f"--part {a.part} of {len(found)} bugs that fit: nothing was tried")
    print(f"{len(found)} bugs, of {len(by)} the test that catches them is known", flush=True)
    if a.some and len(asked) > a.some: asked = random.Random(a.seed).sample(asked, a.some)
    top = tempfile.mkdtemp(prefix="bloodtest-plants-", dir=os.environ.get("ROOM")); copies = queue.Queue(); lock = threading.Lock(); began = time.time()
    picks = open(a.picks, "a"); share = []; far = []; missed = []; told = []; alone = []
    try:
        for _ in range(a.jobs): copies.put(Copy(top))
        first = copies.get()
        if first.picked(): sys.exit("without a bug it picks %s" % sorted(first.picked()))
        copies.put(first)
        def one(p):
            c = copies.get(); file = f"{c.at}/src/{p.path}"
            try:
                was = open(file).read()
                if not a.blind: open(file, "w").write(was.replace(p.old, p.new))
                try: got = c.picked()
                finally: open(file, "w").write(was)
            finally: copies.put(c)
            test = by.get((p.list, p.line), ""); own = p.path.split("/")[0]; names = {n for n, _ in got}
            word = test.split(".")[0]; whose = [at[word]] if word in at else [own] if own in tests else users(own); lost = [w for w in whose if w not in names]
            with lock:
                share.append(len(names)); picks.write(f"{p.list}:{p.line}\t{p.path}\t{' '.join(sorted(names))}\n")
                if word in at: told.append(p)
                if not whose: alone.append(p)
                if word in at and whose != [own]: far.append(p)
                if lost:
                    missed.append(p); print(f"PASSED OVER {p.list}:{p.line} {p.path}{' (' + p.what + ')' if p.what else ''}: {' '.join(lost)} is not picked, {f'caught by {test}' if test else 'though it is the one to see it'}; picked: {' '.join(sorted(names)) or 'nothing'}", flush=True)
        with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool: list(pool.map(one, asked))
    finally: shutil.rmtree(top, ignore_errors=True)
    print(f"{len(asked)} tried in {time.time() - began:.0f} s, of {len(told)} the test is known, {len(far)} of them are seen only by another package's; the other {len(asked) - len(told)} are judged by their own package alone; packages picked: {statistics.median(share):g} at the median, {sum(share) / len(share):.1f} on average, {max(share)} at most ({share.count(max(share))} times); that no test could catch, so not judged: {len(alone)}; passed over: {len(missed)}")
    return 1 if missed else 0


if __name__ == "__main__": sys.exit(main())
