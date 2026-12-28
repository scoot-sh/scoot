#!/usr/bin/env python3
"""scoot --tty from start to end on a pretended machine (see standin/). Nothing
real is opened: it runs in a sandbox without /dev/dri, /dev/input and /run.

    STANDIN_SO=/tmp/standin.so seat.py SCOOT [--rust] [SCENE...]

STANDIN_SO is what standin/make.sh builds, MSG the Rust scoot whose 'msg' asks.
With --rust the scenes that Rust is known to do in another way are left out.
KEEP=1 keeps the folders with the logs. A scene that lacks what it needs is not
played, which is said and counted apart; with --all that is a failure:
  locked   LOCKER, a scootlock
  desktop  APPS, a folder with scootbar, scootbg and scootlaunch
  gpu      GPU_NODE, a render node, or without a GPU LIBGL_ALWAYS_SOFTWARE=1,
           GBM_BACKENDS_PATH, Mesa's lib/gbm, and its 50_mesa.json as
           __EGL_VENDOR_LIBRARY_FILENAMES
"""
import array
import importlib.util
import os
import random
import shutil
import signal
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE + "/standin")
from machine import Connector, modes
from room import DRIVER, Failed, Room, without_x

SCENES, NOT_RUST = {}, {}


def scene(f):
    SCENES[f.__name__] = f
    return f


def blood_only(why):
    def mark(f):
        NOT_RUST[f.__name__] = why
        return scene(f)
    return mark


class NotPlayed(Exception):
    pass


def need(yes, what):
    if not yes:
        raise Failed(what)


def dp(text="1280x720* 1024x768 800x600", plugged=True, reaches=7):
    return Connector(70, "DP", 1, reaches, modes(text), plugged)


def hdmi(text="1024x768* 800x600", plugged=True, reaches=7):
    return Connector(82, "HDMI-A", 1, reaches, modes(text), plugged)


def edp(text="1366x768*", plugged=True, reaches=7):
    return Connector(94, "eDP", 1, reaches, modes(text), plugged)


class Talk:
    """A room, as the clients of compositor-talk.py want it."""

    def __init__(self, r):
        spec = importlib.util.spec_from_file_location("talk", HERE + "/../compositor/compositor-talk.py")
        self.module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.module)
        self.dir, self.still = r.dir + "/run", r.still

    def client(self, name):
        return self.module.Client(self, name)

    def outputs(self, c):
        """The client's outputs by their names."""
        c.shown = getattr(c, "shown", None) or [c.registry.bind(n, "wl_output", 4) for n in c.outputs]
        c.sync()
        return {c.last[o.label, "name"][0]: o for o in c.shown}


def names(r):
    return [o["name"] for o in r.outputs()]


def place(r, name):
    return next(o for o in r.outputs() if o["name"] == name)


def ticks(r):
    f = open(f"/proc/{r.pid()}/stat").read().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


def typed(r, name, codes=(30, 48, 46), text="abc"):
    """A window that writes what is typed to a file, and what came there."""
    out = f"{r.dir}/{name}.typed"
    r.foot(name, f"read x; echo $x > {out}; exec cat")
    r.machine.tap(*codes[:1])
    for c in codes[1:]:
        r.machine.tap(c)
    r.machine.tap(28)
    r.until(lambda: os.path.exists(out) and open(out).read().strip() == text, f"{text} was typed")


@scene
def start(r=None):
    old = Connector(56, "VGA", 1, 7, modes("1024x768"), False)
    old.doubtful = True
    r = Room(SCOOT, connectors=[dp(), old])
    yield r
    # What may be there is not.
    need(names(r) == ["DP-1"], f"outputs {names(r)}")
    r.same("DP-1")
    typed(r, "one")
    r.same("DP-1")
    # All over it, also past the edges.
    for dx, dy in [(-3000, -3000), (30, 40), (3000, 3000), (-200, -300.5)]:
        r.machine.move(dx, dy)
        r.still()
        r.same("DP-1")
    r.machine.point(0.25, 0.5)
    r.machine.click()
    r.machine.wheel(down=15, clicks=1)
    r.still()
    r.same("DP-1")


@scene
def pointing():
    """A pointer that names its place does so on all of the desktop, whatever the scale."""
    r = Room(SCOOT, config='[output]\nscale = 2.0\n', connectors=[dp(), hdmi()])
    yield r
    r.foot("left")
    r.machine.point(0.999, 0.05)
    r.machine.click()
    r.foot("right")
    need({w["app_id"]: w["output"] for w in r.windows()}["right"] == place(r, "HDMI-A-1")["id"], "the pointer did not reach the second screen")
    r.machine.point(0.1, 0.5)
    r.machine.click()
    r.still()
    need(next(w for w in r.windows() if w["focused"])["app_id"] == "left", "the click did not reach the first screen")
    r.same("DP-1")
    r.same("HDMI-A-1")


@scene
def two():
    r = Room(SCOOT, connectors=[dp(), hdmi("1024x768@30*")])
    yield r
    need(names(r) == ["DP-1", "HDMI-A-1"], f"outputs {names(r)}")
    need(place(r, "HDMI-A-1")["rect"]["x"] == 1280, "the second is not beside the first")
    r.foot("one", "while :; do echo $((n+=1)); sleep 0.005; done")
    r.machine.move(1500, 100)
    r.machine.click()
    r.foot("two", "while :; do echo $((n+=1)); sleep 0.005; done")
    where = {w["app_id"]: w["output"] for w in r.windows()}
    need(where["one"] != where["two"], "both windows are on one screen")
    # On a busy machine frames are missing since nobody gets a processor, in many short pauses.
    # That says nothing of the compositor, so it is asked again. But one long pause that its
    # own waiting and the card's do not explain is a compositor that sleeps with work to do.
    for _ in range(10):
        r.machine.flips.clear()
        own, all = r.kept_waiting()
        r.machine.pause = 0
        time.sleep(2)
        now, shown = time.monotonic(), dict(r.machine.shown_at)
        a, b = (r.machine.flips.get(c.crtc.id, 0) for c in r.machine.connectors)
        pause = max(r.machine.pause, *(now - at for at in shown.values()))
        own, all = (y - x for x, y in zip((own, all), r.kept_waiting()))
        # Each at its own speed: neither waits for the other.
        print(f"     {a} and {b} frames in two seconds at 60 and 30 Hz, the longest pause {pause:.2f} s; without a processor {own:.2f} s, with the windows {all:.2f} s")
        need(RUST or pause - own < 0.5, f"no frame for {pause:.2f} s, of which it waited {own:.2f} s for a processor")
        if RUST or a >= 70 and b >= 30 or all < 0.3:
            break
    else:
        raise NotPlayed("this machine has no processor left for it")
    need((RUST or a >= 70) and a <= 125 and 30 <= b <= 63, f"{a} and {b} frames")
    # One screen's answer taken for the other's shows as a flip too early.
    need(not any("a flip is under way" in l for l in r.machine.log), "a flip was asked for while another was under way")
    r.still_pictures()


@scene
def away_and_back():
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    r.foot("busy", "while :; do echo $((n+=1)); sleep 0.003; done")
    for n in range(12):
        r.machine.key(42, True)
        time.sleep(0.013 + 0.0037 * n)
        r.machine.away()
        r.until(lambda: not r.machine.owed, "it lets go of the seat", 2)
        if n % 3 == 0:
            time.sleep(0.05)
        r.machine.back()
        time.sleep(0.02 * (n % 4))
    r.still_pictures()
    need(not r.dead(), "it died")
    r.kill_others()
    # No key stuck: shift would make it ABC.
    typed(r, "after")
    r.same("DP-1")


