"""What the scenes of popup_scenes.py leave out: odd menus and words, things that
happen in the middle of others, and programs that die. See popups.py."""
import json, time
from bus_scenes import HERE, KEEPER, WATCHER
from popup_scenes import SOUND, Logind, config, entry, item

MENU = "com.canonical.dbusmenu"


def tray_of(r, a):
    a.call("org.kde.StatusNotifierWatcher", KEEPER, WATCHER, "RegisterStatusNotifierItem", "s", (HERE,))
    time.sleep(0.5)


def nest(depth, i=100):
    more = [nest(depth - 1, i + 1)] if depth else []
    return entry(i, f"Level {depth}", more, children_display="submenu")


MENUS = {
    "words": [entry(1, "__two __ and _one_"), entry(2, ""), entry(3, "_"), entry(4, "tab\there\nand a line"), entry(5, "مرحبا"), entry(6, "日本 🎉 e" + chr(0x301)), entry(7, chr(0x202E) + "back" + chr(0x202C) + " wards"), entry(8, "  blanks  "), entry(9, "&amp; <b>x</b>")],
    "a word without end": [entry(1, "x" * 5000), entry(2, "é" * 3000), entry(3, "Last")],
    "numbers": [entry(5, "Five"), entry(5, "Five again"), entry(0, "Zero"), entry(-5, "Minus"), entry(2147483647, "Most"), entry(-2147483648, "Least")],
    "marks": [entry(1, "Neither", toggle_type="checkmark", toggle_state=-1), entry(2, "Unknown", toggle_type="lamp", toggle_state=1), entry(3, "Seven", toggle_type="radio", toggle_state=7), entry(4, "No kind", toggle_state=1)],
    "ways": [entry(1, "Empty", children_display="submenu"), entry(2, None, [entry(20, "Under a line")], type="separator"), entry(3, "Off", [entry(30, "Under it")], enabled=False), entry(4, "Unsaid", [entry(40, "Below")]), entry(5, "Out of sight", [entry(50, "Too")], visible=False)],
    "lines": [entry(1, type="separator"), entry(2, type="separator")],
    "all hidden": [entry(1, "A", visible=False), entry(2, "B", visible=False)],
    "deep": [nest(12)],
    "seventy": [entry(i, f"Row {i}") for i in range(1, 71)],
}


def menus(r):
    a = r.fake("app", objects=item())
    a.menu = entry(0, None, [])
    r.config(config('["tray"]', more=""))
    r.start()
    tray_of(r, a)
    for name, rows in MENUS.items():
        a.menu = entry(0, None, rows)
        r.click("tray", "right")
        r.step(name)
        r.key("Up")
        r.step(f"{name}: the last")
        r.key("Return")
        r.step(f"{name}: used")
        r.key("Down", "Return", "Down", "Return")
        r.step(f"{name}: and on")
        r.key("Escape")
        r.away()


def menu_storms(r):
    """The menu's program changes, stops answering, comes back and dies."""
    a = r.fake("app", objects=item())
    full = entry(0, None, [entry(i, f"Row {i}") for i in range(1, 8)])
    a.menu = full
    r.config(config('["tray"]', more=""))
    r.start()
    tray_of(r, a)
    r.click("tray", "right")
    time.sleep(0.3)
    r.row("tray", 5)
    r.button("press")
    a.menu = entry(0, None, [entry(1, "Alone")])
    a.signal("/menu", MENU, "LayoutUpdated", "ui", (2, 0))
    r.step("fewer rows while one is held")
    r.button("release")
    r.step("let go where there is none")
    r.key("Escape")
    a.menu = full
    r.click("tray", "right")
    time.sleep(0.3)
    r.row("tray", 1)
    r.button("press")
    a.menu = entry(0, None, [entry(1, "Row 1"), entry(9, "Something else"), entry(3, "Row 3")])
    a.signal("/menu", MENU, "LayoutUpdated", "ui", (3, 0))
    time.sleep(0.2)
    r.button("release")
    r.step("another row under the finger")
    r.key("Escape")
    a.silent = True
    r.click("tray", "right")
    r.step("no answer")
    r.key("Down", "Return")
    r.step("nothing to use")
    r.click("tray", "right")
    r.step("clicked again")
    a.silent = False
    r.key("Escape")
    r.click("tray", "right")
    r.step("it answers again")
    a.menu = full
    for i in range(60):
        a.signal("/menu", MENU, "LayoutUpdated", "ui", (10 + i, 0))
    r.step("told sixty times", 0.8)
    r.row("tray", 3)
    r.button("press")
    r.fakes.remove(a)
    a.close()
    r.step("it dies while a row is held")
    r.button("release")
    r.step("let go")


