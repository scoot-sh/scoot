#!/usr/bin/env python3
"""soak.py PROGRAMS LOCKER MINUTES [OUT]: does a desktop that runs for days grow?

A whole desktop from the folder PROGRAMS (Blood's or Rust's) in a room of its own: scoot
with Xwayland and two screens, the bar beside a played sound server, player, tray and
logind, the wallpaper with a slideshow, the notifier, the switcher. For MINUTES it is used
at some ten times a person's pace: windows, workspaces, keys that start commands, the
launcher, the look gallery, looks, reloads, scales, screens off and on, popups, toasts,
cards, the center, both clipboards both ways, X programs, wallpapers, lock and unlock.

LOCKER says of itself that its checker is a pretended one (../pretended.sh): bench/probes'
lock-check for Blood, lock-probe for Rust.

Once a minute all of it goes back to one and the same state, and once at rest each program
is counted (../growth.py): memory of its own, descriptors, threads, children and those of
them that ended and were never let go, those also before the rest, and over 10 s its
processor time and how often it woke. OUT keeps a line for each. Then a line is drawn
through the second half: "GROWS" if it rises for sure and by enough to matter. It ends with
1 if anything grows, a program ended or was replaced, or what is done has no effect. In 20
minutes it finds 30 KB a minute only sometimes, in 60 it finds 10.

SEED draws another order. TOOLS are folders with xclip, wl-copy and xterm, for PATH. Needs
foot, Xwayland, dbus-daemon, perl and SCOOT_TEST_FONTS."""
import os, sys; sys.path[1:1] = [os.path.dirname(os.path.dirname(os.path.realpath(__file__))), os.path.dirname(os.path.dirname(os.path.realpath(__file__))) + "/bar"]
import atexit, collections, json, random, shutil, struct, subprocess, tempfile, time, zlib
import stopped
from growth import count, counted, judge

if len(sys.argv) not in (4, 5): sys.exit(__doc__)
PROGRAMS, LOCKER = map(os.path.realpath, sys.argv[1:3]); MINUTES = int(sys.argv[3])
OUT = open(sys.argv[4], "w") if len(sys.argv) == 5 else None
BENCH = os.path.dirname(os.path.dirname(os.path.realpath(__file__))); LOOKS = os.path.realpath(BENCH + "/../../looks")
from bus_scenes import HERE as ITEM_AT, KEEPER, MP, PLAYER, WATCHER, track
from fakebus import Conn, Thing, V
from popup_scenes import Logind, entry, item

FONT = os.environ.get("SCOOT_TEST_FONTS", "") + "/dejavu/DejaVuSans.ttf"
os.path.exists(FONT) or sys.exit("SCOOT_TEST_FONTS has no " + FONT)
if subprocess.run(["bash", BENCH + "/pretended.sh", LOCKER]).returncode: sys.exit(9)
R = random.Random(int(os.environ.get("SEED", "1"))); D = tempfile.mkdtemp(prefix="blood-soak-", dir="/tmp"); KIDS, PASSING, HOME = [], [], []
os.chmod(D, 0o700)
CTL = PROGRAMS + ("/scootctl" if os.path.exists(PROGRAMS + "/scootctl") else "/scoot")
for x in ("bin", "run", "cfg/scoot", "state", "cache", "data/applications", "pulse", "pics"): os.makedirs(D + "/" + x)
os.chmod(D + "/run", 0o700)
for p in ("scootbar", "scootbg", "scootnotify", "scootlaunch", "scoot-look"):
    if os.path.exists(f"{PROGRAMS}/{p}"): os.symlink(f"{PROGRAMS}/{p}", f"{D}/bin/{p}")
os.symlink(CTL, D + "/bin/scoot")
def put(name, text, mode=0o644):
    open(D + "/" + name, "w").write(text); os.chmod(D + "/" + name, mode)
