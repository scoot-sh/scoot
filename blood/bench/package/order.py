#!/usr/bin/env python3
"""order.py BUILT_DIR RUST_DIR OUT_DIR [PROGRAM...]: writes OUT_DIR/PROGRAM.txt, the
functions that a program runs at its start and in its common actions, in the order of
their first call. The linker lays them side by side (nix/blood-apps.nix), so a program
that rests has less of itself in memory: the kernel maps 64 KB around every page touched.

BUILT_DIR holds the programs built as they are shipped, each with lld's map beside it as
NAME.map (BLOOD_MAP, see blood/link.sh). Programs built with --symbols will not do: they have
other functions, and 440 KB of the compositor's start were in no list. BUILT_DIR also has
lock-check, the locker with a pretended PAM, with its map; scootlock-check, a checker that asks
no real PAM; and portal-probe. What is played is what DOES names: first what every session does,
then a day's use, in the other benches' own scenes. FONT and LOOKS as in speed.py. STANDIN_SO is
a pretended machine for "scoot --tty" (seat.py), MESA Mesa's folder, for its GPU part in software
(soft-gl.sh), and X11_TOOLS the X programs that xwayland-scenes.sh names; what lacks its tool is
left out, which is said. Needs cc, on 64-bit ARM; on x86 nearly all names are the same (124 of
the portal's 134). Run it under "unshare -rm": the login and the lock hide their memory from
their own user, and greet-scenes.sh hides the system's bus. RUST_DIR has the desktop that the program
is played on: take the folder of a package in Blood, as Rust's scoot does not tell a new window of the
pointer above it, and what a start does with that would be missing in it. ONLY=NAME,... plays only these
scenes ("a session" is the usual one), SAVE is a file that keeps what was found, so that several
short runs make one list, LOG one for what the scenes say, and HAD the folder of the former lists,
blood/order if it is not set; empty: nothing is kept of them (order_list.py)."""
import json, os, shutil, subprocess, sys, tempfile, time
from order_list import heirs, lay, listed, marked, read, write
if len(sys.argv) < 4: sys.exit(__doc__)
HERE = os.path.dirname(os.path.realpath(__file__)); BENCH = os.path.dirname(HERE); sys.path.insert(1, BENCH + "/bar"); FROM, RUST, OUT = map(os.path.realpath, sys.argv[1:4]); wanted = sys.argv[4:]
# On another disk than the root folder's a program asks otherwise whether its files answer (scootkit/reach.blood).
if os.stat(tempfile.gettempdir()).st_dev != os.stat("/").st_dev: sys.exit("order.py: %s is on another disk than /, where a start runs other functions: set TMPDIR" % tempfile.gettempdir())
top = tempfile.mkdtemp(prefix="blood-order-"); SAYS = open(os.environ.get("LOG") or top + "/says", "a+")
CONFIG = """[layout]
gap = 12
[appearance]
focus_ring_width = 3
background_color = "#203040"
"""
ACTIONS = """focus-column left
focus-column right
focus-window up
focus-window down
move-column left
consume-or-expel left
move-window down
consume-or-expel right
cycle-column-width
set-column-width 1
toggle-maximize
toggle-maximize
toggle-fullscreen
toggle-fullscreen
toggle-floating
toggle-floating-focus
toggle-floating-focus
toggle-floating
move-window-to-workspace down
focus-workspace down
focus-workspace up
focus-output-right
focus-output-left
switcher next
switcher commit
focus-recent 1
close""".split("\n")
STEPS = """set @a.png
set @b.jpg --mode fit --fill '#203040' --transition fade --duration-ms 300
set @c.webp --mode center --transition wipe --angle 90 --duration-ms 300
set @d.gif --mode tile --transition grow --duration-ms 300
set @a.png --mode stretch --transition bloom --duration-ms 300 --glow '#fd8c60'
set @b.jpg --output headless-2 --transition curtain --duration-ms 300
set @a.png --workspace 2 --transition dawn --duration-ms 300
@action focus-workspace down
@action focus-workspace up
@scale 1 1.5
@scale 1 1
@restart
query
clear
apply-config '{"color":"#112233","output":{"headless-2":{"image":"@a.png","mode":"fit"}}}'""".split("\n")
SEAT = "start pointing two plugs terminals power devices lights touchpad moves told colors".split()
LAID = {}
def OWN(names, seen={}):
    if id(names) not in seen: seen[id(names)] = {n for all in names.values() for n in all}
    return seen[id(names)]
