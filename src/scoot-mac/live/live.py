#!/usr/bin/env python3
"""live.py SCOOT_MAC PICTURES: plays with scoot-mac on a real Mac and asks the window server what came of it.

It opens windows of its own and moves every window of every program, so it asks for
SCOOT_LIVE=yes: for a build machine, not for the Mac you work on. All else about tiling
is tested on Linux, in scoot-tiler."""
import os, signal, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
failed = []


def say(ok, what):
    print(("ok   " if ok else "FAIL ") + what, flush=True)
    if not ok:
        failed.append(what)


class Seen:
    def __init__(self, hands):
        self.panes, self.rings = {}, []
        self.order = []
        for line in subprocess.run([hands, "seen"], capture_output=True, text=True, check=True).stdout.splitlines():
            part = line.split("\t")
            if part[0] == "screen":
                self.screen = (0, 0, *(int(n) for n in part[1].split()))
                self.usable = tuple(int(float(n)) for n in part[2].split())
                self.front = int(part[3].split()[1])
                continue
            at = tuple(int(n) for n in part[3].split())
            if part[1] == "0" and part[2][:-1] in ("red", "green", "wide"):
                self.panes[part[2]] = at
                self.order.append(part[2])

    def shown(self, name):
        x, y, w, h = self.panes[name]
        _, _, sw, sh = self.screen
        return max(0, min(x + w, sw) - max(x, 0)), max(0, min(y + h, sh) - max(y, 0))

    def visible(self):
        return sorted(n for n in self.panes if min(self.shown(n)) > 40)


