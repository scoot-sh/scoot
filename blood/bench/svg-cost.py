#!/usr/bin/env python3
# svg-cost.py PROBE RESVG LIST: what drawing an SVG icon costs, in Rust and in Blood by
# turns, each icon in a new process as when a launcher starts. LIST has a file a line.
#
#   SIDES=16,64    sizes in pixels
#   ROUNDS=3       the fastest of so many counts
#
# Time is what each program says it needed to read and draw the file, without starting
# and without writing the picture. Memory is the peak of the process, less that of the
# same process with an empty drawing. Needs GNU time.
import os, re, subprocess, sys, tempfile

SIDES = [int(s) for s in os.environ.get("SIDES", "16,24,48,128").split(",")]
ROUNDS = int(os.environ.get("ROUNDS", 3))


def ran(args, text=""):
    """What it says, and its peak in KB. `time` is small, so its own size does not hide that."""
    with tempfile.NamedTemporaryFile() as peak:
        r = subprocess.run(["time", "-f", "%M", "-o", peak.name, *args], input=text, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        return r.stdout, int(open(peak.name).read().split()[-1])


def blood(probe, path, side):
    said, peak = ran([probe, str(side), "1", "-"], path)
    return int(said.rsplit(" ", 2)[1] if said.endswith(" ok\n") else said.split(f"{path} {side} ")[1].split()[0]) / 1000, peak


def rust(resvg, path, side, out):
    said, peak = ran([resvg, "--perf", "--skip-system-fonts", "-w", str(side), "-h", str(side), path, out])
    took = {k: float(v) for k, v in re.findall(r"^([\w ]+): ([\d.]+)ms", said, re.M)}
    return 1000 * sum(v for k, v in took.items() if k not in ("Reading", "Saving")), peak


def main():
    probe, resvg, names = sys.argv[1:]
    paths = open(names).read().split("\n")[:-1]
    with tempfile.TemporaryDirectory() as room:
        empty, out = os.path.join(room, "empty.svg"), os.path.join(room, "out.png")
        open(empty, "w").write('<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>')
        print("times in microseconds, memory in KB; Rust, then Blood")
        for side in SIDES:
            base = [min(f()[1] for _ in range(5)) for f in (lambda: rust(resvg, empty, 1, out), lambda: blood(probe, empty, 1))]
            rows = []
            for p in paths:
                both = [(rust(resvg, p, side, out), blood(probe, p, side)) for _ in range(ROUNDS)]
                (rt, rm), (bt, bm) = [[min(b[i][k] for b in both) for k in (0, 1)] for i in (0, 1)]
                rows.append((rt, bt, max(rm - base[0], 0), max(bm - base[1], 0), p))
            n = len(rows)
            half = lambda i: sorted(r[i] for r in rows)[n // 2]
            print(f"{side:4} px, {n} icons: median {half(0):.0f} {half(1):.0f}, all {sum(r[0] for r in rows):.0f} {sum(r[1] for r in rows):.0f}, slowest {max(r[0] for r in rows):.0f} {max(r[1] for r in rows):.0f}, Blood slower in {sum(r[1] > r[0] for r in rows)}")
            print(f"         memory median {half(2)} {half(3)}, most {max(r[2] for r in rows)} {max(r[3] for r in rows)}, Blood more in {sum(r[3] > r[2] for r in rows)}; an empty drawing {base[0]} {base[1]}")
            for r in sorted(rows, key=lambda r: r[0] / r[1])[:3]: print(f"         {r[0]:.0f} {r[1]:.0f} us {r[4]}")
            for r in sorted(rows, key=lambda r: r[2] - r[3])[:2]: print(f"         {r[2]} {r[3]} KB {r[4]}")


if __name__ == "__main__": main()
