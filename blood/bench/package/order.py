#!/usr/bin/env python3
"""order.py SYMBOLS_DIR RUST_DIR OUT_DIR [PROGRAM...]: writes OUT_DIR/PROGRAM.txt, the
functions that a program runs at its start and in its common actions, in the order of
their first call. The linker lays them side by side (nix/blood-apps.nix), so a program
that rests has less of itself in memory: the kernel maps 64 KB around every page touched.

SYMBOLS_DIR holds the programs built with "blood build --release --symbols", and as
scootlock-check a checker that asks no real PAM. The actions are those of speed.py, the bar's
popups, tooltips and toast, the switcher and text login of memory-parts.py, and the login screen of greet-scenes.sh; FONT
and LOOKS as there. Needs cc, on 64-bit ARM; on x86 nearly all names are the same (124 of the
portal's 134). Run it under "unshare -rm": the login and the lock hide their memory from
their own user, and greet-scenes.sh hides the system's bus. A name that is gone is passed
over; each such function may cost 64 KB again."""
import os, re, shutil, subprocess, sys, tempfile, time
if len(sys.argv) < 4: sys.exit(__doc__)
HERE = os.path.dirname(os.path.realpath(__file__)); sys.path.insert(1, HERE + "/../bar"); FROM, RUST, OUT = map(os.path.realpath, sys.argv[1:4]); wanted = sys.argv[4:]
top = tempfile.mkdtemp(prefix="blood-order-")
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
    exe = FROM + "/" + name; names = {}
    for l in subprocess.run(["nm", "--defined-only", exe], capture_output=True, text=True, check=True).stdout.splitlines():
        at, kind, what = l.split(" ", 2)
        if kind in "tTwW" and not what.startswith("$"): names.setdefault(int(at, 16), []).append(what)
    open(top + "/" + name + ".fns", "w").write("\n".join("%x" % a for a in names))
    open(top + "/" + name, "w").write('#!/bin/sh\nORDER_FNS=%s.fns ORDER_OUT=%s.ran exec %s/order %s "$@"\n' % (top + "/" + name, top + "/" + name, top, exe)); os.chmod(top + "/" + name, 0o755)
    return names
try:
    subprocess.run(["cc", "-O2", "-o", top + "/order", HERE + "/order.c"], check=True)
    speed, parts = part("../speed/speed.py", "ALL = collections"), part("../speed/memory-parts.py", "save = os.environ")
    speed["OTHER"].clear(); speed["PICTURES"] = top; speed["png"](top + "/1.png", 7); speed["png"](top + "/2.png", 5)
    def quiet(scene, desk):
        w = parts["World"](desk)
        try: list(parts[scene](w, top))
        finally: w.close()
    def screen(name): subprocess.run(["bash", HERE + "/../lock/greet-scenes.sh", top + "/" + name, top + "/greet", "cost"], check=True)
    def client():
        speed["DIRS"]["rust"] = top
        try: speed["control"]("rust")
        finally: speed["DIRS"]["rust"] = RUST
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
        """Each kind of popup, a tooltip and a toast, of bars with a config and with something to tell."""
        space = part("../bar/popup-kinds.py", "os.makedirs(popups.DIR", given=[top + "/kinds", RUST + "/scootbar", top + "/scootbar", RUST + "/scoot"])
        os.makedirs(top + "/kinds", exist_ok=True); kept = dict(os.environ)
        def all():
            for kind in space["volume"], space["power"], space["tray"], space["tip"], "toast": space["one"]("blood", top + "/scootbar", kind, {})
        try: space["popups"].on_a_screen(all)
        finally: os.environ.clear(); os.environ.update(kept)
    DOES = {
        # Also as the client that "scoot msg" is.
        "scoot": [lambda: speed["scoot"]("blood"), client],
        "scootbar": [lambda: speed["bar"]("blood"), popups, kinds],
        "scootbg": [lambda: speed["background"]("blood")],
        "scootlaunch": [lambda: speed["launcher"]("blood"), lambda: quiet("switcher", True), lambda: speed["gallery"]("blood")],
        "scootnotify": [lambda: speed["notify"]("blood")],
        "scootgreet": [lambda: quiet("login", False), lambda: screen("scootgreet")],
        "scootlock": [lambda: speed["lock"]("blood")],
        "scoot-globalshortcuts-portal": [lambda: speed["portal"]("blood")],
    }
    os.makedirs(OUT, exist_ok=True)
    for name in wanted or DOES:
        names = wrap(name)
        # The looks popup starts scootbg by its name.
        if name == "scootlaunch" and not os.path.exists(top + "/scootbg"): os.symlink(RUST + "/scootbg", top + "/scootbg")
        for do in DOES[name]: do()
        ran = list(dict.fromkeys(int(l, 16) for l in open(top + "/" + name + ".ran")))
        lines = [n for at in ran for n in names[at] if not re.match(r"(_start|_init|_fini|call_weak_fn|frame_dummy|(de)?register_tm_clones|__do_global_dtors_aux)$", n)]
        open(OUT + "/" + name + ".txt", "w").write("\n".join(lines) + "\n")
        print("%s: %d of %d functions" % (name, len(ran), len(names)), flush=True)
        if os.path.islink(top + "/scootbg"): os.unlink(top + "/scootbg")
finally: shutil.rmtree(top, ignore_errors=True)