def middles(r):
    """The settings, the bar and the screen change in the middle of a pull."""
    r.config(config('["volume"]'))
    r.play_sound()
    r.start()

    def pull():
        r.click("volume", "right")
        time.sleep(0.3)
        r.row("volume", 1, -20)
        r.button("press")
        r.row("volume", 1, 10)
        time.sleep(0.1)

    def drop(what):
        r.step(what)
        r.row("volume", 1, 40)
        r.button("release")
        r.step(f"{what}: let go")
        r.key("Escape")
        r.away()

    pull()
    r.config(config('["volume"]', more=SOUND + "[colors]\naccent = '#00ff00'\n"), reload=True)
    drop("another color")
    pull()
    r.config(config('["volume"]', more=SOUND.replace("150", "100")), reload=True)
    drop("another most")
    pull()
    r.config(config('["clock", "volume"]').replace('right = ["clock"]', "right = []"), reload=True)
    drop("the modules move")
    pull()
    r.config(config('["clock"]').replace('right = ["clock"]', "right = []"), reload=True)
    r.step("the module goes")
    r.button("release")
    r.config(config('["volume"]'), reload=True)
    time.sleep(0.3)
    pull()
    r.ask("hide")
    r.step("the bar goes")
    r.button("release")
    r.ask("show")
    time.sleep(0.4)
    pull()
    r.level("level 90")
    drop("another program sets the level")
    pull()
    r.sound.terminate()
    r.step("the sound server dies")
    r.button("release")
    r.step("let go of nothing")


def scaled(r):
    """The screen's scale changes under an open popup, tooltip and toast."""
    r.config(config('["volume"]', "tooltip-delay = 100"))
    r.play_sound()
    r.start()
    for to in ("2", "0.5", "1.25", "4", r.scale):
        for what in ("popup", "tooltip", "toast"):
            if what == "popup":
                r.click("volume", "right")
            elif what == "tooltip":
                r.on("volume")
            else:
                r.ask("toast", "volume", "40")
            time.sleep(0.3)
            r.scoot("output-scale", "1", to)
            r.step(f"{what} to {to}", 0.5)
            r.key("Escape")
            r.away()
            time.sleep(1.4 if what == "toast" else 0.2)


def rail(r):
    """One click on the slider of a fresh popup, all along it and past its ends."""
    r.config(config('["volume"]'))
    r.play_sound()
    r.start()
    for dx in (-90, -76, -75, -60, -31, 0, 1, 2, 10, 47, 74, 75, 76, 90):
        r.click("volume", "right")
        time.sleep(0.2)
        r.row("volume", 1, dx)
        r.tap()
        r.step(f"at {dx}")
        r.key("Escape")
        r.away()
        time.sleep(0.2)


def icons(r):
    """The bar's icons at every size of letters: they round as Rust's do."""
    for size in range(8, 49):
        r.config(f"left = ['volume', 'power']\ncenter = ['network']\nright = ['microphone', 'bluetooth']\n[bar]\nheight = 64\nfont-size = {size}\n" + SOUND, reload=r.daemon is not None)
        if r.daemon is None:
            r.play_sound()
            r.start()
        r.level(f"level {size * 3}")
        r.step(f"letters of {size}", 0.35)


def buttons(r):
    r.config(config('["volume"]'))
    r.play_sound()
    r.start()
    r.on("volume")
    r.button("press", "right")
    r.row("volume", 2)
    r.step("pulled from the bar onto a row")
    r.button("release", "right")
    r.step("and let go there")
    r.button("press")
    r.button("press", "right")
    r.button("release")
    r.step("two buttons, one up")
    r.button("release", "right")
    r.step("both up")
    r.button("press")
    r.away()
    r.step("pulled off the popup")
    r.button("release")
    r.step("let go outside")
    r.row("volume", 2)
    for _ in range(5):
        r.scoot("pointer", "button", "left", "press")
        r.scoot("pointer", "button", "left", "release")
    r.step("five quick clicks")
    r.row("volume", 1)
    r.button("press")
    r.wheel(45)
    r.row("volume", 1, 30)
    r.step("the wheel in a pull")
    r.button("release")
    r.scoot("pointer", "scroll", 45, 0)
    r.step("the wheel sideways")
    for i in range(7):
        r.click("volume", "right")
    r.step("seven quick clicks on the bar", 0.6)
    r.key("Escape")
    for i in range(6):
        r.ask("invoke", "volume", "popup")
    r.step("asked for six times")


