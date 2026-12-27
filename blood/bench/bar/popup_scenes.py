"""What is done to a bar's popups: see popups.py."""
import os, time
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from fakebus import V
from bus_scenes import HERE, ITEM, KEEPER, WATCHER

BASE = """
left = ["workspaces"]
center = @CENTER
right = ["clock"]
[bar]
height = 32
@BAR
[clock]
format = "x"
"""
SOUND = """
[volume]
max-volume = 150
on-right-click = "popup"
on-middle-click = "popup"
"""


def config(center, bar="", more=SOUND):
    return BASE.replace("@CENTER", center).replace("@BAR", bar) + more


def volume(r):
    r.config(config('["volume"]'))
    r.play_sound()
    r.start()
    r.click("volume", "right")
    r.step("the popup opens")
    r.row("volume", 2)
    r.step("the pointer on its button")
    r.button("press")
    r.step("held")
    r.row("volume", 0)
    r.step("dragged off")
    r.button("release")
    r.step("let go elsewhere: nothing")
    r.row("volume", 2)
    r.tap()
    r.step("clicked: muted")
    r.tap()
    r.step("and again")
    for dx in (-60, 0, 75, 400):
        r.row("volume", 1, dx)
        r.tap()
        r.step(f"the rail clicked at {dx}")
    r.row("volume", 1, -20)
    r.button("press")
    r.row("volume", 1, 10)
    r.step("the knob pulled")
    r.row("volume", 5, 50)
    r.step("pulled from below")
    r.button("release")
    r.step("and let go")
    r.row("volume", 1)
    r.tap()
    r.wheel(45)
    r.step("the wheel: all is in sight")
    r.button("press", "right")
    r.button("release", "right")
    r.step("another button does nothing")
    r.level("level 20")
    r.step("another program changes the level")
    r.level("mute 1")
    r.step("and mutes")
    r.key("Down")
    r.step("down")
    r.key("Down", "Up", "Up")
    r.step("nowhere else to go")
    r.key("Return")
    r.step("enter")
    r.key("a", "KP_Enter")
    r.step("the other enter")
    r.key("Escape")
    r.step("escape")
    r.away()
    r.click("volume", "right")
    r.away()
    r.step("again, the pointer elsewhere")
    r.click("volume", "left")
    r.step("a click on the bar only closes")
    r.click("volume", "middle")
    r.step("by the other binding")
    scoot_click(r)
    r.step("a click elsewhere closes")
    r.away()
    r.ask("invoke", "volume", "popup")
    r.step("asked for")
    r.ask("invoke", "volume", "popup")
    r.step("and asked away")
    r.ask("invoke", "volume", "popup", "3")
    r.ask("invoke", "volume", "right-click")
    r.step("by its binding")
    r.ask("invoke", "volume", "set", "77")
    r.step("set from outside")
    r.ask("hide")
    r.step("the bar goes")
    r.ask("invoke", "volume", "popup")
    r.ask("toast", "volume", "5")
    r.ask("show")
    r.step("and comes")
    r.click("volume", "right")
    time.sleep(0.2)
    r.sound.terminate()
    r.step("the sound server dies")
    r.ask("invoke", "volume", "popup")
    r.ask("invoke", "clock", "popup")
    r.step("nothing to show")


def scoot_click(r):
    r.scoot("pointer", "click", 200, 420)


class Logind:
    def __init__(self):
        self.can, self.refuse = "yes", False

    def __call__(self, path, interface, member, args, sender):
        if member.startswith("Can"):
            return "s", (self.can,)
        return "org.freedesktop.DBus.Error.AccessDenied" if self.refuse else ("", ())