class Scoot:
    def __init__(self, program, *args):
        self.p = subprocess.Popen([program, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)

    def tell(self, line):
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()

    def windows(self):
        self.tell("windows")
        out = []
        while line := self.p.stdout.readline().strip("\n"):
            number, _app, at, keyboard = line.split("\t")
            place, size = at.split(" ")
            out.append((*(int(n) for n in place.split(",")), *(int(n) for n in size.split("x")), keyboard == "focused"))
        return out


def settle(hands, scoot, limit=5.0):
    """How long until what is seen is what was asked for."""
    start, seen = time.monotonic(), None
    while time.monotonic() - start < limit:
        seen = Seen(hands)
        # macOS keeps a title bar above the Dock: a hidden window counts by what shows across.
        level = lambda r: (r[0], 0, *r[2:]) if r[0] >= seen.screen[2] - 1 or r[0] + r[2] <= 1 else tuple(r)
        want = sorted(level(w[:4]) for w in scoot.windows())
        have = sorted(level(r) for r in seen.panes.values())
        if len(want) == len(have) and all(abs(a - b) <= 2 for w, h in zip(want, have) for a, b in zip(w, h)):
            return (time.monotonic() - start) * 1000, seen
    print("     asked", want, "\n     seen ", have)
    return None, seen


def main():
    if os.environ.get("SCOOT_LIVE") != "yes":
        sys.exit(__doc__)
    program, pictures = sys.argv[1:3]
    signal.alarm(150)  # It takes one.
    os.makedirs(pictures, exist_ok=True)
    hands = os.path.join(pictures, "hands")
    subprocess.run(["xcrun", "clang", "-fobjc-arc", os.path.join(HERE, "hands.m"), "-framework", "AppKit", "-o", hands], check=True)
    picture = lambda name: subprocess.run(["screencapture", "-x", os.path.join(pictures, name + ".png")], check=False)
    panes = {}
    for name, *more in (("red", "2"), ("green", "2"), ("wide", "1", "600")):
        panes[name] = subprocess.Popen([hands, "panes", name, *more], stdin=subprocess.PIPE, text=True, bufsize=1)
        time.sleep(1)
    names = ["green1", "green2", "red1", "red2", "wide1"]
    try:
        picture("before")
        scoot = Scoot(program)
        time.sleep(2)
        ms, seen = settle(hands, scoot)
        say(ms is not None and sorted(seen.panes) == names, "takes the five windows that are open")
        picture("tiled")
        peek = [(n, seen.shown(n)) for n in names if n not in seen.visible()]
        say(all(s[0] <= 1 for _, s in peek), f"hidden windows show a point at most: {peek}")

        times = []
        for line in ["focus-column left"] * 4 + ["focus-column right"] * 3 + ["move-column left", "cycle-column-width", "cycle-column-width", "consume-or-expel left", "focus-window down", "focus-window up", "toggle-maximize", "toggle-maximize"]:
            scoot.tell(line)
            ms, seen = settle(hands, scoot)
            time.sleep(0.15)
            seen = Seen(hands)
            focused = [w[:4] for w in scoot.windows() if w[4]]
            top = seen.panes[seen.order[0]]
            right = ms is not None and len(focused) == 1 and all(abs(a - b) <= 2 for a, b in zip(focused[0], top))
            say(right, f"{line}: {'never' if ms is None else round(ms)} ms, {seen.visible()} seen, {seen.order[0]} in front")
            if ms is not None:
                times.append(ms)
        if times:
            print(f"     settled in {min(times):.0f} to {max(times):.0f} ms, half of them within {sorted(times)[len(times) // 2]:.0f}")
        picture("moved")

        scoot.tell("focus-workspace down")
        ms, seen = settle(hands, scoot)
        say(ms is not None and not seen.visible(), f"an empty workspace shows no window: {seen.visible()}")
        picture("empty")
        scoot.tell("focus-workspace up")
        ms, seen = settle(hands, scoot)
        say(ms is not None and seen.visible(), f"and back: {seen.visible()}")

        # A program that hangs holds up no other.
        os.kill(panes["red"].pid, signal.SIGSTOP)
        slow = []
        for line in ["focus-workspace down", "focus-workspace up"] * 2:
            start = time.monotonic()
            scoot.tell(line)
            scoot.windows()
            slow.append((time.monotonic() - start) * 1000)
        say(max(slow) < 100, f"answers while a program hangs: {max(slow):.0f} ms")
        # Nor does it take the keyboard once it wakes, if the user has gone on.
        for line in ["focus-column left"] * 4 + ["focus-column right"] * 4:
            scoot.tell(line)
            time.sleep(0.05)
        keyboard = [w for w in scoot.windows() if w[4]]
        os.kill(panes["red"].pid, signal.SIGCONT)
        time.sleep(1)
        say(keyboard == [w for w in scoot.windows() if w[4]], f"and does not take the keyboard when it goes on: {keyboard}")
        ms, seen = settle(hands, scoot, 10)
        say(ms is not None, "and that program's windows follow once it goes on")

        press = lambda name, key: (panes[name].stdin.write(key), panes[name].stdin.flush())
        press("green", "c")
        time.sleep(1)
        ms, seen = settle(hands, scoot)
        say(ms is not None and sorted(seen.panes) == ["green1", "red1", "red2", "wide1"], "closes the gap when a window closes")
        press("red", "m")
        time.sleep(2)
        say(len(scoot.windows()) == 3, "a window in the Dock is not tiled")
        press("red", "u")
        time.sleep(2)
        ms, seen = settle(hands, scoot)
        say(ms is not None and len(seen.panes) == 4, "and is once it is back")
        focused = [w[:4] for w in scoot.windows() if w[4]]
        say(len(focused) == 1 and all(abs(a - b) <= 2 for a, b in zip(focused[0], seen.panes[seen.order[0]])), f"with the keyboard where it is: {seen.order[0]}")

        def used():
            took, kib = subprocess.run(["ps", "-o", "time=,rss=", "-p", str(scoot.p.pid)], capture_output=True, text=True, check=True).stdout.split()
            m, s = took.split(":")
            return float(m) * 60 + float(s), int(kib) / 1024

        before, _ = used()
        time.sleep(10)
        after, mib = used()
        footprint = subprocess.run(["footprint", str(scoot.p.pid)], capture_output=True, text=True, check=False).stdout
        own = next((line.strip() for line in footprint.splitlines() if "Footprint" in line), "?")
        say(after - before <= 0.02, f"idle for 10 s: {(after - before) * 1000:.0f} ms of processor time; {mib:.0f} MiB with what all programs share; {own}")

        scoot.tell("focus-workspace down")
        settle(hands, scoot)
        press("red", "h")
        time.sleep(1)
        say(len(scoot.windows()) == 2, "the windows of a hidden program are not tiled")
        # As the Dock and logging out do.
        bundle = program.split("/Contents/")[0]
        subprocess.run(["osascript", "-e", f'tell application "{bundle}" to quit'], check=False, timeout=10)
        say(scoot.p.wait(5) == 0, "quits when macOS asks it to")
        press("red", "s")
        time.sleep(1)
        seen = Seen(hands)
        say(len(seen.visible()) == 4, f"leaves every window where it can be seen: {seen.panes}")

        scoot = Scoot(program)
        time.sleep(2)
        settle(hands, scoot)
        scoot.tell("focus-workspace down")
        settle(hands, scoot)
        scoot.p.kill()
        scoot.p.wait()
        say(not Seen(hands).visible(), "killed with all windows hidden")
        subprocess.run([program, "rescue"], check=True, timeout=20)
        time.sleep(0.5)
        seen = Seen(hands)
        say(len(seen.visible()) == 4, f"rescue brings all back: {seen.panes}")
        picture("rescued")
    finally:
        for p in panes.values():
            p.kill()
    sys.exit(f"{len(failed)} failed" if failed else 0)


main()