@scene
def flicker():
    """Given and taken again before the program has looked."""
    r = Room(SCOOT)
    yield r
    r.foot("one")
    for n in range(5):
        r.machine.away()
        r.until(lambda: not r.machine.owed, "it lets go of the seat", 2)
        with r.machine.lock:
            r.machine.back()
            r.machine.away()
        r.until(lambda: not r.machine.owed, "it lets go again", 2)
        r.machine.back()
        r.still_pictures()


@scene
def terminals():
    """Ctrl+Alt+F3 by hand and over the socket."""
    r = Room(SCOOT)
    yield r
    r.machine.tap(29, 56, 60)
    r.still()
    need(r.machine.active, "F2 is where we are")
    said = r.msg("key", "ctrl+alt+F3")
    need("requested a VT switch" in said.stdout + said.stderr, f"it said {said.stdout} {said.stderr}")
    r.until(lambda: not r.machine.active and not r.machine.owed, "the seat is let go")
    said = r.msg("key", "ctrl+alt+F2")
    need("already paused" in said.stdout + said.stderr, f"it said {said.stdout} {said.stderr}")
    r.machine.back()
    r.same("DP-1")
    r.machine.tap(29, 56, 61)
    r.until(lambda: not r.machine.active and not r.machine.owed, "the seat is let go by hand")
    r.machine.back()
    r.same("DP-1")


@scene
def plugs():
    r = Room(SCOOT, connectors=[edp(), dp(plugged=False)])
    yield r
    r.foot("one")
    r.machine.plug("DP-1")
    r.until(lambda: names(r) == ["eDP-1", "DP-1"], "the second screen is an output")
    r.still_pictures()
    r.machine.move(2000, 50)
    r.machine.click()
    r.foot("two")
    need(len({w["output"] for w in r.windows()}) == 2, "both windows are on one screen")
    r.machine.unplug("DP-1")
    r.until(lambda: names(r) == ["eDP-1"], "the output goes with its screen")
    need({w["output"] for w in r.windows()} == {place(r, "eDP-1")["id"]}, "a window is nowhere")
    r.still_pictures()
    r.machine.plug("DP-1", "1600x900*")
    r.until(lambda: names(r) == ["eDP-1", "DP-1"], "it is back")
    r.until(lambda: len({w["output"] for w in r.windows()}) == 2, "its window goes back to it")
    need(place(r, "DP-1")["rect"]["width"] == 1600, "the new screen has the old one's size")
    r.still_pictures()
    # The first goes: the second stays as it is.
    r.machine.unplug("eDP-1")
    r.until(lambda: names(r) == ["DP-1"], "only the second is left")
    r.still_pictures()
    need(RUST or not getattr(r.machine, "dark", 0), "a buffer was pulled from under a screen that read it")


@scene
def other_screen():
    """Another screen at the same plug gets none of the first one's windows, and the
    first has them again; the one the session begins with is known too. A screen that
    does not say which it is counts as the one that was there, for Rust as another."""
    first, second = edp(), dp(plugged=False)
    first.screen, second.screen = 1, 2
    r = Room(SCOOT, connectors=[first, second])
    yield r
    for name, other in (("DP-1", 3), ("eDP-1", 4)):
        own = r.machine.connector(name).screen
        if not r.machine.connector(name).plugged:
            r.machine.plug(name)
            r.until(lambda: name in names(r), "its screen is an output")
            r.foot("on the first")
            r.machine.move(2000, 50)
            r.machine.click()
            r.foot("on the second")
        there = lambda: sum(w["output"] == place(r, name)["id"] for w in r.windows())
        need(there() == 1, f"{there()} windows are on {name}")
        for screen, windows in ((other, 0), (0, 0 if RUST else 1), (own, 1)):
            r.machine.unplug(name)
            r.until(lambda: name not in names(r), "the output goes with its screen")
            r.machine.plug(name, screen=screen)
            r.until(lambda: name in names(r), "a screen is there")
            time.sleep(0.3)
            need(there() == windows, f"screen {screen} at {name} has {there()} windows")


@scene
def pulled_out():
    """The only screen is unplugged, and comes back; then another in its place."""
    r = Room(SCOOT, connectors=[dp(), hdmi(plugged=False)])
    yield r
    r.foot("one")
    r.machine.unplug("DP-1")
    time.sleep(0.1)
    need(names(r) == ["DP-1"] and len(r.windows()) == 1, "something went with the screen")
    r.foot("two")
    sets = r.machine.asked["SETCRTC"]
    r.machine.plug("DP-1")
    r.still_pictures()
    need(r.machine.asked["SETCRTC"] > sets, "a new screen was not set")
    r.machine.unplug("DP-1")
    time.sleep(0.1)
    r.machine.plug("HDMI-A-1")
    r.until(lambda: r.outputs()[0]["rect"]["width"] == 1024, "it goes on at the other")
    r.same("HDMI-A-1", r.outputs()[0]["id"])
    need(len(r.windows()) == 2, "a window was lost")


@scene
def other_wire():
    """The next screen's connector cannot use the last one's controller, which
    then must not go on by itself."""
    r = Room(SCOOT, connectors=[dp(reaches=1), hdmi(plugged=False, reaches=2)])
    yield r
    r.foot("one")
    first = r.machine.connector("DP-1").crtc
    r.machine.unplug("DP-1")
    time.sleep(0.1)
    r.machine.plug("HDMI-A-1")
    r.until(lambda: r.outputs()[0]["rect"]["width"] == 1024, "it goes on at the other")
    r.same("HDMI-A-1", r.outputs()[0]["id"])
    r.until(lambda: not first.active, "the first controller rests")
    need(RUST or not getattr(r.machine, "dark", 0), "a buffer was pulled from under a screen that read it")


@scene
def plugged_while_away():
    r = Room(SCOOT, connectors=[dp(), hdmi(plugged=False)])
    yield r
    r.foot("one")
    r.machine.away()
    r.until(lambda: not r.machine.owed, "it lets go")
    r.machine.plug("HDMI-A-1")
    r.machine.unplug("DP-1")
    time.sleep(0.2)
    r.machine.back()
    r.until(lambda: r.outputs()[0]["rect"]["width"] == 1024, "it finds the new screen")
    r.same("HDMI-A-1", r.outputs()[0]["id"])


@scene
def other_size():
    """A virtual machine's window is resized."""
    r = Room(SCOOT)
    yield r
    r.foot("one")
    for size in ["1600x900*", "640x480*", "1601x907*"]:
        r.machine.remodel("DP-1", size + " 1024x768")
        w, h = map(int, size[:-1].split("x"))
        r.until(lambda: place(r, "DP-1")["rect"]["width"] == w, f"it is {size}")
        r.still_pictures()


@scene
def asked_size():
    r = Room(SCOOT, args=["--mode", "800x600"], config='[[outputs]]\nname = "HDMI-A-1"\nmode = "640x480"\nposition = [-640, 100]\n[[outputs]]\nname = "DP-1"\nscale = 1.5\n', connectors=[dp(), hdmi("1024x768* 640x480")])
    yield r
    a, b = place(r, "DP-1"), place(r, "HDMI-A-1")
    need(a["scale"] == 1.5 and a["rect"]["width"] == 534 and b["rect"] == {"x": -640, "y": 100, "width": 640, "height": 480}, f"{a} {b}")
    r.still_pictures()
    # Another size, one it has not, and none.
    said = r.reload('[[outputs]]\nname = "DP-1"\nmode = "1024x768"\n[[outputs]]\nname = "HDMI-A-1"\nmode = "1111x222"\nposition = [-1024, 0]\n')
    need("outputs.DP-1.mode" in said["applied"] and "outputs.HDMI-A-1.mode (could not switch to 1111x222; kept 1024x768)" in said["refused"], f"{said}")
    need(place(r, "DP-1")["rect"]["width"] == 1024, "it did not switch")
    r.still_pictures()


