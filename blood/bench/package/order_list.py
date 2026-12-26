"""How order.py lays out what it found. By itself, from what SAVE kept, without tracing again:

    order_list.py MAP SAVED OUT [SPARE]    writes OUT, a list for blood/link.sh

The kernel maps 64 KB around each page that is touched. So the functions of the start lie last,
in as few such windows as they fit in: backwards, helpers first, and the start at the end. Right
behind the last one the linker puts what every start runs and no list can name, some functions of
Blood's runtime that have no name. The list is made so long that they end where a window ends:
otherwise the start may touch one window more. For that the coldest functions, less than 64 KB of
them, are left out. When the code changes this grows inexact, and is then as good as chance.
In front, as comments, are the numbers of all functions that the object files had and that are not listed: by
them blood/link.sh tells later which ones are new."""
import json, re, sys

WINDOW = 65536
# The nameless ones, and what is put between by the alignment.
BEHIND = 2048
# What the C compiler adds to every program: most of it shares one section.
C = ["__do_global_dtors_aux", "register_tm_clones", "deregister_tm_clones", "frame_dummy", "call_weak_fn", "_start"]


def read(file):
    """Of lld's map: where the program's text begins, {address: names} of its functions, and
    {name: (section, size, alignment)}. A line has an address, a second one, a size, an
    alignment, and a section of the program, a part of it from an object file, or a function."""
    start = end = 0
    names, parts, part = {}, {}, None
    for line in open(file):
        w = line.split(None, 4)
        if len(w) < 5 or w[0] == "VMA":
            continue
        at, size, what = int(w[0], 16), int(w[2], 16), w[4].strip()
        if what == ".text":
            start, end = at, at + size
        elif end and start <= at < end:
            if ":(" in what:
                part = at, size, int(w[3])
            elif not what.startswith("$"):
                names.setdefault(at, []).append(what)
                parts[what] = part
    return start, names, parts


def number(name):
    """As in blood/link.sh: the end of a name, the start of the hash behind it, and its length."""
    return name[-35:-33] + name[-32:-29] + str(len(name))


def write(file, lines, map):
    listed, parts = set(lines), read(map)[2]
    rest = [n for n in open(map + ".names").read().split() if n not in listed]
    rows = []
    for mark, some in ("# ", [n for n in rest if n in parts]), ("#- ", [n for n in rest if n not in parts]):
        numbers = sorted(set(number(n) for n in some))
        rows += [mark + " ".join(numbers[i:i + 16]) for i in range(0, len(numbers), 16)]
    open(file, "w").write("\n".join(rows + lines) + "\n")


def end_of(lines, start, parts):
    """Where the last of these functions ends, laid from `start` in this order."""
    at, laid = start, set()
    for n in lines:
        if n in parts and parts[n][0] not in laid:
            section, size, align = parts[n]
            laid.add(section)
            at = -(-at // align) * align + size
    return at


def lay(its, helped, start, parts, spare=0):
    """The list, of what the program itself ran and what its helpers ran, both in the order of
    their first call. With `spare`, so many more windows of the coldest are left out."""
    ran = dict.fromkeys([*its, *helped])
    # The runtime's traps would come between the last function and the nameless ones.
    traps = sorted(n for n in parts if re.match("__blood_(trap_|rt_trap$|blame$)|blood_restore_", n) and n not in ran)
    # _init and _fini have sections of their own, which stay where they are.
    lines = [*traps, *(n for n in reversed(ran) if n not in ("_init", "_fini", *C)), *(n for n in C if n in parts)]
    over = (end_of(lines, start, parts) + BEHIND) % WINDOW + spare * WINDOW
    first = len(traps)
    left = first
    while left < len(lines) and end_of(lines[first:left], 0, parts) < over:
        left += 1
    # Never what the start runs: a small program is taken as it is.
    return lines[:first] + lines[left:] if left - first < len(ran) // 2 else lines


if __name__ == "__main__":
    if len(sys.argv) not in (4, 5):
        sys.exit(__doc__)
    start, _, parts = read(sys.argv[1])
    lines = lay(*json.load(open(sys.argv[2])), start, parts, int((sys.argv + ["0"])[4]))
    write(sys.argv[3], lines, sys.argv[1])
    print("%s: %d functions, the last ends at %x" % (sys.argv[3], len(lines), end_of(lines, start, parts)))
