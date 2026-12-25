#!/usr/bin/env python3
"""bar-storm.py SCOOT SCOOTBAR FIRST COUNT: whatever is done with the bar in whatever
order, it lives and answers, and once at rest both screens show what a bar shows
that starts just now: the bars, and the popups of the volume, of power and of a
tray icon.

Each seed draws STEPS (30) things: clicks, the wheel and keys on the bar and beside
it, popups, tooltips and toasts asked for, looks and settings changed, scales,
workspaces, hiding, and what the sound server, a player and the tray's apps do. All
of those are played, on buses that only this script starts (see popups.py), so
that Shut down shuts nothing down. It ends with 1 and the seed's story if one goes
wrong; that seed as FIRST with COUNT 1 plays it again, and STORM_PICTURES=DIR keeps
what was compared. FONT names a .ttf file
where SCOOT_TEST_FONTS does not say where the tests' own are."""
import json, os, random, shutil, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
if __name__ != "__main__" or len(sys.argv) != 5:
    sys.exit(__doc__)
SCOOT, BAR = map(os.path.realpath, sys.argv[1:3])
FIRST, COUNT = map(int, sys.argv[3:5])
OUT = tempfile.mkdtemp(prefix="bar-storm-")
os.environ.setdefault("LOOKS", HERE + "/../../looks")
if "SCOOT_TEST_FONTS" in os.environ:
    os.environ.setdefault("FONT", os.environ["SCOOT_TEST_FONTS"] + "/dejavu/DejaVuSans.ttf")
os.environ.update(WEAR=SCOOT, SCREEN="--outputs 2")
sys.argv = ["popups.py", OUT, BAR, BAR, SCOOT]
import popups
from bus_scenes import KEEPER, PLAYER, MP, WATCHER, HERE as ITEM_AT, player, track
from fakebus import V
from popup_scenes import Logind, entry, item

LOOKS = sorted(d for d in os.listdir(os.environ["LOOKS"]) if os.path.exists(f"{os.environ['LOOKS']}/{d}/look.toml"))
SETTINGS = ["", "edge = 'bottom'", "height = 40", "radius = 9\nshadow = 'soft'\nmargin = 9", "shadow = 'deep'\npopup-radius = 12", "shadow = 'glow'\nopacity = 0.6\nradius = 14\nmargin = 5", "font-size = 20", "motion = 'none'", "motion = 'spring'\nmotion-duration-ms = 300"]
LISTS = [
    'left = ["workspaces", "window-title"]\ncenter = ["volume", "power", "note"]\nright = ["media", "tray", "clock"]',
    'left = ["power"]\ncenter = ["minimap", "volume"]\nright = ["tray", "note"]',
    'left = ["tray", "volume"]\ncenter = []\nright = ["note", "power", "media", "workspaces"]',
]
MORE = """
[clock]
format = "x"
[volume]
on-right-click = "popup"
[power]
on-click = "popup"
lock-command = ["true"]
logout-command = ["true"]
[push.note]
placeholder = "none"
"""


class Wrong(Exception):
    pass


def told(was, fresh):
    """Where two answers to `query` differ."""
    a, b = (json.loads(t).get("modules", []) for t in (was, fresh))
    return "".join(f"\n  was {x}\n  new {y}" for x, y in zip(a, b) if x != y) or f"\n{was}\n{fresh}"


