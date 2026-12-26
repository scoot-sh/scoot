#!/usr/bin/env python3
"""launch-icons.py RUST BLOOD SVG...: how far Blood's drawing of each SVG icon is
from resvg's. Both launchers show the icons in rows, at three scales; for every
icon the mean and the largest difference of its square's channels, of 255.
SCOOT names the compositor, PANEL_FONT a font; KEEP a folder for the pictures."""
import os, re, shutil, subprocess, sys, tempfile, time
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from verdict import there
rust, blood, files = sys.argv[1], sys.argv[2], [os.path.abspath(f) for f in sys.argv[3:]]
there(rust, blood)
S = os.path.expanduser(os.environ.get("SCOOT", "~/bar-rust-target/release/scoot")); KEEP = os.environ.get("KEEP")
top = tempfile.mkdtemp(prefix="blood-panel-icons-")
for d in ("run", "cfg/scoot", "data/applications", "state", "cache"): os.makedirs(top + "/" + d)
os.chmod(top + "/run", 0o700); open(top + "/cfg/scoot/config.toml", "w").close()
open(top + "/cfg/scoot/launch.toml", "w").write("rows = %d\n" % 14)
env = {"HOME": top, "PATH": os.environ["PATH"], "XDG_RUNTIME_DIR": top + "/run", "XDG_CONFIG_HOME": top + "/cfg", "XDG_DATA_HOME": top + "/data", "XDG_DATA_DIRS": top + "/none", "XDG_STATE_HOME": top + "/state", "XDG_CACHE_HOME": top + "/cache"}
sock = top + "/run/ipc.sock"; none = open(os.devnull, "w")
scoot = subprocess.Popen([S, "--headless", "--width", "2000", "--height", "1400", "--socket", sock], env=env, stdout=none, stderr=none)
def msg(*a): subprocess.run([S, "msg"] + list(a), env=dict(env, SCOOT_SOCKET=sock), capture_output=True)
def pixels(path): return subprocess.run(["magick", path, "-depth", "8", "rgb:-"], capture_output=True).stdout
total = {}; drawn = set()
try:
    while not os.path.exists(sock): time.sleep(.05)
    time.sleep(.5); display = [f for f in os.listdir(top + "/run") if re.match(r"wayland-\d+$", f)][0]
    for scale in (1, 2, 3):
        msg("output-scale", "1", str(scale)); time.sleep(.4)
        for at in range(0, len(files), 13):
            shutil.rmtree(top + "/data/applications"); os.makedirs(top + "/data/applications")
            # The first row is the chosen one.
            some = files[at:at + 13]
            for i, f in enumerate([None] + some): open(top + "/data/applications/a%02d.desktop" % i, "w").write("[Desktop Entry]\nType=Application\nName=%c\nExec=true\n%s" % (chr(65 + i), "Icon=%s\n" % f if f else ""))
            shots = []
            for who, prog in (("rust", rust), ("blood", blood)):
                p = subprocess.Popen([prog, "--font", os.environ["PANEL_FONT"]], env=dict(env, WAYLAND_DISPLAY=display), stderr=none)
                time.sleep(.5); path = top + "/%s-%d-%d.png" % (who, scale, at)
                msg("wait-idle", "--quiet-ms", "100", "--timeout-ms", "3000"); msg("screenshot", "--no-cursor", "--out", path)
                msg("key", "Escape")
                try: p.wait(5)
                except subprocess.TimeoutExpired: p.kill(); p.wait(); sys.exit(who + "'s launcher does not close")
                shots.append(pixels(path))
                if KEEP: os.makedirs(KEEP, exist_ok=True); shutil.copy(path, KEEP)
            a, b = shots; W = 2000
            # Rows are found by the difference between a run with icons and what is known of the layout.
            em = 14 * scale; rows = [y for y in range(1400)]
            left = next(x for x in range(W) if a[(700 * W + x) * 3:(700 * W + x) * 3 + 3] != a[(700 * W) * 3:(700 * W) * 3 + 3])
            x0, x1 = left + 14 * scale, left + 42 * scale
            row = 23 * scale
            first = next(y for y in range(1400) if a[(y * W + left + 60 * scale) * 3:(y * W + left + 60 * scale) * 3 + 3] != a[0:3])
            for i, f in enumerate(some):
                y0 = first + 40 * scale + (i + 1) * row
                off = [abs(a[(y * W + x) * 3 + c] - b[(y * W + x) * 3 + c]) for y in range(y0, y0 + row) for x in range(x0, x1) for c in range(3)]
                inside = [bytes(a[(y * W + x0) * 3:(y * W + x1) * 3]) for y in range(y0, y0 + row)]
                if len(set(inside)) > 1: drawn.add(f)
                total.setdefault(f, []).append((sum(off) / len(off), max(off)))
finally:
    scoot.terminate(); scoot.wait(); shutil.rmtree(top, ignore_errors=True)
for f, v in sorted(total.items(), key=lambda k: -max(m for m, _ in k[1])): print("%-46s %s" % (os.path.basename(f), "  ".join("%6.2f %3d" % x for x in v)))
for f in files:
    if f not in drawn: print("nothing is drawn for", f)
far = [f for f, v in total.items() if max(m for m, _ in v) > 4]
if far: print("another picture:", *far)
sys.exit(1 if far else 75 if len(drawn) < len(files) or not files else 0)
