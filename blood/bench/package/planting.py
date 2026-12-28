"""What package-plants.py and distro-plants.py share: whether each planted bug
still has its place. The files they plant in are edited by people who never
heard of them, so ci.yml and scripts/pre-push ask this with --check, and the
night's run counts a bug without a place as one that nobody noticed."""


def misfit(root, plant):
    """Why the bug cannot be planted, or "" when it can."""
    _, path, old, new, _ = plant
    try:
        there = (root / path).read_text().count(old)
    except OSError:
        return f"{path} is not there"
    if old == new:
        return "it changes nothing"
    return "" if there == 1 else f"its text is {there} times in {path}"


def check(root, plants):
    """Says each bug without a place, and returns how a program ends."""
    wrong = [(p[0], why) for p in plants if (why := misfit(root, p))]
    for name, why in wrong:
        print(f"NO PLACE  {name}: {why}")
    if not wrong:
        print(f"ok   each of {len(plants)} planted bugs has its place")
    return 1 if wrong else 0
