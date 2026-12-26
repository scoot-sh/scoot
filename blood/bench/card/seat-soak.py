#!/usr/bin/env python3
"""seat-soak.py SCOOT ROUNDS [OUT] [--rust]: does scoot --tty grow by screens, terminals and devices
that come and go? On the pretended machine of standin/ (see seat.py for STANDIN_SO and MSG)
with a terminal, and with APPS, a folder of programs, also the bar, wallpaper and notifier.

Each round has some 60 of these: a screen plugged, pulled out, or another in its place, the
session left for another terminal and taken again, a mouse, pen or keyboard that goes and
comes, a flip that is refused, screens turned off and on, windows opened and closed, moves,
clicks, swipes and commands. Then all is as it was before, and each program is counted
(../growth.py) over 4 s. A person does that much in some ten minutes. OUT keeps a line for
each round. It ends with 1 if anything grows, or a program ended. SEED draws another order.
With --rust the card refuses nothing and loses no answer, after which a screen of its stays
dark (RUST-BUGS.md, A6), the session does not leave again within half a second of its
return, it may be told a second time of screens, and what it asks of a card
that is another session's is only said."""
import json, os, random, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[1:1] = [HERE + "/standin", HERE + "/.."]
RUST = "--rust" in sys.argv; sys.argv = [a for a in sys.argv if a != "--rust"]
if len(sys.argv) not in (3, 4): sys.exit(__doc__)
from growth import count, counted, judge
from machine import Connector, modes
from room import Failed, Room

R = random.Random(int(os.environ.get("SEED", "1"))); ROUNDS = int(sys.argv[2]); OUT = open(sys.argv[3], "w") if len(sys.argv) == 4 else None
FONT = os.environ.get("SCOOT_TEST_FONTS", "") + "/dejavu/DejaVuSans.ttf"; APPS = os.environ.get("APPS")
SCREENS = {"eDP-1": "1366x768*", "DP-1": "1280x720* 1024x768", "HDMI-A-1": "1024x768* 800x600"}

def inside(p, name):
    """The program itself, in the box that p is."""
    todo = [p.pid]
    while todo:
        k = todo.pop()
        try:
            if os.path.basename(os.readlink(f"/proc/{k}/exe")).strip(".").startswith(name): return k
            todo += [int(x) for x in open(f"/proc/{k}/task/{k}/children").read().split()]
        except OSError: pass
    return None