class Storm:
    def __init__(self, seed):
        self.seed, self.r, self.tale = seed, random.Random(seed), []
        self.run, self.items, self.player, self.note, self.toasted = popups.Run("blood", 1, str(seed)), [], None, None, 0
        # Keys that no popup takes go to a window: it may not show them.
        self.windows = [subprocess.Popen(["foot", "sh", "-c", "printf '\\033[?25l'; stty -echo; exec sleep infinity"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for _ in range(2)]
        for output in "12":
            popups.scoot("output-scale", output, "1")
        self.settings, self.lists = "", LISTS[0]
        self.configure()
        self.run.fake("logind", "system", serve=Logind()).own("org.freedesktop.login1")
        self.run.play_sound()
        self.up()
        self.icon()

    def configure(self):
        self.run.config(f"{self.lists}\n[bar]\ntooltip-delay = 100\n{self.settings}\n{MORE}\n[look]\nlayer = \"@RUN/worn.toml\"\n")

    def up(self):
        if not os.path.exists(self.run.dir + "/worn.toml"):
            open(self.run.dir + "/worn.toml", "w").close()
        self.run.start(0)
        end = time.monotonic() + 10
        while not self.msg("version")[0]:
            if time.monotonic() > end:
                raise Wrong("the bar does not start")
            time.sleep(0.01)
        self.mind(0.4)
        if self.note is not None:
            self.msg("set", "note", self.note)

    def msg(self, *words):
        if self.run.daemon.poll() is not None:
            raise Wrong(f"the bar ended with {self.run.daemon.returncode}")
        try:
            p = subprocess.run([BAR, "msg", *map(str, words)], capture_output=True, text=True, timeout=10, env=self.run.env)
        except subprocess.TimeoutExpired:
            raise Wrong("no answer in 10 s to " + " ".join(map(str, words)))
        return p.returncode == 0, p.stdout + p.stderr

    # What the programs around the bar do.

    def icon(self):
        n = len(self.items)
        a = self.run.fake(f"app{n}", objects=item())
        self.recolor(a)
        self.menu(a)
        a.match("type='signal',member='NameOwnerChanged',arg0='org.kde.StatusNotifierWatcher'")
        a.new = True
        self.items.append(a)
        self.mind()

    def mind(self, wait=0):
        """The apps enter their icons with each new keeper of the tray, as apps do."""
        end = time.monotonic() + wait
        while True:
            for a in self.items:
                heard, a.heard = a.heard, []
                if a.new or any(h[3] == "NameOwnerChanged" and h[4][2] for h in heard):
                    back = a.call("org.kde.StatusNotifierWatcher", KEEPER, WATCHER, "RegisterStatusNotifierItem", "s", (ITEM_AT,))
                    a.new = isinstance(back, str)
            if time.monotonic() > end:
                break
            time.sleep(0.02)

    def recolor(self, a):
        color = bytes([255] + [self.r.choice([20, 120, 220]) for _ in range(3)])
        a.objects[ITEM_AT]["org.kde.StatusNotifierItem"]["IconPixmap"] = V("a(iiay)", [(2, 2, color * 4)])

    def menu(self, a):
        rows = [entry(i, self.r.choice(["Open", "Quit", "A longer label", "x"]), enabled=self.r.random() < 0.8) for i in range(1, self.r.randrange(2, 9))]
        if self.r.random() < 0.4:
            rows.append(entry(20, "More", [entry(21, "Deep"), entry(22, "Deeper")], children_display="submenu"))
        a.menu = entry(0, None, rows)

    def icon_goes(self):
        if self.items:
            a = self.items.pop(self.r.randrange(len(self.items)))
            self.run.fakes.remove(a)
            a.close()

    def icon_changes(self):
        if self.items:
            a = self.r.choice(self.items)
            if self.r.random() < 0.5:
                self.recolor(a)
                a.signal(ITEM_AT, "org.kde.StatusNotifierItem", "NewIcon")
            else:
                self.menu(a)
                a.signal("/menu", "com.canonical.dbusmenu", "LayoutUpdated", "ui", (self.r.randrange(2, 99), 0))

    def music(self):
        if self.player is None:
            self.player = player(self.run, "vlc")
        elif self.r.random() < 0.3:
            self.run.fakes.remove(self.player)
            self.player.close()
            self.player = None
        else:
            self.player.set(MP, PLAYER, Metadata=track(self.r.choice(["One", "Another, longer song", "東京"]), "Ada"), PlaybackStatus=V("s", self.r.choice(["Playing", "Paused"])))

    # What the person does.

    def point(self):
        """A place on a bar, on or near a module, or beside it where a popup may be."""
        ok, said = self.msg("layout")
        places = [m for o in json.loads(said)["outputs"] for m in o["modules"] if m["width"] > 0] if ok else []
        if not places or self.r.random() < 0.1:
            return 200, 420
        m = self.r.choice(places)
        x, y = m["x"] + self.r.randrange(m["width"]), m["y"] + m["height"] // 2
        if self.r.random() < 0.5:
            x += self.r.randrange(-90, 91)
            y += self.r.randrange(20, 260) * (-1 if y > 450 else 1)
        return max(x, 0), max(y, 0)

    def tell(self, *words):
        self.tale.append(" ".join(map(str, words)))
        return words

    def scoot(self, *words):
        popups.scoot(*self.tell(*words))

    def ask(self, *words):
        self.tell("msg", *words)
        ok, said = self.msg(*words)
        if said and words[0] not in ("hide", "show", "reload"):
            self.tale[-1] += " -> " + said.strip()[:200]

    def step(self):
        r = self.r
        kind = r.choices(list(ODDS), ODDS.values())[0]
        if kind == "move":
            self.scoot("pointer", "move", *self.point())
        elif kind == "click":
            self.scoot("pointer", "click", *self.point(), r.choice(["left", "left", "right", "right", "middle"]))
        elif kind == "button":
            self.scoot("pointer", "button", "left", r.choice(["press", "release"]))
        elif kind == "wheel":
            self.scoot("pointer", "scroll", 0, r.choice([-15, 15, 45]))
        elif kind == "key":
            self.scoot("key", r.choice(["Up", "Down", "Down", "Return", "Escape", "a"]))
        elif kind == "popup":
            words = r.choice([("volume", "popup"), ("power", "popup"), ("tray", "menu", 0), ("tray", "menu-back")])
            self.ask("invoke", *words, *(["--output", "headless-2"] if r.random() < 0.4 else []))
        elif kind == "toast":
            self.toasted = time.monotonic()
            self.ask("toast", r.choice(["volume", "nobody"]), r.randrange(130))
        elif kind == "look":
            self.run.wear(self.tell("wear", r.choice(LOOKS))[1])
            self.ask("reload", "--look")
        elif kind == "settings":
            self.settings = r.choice(SETTINGS)
            if r.random() < 0.4:
                self.lists = r.choice(LISTS)
            self.tell("settings", repr(self.settings), LISTS.index(self.lists))
            self.configure()
            self.ask("reload")
            # Text that was pushed goes with a reload, as Rust's does.
            if self.note is not None:
                self.ask("set", "note", self.note)
        elif kind == "scale":
            self.scoot("output-scale", r.choice("12"), r.choice(["1", "1.25", "1.5", "2"]))
        elif kind == "space":
            self.scoot("action", r.choice(["focus-workspace-down", "focus-workspace-up", "move-window-to-workspace-down", "focus-column-left", "focus-column-right"]))
        elif kind == "hide":
            self.ask(r.choice(["hide", "show", "show"]))
        elif kind == "level":
            self.run.level(self.tell(r.choice([f"level {r.randrange(150)}", "mute 1", "mute 0"]))[0])
        elif kind == "note":
            self.note = json.dumps({"text": r.choice(["ok", "a longer note", "東京"]), "class": r.choice(["normal", "urgent"]), "tooltip": "two\nlines"})
            self.ask("set", "note", self.note)
        else:
            self.tell(kind)
            {"music": self.music, "icon": self.icon, "icon goes": self.icon_goes, "icon changes": self.icon_changes}[kind]()
        self.mind()
        time.sleep(r.choice([0, 0, 0.016, 0.05, 0.1, 0.2, 0.4]))

    # What there is to see.

    def shots(self, name):
        """Both screens once nothing moves any more."""
        end, last = time.monotonic() + 15, None
        while time.monotonic() < end:
            time.sleep(0.12)
            now = [self.msg("query")[1]]
            for output in "12":
                path = f"{OUT}/{self.seed}-{output}-{name}.png"
                popups.scoot("screenshot", "--no-cursor", "--output", output, "--out", path)
                with open(path, "rb") as f:
                    now.append(f.read())
            if now == last:
                return now
            last = now
        raise Wrong(f"it does not come to rest: {name}")

    def ticks(self):
        with open(f"/proc/{self.run.daemon.pid}/stat") as f:
            return sum(int(n) for n in f.read().rsplit(")", 1)[1].split()[11:13])

    def views(self, when):
        """The bars, then each popup."""
        seen = {"bars": self.shots(f"bars-{when}")}
        before = self.ticks()
        time.sleep(0.3)
        if self.ticks() - before > 1:
            raise Wrong("it works though nothing moves")
        for name in ("volume", "power"):
            self.popup(name)
            seen[name] = self.shots(f"{name}-{when}")
            self.popup(name)
        if self.msg("invoke", "tray", "menu", 0)[0]:
            seen["tray"] = self.shots(f"tray-{when}")
            self.msg("invoke", "tray", "menu", 0)
        return seen

    def popup(self, name):
        """Opens or closes it. The volume has none until the sound server answered."""
        end = time.monotonic() + 5
        while not self.msg("invoke", name, "popup")[0]:
            if time.monotonic() > end:
                raise Wrong(f"no popup of {name}")
            time.sleep(0.05)

    def rest(self):
        popups.scoot("pointer", "button", "left", "release")
        popups.scoot("pointer", "move", 200, 420)
        self.msg("show")
        # To open another closes any; a second look at one closes it.
        for name in ("volume", "power", "power"):
            self.popup(name)
        self.mind(max(self.toasted + 2.2 - time.monotonic(), 0.4))
        # A row of power that asks "click again" does so for 5 s, its popup open or not.
        end = time.monotonic() + 6
        while '"armed"' in self.msg("query")[1]:
            if time.monotonic() > end:
                raise Wrong("a row of power asks for ever")
            time.sleep(0.1)

    def play(self, steps):
        for _ in range(steps):
            self.step()
        self.rest()
        was = self.views("was")
        self.msg("kill")
        if self.run.daemon.wait(5) != 0:
            raise Wrong(f"the bar ended with {self.run.daemon.returncode}")
        self.up()
        fresh = self.views("fresh")
        for name in was:
            for i, what in enumerate(("query", "output 1", "output 2")):
                if name not in fresh or was[name][i] != fresh[name][i]:
                    raise Wrong(f"{name}, {what}: not as a bar that starts just now" + (told(was[name][0], fresh[name][0]) if i == 0 and name in fresh else ""))
        if len(fresh) != len(was):
            raise Wrong("a popup that only a new bar opens")

    def end(self):
        for w in self.windows:
            w.kill()
            w.wait()
        self.run.fakes, fakes = [], self.run.fakes
        for f in fakes:
            f.close()
        self.run.end()


ODDS = {
    "move": 14, "click": 20, "button": 8, "wheel": 5, "key": 10, "popup": 9, "toast": 4, "look": 4, "settings": 3, "scale": 4, "space": 5, "hide": 4, "level": 9,
    "music": 9, "icon": 3, "icon goes": 2, "icon changes": 12, "note": 7,
}


def every():
    for seed in range(FIRST, FIRST + COUNT):
        storm, wrong = Storm(seed), None
        try:
            storm.play(int(os.environ.get("STEPS", "30")))
        except (Wrong, subprocess.TimeoutExpired) as why:
            wrong = why
        storm.end()
        if wrong:
            print("\n".join(storm.tale))
            with open(f"{OUT}/blood-1-{seed}.log") as f:
                print(f.read()[-2000:])
            print(f"BAD seed {seed}: {wrong}")
            sys.exit(1)
        print(f"seed {seed} ok", flush=True)
        for f in os.listdir(OUT):
            os.unlink(f"{OUT}/{f}")
    print(f"ok: {COUNT} storms from {FIRST}")


try:
    popups.on_a_screen(every)
finally:
    keep = os.environ.get("STORM_PICTURES")
    for f in os.listdir(OUT):
        if keep and f.endswith(".png"):
            shutil.move(f"{OUT}/{f}", f"{keep}/{f}")
    shutil.rmtree(OUT, ignore_errors=True)