def part(name, end, *argv, given=None):
    """A bench's own scenes, without its rounds; with the arguments `given`, if it takes others."""
    file = HERE + "/" + name; space = {"__file__": file, "__name__": name}; kept, sys.argv = sys.argv, [name, *(given or [RUST, top, "1", *argv])]
    scenes, found, _ = open(file).read().partition(end)
    if not found: sys.exit("%s has no \"%s\", where its rounds begin" % (name, end))
    try: exec(compile(scenes, file, "exec"), space)
    finally: sys.argv = kept
    return space
def wrap(name):
    """A program of this name in `top` that is traced each time it starts."""
    exe = FROM + "/" + name
    # The pretended machine has another /dev, so not what lies in /dev/shm.
    if name == "scoot": exe = shutil.copy(exe, top + "/.scoot-wrapped")
    start, names, sections = read(FROM + "/" + name + ".map"); LAID[name] = start, sections
    open(top + "/" + name + ".fns", "w").write("\n".join("%x" % a for a in names))
    open(top + "/" + name, "w").write('#!/bin/sh\necho >>%s.starts; ORDER_FNS=%s.fns ORDER_OUT=%s.ran exec %s/order %s "$@"\n' % (*[top + "/" + name] * 3, top, exe)); os.chmod(top + "/" + name, 0o755)
    return names