def power(r):
    icons = '[power]\non-click = "popup"\nlock-command = ["sh", "-c", "echo lock >> @RUN/ran"]\nlogout-command = ["true"]\n'
    r.config(config('["power"]', more=icons))
    l = Logind()
    r.fake("logind", "system", serve=l).own("org.freedesktop.login1")
    r.start()
    r.click("power")
    r.step("the menu")
    for i in range(5):
        r.row("power", i)
        r.step(f"on row {i}")
    r.row("power", 2)
    r.tap()
    r.step("armed")
    r.row("power", 3)
    r.tap()
    r.step("another armed")
    r.row("power", 3, 2)
    r.button("press")
    r.step("held")
    r.button("release")
    r.step("sure")
    r.click("power")
    r.step("again")
    r.key("Down", "Down", "Return")
    r.step("armed by keys")
    r.key("Return")
    r.step("done by keys")
    l.refuse = True
    r.click("power")
    r.key("Up", "Return", "Return")
    r.step("refused")
    r.click("power")
    r.step("it says so")
    r.key("Escape")
    r.click("power")
    r.row("power", 1)
    r.tap()
    r.step("lock closes")
    l.can = "no"
    r.ask("invoke", "power", "suspend")
    r.ask("invoke", "power", "popup")
    r.step("one armed from outside")
    r.step("too late", 5.2)
    r.ask("invoke", "power", "popup")
    r.step("closed")


def item(menu=None, **more):
    return {HERE: {ITEM: dict(Status=V("s", "Active"), Title=V("s", "Thing"), Id=V("s", "thing"), IconPixmap=V("a(iiay)", [(2, 2, bytes([255, 90, 160, 220]) * 4)]), Menu=V("o", menu or "/menu"), ItemIsMenu=V("b", False), **more)}}


def entry(i, label=None, children=(), **p):
    d = {} if label is None else {"label": V("s", label)}
    d.update({k.replace("_", "-"): V("b" if isinstance(v, bool) else "i" if isinstance(v, int) else "s", v) for k, v in p.items()})
    return (i, d, [V("(ia{sv}av)", c) for c in children])


def tray(r):
    a = r.fake("app", objects=item())
    a.menu = entry(0, None, [
        entry(1, "_Open"), entry(2, type="separator"), entry(3, "Off", enabled=False),
        entry(4, "Checked", toggle_type="checkmark", toggle_state=1), entry(5, "Unchecked", toggle_type="checkmark", toggle_state=0),
        entry(6, "One", toggle_type="radio", toggle_state=1), entry(7, "Hidden", visible=False),
        entry(8, "More", [entry(20, "Deep"), entry(21, "Deeper", [entry(30, "Deepest")], children_display="submenu")], children_display="submenu"),
        entry(9, "A label that is far too long to be shown whole, even in a popup as wide as they get to be"), entry(10, "Quit"),
    ])
    r.config(config('["tray"]', more=""))
    r.start()
    a.call("org.kde.StatusNotifierWatcher", KEEPER, WATCHER, "RegisterStatusNotifierItem", "s", (HERE,))
    r.step("an icon", 0.6)
    r.click("tray", "right")
    r.step("its menu")
    for i in range(10):
        r.row("tray", i)
        r.step(f"on row {i}")
    r.row("tray", 6)
    r.tap()
    r.step("into the submenu")
    r.row("tray", 2)
    r.tap()
    r.step("and deeper")
    r.row("tray", 0)
    r.tap()
    r.step("back")
    r.key("Down", "Return")
    r.step("back by keys")
    r.key("Down", "Down", "Down", "Down", "Up", "Return")
    r.step("one picked")
    r.click("tray", "right")
    a.menu = entry(0, None, [entry(1, "Another"), entry(2, "Menu")])
    a.signal("/menu", "com.canonical.dbusmenu", "LayoutUpdated", "ui", (2, 0))
    r.step("it changes while open")
    a.menu = entry(0, None, [entry(i, f"Row {i}") for i in range(1, 30)])
    a.signal("/menu", "com.canonical.dbusmenu", "LayoutUpdated", "ui", (3, 0))
    r.step("more than fits")
    r.key("Escape")
    r.ask("invoke", "tray", "menu", "0")
    r.step("asked for")
    r.ask("invoke", "tray", "menu-select", "3")
    r.step("picked from outside")
    r.ask("invoke", "tray", "menu", "0")
    r.ask("invoke", "tray", "menu-select", "99")
    r.ask("invoke", "tray", "menu-back")
    r.step("closed from outside")
    r.ask("invoke", "tray", "menu", "4")
    a.menu = entry(0, None, [])
    r.click("tray", "right")
    r.step("an empty one")
    r.key("Escape")
    a.menu = entry(0, None, [entry(1, "Last")])
    r.click("tray", "right")
    r.step("there again")
    r.fakes.remove(a)
    a.close()
    r.step("its program ends")


