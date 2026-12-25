#!/usr/bin/env python3
"""typing-cost.py ROUNDS NAME=SCOOT...: what it costs to have text typed, on a German keyboard.

For each scoot, headless and with a foot that throws all of it away: the time of a
request for one sign (the first such, and the middle of 200 later ones) and of 5,000
signs at once, for plain letters, for signs behind AltGr and for accents; and the
memory at the start and at the end. A program that refuses the text has no number.
"""
import re, statistics, sys, time, typing as _
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import importlib.util
spec = importlib.util.spec_from_file_location("boards", __file__.rsplit("/", 1)[0] + "/typing-signs.py"); boards = importlib.util.module_from_spec(spec); spec.loader.exec_module(boards)

def memory(pid): return int(re.search(r"^Private_Dirty:\s+(\d+)", open("/proc/%d/smaps_rollup" % pid).read(), re.M).group(1))

def once(scoot):
    s = boards.Session(scoot, ("de", "de", "", "", 0, "")); out = {}
    def ask(text):
        t = time.perf_counter(); a = s.ask({"type": "type", "text": text}); t = (time.perf_counter() - t) * 1e6
        return None if a["type"] == "error" else t
    try:
        out["memory at the start, KiB"] = memory(s.p.pid)
        for what, text in [("letters", "abcdefghij"), ("AltGr", "@{[]}\\~|€µ"), ("accents", "éèêáàâíìîó")]:
            out[what + ", the first, us"] = ask(text[0])
            some = [ask(text[0]) for _ in range(200)]
            out[what + ", one, us"] = None if None in some else statistics.median(some)
            time.sleep(.3); out[what + ", 5000, us"] = ask(text * 500); time.sleep(.5)
        out["memory at the end, KiB"] = memory(s.p.pid)
    finally: s.close()
    return out

if __name__ == "__main__":
    all_ = {a.split("=", 1)[0]: [] for a in sys.argv[2:]}
    for _ in range(int(sys.argv[1])):
        for a in sys.argv[2:]: name, path = a.split("=", 1); all_[name].append(once(path))
    print("%-28s" % "" + "".join("%12s" % n for n in all_))
    for key in next(iter(all_.values()))[0]:
        print("%-28s" % key + "".join("%12s" % ("-" if any(r[key] is None for r in runs) else "%.0f" % statistics.median(r[key] for r in runs)) for runs in all_.values()))
