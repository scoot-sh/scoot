"""verdict.sh for the scripts in Python: how they end says what they saw."""
import os, subprocess, sys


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