try:
    subprocess.run(["cc", "-O2", "-o", top + "/order", HERE + "/order.c"], check=True)
    speed, parts = part("../speed/speed.py", "ALL = collections"), part("../speed/memory-parts.py", "save = os.environ")
    speed["OTHER"].clear(); speed["PICTURES"] = top; speed["png"](top + "/1.png", 7); speed["png"](top + "/2.png", 5)
    def quiet(scene, desk):
        w = parts["World"](desk)
        try: list(parts[scene](w, top))
        finally: w.close()
    def screen(name): script("lock/greet-scenes.sh", top + "/" + name, top + "/greet", "cost", **HELPERS)
    # The packages have none of these: the scenes then build their own.
    HELPERS = {k: RUST + "/" + f for k, f in (("PROBE", "dbus-probe"), ("EARS", "a11y-probe")) if os.path.exists(RUST + "/" + f)}
    def client():
        speed["DIRS"]["rust"] = top
        try: speed["control"]("rust")
        finally: speed["DIRS"]["rust"] = RUST
    def script(name, *argv, **env):
        """Another bench, which plays its scenes itself; what it compares is not asked, as a traced program is slow."""
        how = [sys.executable] if name.endswith(".py") else [shutil.which("bash")]
        subprocess.run([*how, BENCH + "/" + name, *argv], env={**os.environ, "SCOOT": RUST + "/scoot", "MSG": RUST + "/scoot", "PANEL_FONT": speed["FONT"], "SCALES": "1", **env}, stdout=SAYS, stderr=SAYS)
    def popups():
        """The bar's own menu and a tooltip. No row is ever pressed: they end the session."""
        w = speed["World"](bus=True); point = lambda *a: (w.msg("pointer", *map(str, a)), time.sleep(.3))
        try:
            w.start([speed["program"]("blood", "scootbar"), "daemon", "--font", speed["FONT"]]); time.sleep(2)
            point("click", 1882, 26)
            for y in 59, 86, 113, 140: point("move", 1780, y)
            point("click", 1882, 26); point("click", 1882, 26); point("click", 1882, 26)
            point("move", 1820, 26); time.sleep(1.5); point("move", 900, 600)
        finally: w.close()
    def kinds():
        """Each kind of popup, a tooltip and a toast, of bars with a config and with something to tell.
        The shortest work comes first: it lies next to the start, and is felt most when it brings pages in."""
        space = part("../bar/popup-kinds.py", "os.makedirs(popups.DIR", given=[top + "/kinds", RUST + "/scootbar", top + "/scootbar", RUST + "/scoot"])
        os.makedirs(top + "/kinds", exist_ok=True); kept = dict(os.environ)
        def all():
            for kind in "toast", space["tray"], space["power"], space["volume"], space["tip"]: space["one"]("blood", top + "/scootbar", kind, {})
        try: space["popups"].on_a_screen(all)
        finally: os.environ.clear(); os.environ.update(kept)
    def dressed():
        """All the shell apps on one desktop, in two looks: cards, center, popup, launcher and gallery."""
        lent = [n for n in ("scootctl", "scootbar", "scootbg", "scootlaunch", "scootnotify") if not os.path.exists(top + "/" + n)]
        for n in lent: os.symlink((FROM if os.path.exists(FROM + "/" + n) else RUST) + "/" + n, top + "/" + n)
        try: script("look/wear-live.sh", RUST, top, speed["LOOKS"], top + "/dressed", WEAR="linen afterglow")
        finally:
            # Or wrap() would write the next program's wrapper through its link, over the program.
            for n in lent: os.unlink(top + "/" + n)
    def windows(*flags):
        """A look, terminals that come, move, grow, float and go, workspaces, menus of the pointer and two screens."""
        w = speed["World"]("blood", config=CONFIG, flags=("--outputs", "2", *flags)); act = lambda *a: (w.msg("action", *map(str, a)), time.sleep(.12))
        try:
            w.env["SCOOT_LOOKS_DIR"] = speed["LOOKS"]
            for i in range(4): w.start([shutil.which("foot"), "-a", "app%d" % i, "-T", "window %d" % i, shutil.which("cat")]); time.sleep(.4)
            for a in ACTIONS: act(*a.split())
            for x in range(0, 900, 90): w.msg("pointer", "move", str(x), "300")
            w.msg("pointer", "click", "300", "300"); w.msg("pointer", "scroll", "0", "30"); w.msg("type", "Hello, World"); w.msg("key", "super+Right")
            w.msg("output-scale", "1", "1.5"); time.sleep(.3); w.msg("output-scale", "1", "1"); w.msg("output-power", "2", "off"); time.sleep(.2); w.msg("output-power", "2", "on"); time.sleep(.2)
            open(w.dir + "/cfg/scoot/config.toml", "w").write(CONFIG.replace("= 3", "= 4")); w.msg("reload"); w.msg("toast", "volume", "--value", "40"); time.sleep(1.5)
            for k in w.kids[-4:]: k.terminate(); time.sleep(.3)
        finally: w.close()
    def clients():
        """What programs ask for beside windows: menus, clipboard, drag and drop, dialogs, pictures of the screen, a locker."""
        script("compositor/compositor-talk.py", RUST + "/scoot", top + "/scoot", "panel_and_menu", "nesting", "clipboard", "primary", "dragging", "dialogs", "themed", "presentation", "typing", "capture", "outputs", "lock", "idle", "partly", "made", "far_motion", "far_keys")
    def seat():
        """On a screen of its own, with a seat, keyboards, a pointer and a touchpad, all pretended."""
        soft = {"LIBGL_ALWAYS_SOFTWARE": "1", "GBM_BACKENDS_PATH": os.environ["MESA"] + "/lib/gbm", "__EGL_VENDOR_LIBRARY_FILENAMES": os.environ["MESA"] + "/share/glvnd/egl_vendor.d/50_mesa.json"} if os.environ.get("MESA") else {}
        script("card/seat.py", top + "/scoot", *SEAT, *(["gpu"] if soft else []), ALSO=top, **soft)
    def x11():
        """X programs: windows, dialogs and menus of all kinds, and the clipboard both ways."""
        script("compositor/xwayland-try.sh", top + "/scoot", top + "/x11", BENCH + "/compositor/xwayland-scenes.sh", TOOLS=os.environ["X11_TOOLS"])
    def gl():
        script("soft-gl.sh", sys.executable, BENCH + "/compositor/compositor-talk.py", RUST + "/scoot", top + "/scoot", "panel_and_menu", "presentation", "shapes", "made", "capture", FLAGS="--renderer gpu")
    def wallpapers():
        """Pictures of each format and mode, transitions, one for a workspace, a slideshow, and a start that shows them again."""
        at = top + "/pictures/"; os.makedirs(at + "many", exist_ok=True)
        for file, how in ("a.png", "gradient:#d08040-#203060"), ("b.jpg", "plasma:#40d080-#602030"), ("c.webp", "gradient:#102030-#c0d0e0"), ("d.gif", "gradient:#ff0000-#0000ff"), ("many/1.png", "gradient:#304050-#90a0b0"), ("many/2.jpg", "gradient:#805030-#90a0b0"):
            subprocess.run(["magick", "-seed", "3", "-size", "900x600", how, at + file], check=True)
        open(top + "/steps", "w").write("\n".join(l.replace("@", at) if not l.startswith("@") else l for l in STEPS) + "\n")
        script("wallpaper/bg-daemon.sh", RUST + "/scoot", RUST + "/scootbg", top + "/scootbg", top + "/steps")
        w = speed["World"](); me = top + "/scootbg"
        try: w.start([me, "daemon", "--no-restore"]); time.sleep(1); w.run(me, "set", at + "many", "--every", "1m", "--shuffle", "--transition", "fade"); time.sleep(62)
        finally: w.close()
    def cards():
        for name in "notify-look.sh", "notify-hands.sh", "notify-center.sh": script("notify/" + name, top + "/" + name, top + "/scootnotify", "1")
    def panel():
        """A look, icons, a search with results, programs that start, menus of other programs, windows."""
        script("launch/launch-panel.py", RUST + "/scootlaunch", top + "/scootlaunch", "walk", "type", "start", "action", "click", "wheel", "look-light", "dmenu", "dmenu-password", "windows", "move-start", LOOKS="") # There: files.
        script("launch/launch-switcher.py", RUST + "/scootlaunch", top + "/scootlaunch")
        # SIZE is a program's name in `nix develop`. The bench copies the compositor beside looks of its own: a package's
        # wrapper would go back to the package's looks.
        bare = os.path.dirname(os.path.realpath(RUST + "/scoot")) + "/.scoot-wrapped"
        script("launch/launch-looks.py", RUST + "/scootlaunch", top + "/scootlaunch", "filter", "keep", "click", SCOOT=bare if os.path.exists(bare) else RUST + "/scoot", LOOKS=speed["LOOKS"], SIZE="1280x800", ONCE="1", SLOW=".5", SCOOTBG=RUST + "/scootbg")
    def locked():
        """Wrong passwords, a wait, Caps Lock, a look, a picture behind it, layouts and a second screen."""
        script("lock/lock-scenes.sh", top + "/lock-check", top + "/locked", "basic", "capslock", "again", "picture", "layouts", "outputs", "scale2")
    def lock_looks():
        script("lock/lock-scenes.sh", top + "/lock-check", top + "/locked", "light")
    def logins():
        """A picture, a face, people, sessions, a code from a phone, the buttons of the corner and two layouts."""
        script("lock/greet-scenes.sh", top + "/scootgreet", top + "/logins", "photo", "face", "people", "sessions", "typed", "otp", "mouse", "layouts", **HELPERS)
    def shortcuts():
        """Apps that make a session, bind keys and hear them, and a compositor that dies and comes back."""
        script("speed/portal.sh", top + "/scoot-globalshortcuts-portal", RUST + "/scoot-globalshortcuts-portal", FROM + "/portal-probe", RUST + "/scoot", "2")
    def controls():
        """What people and scripts ask: a state, a move, a look that is worn, checked and shown."""
        speed["control"]("blood"); w = speed["World"](); w.env["SCOOT_LOOKS_DIR"] = speed["LOOKS"]; w.env["PATH"] = os.path.dirname(shutil.which("sh")); w.env["SCOOT_LOOK_STATE"] = w.dir + "/scoot-look-" + w.env["WAYLAND_DISPLAY"]
        try:
            for words in ("msg outputs", "msg version", "msg binds", "msg action focus-workspace down", "msg key a", "msg pointer click 9 9", "msg screenshot --out %s/s.png" % w.dir, "look list", "look show linen", "look apply linen --no-toolkit", "look current"):
                subprocess.run([top + "/scootctl", *words.split()], env=w.env, cwd=w.dir, stdout=SAYS, stderr=SAYS, timeout=60)
        finally: w.close()
    DOES = {
        # Also as the client that "scoot msg" is.
        "scoot": [lambda: speed["scoot"]("blood"), client, windows, clients, seat, x11, gl],
        "scootbar": [lambda: speed["bar"]("blood"), kinds, popups, dressed],
        "scootbg": [lambda: speed["background"]("blood"), wallpapers, dressed],
        "scootlaunch": [lambda: speed["launcher"]("blood"), lambda: quiet("switcher", True), lambda: speed["gallery"]("blood"), panel, dressed],
        "scootnotify": [lambda: speed["notify"]("blood"), cards, dressed],
        "scootgreet": [lambda: quiet("login", False), lambda: screen("scootgreet"), logins],
        "scootlock": [lambda: speed["lock"]("blood"), lock_looks, locked],
        "scootctl": [controls, dressed],
        "scoot-globalshortcuts-portal": [lambda: speed["portal"]("blood"), shortcuts],
    }
    # The locker that is shown wrong passwords is another program with the same functions.
    ALSO = {"scootlock": ["lock-check"]}
    # The first window of a program is half empty, and a small one fits into that and a window less.
    SPARE = {"scootlock": 1}
    LEFT = [f for f, needs in ((seat, "STANDIN_SO"), (x11, "X11_TOOLS"), (gl, "MESA")) if not os.environ.get(needs)]
    os.makedirs(OUT, exist_ok=True)
    def ran(name):
        """Where the functions start that ran, and whether in the program itself (1) or in a helper (2)."""
        try: return list(dict.fromkeys((int(l.split()[0], 16), int(l.split()[1])) for l in open(top + "/" + name + ".ran")))
        except FileNotFoundError: return []
    def starts(name):
        try: return len(open(top + "/" + name + ".starts").read())
        except FileNotFoundError: return 0
    for name in wanted or DOES:
        all = [name, *ALSO.get(name, [])]; names = {n: wrap(n) for n in all}
        # The looks popup starts scootbg by its name.
        if name == "scootlaunch" and not os.path.exists(top + "/scootbg"): os.symlink(RUST + "/scootbg", top + "/scootbg")
        # Those of the program itself, and those of its helpers.
        keep = os.environ.get("SAVE") and os.environ["SAVE"] + "." + name
        its, helped = map(dict.fromkeys, json.load(open(keep))) if keep and os.path.exists(keep) else ({}, {})
        for do in DOES[name]:
            what = do.__name__ if do.__name__ != "<lambda>" else "a session"
            if os.environ.get("ONLY") and what not in os.environ["ONLY"].split(","): continue
            if do in LEFT: print("%s: %s is NOT played, see order.py" % (name, what), flush=True); continue
            before, had, since = sum(map(starts, all)), len(its | helped), time.time(); do()
            if sum(map(starts, all)) == before: sys.exit("%s: it was never started in %s: %s" % (name, what, open(SAYS.name).read()[-900:]))
            for n in all:
                for at, kind in ran(n):
                    # What only the pretended PAM has is no part of the program.
                    for f in names[n][at]:
                        if n == name or f in OWN(names[name]): (its if kind == 1 else helped).setdefault(f)
            print("%s: %4d functions more in %3.0f s of %s" % (name, len(its | helped) - had, time.time() - since, what), flush=True)
        if keep: json.dump([list(its), list(helped)], open(keep, "w"))
        had = os.environ.get("HAD", HERE + "/../../order"); had = had and had + "/" + name + ".txt"
        known = had and os.path.exists(had); marks = [n for some in heirs(marked(had), LAID[name][1]).values() for n in some] if known else []
        lines = lay(its, helped, *LAID[name], SPARE.get(name, 0), listed(had) if known else (), marks)
        write(OUT + "/" + name + ".txt", lines, FROM + "/" + name + ".map", marks)
        print("%s: %d of %d functions" % (name, len(lines), len(names[name])), flush=True)
        # The next one's desktop has the plain programs.
        for n in all: os.unlink(top + "/" + n)
        if os.path.islink(top + "/scootbg"): os.unlink(top + "/scootbg")
finally: shutil.rmtree(top, ignore_errors=True)