@blood_only("Rust leaves such a screen dark")
def refused_size():
    """The card cannot do a screen's best size, whatever that says."""
    r = Room(SCOOT, start=False)
    yield r
    import struct
    r.machine.refuse("SETCRTC", 22, 10**6, lambda m, d: struct.unpack_from("<HHHHH", d, 40)[0] == 1280)
    r.start()
    r.until(lambda: place(r, "DP-1")["rect"]["width"] == 1024, "it takes the next size")
    r.foot("one")
    r.still_pictures()
    need("cannot be driven at 1280x720" in r.log(), "the log does not say so")


@scene
def busy_card():
    """The card says no for a while, in ways that pass."""
    r = Room(SCOOT)
    yield r
    r.foot("one")
    for name, code, times in [("PAGE_FLIP", 16, 2), ("PAGE_FLIP", 12, 1), ("PAGE_FLIP", 16, 3)]:
        r.machine.refuse(name, code, times)
        r.machine.move(20, 10)
        time.sleep(0.2)
    r.still_pictures()


@blood_only("Rust shows the frame only when there is news")
def stubborn_card():
    """It says no for longer: the last frame must get there all the same."""
    r = Room(SCOOT)
    yield r
    r.foot("one")
    r.machine.refuse("PAGE_FLIP", 16, 9)
    r.machine.move(-5000, -5000)
    r.machine.move(50, 60)
    time.sleep(3)
    r.same("DP-1")
    # One that says no for good is asked again now and then, not all the time.
    r.machine.refused.clear()
    r.machine.refuse("PAGE_FLIP", 16, 10**6)
    r.machine.move(20, 10)
    time.sleep(3)
    asked = len(r.machine.refused)
    print("     asked", asked, "times in three seconds")
    need(2 <= asked <= 20, f"a card that says no was asked {asked} times in three seconds")


@blood_only("Rust waits for the answer for ever")
def lost_answer():
    """A flip is shown and nobody is told. The next frame waits for that."""
    r = Room(SCOOT)
    yield r
    r.foot("one")
    r.machine.stuck = True
    r.machine.move(20, 10)
    time.sleep(0.05)
    r.machine.move(100, 100)
    time.sleep(0.05)
    r.machine.stuck = False
    time.sleep(1.5)
    r.same("DP-1")


@scene
def card_gone():
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    r.foot("one")
    r.machine.vanish()
    time.sleep(0.3)
    before = ticks(r)
    time.sleep(1)
    need(ticks(r) - before < 15, f"it uses {ticks(r) - before} % of a processor")
    need(not r.dead() and len(r.windows()) == 1, "the session went with the card")
    r.machine.move(20, 10)
    r.machine.tap(30)
    need(r.said("version") is not None, "it does not answer")
    r.machine.away()
    r.until(lambda: not r.machine.owed, "it lets go", 2)
    r.machine.back()
    time.sleep(0.2)
    need(r.said("version") is not None and not r.dead(), "it does not answer any more")


@blood_only("it was not tried")
def card_gone_unheard():
    """No event says so, as in a container: the card's own answers do."""
    r = Room(SCOOT)
    yield r
    r.foot("one", "while :; do echo $((n+=1)); sleep 0.01; done")
    r.machine.vanish(quietly=True)
    r.until(lambda: "is gone" in r.log(), "it notices")
    before = ticks(r)
    time.sleep(1)
    need(ticks(r) - before < 25, f"it uses {ticks(r) - before} % of a processor")
    need(r.said("version") is not None and len(r.windows()) == 1, "the session went with the card")


@scene
def no_buffers():
    """No memory for a second screen: the first goes on."""
    r = Room(SCOOT, connectors=[dp(), hdmi(plugged=False)])
    yield r
    r.machine.refuse("CREATE_DUMB", 12, 1)
    r.machine.plug("HDMI-A-1")
    time.sleep(0.3)
    r.foot("one")
    r.same("DP-1")
    r.machine.plug("HDMI-A-1")
    r.until(lambda: len(r.outputs()) == 2, "it is tried again with the next event")
    r.still_pictures()


@scene
def few_controllers():
    """Three screens and two controllers, and a way for two only if the first moves over."""
    r = Room(SCOOT, crtcs=2, connectors=[edp(reaches=3), dp(reaches=1), hdmi(reaches=1)])
    yield r
    need(names(r) == ["eDP-1", "DP-1"], f"outputs {names(r)}")
    r.still_pictures()
    r.machine.unplug("DP-1")
    r.until(lambda: names(r) == ["eDP-1", "HDMI-A-1"], "the third has its place")
    r.still_pictures()


@scene
def power():
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    r.foot("one")
    first, second = (o["id"] for o in r.outputs())
    r.msg("output-power", second, "off")
    r.until(lambda: r.machine.picture("HDMI-A-1") is None, "the second goes dark")
    r.same("DP-1")
    # It stays dark over a change of terminals and a plug.
    r.machine.away()
    r.until(lambda: not r.machine.owed, "it lets go")
    r.machine.back()
    time.sleep(0.2)
    need(r.machine.picture("HDMI-A-1") is None, "it is lit by a change of terminals")
    r.same("DP-1")
    r.machine.move(2000, 100)
    r.foot("two")
    need(r.machine.picture("HDMI-A-1") is None, "it is lit by a window")
    r.msg("output-power", "all", "off")
    r.until(lambda: r.machine.picture("DP-1") is None, "both are dark")
    r.foot("three")
    r.msg("output-power", "all", "on")
    r.still_pictures()
    need(all(o["powered"] for o in r.outputs()), "they do not say so")
    # Setting a mode turned the switch here, which not every driver does.
    need(all(any(f"{c.name} is switched on" in l for l in r.machine.log) for c in r.machine.connectors), "a switch was not turned")


@scene
def nobody_there():
    """No screen at all, a taken seat."""
    r = Room(SCOOT, start=False, connectors=[dp(plugged=False)])
    yield r
    r.start(wait=False)
    need(r.process.wait(10) != 0, "it runs without a screen")
    need("no usable DRM device on seat `seat0`" in r.log(), "it advises another card: " + r.log())
    need("drm: device unusable" in r.log(), "it tells of the card: " + r.log())


def gives_none(*named):
    r = Room(SCOOT, named, start=False)
    r.machine.dead = True
    yield r
    r.start(wait=False)
    need(r.process.wait(10) != 0, "it runs without a card")
    return r


@scene
def seat_taken():
    """The seat gives no card: that is said, and no other card advised."""
    r = yield from gives_none()
    need("A seat takes one client at a time" in r.log() and "pass `--gpu" not in r.log(), "it says why: " + r.log())


@scene
def seat_taken_named():
    """The same of a card that was named."""
    r = yield from gives_none("--gpu", "/dev/dri/card0")
    need("the device given by `--gpu /dev/dri/card0` could not be opened" in r.log(), "it says why: " + r.log())


@scene
def unasked():
    """No text console has asked the screens before."""
    r = Room(SCOOT, probed=False)
    yield r
    r.still_pictures()


