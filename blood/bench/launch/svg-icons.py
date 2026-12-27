#!/usr/bin/env python3
# svg-icons.py PROBE RESVG FOLDER...: draws every SVG icon in the folders with both
# (PROBE is bench/probes/svg-probe built, RESVG the `resvg` command) and counts the icons
# that look different. Needs numpy and Pillow.
#
#   SIDES=16,24,...   sizes in pixels; the default is 16, 24, 32, 48 and 64 at scales 1, 1.5 and 2
#   EVERY=N           only each Nth icon
#   FROM=N            starting with the Nth of them
#   SHOW=N            names the N worst icons
#   ALL=1             also names those that are like Rust's picture drawn large and made small
#   KEEP=DIR          writes ours, Rust's and the difference of those side by side
#
# Edges may differ: both reckon them in steps of their own. An icon counts as different
# if a pixel is off by more than 48 of 255 where Rust's picture is even around it, or if
# the mean of 3 by 3 pixels is.
import concurrent.futures, hashlib, os, re, subprocess, sys, tempfile
import numpy as np
from PIL import Image

SIDES = [int(s) for s in os.environ.get("SIDES", "16,24,32,36,48,64,72,96,128").split(",")]
EVERY, SHOW, KEEP = int(os.environ.get("EVERY", 1)), int(os.environ.get("SHOW", 20)), os.environ.get("KEEP")
LIMIT = 48


def names(folders):
    seen, out = set(), []
    for folder in folders:
        for at, dirs, files in os.walk(folder):
            dirs.sort()
            for f in sorted(files):
                path = os.path.join(at, f)
                if not f.endswith(".svg") or not os.path.exists(path): continue
                key = hashlib.sha256(open(path, "rb").read()).digest()
                if key not in seen: seen.add(key); out.append(path)
    return out[int(os.environ.get("FROM", 0))::EVERY]


def uneven(path, side):
    """Whether resvg has to round the shorter side, and so stretches the picture."""
    head = re.search(r"<svg[^>]*>", open(path, encoding="utf-8", errors="replace").read(), re.S)
    of = lambda k: re.search(rf'\s{k}\s*=\s*["\']([^"\']*)', head[0]) if head else None
    size = [re.match(r"[\d.]+(?=(px)?$)", m[1]) if (m := of(k)) else None for k in ("width", "height")]
    if all(size): w, h = (float(m[0]) for m in size)
    elif of("viewBox"): w, h = map(float, re.split(r"[\s,]+", of("viewBox")[1].strip())[2:])
    else: return False
    short = side * min(w, h) / max(w, h)
    return abs(short - round(short)) > 0.01


