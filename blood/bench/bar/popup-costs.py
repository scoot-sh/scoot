"""popup-costs.py DIR RUST_BAR BLOOD_BAR SCOOT OLD_BLOOD_BAR: what popups cost the bar:
memory (PSS) before one was ever opened, with one open and after it closed; and
processor time to open and close one, to move the pointer over its rows, and to
do nothing with it open. OLD is the Blood bar from before it had popups. The bars
take turns, ROUNDS times; the middle of all rounds is told."""
import os, statistics, time
import popups
from popup_scenes import SOUND, config

ROUNDS = int(os.environ.get("ROUNDS", 5))
BARS = {"rust": popups.RUST, "blood": popups.BLOOD, "old": popups.ONLY[0]}
seen = {}


def kb(pid):
    for line in open(f"/proc/{pid}/smaps_rollup"):
        if line.startswith("Pss:"):
            return int(line.split()[1])


def cpu(pid):
    """Microseconds on a processor so far."""
    return int(open(f"/proc/{pid}/schedstat").read().split()[0]) / 1000


def wakes(pid):
    return sum(int(l.split()[1]) for l in open(f"/proc/{pid}/status") if "ctxt_switches" in l)


def note(bar, what, value):
    seen.setdefault((what, bar), []).append(value)


def one(bar, exe):
    r = popups.Run("rust", "1", "costs")
    r.exe = exe
    try:
        # The old one knows no popup to bind.
        r.config(config('["volume"]', more="\n[volume]\nmax-volume = 150\n" if bar == "old" else SOUND))
        r.play_sound()
        r.start(1.5)
        pid = r.daemon.pid
        note(bar, "memory, never opened (KB)", kb(pid))
        if bar == "old":
            return
        r.click("volume", "right")
        time.sleep(0.6)
        note(bar, "memory, open (KB)", kb(pid))
        at, times = cpu(pid), wakes(pid)
        time.sleep(3)
        note(bar, "3 s open and still (us)", cpu(pid) - at)
        note(bar, "3 s open and still (wakes)", wakes(pid) - times)
        x, low, _ = r.module("volume")
        time.sleep(0.2)
        at = cpu(pid)
        for i in range(200):
            r.scoot("pointer", "move", x + i % 7, low + (6 + 27 * 2 + 9 if i % 2 else 12))
        time.sleep(0.2)
        note(bar, "a move that lights a row or puts it out (us)", (cpu(pid) - at) / 200)
        at = cpu(pid)
        for i in range(200):
            r.scoot("pointer", "move", x + i % 40, low + 12)
        time.sleep(0.2)
        note(bar, "a move that changes nothing (us)", (cpu(pid) - at) / 200)
        r.key("Escape")
        r.away()
        time.sleep(0.6)
        note(bar, "memory, closed (KB)", kb(pid))
        x, low, top = r.module("volume")
        time.sleep(0.2)
        at = cpu(pid)
        for i in range(40):
            r.scoot("pointer", "click", x, (low + top) // 2, "right")
            time.sleep(0.05)
            r.scoot("key", "Escape")
            time.sleep(0.05)
        note(bar, "open and close (us)", (cpu(pid) - at) / 40)
        note(bar, "memory, closed 41 times (KB)", kb(pid))
    finally:
        r.end()


def rounds():
    for _ in range(ROUNDS):
        for bar, exe in BARS.items():
            one(bar, exe)


os.makedirs(popups.DIR, exist_ok=True)
popups.on_a_screen(rounds)
print("load", *os.getloadavg())
for (what, bar), values in sorted(seen.items()):
    print(f"{what:48} {bar:6} {statistics.median(values):9.0f}   {' '.join(f'{v:.0f}' for v in values)}")