put("bin/said", "#!/bin/sh\nexit 0\n", 0o755)
for n in ("Files", "Editor", "Music"): put(f"data/applications/{n}.desktop", f"[Desktop Entry]\nType=Application\nName={n}\nExec=said {n}\n")
put("fonts.conf", f"<fontconfig><dir>{os.environ['SCOOT_TEST_FONTS']}</dir><cachedir>{D}/cache/fonts</cachedir></fontconfig>")
ENV = {"PATH": D + "/bin:" + os.environ["PATH"] + ":" + os.environ.get("TOOLS", ""), "HOME": D, "USER": "nobody", "LANG": "C.UTF-8", "TZ": "UTC", "XDG_RUNTIME_DIR": D + "/run",
       "XDG_CONFIG_HOME": D + "/cfg", "XDG_STATE_HOME": D + "/state", "XDG_CACHE_HOME": D + "/cache", "XDG_DATA_HOME": D + "/data", "XDG_DATA_DIRS": D + "/data", "FONTCONFIG_FILE": D + "/fonts.conf",
       "SCOOT_SOCKET": D + "/run/ipc.sock", "SCOOT_LOOKS_DIR": LOOKS, "SCOOT_RENDERER": "cpu", "PULSE_SERVER": f"unix:{D}/pulse/native",
       "DBUS_SESSION_BUS_ADDRESS": f"unix:path={D}/session", "DBUS_SYSTEM_BUS_ADDRESS": f"unix:path={D}/system"}

class Bad(Exception): pass

def start(name, *words, among=KIDS):
    p = subprocess.Popen(words, env=ENV, cwd=D, stdin=subprocess.DEVNULL, stdout=open(f"{D}/{name}.log", "ab"), stderr=subprocess.STDOUT)
    among.append(p); return p

def ours():
    """Every process of the room, by the folder in its environment."""
    mark, got = ("XDG_RUNTIME_DIR=" + D + "/run").encode(), []
    for p in filter(str.isdigit, os.listdir("/proc")):
        try:
            if mark in open(f"/proc/{p}/environ", "rb").read(): got.append(int(p))
        except OSError: pass
    return got

@atexit.register
def clean():
    for p in KIDS + PASSING + HOME:
        if p.poll() is None: p.terminate()
    end = time.time() + 5
    while time.time() < end and any(p.poll() is None for p in KIDS): time.sleep(.05)
    for p in ours():
        try: os.kill(p, 9)
        except OSError: pass
    for p in KIDS + PASSING + HOME: p.wait()
    if not os.environ.get("KEEP"): shutil.rmtree(D, ignore_errors=True)
stopped.on_term()

DONE, FAILED = collections.Counter(), collections.Counter()
def run(*words, feed=None, wait=20, may_fail=False):
    try: p = subprocess.run(list(map(str, words)), env=ENV, cwd=D, input=feed, capture_output=True, timeout=wait)
    except subprocess.TimeoutExpired:
        if not may_fail: FAILED[" ".join(map(str, words[:3])).replace(PROGRAMS + "/", "") + ": no answer"] += 1
        return b""
    if p.returncode and not may_fail: FAILED[" ".join(map(str, words[:4])).replace(PROGRAMS + "/", "") + ": " + (p.stderr or p.stdout).decode(errors="replace").strip()[:90]] += 1
    return p.stdout
def msg(*w, **k): return run(CTL, "msg", *w, **k)
def bar(*w, **k): return run(PROGRAMS + "/scootbar", "msg", *w, **k)
def note(*w, **k): return run(PROGRAMS + "/scootnotify", "msg", *w, **k)
def until(ready, what, seconds=15):
    end = time.time() + seconds
    while not ready():
        if time.time() > end: raise Bad("waited in vain until " + what)
        time.sleep(.03)
def windows():
    try: return json.loads(msg("windows"))["windows"]
    except (ValueError, KeyError): return []
def locked(): return b"true" in msg("locked")