@scene
def race_lost():
    """Back on our terminal, but another program still has the card."""
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    r.foot("one")
    r.machine.away()
    r.until(lambda: not r.machine.owed, "it lets go")
    r.machine.loses_race = True
    r.machine.back()
    time.sleep(0.05)
    r.machine.loses_race = False
    r.until(lambda: r.machine.master, "it is the card's master again", 8)
    r.still_pictures()
    r.machine.away()
    r.until(lambda: not r.machine.owed, "it lets go again")
    r.machine.back()
    r.still_pictures()


@blood_only("it gives up on the card, or was not tried")
def taken_while_taking():
    """The seat goes just when the card is fetched anew: it gives nothing then, and that is no lost card."""
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    m = r.machine
    r.foot("one")
    for leaves in (False, True, True):
        m.away()
        r.until(lambda: not m.owed, "it lets go")
        m.loses_race = True
        m.refused.clear()
        m.refuse("OPEN", 1)
        m.back()
        m.loses_race = False
        r.until(lambda: any(f[0] == "OPEN" and f[2] == 0 for f in m.faults), "the card is asked for in vain", 8)
        m.faults.clear()
        if leaves:
            m.away()
            r.until(lambda: not m.owed, "it lets go again")
            m.plug("HDMI-A-1", "800x600*")
            m.back()
        r.until(lambda: m.master, "it has the card again", 8)
        r.still_pictures()
    typed(r, "after")
    r.still_pictures()


@scene
def seat_gone():
    """The daemon that hands out the seat ends."""
    r = Room(SCOOT)
    yield r
    r.machine.lose_seat_daemon()
    r.until(r.dead, "it ends", 10)
    need(r.process.returncode == 1, f"it ends with {r.process.returncode}")


@scene
def crash():
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    r.foot("one", "while :; do echo $((n+=1)); sleep 0.003; done")
    os.kill(r.pid(), signal.SIGKILL)
    r.until(r.dead, "it is dead")
    r.until(lambda: getattr(r.machine, "exited", None), "the machine knows")
    need(r.machine.console, "the console is not back")
    # And it can start again at once, on what is left.
    r.start()
    r.still_pictures()


@scene
def hangup():
    """SIGHUP reads the settings again."""
    r = Room(SCOOT, config="[layout]\ngap = 12\n")
    yield r
    r.configure('[layout]\ngap = 30\n[[outputs]]\nname = "DP-1"\nmode = "800x600"\n')
    os.kill(r.pid(), signal.SIGHUP)
    r.until(lambda: r.outputs() and r.outputs()[0]["gap"] == 30 and r.outputs()[0]["rect"]["width"] == 800, "the settings are new")
    r.still_pictures()


@scene
def devices():
    """Input devices come and go."""
    r = Room(SCOOT)
    yield r
    r.machine.unplug_device(0)
    r.machine.unplug_device(1)
    time.sleep(0.1)
    r.machine.plug_device(1)
    r.machine.plug_device(0)
    typed(r, "one")
    r.machine.move(33, 44)
    r.still_pictures()


@blood_only("it never lights them")
def lights():
    """The locks show on every keyboard, also after another terminal, and on one that comes later."""
    r = Room(SCOOT)
    yield r
    m = r.machine
    shown = lambda want: r.until(lambda: m.lights == want, f"the lights are {want}")
    m.tap(58)
    shown(2)
    m.tap(69)
    shown(3)
    m.lights = None
    m.away()
    r.until(lambda: not m.owed, "it lets go")
    m.back()
    shown(3)
    m.lights = None
    m.unplug_device(0)
    m.plug_device(0)
    shown(3)
    # Pressed over the socket, as a test does.
    r.msg("key", "Caps_Lock")
    shown(1)


@scene
def touchpad():
    """A swipe is cut off by another terminal, by a lock and by its screen going."""
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    m = r.machine
    for n in ("one", "two", "three"):
        r.foot(n)
    before = [w["rect"] for w in r.windows()]
    r.still_pictures()
    m.feel(800, 2, i=(3,))
    m.feel(801, 2, (300, 0), (3,))
    r.still_pictures()
    m.away()
    r.until(lambda: not m.owed, "it lets go")
    m.back()
    m.feel(801, 2, (300, 0), (3,))
    m.feel(802, 2, i=(3, 1))
    r.still_pictures()
    need([w["rect"] for w in r.windows()] == before, "the columns moved")
    m.feel(800, 2, i=(3,))
    m.feel(801, 2, (300, 0), (3,))
    m.unplug("DP-1")
    r.until(lambda: len(r.outputs()) == 1, "it is gone")
    m.feel(801, 2, (300, 0), (3,))
    m.feel(802, 2, i=(3, 0))
    m.swipe(3, [(0, -200)])
    r.still_pictures()


def moving(ms, more=""):
    return f'[animation]\nenabled = true\nduration_ms = {ms}\neasing = "linear"\n[appearance]\ncorner_radius = 12\nwindow_shadow = "deep"\nfocus_ring_glow = 0.8\n{more}'


def column(m, name, y=400):
    """One row of a screen."""
    w, h, p = m.picture(name)
    return p[y * w * 4:(y + 1) * w * 4]


@scene
def moves():
    """Windows slide and fade on one screen while the other rests, are pulled
    by fingers meanwhile, and go on from where those left them."""
    r = Room(SCOOT, config=moving(500), connectors=[dp(), hdmi()])
    yield r
    m = r.machine
    m.point(0.8, 0.5)
    m.click()
    r.foot("other")
    m.point(0.2, 0.5)
    m.click()
    for n in ("one", "two"):
        r.foot(n)
    time.sleep(0.6)
    r.still_pictures()
    # The pointer is on the first, so the other has nothing new to show.
    a, b = (m.connector(n).crtc for n in ("DP-1", "HDMI-A-1"))
    m.flips.clear()
    r.msg("action", "move-column", "left")
    time.sleep(0.7)
    on, off = m.flips.get(a.id, 0), m.flips.get(b.id, 0)
    print(f"     {on} frames where it moves, {off} beside")
    need(on >= 20 and (RUST or off <= 1), f"{on} and {off} frames")
    r.still_pictures()
    r.foot("three")
    time.sleep(0.6)
    r.still_pictures()
    # Pulled in the middle of a slide.
    r.msg("action", "move-column", "left")
    m.feel(800, 2, i=(3,))
    m.feel(801, 2, (150, 0), (3,))
    time.sleep(0.15)
    m.feel(801, 2, (50, 0), (3,))
    time.sleep(0.6)
    r.still_pictures()
    held = column(m, "DP-1")
    m.feel(802, 2, i=(3, 0))
    seen, end = [held], time.monotonic() + 0.45
    while time.monotonic() < end:
        c = column(m, "DP-1")
        if c != seen[-1]:
            seen.append(c)
        time.sleep(0.004)
    print(f"     {len(seen)} pictures on the way back")
    need(len(seen) > 8, "it does not ease back")
    # The first step is a small one: how far the held picture went.
    def shift(x, y):
        return min(range(-200, 201), key=lambda s: sum(x[4 * k:4 * k + 3] != y[4 * (k + s):4 * (k + s) + 3] for k in range(300, 900, 3)))
    need(abs(shift(held, seen[1])) <= 60, f"it jumped by {shift(held, seen[1])}")
    time.sleep(0.3)
    r.still_pictures()
    # Caught on the way, and given up.
    m.swipe(3, [(200, 0), (100, 0)])
    m.feel(800, 2, i=(3,))
    time.sleep(0.05)
    caught = column(m, "DP-1")
    time.sleep(0.15)
    need(column(m, "DP-1") == caught, "the columns go on under fingers that are down")
    m.feel(801, 2, (-40, 0), (3,))
    time.sleep(0.3)
    r.still_pictures()
    m.feel(802, 2, i=(3, 1))
    time.sleep(0.6)
    r.still_pictures()
    # Away in the middle: back, all is where it belongs.
    r.msg("action", "move-column", "left")
    m.away()
    r.until(lambda: not m.owed, "it lets go")
    time.sleep(0.6)
    m.back()
    r.still_pictures()