def keys(r):
    r.config(config('["power"]', more='[power]\non-click = "popup"\nlock-command = ["true"]\nlogout-command = ["true"]\n'))
    r.fake("logind", "system", serve=Logind()).own("org.freedesktop.login1")
    r.start()
    r.click("power")
    r.away()
    for combo in ("Return", "Tab", "space", "Left", "Right", "Home", "End", "Page_Down", "a", "shift+Down", "ctrl+Down", "alt+Up", "shift+Escape"):
        r.key(combo)
        r.step(combo)
    r.click("power")
    r.row("power", 1)
    r.key(*["Down"] * 7)
    r.step("down past the end")
    r.row("power", 1, 3)
    r.step("the pointer moves again")
    r.button("press")
    r.key("Down", "Return")
    r.step("keys while a row is held")
    r.button("release")
    r.step("let go")


WORDS = [
    "\t tabs\tand " + chr(7) + " bells", "مرحبا שלום", "🎉👨" + chr(0x200D) + "👩 e" + chr(0x301), "x" * 9000, "\n\n\n", "\n\n a \n\n b \n", "1\n2\n3\n4\n5\n6", "1\n2\n3\n4\n5\n6\n7", "1\n2\n3\n4\n5\n6\n\n \n",
    "", " ", chr(0xA0) + chr(0x2003), "word " * 700, "日本語" * 80, "a\r\nb\rc", "a" + chr(0x2028) + "b" + chr(0x85) + "c", chr(0x200B), "<b>bold</b> &amp;", "-" * 128 + " " + "-" * 128,
]


def words(r):
    """Tooltips of odd words, in the middle and at the ends of the bar."""
    r.config('left = ["one"]\ncenter = ["two"]\nright = ["three"]\n[bar]\nheight = 32\ntooltip-delay = 60\n[push.one]\n[push.two]\n[push.three]\n')
    r.start()
    for m in ("one", "two", "three"):
        r.ask("set", m, json.dumps({"text": m, "tooltip": "A tooltip at " + m}))
        r.on(m)
        r.step(f"at {m}", 0.4)
    r.away()
    for i, text in enumerate(WORDS):
        r.ask("set", "two", json.dumps({"text": "two", "tooltip": text}))
        r.on("two")
        r.step(f"words {i}", 0.4)
        r.away()
        time.sleep(0.1)
    r.on("one")
    time.sleep(0.3)
    r.ask("set", "one", "null")
    r.step("its words are taken away")
    r.ask("hide")
    r.ask("show")
    r.step("the bar comes back under the pointer", 0.6)


def counts(r):
    """Toasts with odd numbers and names."""
    r.config(config('["volume"]'))
    r.play_sound()
    r.start()
    for args in (
        ("volume", "0"), ("volume", "-1"), ("volume", "101"), ("volume", "4294967295"), ("volume", "4294967296"), ("volume", "18446744073709551615"), ("volume", "x"), ("volume", "5", "--max", "0"), ("volume", "5", "--max", "1"),
        ("volume", "1", "--max", "4294967295"), ("volume", "0", "--max", "0", "--muted"), ("", "5"), ("öl 🎉", "5"), ("a\nb", "5"), ("n" * 300, "5"), ("workspaces", "5"), ("clock", "5"),
    ):
        r.ask("toast", *args)
        r.step(f"{args}"[:80])
    for i in range(40):
        r.msg("toast", "volume", i)
    r.step("forty")
    r.click("volume", "right")
    r.ask("toast", "clock", "9")
    r.step("with a popup")
    r.ask("hide")
    r.ask("toast", "volume", "9")
    r.step("while hidden")
    r.ask("show")
    r.step("shown again", 0.5)
    r.ask("toast", "volume", "9")


def ends(r):
    """Popups of modules at the ends of the bar, on bars of odd heights."""
    for extra in ("height = 20", "height = 90", "height = 32\nmargin = 40\nedge = 'bottom'", "height = 32\nfont-size = 30", "height = 32\npadding = 0"):
        for left, right in (('["volume"]', "[]"), ("[]", '["volume"]')):
            r.config(f"left = {left}\ncenter = []\nright = {right}\n[bar]\n{extra}\ntooltip-delay = 60\n" + SOUND, reload=r.daemon is not None)
            if r.daemon is None:
                r.play_sound()
                r.start()
            time.sleep(0.4)
            r.on("volume")
            r.step(f"tooltip {extra!r} {left}", 0.4)
            r.click("volume", "right")
            r.step(f"popup {extra!r} {left}", 0.4)
            r.key("Down")
            r.step("its button lit")
            r.key("Escape")
            r.ask("toast", "volume", "31")
            r.step(f"toast {extra!r} {left}", 0.4)
            r.away()
            time.sleep(1.4)


ODD = dict(menus=menus, menu_storms=menu_storms, middles=middles, scaled=scaled, rail=rail, icons=icons, buttons=buttons, keys=keys, words=words, counts=counts, ends=ends)
