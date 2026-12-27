#!/usr/bin/env python3
"""order_rest.py PROGRAMS OLD NEW OLD_LISTS NEW_LISTS NAME...: why a program at rest holds more with
one list of functions than with another. OLD and NEW are folders of order.sh: the programs, with
lld's maps. Each is played to its rest twice: as it is, for what it has in memory, and under order.c,
for what it ran until then. It says

- the memory by what it is for, as speed.py counts it, where the two differ;
- which windows of 64 KB of the program's code and data are in memory, and how many pages of each;
- of each window of code of which less than a quarter ran, every function that did: its window, whether
  the list has it, and behind which one it stands in the other list.

For order-age.sh, which asks it for each program over its limit. Needs what order-cost.py does, and
cc on 64-bit ARM. Run it under "unshare -rm"."""
import os, shutil, struct, subprocess, sys, tempfile, time

from order_list import listed, read

WINDOW = 65536
PAGE = os.sysconf("SC_PAGE_SIZE")


class Enough(BaseException):
    """It rests, and nothing after that is asked."""


def look(pid, exe):
    """{what: KB} as memory() in speed.py counts, and {rights: addresses of the pages in memory} of the program itself."""
    kb, pages, base, what, own = {}, {}, None, "", False
    with open("/proc/%d/pagemap" % pid, "rb", 0) as f:
        for line in open("/proc/%d/smaps" % pid):
            w = line.split(None, 5)
            if not w[0].endswith(":"):
                a, b = (int(x, 16) for x in w[0].split("-"))
                file = w[5].strip() if len(w) > 5 else "anonymous"
                own = file == exe
                what = "the program, " + w[1][:3] if own else os.path.basename(file)
                if own:
                    base = a - int(w[2], 16) if base is None else base
                    f.seek(a // PAGE * 8)
                    raw = f.read((b - a) // PAGE * 8)
                    pages.setdefault(w[1][:3], set()).update(a - base + i * PAGE for i, (x,) in enumerate(struct.iter_unpack("<Q", raw)) if x >> 63)
            elif w[0] == ("Rss:" if own else "Pss:"):
                kb[what] = kb.get(what, 0) + int(w[1])
    return kb, pages


def windows(pages):
    count = {}
    for at in pages:
        count[at // WINDOW] = count.get(at // WINDOW, 0) + 1
    return count


def cold(names, parts, ran, pages, lines, other):
    """What is in memory for little: text of each such window and of the functions that ran in it.
    `ran` are addresses, `lines` the list of this build, `other` that of the other one."""
    here, there = set(lines), dict(zip(other, ["the start", *other]))
    count, all = windows(pages), {}
    for at in sorted(ran):
        # Some functions have several names; the listed one says most.
        some = names.get(at)
        if some:
            all.setdefault(at // WINDOW, []).append(next((n for n in some if n in here or n in there), some[0]))
    out = []
    for w in sorted({*count, *all}):
        some = all.get(w, [])
        size = sum(parts[n][1] for n in some if parts.get(n))
        if size * 4 >= WINDOW:
            continue
        out.append("  window %x: %d pages in memory, %d functions ran, %d bytes" % (w, count.get(w, 0), len(some), size))
        for n in some:
            out.append("    %x %s, %s; in the other list %s" % (w, n, "listed" if n in here else "in no list", "behind " + there[n] if n in there else "it is not"))
    return out


def tell(name, old, new, lists):
    """All of it as lines. `old` and `new` are (kb, pages, ran, names, parts), `lists` theirs."""
    out = ["%s at rest, KB with its list and with a new one, where they differ:" % name]
    for what in sorted({*old[0], *new[0]}):
        a, b = old[0].get(what, 0), new[0].get(what, 0)
        if a != b:
            out.append("  %-34s %6d %6d  %+d" % (what, a, b, a - b))
    out.append("  %-34s %6d %6d  %+d" % ("all", sum(old[0].values()), sum(new[0].values()), sum(old[0].values()) - sum(new[0].values())))
    for who, got, mine, other in ("its list", old, *lists), ("a new one", new, *reversed(lists)):
        for rights, pages in sorted(got[1].items()):
            count = windows(pages)
            out.append("with %s, %s, window:pages in memory: %s" % (who, rights, " ".join("%x:%d" % x for x in sorted(count.items())) or "none"))
        out.append("with %s, windows of code of which less than a quarter ran:" % who)
        out += cold(got[3], got[4], got[2], got[1].get("r-x", ()), mine, other) or ["  none"]
    return out


def main():
    if len(sys.argv) < 7:
        sys.exit(__doc__)
    on, old, new, old_lists, new_lists = map(os.path.realpath, sys.argv[1:6])
    wanted = sys.argv[6:]
    here = os.path.dirname(os.path.realpath(__file__))
    file = here + "/order-cost.py"
    scenes, found, _ = open(file).read().partition('\ntry:\n    speed["png"]')
    if not found:
        sys.exit("order-cost.py has another place where its rounds begin")
    space = {"__file__": file, "__name__": "scenes"}
    sys.argv = [file, on, old, new, "1"]
    exec(compile(scenes, file, "exec"), space)
    speed, top = space["speed"], space["top"]
    speed["png"](top + "/1.png", 7)
    speed["png"](top + "/2.png", 5)
    children = speed["children"]
    try:
        subprocess.run(["cc", "-O2", "-o", top + "/order", here + "/order.c"], check=True)
        for name in wanted:
            scene = "portal" if name == "scoot-globalshortcuts-portal" else name
            both = []
            for dir in old, new:
                exe = os.path.realpath(dir + "/" + name)
                _, names, parts = read(dir + "/" + name + ".map")
                got = {}

                def plain(pid):
                    kb, pages = look(pid, exe)
                    for p in children(pid):
                        for what, n in look(p, exe)[0].items():
                            kb["a helper: " + what] = kb.get("a helper: " + what, 0) + n
                    got["seen"] = kb, pages
                    raise Enough

                traced = tempfile.mkdtemp(dir=top)
                for n in os.listdir(dir):
                    if n != name:
                        os.symlink(dir + "/" + n, traced + "/" + n)
                said = traced + "/.ran"
                open(said, "w").close()
                open(traced + "/.fns", "w").write("\n".join("%x" % a for a in names))
                with open(traced + "/" + name, "w") as f:
                    f.write('#!/bin/sh\nORDER_FNS=%s/.fns ORDER_OUT=%s exec %s/order %s "$@"\n' % (traced, said, top, exe))
                os.chmod(traced + "/" + name, 0o755)

                def slow(pid):
                    # Under the tracer it takes longer to come to rest.
                    size = -1
                    while size != os.path.getsize(said):
                        size = os.path.getsize(said)
                        time.sleep(2)
                    got["ran"] = {int(l.split()[0], 16) for l in open(said)}
                    raise Enough

                for where, hook in (dir, plain), (traced, slow):
                    speed["DIRS"]["asked"] = where
                    speed["memory"] = hook
                    try:
                        space["play"]("asked", scene)
                    except Enough:
                        pass
                if not got.get("ran"):
                    sys.exit("%s: nothing was traced" % name)
                both.append((*got["seen"], got["ran"], names, parts))
            print("\n".join(tell(name, *both, [listed("%s/%s.txt" % (d, name)) for d in (old_lists, new_lists)])), flush=True)
    finally:
        shutil.rmtree(top, ignore_errors=True)


if __name__ == "__main__":
    main()