@scene
def told():
    """A program hears when its frame was on the screen it is on, by that screen's clock."""
    r = Room(SCOOT, connectors=[dp("1280x720@75*"), hdmi("1024x768@30*")])
    yield r
    m, t = r.machine, Talk(r)
    a = t.client("a")
    present = a.bind("wp_presentation")
    m.point(0.2, 0.5)
    left = a.window("left")
    m.point(0.8, 0.5)
    m.click()
    r.still()
    right = a.window("right", 0xff996633)
    outputs, frames = t.outputs(a), {}
    need(len({w["output"] for w in r.windows()}) == 2, "both windows are on one screen")
    for k in range(12):
        asked = {}
        for name, s in (("DP-1", left), ("HDMI-A-1", right)):
            asked[name] = present.feedback(s)
            s.attach(a.buffer(300, 200, 0xff000000 | 0x10203 * (k + 1)), 0, 0)
            s.damage_buffer(0, 0, 300, 200)
            s.commit()
        a.sync()
        end = time.monotonic() + 2
        while not all((f.label, "presented") in a.last for f in asked.values()) and time.monotonic() < end:
            a.hear(0.02)
        for name, f in asked.items():
            need((f.label, "presented") in a.last, f"{name}: a frame was not told of")
            need(a.last[f.label, "sync_output"][0] is outputs[name], f"{name}: told of another output")
            frames.setdefault(name, []).append(a.last[f.label, "presented"])
    a.sync()
    for name, refresh in (("DP-1", 1e9 / 75), ("HDMI-A-1", 1e9 / 30)):
        times = set(m.connector(name).crtc.times)
        for hi, lo, ns, every, _, _, flags in frames[name]:
            need(flags & 1, f"{name}: not at a refresh")
            if not RUST:
                need((lo, ns) in times, f"{name}: no flip was at {lo}.{ns:09}")
                need(abs(every - refresh) < refresh / 100, f"{name}: {every} ns from one refresh to the next")
        print(f"     {name}: {len(frames[name])} frames, {frames[name][0][3]} ns apart")