def main():
    r = Room(sys.argv[1], config='[binds]\n"super+F1" = "spawn true"\n', 
        connectors=[Connector(70 + 12 * i, name[:-2], 1, 7, modes(text)) for i, (name, text) in enumerate(SCREENS.items())])
    m, them, windows, done, missed, since = r.machine, {}, [], 0, 0, [0]
    # The pages of a program that was only just copied here count as its own until they are on the disk.
    os.sync()
    r.foot("home"); them["scoot"] = r.pid()
    def run(name, *words):
        p = r.box("env", "WAYLAND_DISPLAY=wayland-1", "SCOOT_SOCKET=" + r.socket, f"XDG_STATE_HOME={r.dir}/state", f"XDG_CACHE_HOME={r.dir}/cache", *words, log=name + ".log"); r.others.append(p); return p
    if APPS:
        if not os.path.exists(FONT): sys.exit("SCOOT_TEST_FONTS has no " + FONT)
        open(r.dir + "/config/scoot/bar.toml", "w").write('left = ["workspaces"]\ncenter = ["window-title"]\nright = ["clock"]\n')
        for name, more in (("scootbar", ["--font", FONT]), ("scootbg", [])):
            p = run(name, f"{APPS}/{name}", "daemon", *more); them[name] = r.until(lambda: inside(p, name), name + " is there")
        time.sleep(1)
        if run("set", APPS + "/scootbg", "set", "#304060").wait(5): raise Failed("no wallpaper")
    def shut():
        # Killed before its box is made, a terminal would live on without one.
        p = windows.pop(); r.until(lambda: inside(p, "foot") or p.poll() is not None, "a terminal is there", 20); r.kill(p)
    def rest():
        nonlocal missed
        m.stuck = False; m.faults.clear()
        if not m.active: m.back(); since[0] = time.time(); time.sleep(.3 * RUST)
        for name, text in SCREENS.items(): m.plug(name, text)
        for n in range(4): m.plug_device(n)
        time.sleep(.3); m.feel(802, 2, i=(3, 0)); m.pen(601, .5, .5, 0); m.button(0x110, False)
        while windows: shut()
        for again in range(3 * RUST):
            try: r.until(lambda: len(r.outputs()) == 3, "", 2); break
            except Failed: missed += 1; m.tell()
        r.until(lambda: len(r.outputs()) == 3, f"all of {[c.name for c in m.connectors if c.plugged]} are there again, not only {[o['name'] for o in r.outputs()]}"); r.msg("output-power", "all", "on")
        try: r.until(lambda: len(r.windows()) == 1, "", 20)
        except Failed: raise Failed(f"not one window is left, but {r.windows()}; running: {[p.args[-3:] for p in r.others if p.poll() is None]}")
        m.point(300, 300); time.sleep(1.5)
    def step():
        what, c = R.randrange(16), R.choice(m.connectors)
        if RUST and what in (6, 7): return
        if what == 0 and m.active and (not RUST or time.time() - since[0] > .5): m.away(); r.until(lambda: not m.owed, "it lets go")
        elif what in (1, 2) and not m.active: m.back(); since[0] = time.time()
        elif what == 3: m.unplug(c.name) if c.plugged else m.plug(c.name)
        elif what == 4: m.plug(c.name, R.choice(["1280x720* 1024x768", "800x600*", "1366x768*", "640x480@75* 1024x768"]))
        elif what == 5 and (o := r.outputs()): r.msg("output-power", R.choice(o)["id"], R.choice(["on", "off"]))
        elif what == 6: m.refuse(R.choice(["PAGE_FLIP", "SETCRTC"]), R.choice([16, 12]), R.randrange(1, 4))
        elif what == 7: m.stuck = not m.stuck
        elif what == 8: m.tap(R.choice([30, 48, 28]))
        elif what == 9: m.click()
        elif what == 10: m.swipe(R.choice([3, 4]), [(R.uniform(-90, 90), R.uniform(-90, 90))] * 3)
        elif what == 11: m.pen(R.choice([600, 601, 602, 603]), R.random(), R.random(), R.randrange(2), R.randrange(2), 0x14b, R.randrange(2), 0x1fc, .5)
        elif what == 12: n = R.randrange(4); m.plug_device(n) if m.devices[n][0] in m.gone else m.unplug_device(n)
        elif what == 13:
            if windows and R.random() < .5: shut()
            elif len(windows) < 2: windows.append(r.box("env", "WAYLAND_DISPLAY=wayland-1", "foot", "sh", "-c", "ls /; exec cat"))
        elif what == 14: r.msg("key", "super+F1")
        else: m.move(R.uniform(-900, 900), R.uniform(-500, 500))
        time.sleep(R.choice([0, .002, .01, .03, .1]))
    seen, bad, begun = [], [], time.time()
    try:
        rest()
        for k in range(ROUNDS):
            for _ in range(60): step(); done += 1
            left = {n: count(p)["dead children"] for n, p in them.items()}; rest(); s = counted(them, 4, {"the machine": {"buffers": len(m.buffers), "devices": len(m.opened), "files": len(os.listdir("/proc/self/fd"))}})
            for n in left: s[n]["dead in use"] = left[n]
            seen.append(s)
            if OUT: OUT.write(json.dumps({"round": k, "at": round(time.time() - begun)} | s) + "\n"); OUT.flush()
            print(k, " ".join(f"{n}={s[n]['own KB']}K/{s[n]['files']}f/{s[n]['children']}c/{left[n]}z/{s[n]['rest ms']}ms" for n in them), *(f"{v} {k}" for k, v in s["the machine"].items()), flush=True)
            if m.wrong and not RUST: raise Failed("; ".join(dict.fromkeys(m.wrong)))
    except (Failed, OSError, TypeError, subprocess.TimeoutExpired) as e: print(r.waits()[:3000]); bad.append(f"after {len(seen)} rounds: {e}"); print(r.log()[-1500:], *m.log[-int(os.environ.get("LINES", 40)):], sep="\n")
    if len(seen) >= 10: bad += judge(seen, len(seen) * 3600 / (time.time() - begun), 10 * len(seen) * 60 / (time.time() - begun))
    if m.wrong: print("asked wrongly:", "; ".join(dict.fromkeys(m.wrong)))
    if os.environ.get("FILES"): print(*sorted(os.readlink(f"/proc/self/fd/{f}") for f in os.listdir("/proc/self/fd") if os.path.lexists(f"/proc/self/fd/{f}")), sep="\n")
    print(f"done: {done} things in {len(seen)} rounds" + f"; screens missed {missed} times" * bool(missed)); r.clear()
    print("\n".join("BAD " + b for b in bad) or "ok: nothing grows"); sys.exit(bool(bad))
main()