def tips(r):
    more = SOUND + '[push.one]\n[push.two]\n[button.none]\ntext = "none"\n'
    r.config(config('["volume", "one", "two", "none"]', "tooltip-delay = 200", more))
    r.play_sound()
    r.start()
    r.ask("set", "one", '{"text":"one","tooltip":"Two lines\\nof words"}')
    r.ask("set", "two", '{"text":"two","tooltip":"' + "A very long story, told in one breath. " * 12 + '"}')
    r.on("volume")
    r.step("too soon", 0.02)
    r.step("the tooltip", 0.5)
    r.level("level 30")
    r.step("it changes")
    r.on("one")
    r.step("on to the next", 0.5)
    r.ask("set", "one", '{"text":"one","tooltip":"Shorter"}')
    r.step("shorter")
    r.ask("set", "one", '{"text":"one","tooltip":"Now this one is a good deal longer than it was"}')
    r.step("longer")
    r.ask("set", "one", '{"text":"one two three","tooltip":"Moved"}')
    r.step("the module grows", 0.6)
    r.ask("set", "one", '{"text":"one"}')
    r.step("none left", 0.6)
    r.on("two")
    r.step("a long one", 0.6)
    r.wheel(15)
    r.step("a scroll ends it", 0.6)
    r.on("none")
    r.step("without one", 0.6)
    r.on("volume")
    r.step("back", 0.6)
    r.click("volume", "right")
    r.step("a popup instead", 0.6)
    r.key("Escape")
    r.step("not again", 0.6)
    r.away()
    r.step("away", 0.6)
    r.on("volume")
    time.sleep(0.4)
    r.away()
    r.step("shown and left")


def toasts(r):
    r.config(config('["volume"]'))
    r.play_sound()
    r.start()
    r.ask("toast", "volume", "49")
    r.step("a toast")
    r.ask("toast", "volume", "50", "--muted")
    r.step("another in its place")
    r.ask("toast", "volume", "7", "--max", "10")
    r.step("of ten", 0.9)
    r.step("still there", 0.1)
    r.step("gone", 1.6)
    r.ask("toast", "brightness", "120")
    r.step("of a module that is not there")
    r.ask("toast", "nobody", "3")
    r.ask("toast", "volume", "100")
    r.step("back under its module")
    r.row("volume", 0)
    r.step("the pointer sends it off")
    r.away()
    r.ask("toast", "volume", "10")
    r.click("volume", "right")
    r.step("a popup sends it off")
    r.ask("toast", "volume", "10")
    r.step("one beside a popup")
    r.key("Escape")
    r.step("none", 1.8)


LOOKS = [
    "", "radius = 0", "popup-radius = 20", "popup-radius = 0", "radius = 9\nshadow = 'soft'\nmargin = 9", "shadow = 'deep'\nfill = 'gradient'\npopup-radius = 12",
    "shadow = 'glow'\nopacity = 0.6\nradius = 14\nmargin = 5", "edge = 'bottom'", "edge = 'bottom'\nshadow = 'deep'\nradius = 10\nmargin = 12",
    "padding = 3\nfont-size = 20", "padding = 22\nfont-size = 10", "motion = 'none'\nmotion-duration-ms = 80", "motion = 'spring'\nmotion-duration-ms = 80", "motion = 'ease-out'\nmotion-duration-ms = 80\nshadow = 'soft'\nedge = 'bottom'",
    "opacity = 0.8\n[colors]\nbackground = '#f4f0e8'\nforeground = '#202428'\naccent = '#b03060'\nurgent = '#ff8800'",
]