@scene
def colors():
    """A program sets the colors of one screen, and the screen keeps them until it goes."""
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    m, t = r.machine, Talk(r)
    r.until(lambda: m.connector("DP-1").crtc and m.connector("HDMI-A-1").crtc, "both screens are lit")
    a, b = m.connector("DP-1").crtc, m.connector("HDMI-A-1").crtc

    def table(size, k=1.0):
        return [tuple(int(i * 65535 / (size - 1) * c * k) for i in range(size)) for c in (1.0, 0.8, 0.5)]

    def sent(control, rows):
        fd = os.memfd_create("table")
        os.write(fd, b"".join(array.array("H", x).tobytes() for x in rows))
        os.lseek(fd, 0, 0)
        control.set_gamma(fd)
        os.close(fd)
        night.sync()

    plain = [tuple(i * 65535 // 255 for i in range(256))] * 3

    def is_plain(rows):
        return all(abs(x - y) <= 1 for p in zip(rows, plain) for x, y in zip(*p))

    night = t.client("night")
    manager = night.bind("zwlr_gamma_control_manager_v1")
    first = manager.get_gamma_control(t.outputs(night)["DP-1"])
    night.sync()
    need(night.last[first.label, "gamma_size"] == [256], "the size of the table")
    sent(first, table(256))
    r.until(lambda: a.table == table(256), "the screen has the colors")
    # Its own, which scoot sets when it lights a screen: another session may have left
    # others there. Rust leaves it as it was.
    need(b.table is None if RUST else b.table is not None and is_plain(b.table), "the other screen has not its own colors")
    r.foot("one")
    # A screenshot is the picture as it was before the card colored it.
    r.still_pictures()
    # Another session puts its own there, and ours are back with us.
    m.away()
    r.until(lambda: not m.owed, "it lets go")
    a.table = None
    m.back()
    if not RUST:
        r.until(lambda: a.table == table(256), "the colors are back")
    # The newest has the screen, and the first hears that it has not.
    second = manager.get_gamma_control(t.outputs(night)["DP-1"])
    night.sync()
    need((first.label, "failed") in night.last and (second.label, "failed") not in night.last, "who has the screen?")
    sent(second, table(256, 0.5))
    r.until(lambda: a.table == table(256, 0.5), "the screen has the other colors")
    first.destroy()
    night.sync()
    r.still()
    need(a.table == table(256, 0.5), "the last one took the colors along")
    second.destroy()
    night.sync()
    r.until(lambda: is_plain(a.table), "the screen has its own colors")
    # A card that says no, a table of the wrong length, and a program that dies.
    third = manager.get_gamma_control(t.outputs(night)["HDMI-A-1"])
    night.sync()
    m.refuse("SETGAMMA", 22, 1)
    sent(third, table(256))
    r.until(lambda: night.hear(0.01) or (third.label, "failed") in night.last, "it hears that the card said no")
    fourth = manager.get_gamma_control(t.outputs(night)["HDMI-A-1"])
    sent(fourth, table(256))
    r.until(lambda: b.table == table(256), "the second screen has them")
    night.sock.close()
    r.until(lambda: b.table != table(256), "they go with the program")
    bad = t.client("bad")
    fifth = bad.bind("zwlr_gamma_control_manager_v1").get_gamma_control(t.outputs(bad)["DP-1"])
    night = bad
    sent(fifth, table(200))
    r.until(lambda: bad.hear(0.01) or bad.gone, "a table that is too short is a mistake")
    r.still_pictures()


def focused(r):
    return next((w["app_id"] for w in r.windows() if w["focused"]), None)


@scene
def pen():
    """A pen's tip is a click, also on another screen; a swipe that is taken back is none."""
    r = Room(SCOOT, connectors=[dp(), hdmi()])
    yield r
    m = r.machine
    r.foot("left")
    m.point(0.999, 0.05)
    m.click()
    r.foot("right")
    m.pen(601, 0.2, 0.5)
    m.pen(600, 0.21, 0.5)
    r.still()
    need(focused(r) == "right", "a pen in the air took the keyboard")
    m.pen(602, 0.21, 0.5, tip=1)
    r.until(lambda: focused(r) == "left", "the tip clicks")
    m.pen(602, 0.21, 0.5)
    m.pen(601, 0.21, 0.5, near=0)
    r.foot("more")
    r.until(lambda: focused(r) == "more", "the new window has the keyboard")
    m.swipe(3, [(300, 0)] * 3, cancel=True, wait=0.15)
    r.still_pictures()
    need(focused(r) == "more", "a swipe that was taken back did something")
    m.swipe(3, [(300, 0)] * 3, wait=0.15)
    r.until(lambda: focused(r) == "left", "a whole one goes to the column beside")
    r.still_pictures()


@scene
def locked():
    """Behind the lock nothing of a window is ever shown, whatever happens to the screens."""
    locker = os.environ.get("LOCKER")
    if not locker:
        raise NotPlayed("LOCKER names no scootlock")
    r = Room(SCOOT, config=f'[lock]\ncommand = ["{locker}"]\n', connectors=[dp(), hdmi(), edp(plugged=False)])
    yield r
    m = r.machine
    p = r.box("env", "WAYLAND_DISPLAY=wayland-1", "foot", "-a", "secret", "-o", "colors-dark.background=ff0000", "sh", "-c", "while :; do echo $((n+=1)); sleep 0.004; done")
    r.others.append(p)
    r.until(lambda: any(w["app_id"] == "secret" for w in r.windows()), "the secret is there")

    def red(name):
        p = m.picture(name)
        return p is not None and (lambda a: a.count(0xffff0000) + a.count(0x00ff0000) > 50)(array.array("I", p[2]))
    r.until(lambda: red("DP-1"), "the secret shows")
    leaks = []
    r.msg("action", "lock")
    r.until(lambda: (r.said("locked") or {}).get("locked"), "it is locked")
    r.until(lambda: not red("DP-1"), "the secret is gone")

    def look(what):
        for _ in range(12):
            leaks.extend(f"{what}: {c.name}" for c in m.connectors if red(c.name))
            if leaks and os.environ.get("KEEP") and not os.path.exists(r.dir + "/leak.raw"):
                name = leaks[0].split(": ")[1]
                w, h, p = m.picture(name)
                open(r.dir + "/leak.raw", "wb").write(p)
                print("     magick -size", f"{w}x{h}", "-depth 8 bgra:" + r.dir + "/leak.raw", flush=True)
            time.sleep(0.02)
    look("locked")
    m.away()
    r.until(lambda: not m.owed, "it lets go")
    m.back()
    look("back")
    m.plug("eDP-1")
    look("a new screen")
    m.unplug("DP-1")
    look("without the first")
    m.plug("DP-1", "800x600*")
    look("and with another")
    r.msg("output-power", "all", "off")
    look("off")
    r.msg("output-power", "all", "on")
    m.swipe(3, [(300, 0), (0, 300)])
    look("on")
    m.pen(601, 0.3, 0.3)
    m.pen(602, 0.3, 0.3, tip=1)
    look("a pen")
    need(not leaks, f"shown behind the lock: {sorted(set(leaks))}")
    r.until(lambda: all(m.picture(c.name) is not None for c in m.connectors), "all are lit")


@scene
def locked_late():
    """Who locks the session hears so once the screens show it, not once it is drawn."""
    spec = importlib.util.spec_from_file_location("seat_talk", HERE + "/seat-talk.py")
    talk = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(talk)
    w = talk.World(SCOOT, "")
    yield w.room

    def lock():
        c = w.client("locker")
        since = time.monotonic()
        c.lock = c.bind("ext_session_lock_manager_v1").lock()
        while ("ext_session_lock_v1", "locked") not in c.last and time.monotonic() < since + 4:
            c.hear(0.05)
        took = time.monotonic() - since
        c.lock.unlock_and_destroy()
        c.sync()
        return took
    soon = lock()
    need(soon < 0.4, f"it took {soon:.2f} s")
    w.room.foot("busy", "while :; do echo $((n+=1)); sleep 0.004; done")
    w.machine.stuck = True
    time.sleep(0.05)
    late = lock()
    w.machine.stuck = False
    need(0.4 < late < 3, f"with a screen that does not answer it took {late:.2f} s")
    time.sleep(1.2)


@blood_only("its GPU pictures differ by 1 of 255 here and there")
def gpu():
    """Drawn by the GPU, two screens of two sizes and scales show what the CPU draws."""
    if not DRIVER:
        raise NotPlayed("GPU_NODE names no render node, __EGL_VENDOR_LIBRARY_FILENAMES no driver")
    seen = []
    for renderer in ("cpu", "gpu"):
        r = Room(SCOOT, args=["--renderer", renderer], config="[appearance]\ncorner_radius = 14\nwindow_shadow = \"deep\"\nfocus_ring_glow = 0.7\n[[outputs]]\nname = \"HDMI-A-1\"\nscale = 1.5\n", connectors=[dp(), hdmi("1366x768* 800x600")])
        yield r
        m, shown = r.machine, []
        look = lambda: (r.still_pictures(), shown.append([m.picture(c.name)[2] for c in m.connectors if c.plugged]))
        look()
        r.foot("one")
        look()
        m.point(0.8, 0.4)
        m.click()
        r.foot("two")
        look()
        m.tap(30, 48)
        m.swipe(3, [(300, 0)], cancel=True)
        look()
        r.msg("output-power", place(r, "DP-1")["id"], "off")
        r.until(lambda: m.picture("DP-1") is None, "one is dark")
        r.foot("three")
        r.msg("output-power", "all", "on")
        look()
        m.away()
        r.until(lambda: not m.owed, "it lets go")
        m.back()
        # Narrower and taller than the other: the canvas must hold both.
        m.plug("HDMI-A-1", "800x1200*")
        r.until(lambda: place(r, "HDMI-A-1")["rect"]["width"] < 600, "it has the other size")
        look()
        need(f"renderer={renderer}\n" in r.log(), "who drew? " + r.log())
        seen.append(shown)
        if renderer == "cpu":
            need(r.stop() == 0, "it does not end well")
            r.clear()
    for i, (a, b) in enumerate(zip(*seen)):
        for k, (x, y) in enumerate(zip(a, b)):
            n = sum(x[j:j + 3] != y[j:j + 3] for j in range(0, len(x), 4))
            need(n == 0, f"step {i}, screen {k}: {n} pixels differ")
    print(f"     {len(seen[0])} steps, no pixel differs")


@scene
def no_gpu_libraries():
    """Without libgbm, or any library of a GPU, the CPU shows the same on the card, whoever was asked for."""
    shown = []
    for renderer, gone in (("cpu", []), ("auto", ["libgbm.so.1"]), ("auto", ["libEGL.so.1", "libGLESv2.so.2", "libgbm.so.1"]), ("gpu", ["libEGL.so.1", "libGLESv2.so.2", "libgbm.so.1"])):
        r = Room(SCOOT, args=["--renderer", renderer], start=False)
        yield r
        # Looked in first, and an empty file is no library: as good as gone.
        os.makedirs(r.dir + "/lib")
        for name in gone:
            open(f"{r.dir}/lib/{name}", "w").close()
        r.start()
        r.foot("one")
        r.still_pictures()
        shown.append([r.machine.picture(c.name)[2] for c in r.machine.connectors if c.plugged])
        said = r.log()
        need("tier=cpu" in said, f"{renderer} without {gone}: who drew? {said}")
        if gone:
            # libEGL is asked for first, and not every machine has one.
            words = ["libgbm.so.1"] if len(gone) == 1 and DRIVER else ["libgbm.so.1", "libEGL.so.1"]
            need(any(f"there is no {w} that can be loaded" in said for w in words), f"{renderer} without {gone}: it does not say what is missing: {said}")
            need(shown[-1] == shown[0], f"{renderer} without {gone}: another picture")
        if renderer != "gpu":
            need(r.stop() == 0, "it does not end well")
            r.clear()


@blood_only("the script is the same for both")
def tried():
    """seat-try.sh, for real machines, ends scoot in time and tells what it saw."""
    with tempfile.TemporaryDirectory(prefix="blood-seat-") as d:
        wrap = d + "/wrap"
        # Its own folder of programs, as /run is not in the box.
        tools = ":".join(os.path.dirname(os.path.realpath(shutil.which(t))) for t in ("ls", "grep", "tar", "gzip", "sed"))
        with open(wrap, "w") as f:
            f.write(f'#!/bin/sh\nshift\nexport PATH=$PATH:{tools}\nOUT=$XDG_RUNTIME_DIR/try exec bash {d}/seat-try.sh {SCOOT} 5 "$@"\n')
        os.chmod(wrap, 0o755)
        shutil.copy(HERE + "/seat-try.sh", d)
        r = Room(wrap)
        yield r
        r.until(r.dead, "its time is over", 15)
        read = lambda name: open(f"{r.dir}/run/try/{name}").read()
        need("ended with 124" in read("facts"), read("facts"))
        need("scoot: on DP-1" in read("log"), read("log"))
        need(read("grows").count("Pss") >= 1 and "ticks" in read("grows"), read("grows"))
        need(os.path.getsize(r.dir + "/run/try.tar.gz") > 200, "no archive")


@scene
def desktop():
    """The bar, the wallpaper, the launcher and foot together, with hands and plugs."""
    apps = os.environ.get("APPS")
    if not apps:
        raise NotPlayed("APPS names no folder with scootbar, scootbg and scootlaunch")
    r = Room(SCOOT, connectors=[dp(), hdmi(plugged=False)])
    yield r
    m, at = r.machine, r.dir
    os.makedirs(at + "/share/applications")
    with open(at + "/share/applications/hello.desktop", "w") as f:
        f.write("[Desktop Entry]\nType=Application\nName=Hello Terminal\nExec=foot -a launched -T launched sleep 1000\n")

    def run(name, *words):
        words = ["env", "WAYLAND_DISPLAY=wayland-1", "SCOOT_SOCKET=" + r.socket, f"XDG_DATA_HOME={at}/share", f"XDG_DATA_DIRS={at}/share", f"XDG_STATE_HOME={at}/state", f"XDG_CACHE_HOME={at}/cache", *words]
        p = r.box(*words, log=name + ".log")
        r.others.append(p)
        return p

    def keep(what):
        """What both screens show, and that the compositor says the same."""
        r.still_pictures()
        if os.environ.get("OUT"):
            for c in m.connectors:
                if m.picture(c.name):
                    w, h, p = m.picture(c.name)
                    with open(f"{os.environ['OUT']}/{what}-{c.name}.{w}x{h}.bgra", "wb") as f:
                        f.write(p)
    usable = lambda name: place(r, name)["usable"]["height"]
    run("scootbg", apps + "/scootbg", "daemon")
    time.sleep(0.3)
    need(run("scootbg-set", apps + "/scootbg", "set", "#304060").wait(5) == 0, "no wallpaper")
    # A clock would never hold still.
    with open(at + "/config/scoot/bar.toml", "w") as f:
        f.write('left = ["workspaces"]\ncenter = ["window-title"]\nright = []\n')
    # Fonts are found by way of /run on NixOS, which the box has not.
    font = ["--font", os.environ.get("SCOOT_TEST_FONTS", "") + "/dejavu/DejaVuSans.ttf"]
    need(os.path.isfile(font[1]), "no " + font[1] + ": `nix develop .#blood-ci` sets SCOOT_TEST_FONTS")
    run("scootbar", apps + "/scootbar", "daemon", *font)
    r.until(lambda: usable("DP-1") < 720, "the bar is there")
    r.foot("one")
    keep("one")
    m.plug("HDMI-A-1")
    r.until(lambda: len(r.outputs()) == 2 and usable("HDMI-A-1") < 768, "the other screen has a bar too")
    launch = run("scootlaunch", apps + "/scootlaunch", *font)
    time.sleep(1)
    for c in (35, 18, 38):
        m.tap(c)
    time.sleep(0.5)
    keep("launcher")
    m.tap(28)
    r.until(lambda: any(w["app_id"] == "launched" for w in r.windows()), "the launcher starts a program")
    need(launch.wait(5) == 0, "the launcher did not end well")
    m.away()
    r.until(lambda: not m.owed, "it lets go")
    m.back()
    m.swipe(3, [(300, 0)] * 2, wait=0.15)
    keep("both")
    m.unplug("DP-1")
    r.until(lambda: names(r) == ["HDMI-A-1"], "one is left")
    keep("left")
    m.plug("DP-1", "1600x900*")
    r.until(lambda: len(r.outputs()) == 2 and usable("DP-1") < 900, "it has its bar again")
    keep("again")
    need(all(p.poll() is None for p in r.others if p not in (launch,) and "daemon" in p.args), "a program died")
    for name in ("scootbg", "scootbg-set", "scootbar", "scootlaunch", "log", "other"):
        path = f"{at}/{name}" + ("" if name == "log" else ".log")
        if os.path.exists(path):
            print(f"     -- {name} said:", *open(path, errors="replace").read().splitlines()[:12], sep="\n        ")


def storm(seed):
    def run():
        dice = random.Random(seed)
        # Every other one with everything on its way.
        r = Room(SCOOT, config=moving(300) if seed % 2 else "", crtcs=dice.choice([2, 3]), connectors=[edp(), dp(plugged=dice.random() < .7), hdmi("1024x768@75* 800x600", plugged=dice.random() < .5)])
        yield r
        m = r.machine
        r.foot("busy", "while :; do echo $((n+=1)); sleep 0.004; done")
        gone = False
        for step in range(70):
            what = dice.randrange(16)
            c = dice.choice(m.connectors)
            if what == 0 and m.active:
                m.away()
                r.until(lambda: not m.owed, "it lets go", 3)
            elif what in (1, 2) and not m.active:
                m.back()
            elif what == 3:
                m.unplug(c.name) if c.plugged else m.plug(c.name)
            elif what == 4:
                m.plug(c.name, dice.choice(["1280x720* 1024x768", "800x600*", "1366x768*", "640x480@75* 1024x768"]))
            elif what == 5:
                r.msg("output-power", dice.choice(r.outputs())["id"], dice.choice(["on", "off"]))
            elif what == 6:
                m.refuse(dice.choice(["PAGE_FLIP", "PAGE_FLIP", "SETCRTC"]), dice.choice([16, 12]), dice.randrange(1, 4))
            elif what == 7:
                m.stuck = not m.stuck
            elif what == 8:
                m.tap(dice.choice([30, 48, 28]))
            elif what == 9:
                m.click()
            elif what == 10:
                m.feel(dice.choice([800, 801, 801, 802, 803, 804, 805, 806, 807]), 2, (dice.uniform(-90, 90), dice.uniform(-90, 90), 1.1, 3), (dice.choice([3, 3, 4]), 0))
            elif what == 11:
                kind = dice.choice([600, 600, 601, 602, 603])
                m.pen(kind, dice.random(), dice.random(), dice.randrange(2), dice.randrange(2), 0x14b, dice.randrange(2), 0x1fc, 0.5)
            elif what == 12:
                n = dice.randrange(4)
                m.plug_device(n) if m.devices[n][0] in m.gone else m.unplug_device(n)
            elif what == 13:
                m.tap(58)
            else:
                m.move(dice.uniform(-900, 900), dice.uniform(-500, 500))
            time.sleep(dice.choice([0, 0.002, 0.01, 0.03, 0.1]))
        m.stuck = False
        m.faults.clear()
        if not m.active:
            m.back()
        if not any(c.plugged for c in m.connectors):
            m.plug("eDP-1")
        for n in range(4):
            m.plug_device(n)
        time.sleep(0.2)
        m.feel(802, 2, i=(3, 0))
        m.pen(601, 0.5, 0.5, 0)
        m.button(0x110, False)
        r.msg("output-power", "all", "on")
        r.kill_others()
        time.sleep(1.5)
        lit = [c for c in m.connectors if c.plugged]
        need(len(r.outputs()) == min(len(lit), len(m.crtcs)), f"{len(r.outputs())} outputs for {len(lit)} screens")
        # A screen that moved to another connector keeps its name, as in Rust.
        r.still_pictures(by_name=False)
        r.foot("last")
        r.still_pictures(by_name=False)
    run.__doc__ = f"All at once, by the dice {seed}."
    return run


def wild(seed):
    def run():
        dice = random.Random(seed)
        sizes = ["", "", 'mode = "800x600"\n', 'mode = "1024x768"\n', 'mode = "5x5"\n']

        def config():
            text = moving(dice.choice([0, 80, 400])) if dice.random() < .6 else "[layout]\ngap = " + str(dice.choice([0, 7, 40])) + "\n"
            for name in ("DP-1", "HDMI-A-1", "eDP-1"):
                if dice.random() < .6:
                    text += f'[[outputs]]\nname = "{name}"\nscale = {dice.choice([1, 1.25, 1.5, 2])}\n' + dice.choice(sizes) + dice.choice(["", "", f"position = [{dice.randrange(-3000, 3000)}, {dice.randrange(-900, 900)}]\n"])
            return text + (f'[lock]\ncommand = ["{os.environ["LOCKER"]}"]\n' if os.environ.get("LOCKER") else "")
        r = Room(SCOOT, config=config(), connectors=[edp(plugged=dice.random() < .5), dp("1280x720* 1024x768 800x600"), hdmi("1024x768@75* 800x600", plugged=dice.random() < .5)])
        yield r
        m, n = r.machine, 0
        is_locked = lambda: (r.said("locked") or {}).get("locked")
        for step in range(60):
            what = dice.randrange(14)
            c = dice.choice(m.connectors)
            if what == 0:
                r.configure(config())
                r.msg("reload")
            elif what == 1 and r.outputs():
                r.msg("output-scale", dice.choice(r.outputs())["id"], dice.choice(["0.5", "1", "1.3", "2", "4", "reset"]))
            elif what in (2, 3) and len(r.others) < 6:
                n += 1
                r.others.append(r.box("env", "WAYLAND_DISPLAY=wayland-1", "foot", "-a", f"w{n}", "sh", "-c", dice.choice(["exec cat", "while :; do echo $((n+=1)); sleep 0.01; done"])))
            elif what == 4 and r.others:
                r.kill(r.others.pop(dice.randrange(len(r.others))))
            elif what == 5:
                m.unplug(c.name) if c.plugged else m.plug(c.name)
            elif what == 6:
                if m.active:
                    m.away()
                    r.until(lambda: not m.owed, "it lets go", 3)
                else:
                    m.back()
            elif what == 7 and os.environ.get("LOCKER") and dice.random() < .4:
                r.msg("action", "lock")
            elif what in (8, 9, 10):
                r.msg("action", *dice.choice([("focus-workspace", "down"), ("focus-workspace", "up"), ("focus-column", "left"), ("move-column", "right"), ("toggle-floating",), ("toggle-fullscreen",), ("toggle-maximize",), ("move-window-to-output-right",), ("focus-output-left",), ("consume-or-expel", "left"), ("cycle-column-width",), ("move-window-to-workspace", "down"), ("switcher", "next"), ("switcher", "commit")]))
            elif what == 11:
                r.msg("output-power", dice.choice(["all"] + [o["id"] for o in r.outputs()]), dice.choice(["on", "off"]))
            elif what == 12:
                m.feel(dice.choice([800, 801, 801, 802]), 3, (dice.uniform(-300, 300), dice.uniform(-90, 90), 1.0, 0), (3, 0))
            else:
                m.move(dice.uniform(-900, 900), dice.uniform(-500, 500))
                m.click()
            need(not r.dead(), f"it died at step {step}")
            time.sleep(dice.choice([0, 0.01, 0.05]))
        if not m.active:
            m.back()
        if not any(c.plugged for c in m.connectors):
            m.plug("eDP-1")
        m.feel(802, 3, i=(3, 0))
        r.msg("output-power", "all", "on")
        time.sleep(1)
        print(f"     {n} windows opened, {len(r.windows())} are left on {len(r.outputs())} screens" + (", locked" if is_locked() else ""))
        if is_locked():
            # Whoever locked it is no window: the locker is killed, and it stays shut.
            r.still_pictures(by_name=False)
            return
        r.kill_others()
        time.sleep(1.2)
        r.still_pictures(by_name=False)
        r.foot("last")
        r.still_pictures(by_name=False)
        lit = [c for c in m.connectors if c.plugged]
        need(len(r.outputs()) == len(lit), f"{len(r.outputs())} outputs for {len(lit)} screens")
    run.__doc__ = f"Settings, windows, locks and plugs, by the dice {seed}."
    return run


for n in range(int(os.environ.get("STORMS", 6))):
    for kind, make in (("storm", storm), ("wild", wild)):
        NOT_RUST[f"{kind}{n}"] = "it has scenes in it that Rust does in another way"
        SCENES[f"{kind}{n}"] = make(n)


def play(name):
    r = None
    try:
        steps = SCENES[name]()
        r = next(steps)
        for _ in steps:
            pass
        if r.process and not r.dead():
            # Two for each screen, and none forgotten when it got others.
            most = lambda: 2 * max(1, len(r.outputs()))
            if not RUST:
                r.until(lambda: len(r.machine.buffers) <= most(), f"no buffer is forgotten: {len(r.machine.buffers)} for {len(r.outputs())} outputs", 3)
            code = r.stop()
            r.until(lambda: getattr(r.machine, "exited", None), "the machine knows that it ended")
            need(code == 0 or RUST and code == 143, f"it ended with {code}")
            left = r.machine.exited
            # Rust leaves this to the kernel and the daemon.
            need(RUST or not left["seat"] and not left["devices"] and not left["buffers"], f"it left {left}")
        need(r.machine.console, "the console is not back")
        need(not r.machine.wrong, "; ".join(dict.fromkeys(r.machine.wrong)))
        return ""
    except NotPlayed:
        raise
    except Exception as e:
        log = r.machine.log if r else []
        first = next((i for i, l in enumerate(log) if "WRONG" in l), None)
        tail = "\n".join(log[max(0, first - 25):first + 5] + ["..."] if first is not None else [])
        tail += "\n".join(r.machine.log[-25:] + ["--"] + (r.log().splitlines()[-12:] if os.path.exists(r.dir + "/log") else [])) if r else ""
        if os.environ.get("QUIET"):
            tail = ""
        return f"{type(e).__name__}: {e}\n{tail}"
    finally:
        if r:
            r.clear()


words = [w for w in sys.argv[1:] if not w.startswith("--")]
SCOOT, RUST = words[0], "--rust" in sys.argv
if __name__ == "__main__":
    good = bad = 0
    chosen = words[1:] or [n for n in SCENES if not (RUST and n in NOT_RUST)]
    for name in chosen:
        since = time.monotonic()
        try:
            why = play(name)
        except NotPlayed as e:
            print(f"not played: {name}: {e}", flush=True)
            continue
        good, bad = good + (not why), bad + bool(why)
        if why and os.environ.get("FIRST_BAD"):
            print("FAIL", name, why)
            break
        print(f"{'FAIL' if why else 'ok  '} {name} {time.monotonic() - since:.1f} s {why}", flush=True)
    if RUST and not words[1:]:
        for name, why in NOT_RUST.items():
            if not name.startswith(("storm", "wild")):
                print(f"left out: {name}: {why}")
    left = len(chosen) - good - bad
    print(f"{good} of {len(chosen)} scenes passed, {bad} failed, {left} not played")
    sys.exit(bad > 0 or "--all" in sys.argv and left > 0)