def scoot_config(gap=12):
    put("cfg/scoot/config.toml", f"""[layout]
gap = {gap}
[animation]
enabled = true
[xwayland]
enabled = true
[lock]
command = ["{LOCKER}", "--font", "{FONT}"]
[binds]
"super+F1" = "spawn true"
"super+F2" = "spawn sh -c 'sleep 0.1; exit 3'"
"super+F3" = "spawn said"
""")
BARS = ["", "edge = 'bottom'", "height = 40", "radius = 9\nshadow = 'soft'\nmargin = 9"]
def bar_config(more=""):
    put("cfg/scoot/bar.toml", f"""left = ["workspaces", "window-title"]
center = ["volume", "power", "note"]
right = ["media", "tray", "clock"]
[bar]
{more}
[clock]
format = "%H:%M:%S"
[volume]
on-right-click = "popup"
[power]
on-click = "popup"
lock-command = ["true"]
logout-command = ["true"]
[push.note]
placeholder = "none"
""")

# The pages of a program that was only just built count as its own until they are on the disk.
os.sync()
# The room.
for kind in ("session", "system"):
    put(kind + ".conf", f'<busconfig><type>{kind}</type><auth>EXTERNAL</auth><listen>unix:path={D}/{kind}</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
    start("bus", "dbus-daemon", "--nofork", "--config-file", f"{D}/{kind}.conf"); until(lambda: os.path.exists(f"{D}/{kind}"), "there is a bus")
def fake(kind="session", objects=None, serve=None):
    f = Thing(f"{D}/{kind}", objects or {})
    if serve: f.serve = serve
    return f
LOGIND = fake("system", serve=Logind()); LOGIND.own("org.freedesktop.login1")
start("sound", "perl", BENCH + "/bar/pulse.pl", D + "/pulse/native", D + "/asked"); until(lambda: os.path.exists(D + "/pulse/native"), "there is sound")
def level(what):
    put("pulse/native.new", what + "\n"); os.rename(D + "/pulse/native.new", D + "/pulse/native.do")
def png(path, w, h, k):
    rows = b"".join(b"\0" + bytes(v & 255 for x in range(w) for v in (x * 5 + k * 60, y * 7, x + y + k * 90)) for y in range(h))
    chunk = lambda n, d: struct.pack(">I", len(d)) + n + d + struct.pack(">I", zlib.crc32(n + d))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
for k in range(4): png(f"{D}/pics/{k}.png", 320, 200, k)

scoot_config(); bar_config()
SCOOT = start("scoot", PROGRAMS + "/scoot", "--headless", "--width", "1280", "--height", "800", "--outputs", "2", "--socket", ENV["SCOOT_SOCKET"])
until(lambda: os.path.exists(ENV["SCOOT_SOCKET"]) and any(n.startswith("wayland-") and "." not in n for n in os.listdir(D + "/run")), "scoot is up")
ENV["WAYLAND_DISPLAY"] = [n for n in os.listdir(D + "/run") if n.startswith("wayland-") and "." not in n][0]
ENV["SCOOT_LOOK_STATE"] = f"{D}/run/scoot-look-{ENV['WAYLAND_DISPLAY']}"
def x_display():
    """What scoot tells its children."""
    msg("action", "spawn", "sh", "-c", "echo $DISPLAY > %s/display" % D)
    until(lambda: os.path.exists(D + "/display") and open(D + "/display").read().strip(), "there is an X display")
    return open(D + "/display").read().strip()
ENV["DISPLAY"] = x_display()
OUTPUTS = [o["id"] for o in json.loads(msg("outputs"))["outputs"]]
BG = start("scootbg", PROGRAMS + "/scootbg", "daemon"); BAR = start("scootbar", PROGRAMS + "/scootbar", "daemon", "--font", FONT); NOTIFY = start("scootnotify", PROGRAMS + "/scootnotify", "daemon", "--font", FONT)
until(lambda: bar("version", may_fail=True) and note("version", may_fail=True) and run(PROGRAMS + "/scootbg", "query", may_fail=True), "bar, notifier and wallpaper answer")

def foot(*what): return ("foot", "-o", "cursor.blink=no", *what)
ICONS, SOUND = [], []
def icon():
    a = fake(objects=item()); a.menu = entry(0, None, [entry(i, "Row %d" % i) for i in range(1, R.randrange(3, 8))])
    a.call("org.kde.StatusNotifierWatcher", KEEPER, WATCHER, "RegisterStatusNotifierItem", "s", (ITEM_AT,)); ICONS.append(a)
def person(): return R.choice(["left", "right"])

# What is done. Each is one thing that a person does, or the programs around him.
def a_window():
    if len(windows()) < 7: start("foot", *foot("sh", "-c", "ls /; exec cat"), among=PASSING)
    else: msg("action", "close")
def a_close():
    if len(windows()) > 3: msg("action", "close")
def a_move(): msg("action", *R.choice([["focus-column", person()], ["move-column", person()], ["focus-window", "up"], ["consume-or-expel", person()], ["cycle-column-width"], ["toggle-maximize"], ["toggle-fullscreen"], ["toggle-floating"], ["focus-workspace", R.choice(["up", "down"])], ["move-window-to-workspace", R.choice(["up", "down"])], ["focus-output-right"], ["focus-output-left"], ["move-window-to-output-right"]]), may_fail=True)
def a_type(): msg("type", R.choice(["hello", "a line of text", "x"])); msg("key", "Return")
def a_command(): msg("key", R.choice(["super+F1", "super+F2", "super+F3"]))
def a_pointer():
    x, y = R.randrange(1280), R.randrange(800); msg("pointer", "move", x, y)
    if R.random() < .6: msg("pointer", "click", x, y, R.choice(["left", "left", "right"]))
    if R.random() < .3: msg("pointer", "scroll", 0, R.choice([-15, 15, 45]))
def a_launcher():
    p = start("scootlaunch", PROGRAMS + "/scootlaunch", "--font", FONT, among=PASSING); time.sleep(.5)
    msg("type", R.choice(["fi", "ed", "mu"])); msg("key", R.choice(["Return", "Escape", "Escape"])); over(p)
def a_gallery():
    p = start("scootlaunch", PROGRAMS + "/scootlaunch", "--looks", among=PASSING); time.sleep(1); msg("key", "Right"); time.sleep(.2); msg("key", "Escape"); over(p)
def over(p):
    try: p.wait(3)
    except subprocess.TimeoutExpired: msg("key", "Escape"); stopped.end(p)
def a_switcher():
    for _ in range(R.randrange(1, 4)): msg("action", "switcher", "next")
    msg("action", "switcher", R.choice(["commit", "cancel"]))
def a_lock():
    msg("lock", "--wait")
    if R.random() < .5: msg("type", "wrong"); msg("key", "Return"); time.sleep(.3)
    unlock()
def unlock():
    for _ in range(5):
        msg("type", "right"); msg("key", "Return")
        end = time.time() + 4
        while time.time() < end:
            if not locked(): DONE["unlocked"] += 1; return
            time.sleep(.05)
        for _ in range(12): msg("key", "BackSpace")
    raise Bad("the lock does not open")
LOOK = [None]
def look(name):
    if LOOK[0] != name: run(D + "/bin/scoot", "look", "apply", name, "--no-toolkit"); LOOK[0] = name
def a_look(): look(R.choice(["afterglow", "linen"]))
def a_reload(): scoot_config(R.choice([4, 12, 20])); msg("reload")
def a_scale(): msg("output-scale", R.choice(OUTPUTS), R.choice(["1", "1.25", "1.5", "2"]))
def a_dark(): o = R.choice(OUTPUTS); msg("output-power", o, "off"); time.sleep(.2); msg("output-power", o, "on")
def a_popup(): bar("invoke", *R.choice([("volume", "popup"), ("power", "popup"), ("tray", "menu", 0)]), may_fail=True)
def a_bar(): bar_config(R.choice(BARS)); bar("reload")
def a_toast(): bar("toast", "volume", R.randrange(130)); msg("toast", "clipboard")
def a_level(): level(R.choice(["level %d" % R.randrange(150), "mute 1", "mute 0"]))
def a_news(): bar("set", "note", json.dumps({"text": R.choice(["ok", "a longer note"]), "class": R.choice(["normal", "urgent"])}))
def a_player():
    if SOUND and R.random() < .3: SOUND.pop().close()
    elif not SOUND:
        p = fake(objects={MP: {PLAYER: dict(PlaybackStatus=V("s", "Playing"), Metadata=track("One", "Ada"), CanGoNext=V("b", True), CanGoPrevious=V("b", True), CanControl=V("b", True))}}); p.own("org.mpris.MediaPlayer2.vlc"); SOUND.append(p)
    else: SOUND[0].set(MP, PLAYER, Metadata=track(R.choice(["One", "Another, longer song"]), "Ada"))
def a_tray():
    if len(ICONS) > 2 or ICONS and R.random() < .4: ICONS.pop().close()
    else: icon()
def a_card():
    a = fake(); got = a.call("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i",
        (R.choice(["mail", "chat"]), 0, "", "A title %d" % R.randrange(99), "and a <b>body</b>", ["open", "Open"], {"urgency": V("y", R.choice([0, 1, 1, 2]))}, R.choice([-1, 500, 0])))
    a.close()
    if isinstance(got, str) or not got: FAILED["a card: %s" % got] += 1
def a_dismiss(): note("dismiss", *R.choice([(), ("--all",)]), may_fail=True)
def a_center(): note("center", "open"); time.sleep(.3); note("center", "close")
def give(*words, text):
    """What it copied is handed out by a program that stays, so nobody waits for its last word."""
    subprocess.run(words, env=ENV, input=text, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
def a_copy():
    text = b"x" * R.choice([5, 3000, 200_000]); kind = R.random()
    if kind < .5: give("wl-copy", text=text); got = run("wl-paste", "-n")
    else:
        # An X program copies only while one has the keyboard.
        give("xclip", "-selection", "clipboard", text=text); got = run("xclip", "-o", "-selection", "clipboard", may_fail=True, wait=5)
    if len(got) == len(text): DONE["copied"] += 1
def a_x():
    p = start("xterm", "xterm", "-e", "sleep", "30", among=PASSING); n = time.time() + 4
    while time.time() < n and not any("term" in (w.get("app_id") or "").lower() for w in windows()): time.sleep(.05)
    else: DONE["X window"] += time.time() < n
    msg("type", "abc"); stopped.end(p)
def a_wallpaper():
    # Two minutes of three are the slideshow's, which turns once a minute.
    if MINUTE[0] % 3 != 2: return
    way = R.choice([[], ["--transition", R.choice(["fade", "wipe", "grow"]), "--duration-ms", "400"]])
    run(PROGRAMS + "/scootbg", "set", *R.choice([[f"{D}/pics/{R.randrange(4)}.png"], ["#204060"]]), *way)
def a_shot(): msg("screenshot", "--out", D + "/shot.png")

ODDS = {a_window: 6, a_close: 5, a_move: 14, a_type: 6, a_command: 12, a_pointer: 14, a_launcher: 3, a_gallery: 1, a_switcher: 4, a_lock: 2, a_look: 2, a_reload: 2, a_scale: 2, a_dark: 2, a_popup: 6, a_bar: 2,
        a_toast: 3, a_level: 5, a_news: 4, a_player: 4, a_tray: 3, a_card: 9, a_dismiss: 5, a_center: 2, a_copy: 4, a_x: 2, a_wallpaper: 3, a_shot: 2}

MINUTE = [0]
def rest():
    """One and the same state each time, or what is open is counted for a leak."""
    if locked(): unlock()
    msg("pointer", "button", "left", "release")
    for _ in range(2): msg("key", "Escape")
    for p in PASSING:
        if p.poll() is None: stopped.end(p)
    PASSING.clear()
    scoot_config(); bar_config(); look("afterglow"); msg("reload"); bar("reload")
    for o in OUTPUTS: msg("output-power", o, "on"); msg("output-scale", o, "1")
    HOME[:] = [p for p in HOME if p.poll() is None]
    while len(HOME) < 2: start("home", *foot("-a", "home", "sleep", "infinity"), among=HOME)
    until(lambda: len(windows()) == 2, "two windows are left")
    for w in windows():
        msg("action", "set-fullscreen", w["id"], "off", may_fail=True); msg("action", "set-maximized", w["id"], "off", may_fail=True); msg("action", "set-floating", w["id"], "off", may_fail=True)
        msg("action", "focus-window-id", w["id"]); msg("action", "move-window-to-output-index", 0, may_fail=True); msg("action", "move-window-to-workspace-index", 0, may_fail=True); msg("action", "set-column-width", "0.5", may_fail=True)
    while SOUND: SOUND.pop().close()
    while len(ICONS) > 1: ICONS.pop().close()
    if not ICONS: icon()
    level("level 50"); level("mute 0"); bar("set", "note", '{"text": "ok", "class": "normal"}')
    note("center", "close", may_fail=True); note("dismiss", "--all", may_fail=True); note("clear", "--all", may_fail=True)
    run("wl-copy", "--clear", may_fail=True)
    if MINUTE[0] % 3 in (0, 2): run(PROGRAMS + "/scootbg", "set", D + "/pics", "--every", "1m")
    msg("pointer", "move", 640, 500)
    # The frame, a toast, a card and the switcher's patience are over by then.
    time.sleep(6)

def named(what):
    for p in ours():
        try: words = open(f"/proc/{p}/cmdline").read().split("\0")
        except OSError: continue
        if what in " ".join(words[:2]): return p
    return None
def who():
    got = {"scoot": SCOOT.pid, "scootbar": BAR.pid, "scootbg": BG.pid, "scootnotify": NOTIFY.pid}
    if (p := named("scootlaunch --switcher")): got["switcher"] = p
    return got
def left_over():
    """What ended and was not let go while there was something to do all the time: at rest it may be."""
    return {n: count(p)["dead children"] for n, p in who().items()}
def look_at(): return counted(who(), also={"the room": {"processes": len(ours())}})

def main():
    seen, bad, begun = [], [], time.time(); deeds = list(ODDS)
    icon(); rest()
    try:
        for minute in range(MINUTES):
            MINUTE[0] = minute
            # What is left of the minute is for coming to rest and for counting.
            end = max(begun + 60 * (minute + 1) - 21, time.time() + 15)
            while time.time() < end:
                for p in KIDS[:]:
                    if p.poll() is not None: raise Bad(f"{p.args[0]} ended with {p.returncode}")
                a = R.choices(deeds, ODDS.values())[0]; DONE[a.__name__[2:]] += 1; a(); time.sleep(R.choice([0, .05, .1, .2, .3]))
            left = left_over(); rest(); s = look_at(); seen.append(s)
            for n, k in left.items():
                if n in s: s[n]["dead in use"] = k
            if OUT: OUT.write(json.dumps({"minute": minute, "at": round(time.time() - begun)} | s) + "\n"); OUT.flush()
            print(minute, " ".join(f"{n}={s[n]['own KB']}K/{s[n]['files']}f/{s[n]['children']}c/{s[n]['dead children']}z/{s[n]['rest ms']}ms" for n in s if n != "the room"), s["the room"]["processes"], flush=True)
    except (Bad, OSError) as e:
        bad.append(f"after {len(seen)} minutes: {e}")
        for n in ("scoot", "scootbar", "scootbg", "scootnotify"): print(f"-- {n}:", open(f"{D}/{n}.log", errors="replace").read()[-900:])
    if len(seen) >= 10: bad += judge(seen)
    minutes = max((time.time() - begun) / 60, 1); deedsdone = sum(DONE[a.__name__[2:]] for a in deeds)
    print(f"done: {deedsdone} things, {deedsdone / minutes:.0f} a minute:", ", ".join(f"{k} {v}" for k, v in DONE.most_common()))
    if FAILED: print("did not go well:", "; ".join(f"{k} x{v}" for k, v in FAILED.most_common(12)))
    for what, least in (("unlocked", DONE["lock"] * .9), ("copied", DONE["copy"] * .4), ("X window", DONE["x"] * .8)):
        if DONE[what] < least: bad.append(f"{what} only {DONE[what]} times: it proves nothing of that")
    print("\n".join("BAD " + b for b in bad) or "ok: nothing grows"); sys.exit(bool(bad))
main()