def looks(r):
    """The popup, a tooltip and a toast in each look; each put on by a reload."""
    r.config(config('["volume"]', "tooltip-delay = 100"))
    r.play_sound()
    r.start()
    for look in LOOKS:
        r.config(config('["volume"]', "tooltip-delay = 100\n" + look), reload=True)
        time.sleep(0.3)
        r.on("volume")
        r.step(f"a tooltip: {look!r}", 0.5)
        r.click("volume", "right")
        r.step("a popup", 0.5)
        r.key("Down")
        r.step("its button lit")
        r.key("Escape")
        r.away()
        r.ask("toast", "volume", "66")
        r.step("a toast", 0.5)
        time.sleep(1.4)


RESTYLES = [
    ("accent = '#ff0000'", "colors"), ("popup-radius = 3", ""), ("popup-radius = 0", ""), ("popup-radius = 9", ""), ("opacity = 0.5\npopup-radius = 9", ""), ("opacity = 0.5\npopup-radius = 9\nfill = 'gradient'", ""),
    ("padding = 20", ""), ("padding = 2", ""), ("font-size = 18", ""), ("font-size = 9", ""), ("motion = 'spring'\nmotion-duration-ms = 60", ""), ("motion = 'spring'\nmotion-duration-ms = 60\nshadow = 'soft'", ""), ("spacing = 30", ""), ("margin = 20", ""), ("", ""),
]


def restyled(r):
    """The settings change while a popup is open, a tooltip, or a toast."""
    quick = "tooltip-delay = 100\n"
    r.config(config('["volume"]', quick))
    r.play_sound()
    r.start()
    for look, table in RESTYLES:
        for what in ("popup", "tooltip"):
            r.away()
            r.config(config('["volume"]', quick), reload=True)
            time.sleep(0.3)
            if what == "popup":
                r.click("volume", "right")
            else:
                r.on("volume")
            time.sleep(0.4)
            r.config(config('["volume"]', quick + (f"[{table}]\n" if table else "") + look), reload=True)
            r.step(f"{what}: {look!r}", 0.4)
            r.key("Escape")
    r.click("volume", "right")
    r.key("Down")
    r.config(config('["clock", "volume"]', quick).replace('right = ["clock"]', "right = []"), reload=True)
    r.away()
    r.step("the modules change", 0.4)
    r.config(config('["nonsense"]'), reload=True)
    r.step("a refused file", 0.4)
    r.ask("invoke", "volume", "popup")
    r.step("and open")


def kept(r):
    """Looks put on over an open popup, on a bar that lacks one of its modules and
    runs a command of its own."""
    more = SOUND + '[brightness]\ndevice = "none such"\n[exec.run]\ncommand = ["sh", "-c", "echo x >> @RUN/started; echo runs; exec sleep 60"]\n[look]\nlayer = "@RUN/worn.toml"\n'
    open(r.dir + "/worn.toml", "w").close()
    r.config(config('["volume", "brightness", "run"]', more=more))
    r.play_sound()
    r.start()
    r.click("volume", "right")
    r.key("Down")
    r.step("a popup without a look")
    for look in ("afterglow", "linen", "linen", "afterglow"):
        r.wear(look)
        r.ask("reload", "--look")
        r.step(f"in {look}", 0.6)
        r.write(f"started {len(open(r.dir + '/started').readlines())}")
    r.away()
    r.key("Down", "Return")
    r.step("a key still mutes")
    x, low, _ = r.module("volume")
    r.scoot("pointer", "move", x, low + 60)
    r.step("the pointer on it")
    r.key("Escape")
    r.step("and closed")


SCENES = dict(kept=kept, volume=volume, power=power, tray=tray, tips=tips, toasts=toasts, looks=looks, restyled=restyled)
if "AIR" in os.environ:
    from popup_wifi import wifi
    SCENES["wifi"] = wifi
