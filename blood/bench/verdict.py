"""verdict.sh for the scripts in Python: how they end says what they saw."""
import fnmatch, os, subprocess, sys, tempfile


def there(*programs):
    """Two that cannot start look the same, and prove nothing."""
    for p in programs:
        if not (os.path.isfile(p) and os.access(p, os.X_OK)):
            print(f"no program {p}: not run", file=sys.stderr)
            sys.exit(9)


def alike(folder, pictures, but=""):
    """What verdict.sh finds in a folder of pictures and texts named rust-, again- and blood-."""
    sh = os.path.join(os.path.dirname(os.path.realpath(__file__)), "verdict.sh")
    return subprocess.call(["bash", "-c", '. "$0"; alike "$@"', sh, folder, str(pictures), but])


def apart(name, rust, blood):
    """How two lists of lines differ, as diff says it, or [] when they do not. What wanted.txt lists
    for this script and NAME must differ, and just so: then it is [] too."""
    here, script, want, on = os.path.dirname(os.path.realpath(__file__)), os.path.basename(sys.argv[0]), [], False
    for line in open(here + "/wanted.txt", encoding="utf8").read().split("\n"):
        if line[:1] not in ("<", ">"): on = line.startswith(script + " ") and fnmatch.fnmatchcase(name, line[len(script) + 1:])
        elif on: want.append(line)
    with tempfile.TemporaryDirectory(prefix="blood-apart-") as d:
        for who, lines in (("rust", rust), ("blood", blood)):
            with open(d + "/" + who, "w", encoding="utf8", errors="surrogateescape") as f: f.write("".join(l + "\n" for l in lines))
        said = subprocess.run(["diff", "-a", d + "/rust", d + "/blood"], capture_output=True, encoding="utf8", errors="surrogateescape").stdout.split("\n")
    said = [l for l in said if l[:1] in ("<", ">")]
    return [] if said == want else said or ["not the difference that wanted.txt lists: none"]


def judge(cases, torn, bad, seen=True):
    """The same for a script that compares by itself: how many cases there were, in which of them
    Rust differs from itself and in which Blood does, and whether anything was seen at all."""
    alone = sorted(set(bad) - set(torn))
    if alone:
        print("Blood alone differs in", ", ".join(map(str, alone[:20])))
        return 1
    if not cases or not seen:
        print("nothing was seen: proves nothing")
        return 75
    if len(set(torn)) * 2 > cases:
        print(f"Rust differs from itself in {len(set(torn))} of {cases}: proves nothing")
        return 75
    return 0