def theirs(resvg, path, side, room):
    out = os.path.join(room, f"{os.getpid()}.png")
    r = subprocess.run([resvg, "--skip-system-fonts", "-w", str(side), "-h", str(side), path, out], capture_output=True, text=True)
    if r.returncode or not os.path.exists(out): return None
    im = np.asarray(Image.open(out).convert("RGBA")).astype(np.uint16)
    os.unlink(out)
    a = im[..., 3:4]
    im = np.concatenate([(im[..., :3] * a + 127) // 255, a], 2)
    full = np.zeros((side, side, 4), np.uint16)
    h, w = min(im.shape[0], side), min(im.shape[1], side)
    y, x = (side - h) // 2, (side - w) // 2
    full[y:y + h, x:x + w] = im[:h, :w]
    # Parts of a pixel are lost when it is put in the middle, so such icons are left out.
    return full, (side - h) % 2 or (side - w) % 2 or uneven(path, side)


def around(im, f):
    p = np.pad(im, ((1, 1), (1, 1), (0, 0)), "edge")
    n, m = im.shape[:2]
    return f(np.stack([p[1 + i:1 + i + n, 1 + j:1 + j + m] for i in (-1, 0, 1) for j in (-1, 0, 1)]), axis=0)


def judge(ours, rust):
    d = np.abs(ours.astype(int) - rust.astype(int)).max(2)
    even = (around(rust, np.max) - around(rust, np.min)).max(2) <= 16
    mean = np.abs(around(ours.astype(float), np.mean) - around(rust.astype(float), np.mean)).max(2)
    return int(((d > LIMIT) & even).sum() + (mean > LIMIT).sum()), int(d.max()), float(d.mean())


def batch(job):
    probe, resvg, paths = job
    found = []
    with tempfile.TemporaryDirectory(dir=os.environ.get("ROOM")) as room:
        raw = os.path.join(room, "raw")
        said = subprocess.run([probe, ",".join(map(str, SIDES)), "1", raw], input="\n".join(paths), capture_output=True, text=True)
        if said.returncode: return [(p, 0, "the probe ended", 0, 0, 0) for p in paths]
        lines = said.stdout.splitlines()
        with open(raw, "rb") as f:
            for i, line in enumerate(lines):
                path, side = paths[i // len(SIDES)], SIDES[i % len(SIDES)]
                ours = np.frombuffer(f.read(side * side * 4), np.uint8).reshape(side, side, 4)[..., [2, 1, 0, 3]].astype(np.uint16)
                why = line.split(f"{path} {side} ", 1)[1].split(" ", 1)[1]
                got = theirs(resvg, path, side, room)
                if got is None or why != "ok":
                    if got is not None: found.append((path, side, f"refused: {why}", 1 << 20 if got[0].any() else 0, 255, 0))
                    elif ours.any(): found.append((path, side, "Rust refuses it", 0, 0, 0))
                    continue
                rust, half = got
                if half: found.append((path, side, "not a square, and off by part of a pixel", 0, 0, 0)); continue
                bad, most, mean = judge(ours, rust)
                found.append((path, side, "", bad, most, mean))
                if bad:
                    # Lines far thinner than a pixel are lost in Rust's picture, but not in one eight times as large.
                    large = theirs(resvg, path, side * 8, room)[0].reshape(side, 8, side, 8, 4).mean((1, 3))
                    if not judge(ours, large)[0]: found[-1] += ("the same as Rust's own picture eight times as large, made small",)
                if bad and KEEP:
                    d = np.abs(ours.astype(int) - rust.astype(int)).astype(np.uint16); d[..., 3] = 255
                    show = lambda im: np.concatenate([im[..., :3] + (255 - im[..., 3:4]) * 200 // 255, np.full_like(im[..., 3:4], 255)], 2)
                    im = Image.fromarray(np.concatenate([show(ours), show(rust), d], 1).clip(0, 255).astype(np.uint8))
                    im.resize((im.width * 4, im.height * 4), 0).save(os.path.join(KEEP, f"{side}-{os.path.basename(path)}.png"))
    return found


def main():
    probe, resvg, *folders = sys.argv[1:]
    paths = names(folders)
    jobs = [(probe, resvg, paths[i:i + 40]) for i in range(0, len(paths), 40)]
    rows = []
    with concurrent.futures.ProcessPoolExecutor(int(os.environ.get("JOBS", 3))) as pool:
        for r in pool.map(batch, jobs): rows += r
    print(f"{len(paths)} icons")
    for side in SIDES:
        mine = [r for r in rows if r[1] == side and not r[2]]
        if mine: print(f"{side:4} px: {len(mine)} held against Rust, {sum(r[3] > 0 for r in mine)} different, mean difference {sum(r[5] for r in mine) / len(mine):.3f} of 255")
    for what in sorted({r[2] for r in rows if r[2]}): print(f"{what}: {len({r[0] for r in rows if r[2] == what})} icons")
    worst = {}
    for r in rows:
        if r[3] and r[3] / max(r[1], 1) ** 2 > worst.get(r[0], (0,))[0]: worst[r[0]] = (r[3] / max(r[1], 1) ** 2, r[1], r[3], r[4], r[2])
    odd = {r[0] for r in rows if r[3] and len(r) == 6}
    print(f"{len(worst)} icons differ at some size; {len(worst) - len(odd)} of them are the same as Rust's own picture drawn eight times as large and made small")
    if not os.environ.get("ALL"): worst = {p: w for p, w in worst.items() if p in odd}
    for path, w in sorted(worst.items(), key=lambda x: -x[1][0])[:SHOW]: print(f"  {w[1]} px, {w[2]} pixels, up to {w[3]} {w[4]} {path}")


    # Of thousands of icons, one in a hundred may look different; none at all was not looked at.
    if not any(not r[2] for r in rows): print("no icon was held against Rust: proves nothing"); return 75
    return int(len(odd) * 100 > len(paths))


if __name__ == "__main__": sys.exit(main())
