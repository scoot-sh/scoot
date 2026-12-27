"""popup-kinds.py DIR RUST_BAR BLOOD_BAR SCOOT [OLD_BLOOD_BAR]: microseconds of processor
time that each kind of popup costs a bar that has shown none yet: its first opening,
closing, the second opening, and the pointer from row to row; the same for a tooltip and
a toast. By wifi.sh, on made-up WiFi: the list of networks, and that module's tooltip. The bars take turns, ROUNDS times. What was measured is kept in DIR/kinds.json
and added to, so that many short runs make one long one."""
import json, math, os, statistics, sys, time
import popups, shipped
from popup_scenes import HERE, ITEM, KEEPER, SOUND, WATCHER, Logind, config, entry, item
from popup_wifi import air

BARS = dict([("rust", popups.RUST), ("blood", popups.BLOOD)] + [("old", x) for x in popups.ONLY[:1]])
shipped.start({**BARS, "scoot": popups.SCOOT}, save=popups.DIR + "/kinds.json")


def cpu(pid):
    return time.clock_gettime((~pid << 3) | 2) * 1e6


def volume(r):
    r.config(config('["volume"]'))
    r.play_sound()
    return "right"


def power(r):
    r.config(config('["power"]', more='[power]\non-click = "popup"\nlock-command = ["true"]\nlogout-command = ["true"]\n'))
    r.fake("logind", "system", serve=Logind()).own("org.freedesktop.login1")
    return "left"


def tray(r):
    r.app = r.fake("app", objects=item())
    r.app.menu = entry(0, None, [entry(i, f"Row {i}") for i in range(1, 6)])
    r.config(config('["tray"]', more=""))
    return "right"


def network(r):
    # The kernel forgets what it heard 30 s ago.
    air("scan")
    r.config(config('["network"]', more='[network]\non-click = "popup"\n'))
    return "left"


def wifi_tip(r):
    air("scan")
    r.config(config('["network"]', "tooltip-delay = 100", ""))


def tip(r):
    r.config(config('["volume"]', "tooltip-delay = 100"))
    r.play_sound()


def one(bar, exe, kind, seen):
    r = popups.Run("rust", "1", "kinds")
    r.exe = exe
    name = {tip: "volume", "toast": "volume", wifi_tip: "network"}.get(kind, getattr(kind, "__name__", ""))
    button = (volume if kind == "toast" else kind)(r)
    try:
        r.start(1)
        if kind is tray:
            r.app.call("org.kde.StatusNotifierWatcher", KEEPER, WATCHER, "RegisterStatusNotifierItem", "s", (HERE,))
            time.sleep(.5)
        x, low, top = r.module(name)
        y, pid = (low + top) // 2, r.daemon.pid
        time.sleep(.1)
        last = cpu(pid)

        def mark(what, wait, times=1):
            nonlocal last
            time.sleep(wait)
            now = cpu(pid)
            seen.setdefault(f"{getattr(kind, '__name__', kind)}: {what}", {}).setdefault(bar, []).append((now - last) / times)
            last = now

        if kind in (tip, wifi_tip, "toast"):
            for what in "the first", "the second":
                if kind != "toast":
                    # Coming to rest there is no wish for one: only a hand's motion is.
                    r.scoot("pointer", "move", x - 1, y)
                    r.scoot("pointer", "move", x, y)
                else:
                    r.msg("toast", "volume", "49")
                mark(what, .4)
                r.away()
                # A toast goes by itself.
                mark("gone", 1.8 if kind == "toast" else .3)
            return
        for what in "the first", "the second":
            r.scoot("pointer", "click", x, y, button)
            mark(what, .3)
            if what == "the second":
                break
            r.key("Escape")
            r.away()
            mark("closed", .2)
        for i in range(24):
            r.scoot("pointer", "move", x, int(low + 6 + 27 * ((i % 2 * 2 if kind is volume else i % (3 if kind is network else 4)) + .5)))
        mark("from row to row", .1, 24)
        assert r.daemon.poll() is None
    finally:
        r.end()


def rounds():
    at = popups.DIR + "/kinds.json"
    seen = json.load(open(at)) if os.path.exists(at) else {}
    for n in range(int(os.environ.get("ROUNDS", 4))):
        for kind in (network, wifi_tip) if "AIR" in os.environ else (volume, power, tray, tip, "toast"):
            for bar in sorted(BARS, reverse=n % 2):
                one(bar, BARS[bar], kind, seen)
        json.dump(seen, open(at, "w"))
    for what, bars in seen.items():
        told = [f"{bar} {statistics.median(v):6.0f}" for bar, v in bars.items()]
        a, b = bars["rust"], bars["blood"]
        less, n = sum(y < x for x, y in zip(a, b)), min(len(a), len(b))
        p = min(1, 2 * sum(math.comb(n, i) for i in range(max(less, n - less), n + 1)) / 2**n)
        print(f"{what:28} {'  '.join(told)}   less in {less} of {n}, p={p:.3f}")


os.makedirs(popups.DIR, exist_ok=True)
popups.on_a_screen(rounds)
