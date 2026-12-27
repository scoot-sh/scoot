"""Whether a program grows: what is counted of it, and the line drawn through the counts.
For hostile/soak.py and card/seat-soak.py."""
import collections, math, os, statistics, struct, time

def task(p, what, pick):
    n = 0
    for t in os.listdir(f"/proc/{p}/task"):
        try: n += pick(open(f"/proc/{p}/task/{t}/{what}").read())
        except OSError: pass
    return n
def heap(memory):
    """How many bytes of a heap of glibc's are in use, block by block; None when it changes meanwhile."""
    at = used = 0; size = lambda at: struct.unpack_from("<Q", memory, at + 8)[0]
    while at + 32 <= len(memory):
        n = size(at) & ~7
        if n < 32 or at + n > len(memory): return None
        if at + n + 16 > len(memory): return used # What is free at the top.
        if size(at + n) & 1: used += n
        at += n
    return used
def spare(p):
    """KB of its heap that a program has free and will use again: 2 MB of scoot's, in which a leak
    of 1 MB an hour would hide for two. 0 where its memory may not be read: only its parent's may."""
    for _ in range(5):
        here, room, dirty = False, [], 0
        for l in open(f"/proc/{p}/smaps"):
            w = l.split()
            if not w[0].endswith(":"):
                here = w[-1] == "[heap]"
                if here: room += [int(x, 16) for x in w[0].split("-")]
            elif here and w[0] in ("Private_Dirty:", "Swap:"): dirty += int(w[1])
        if not room: return 0
        try:
            with open(f"/proc/{p}/mem", "rb", 0) as f: f.seek(min(room)); used = heap(f.read(max(room) - min(room)))
        except OSError: return 0
        if used is not None: return max(dirty - used // 1024, 0)
        time.sleep(.1)
    return 0
def count(p):
    roll = dict(l.split(":")[:2] for l in open(f"/proc/{p}/smaps_rollup") if ":" in l and "kB" in l); kb = lambda k: int(roll.get(k, "0 kB").split()[0])
    own = kb("Private_Dirty") + kb("Swap"); own -= spare(p)
    kids = [int(k) for t in os.listdir(f"/proc/{p}/task") for k in open(f"/proc/{p}/task/{t}/children").read().split()]; dead = 0
    for k in kids:
        try: dead += open(f"/proc/{k}/stat").read().rsplit(")", 1)[1].split()[0] == "Z"
        except OSError: pass
    return {"own KB": own, "files": len(os.listdir(f"/proc/{p}/fd")), "threads": len(os.listdir(f"/proc/{p}/task")), "children": len(kids), "dead children": dead}
def work(p): return task(p, "schedstat", lambda s: int(s.split()[0])) / 1e6, task(p, "status", lambda s: int(s.split("\nvoluntary_ctxt_switches:")[1].split()[0]))
def counted(them, seconds=10, also=None):
    """Each of the programs NAME: PID, after so many seconds in which nothing is done."""
    before = {n: work(p) for n, p in them.items()}; time.sleep(seconds); got = {}
    for n, p in them.items():
        a, b = before[n], work(p); got[n] = count(p) | {"rest ms": round(b[0] - a[0], 2), "wakeups": b[1] - a[1], "pid": p}
    return got | (also or {})

# What is little enough to be no matter, for the second half as a whole.
ENOUGH = {"own KB": 256, "files": 1, "threads": 1, "children": 1, "dead children": 1, "rest ms": 2, "wakeups": 5, "processes": 1, "buffers": 1, "devices": 1}
def slope(y):
    """The middle of all slopes between two points, and how sure it is that there is one."""
    n = len(y); pairs = [(y[j] - y[i]) / (j - i) for i in range(n) for j in range(i + 1, n)]
    s = sum((d > 0) - (d < 0) for d in pairs); ties = sum(t * (t - 1) * (2 * t + 5) for t in collections.Counter(y).values())
    var = (n * (n - 1) * (2 * n + 5) - ties) / 18
    return statistics.median(pairs), (s - (s > 0) + (s < 0)) / math.sqrt(var) if var > 0 else 0.0

# Room that is kept for the largest so far comes in a few jumps, at any time, and ends; a
# leak goes on. So this many jumps of memory are taken out, each of so many KB between two
# counts, and what is left must be level. One jump more is growth.
JUMPS, JUMP = 3, 128
def level(y):
    """Memory without its largest jumps, nor what was there for one count only; and the jumps."""
    y, out = [min(y[max(0, i - 1):i + 2]) for i in range(len(y))], []
    while len(out) < JUMPS:
        rise, i = max((min(y[i:i + 3]) - max(y[max(0, i - 3):i]), i) for i in range(1, len(y)))
        if rise < JUMP: break
        y = y[:i] + [v - rise for v in y[i:]]; out.append(rise)
    return y, out

def judge(seen, an_hour=60, pace=10):
    """What grows, of counts taken so often an hour while it was used at `pace` times a person's.
    It has to rise for sure (Mann and Kendall's test, z over 3) and by enough to matter. Of
    memory the last two thirds count, of all else the second half."""
    bad, late = [], seen[len(seen) // 2:]
    print(f"{'':12} {'':14} {'first':>9} {'middle':>9} {'last':>9} {'an hour':>9} {'sure':>6}   a day of a person")
    for n in seen[-1]:
        for what in ENOUGH:
            if what not in seen[-1][n]: continue
            y = [s[n][what] for s in (seen[len(seen) // 3:] if what == "own KB" else late) if n in s]
            if len(y) < 5: continue
            a, b, jumps = y[0], y[-1], []
            if what == "own KB": y, jumps = level(y)
            m, z = slope(y); grows = z > 3 and max(m * (len(y) - 1), statistics.mean(y[-3:]) - statistics.mean(y[:3])) >= ENOUGH[what]
            print(f"{n:12} {what:14} {seen[0].get(n, {}).get(what, 0):9g} {a:9g} {b:9g} {m * an_hour:9.1f} {z:6.1f}   {m * an_hour * 24 / pace:+.1f}{'   GROWS' if grows else ''}{'   but for jumps of ' + ', '.join(map(str, jumps)) if jumps else ''}")
            if grows: bad.append(f"{n}: {what} grows")
        if len(pids := {s[n]["pid"] for s in seen if "pid" in s.get(n, {})}) > 1: bad.append(f"{n} was replaced {len(pids) - 1} times")
        # One or two that ended just now are no matter.
        if statistics.median(lying := [s[n].get("dead in use", 0) for s in late if n in s]) > 3: bad.append(f"{n}: up to {max(lying)} children that ended are not let go of while it is used")
    return bad
