#!/usr/bin/env python3
"""What programs hear of a touchpad and a drawing tablet, what a swipe shows, and
what becomes of windows, menus and a lock when screens come, go and change, on a
pretended machine (see seat.py): Rust, Blood and Rust again.

    STANDIN_SO=/tmp/standin.so seat-talk.py RUST_SCOOT BLOOD_SCOOT [SCENE ...]
"""
import difflib
import hashlib
import importlib.util
import os
import re
import socket
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE + "/standin", HERE + '/../compositor']
import room
from machine import Connector, modes

spec = importlib.util.spec_from_file_location("talk", HERE + "/../compositor/compositor-talk.py")
talk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(talk)
import compositor_plug_scenes
import seat_plug_scenes


def three():
    """A screen, and two connectors for more."""
    return [Connector(94, "eDP", 1, 7, modes("1366x768*")), Connector(70, "DP", 1, 7, modes("1280x720* 1024x768 800x600"), False), Connector(82, "HDMI-A", 1, 7, modes("1024x768* 800x600"), False)]


class World:
    """A room, as the clients of compositor-talk.py want it."""

    def __init__(self, scoot, config, screens=None):
        self.room = room.Room(scoot, config=config, **({"connectors": screens()} if screens else {}))
        self.machine = self.room.machine
        self.dir = self.room.dir + "/run"
        self.clients, self.lines, self.knows, self.scoot = [], [], [], room.MSG
        # As the scenes of compositor-talk.py know it.
        os.symlink("ipc.sock", self.dir + "/s")
        self.ipc = socket.socket(socket.AF_UNIX)
        self.ipc.connect(self.dir + "/s")
        self.file = self.ipc.makefile("rw")

    still = lambda self: self.room.still()
    client = talk.World.client
    known = talk.World.known
    fresh = talk.World.fresh
    note = talk.World.note
    look = talk.World.look
    ask, tell, act, move, button, key = (getattr(talk.World, n) for n in ("ask", "tell", "act", "move", "button", "key"))

    def screens(self, what):
        """What each connector shows is what a screenshot of its output has."""
        for c in self.machine.connectors:
            output = next((o["id"] for o in self.room.outputs() if o["name"] == c.name), None)
            if c.plugged and output is None:
                self.note(what, f"{c.name} is lit" if self.machine.picture(c.name) else f"{c.name} is dark")
            elif c.plugged:
                try:
                    self.room.same(c.name, output)
                except room.Failed as e:
                    self.note(what, str(e))

    def shown(self, what):
        """What is on the screen, as a hash, and where the windows are."""
        self.still()
        w, h, p = self.machine.picture("DP-1")
        self.note(what, f"{w}x{h} {hashlib.sha256(room.without_x(p)).hexdigest()[:16]}")
        for x in self.room.windows():
            self.note(what, " ".join(f"{k}={x.get(k)}" for k in ("app_id", "rect", "focused", "visible", "workspace")))


def _windows(w, *names):
    all = []
    for i, n in enumerate(names):
        c = w.client(n)
        c.surface = c.window(n, 0xff000000 | (0x40 + 60 * i) << 16 | 0x8090 + 700 * i)
        all.append(c)
    w.fresh()
    return all


NEAR, MOVED, TIP, BUTTON = 601, 600, 602, 603


def pens(w):
    a, b = _windows(w, "a", "b")
    w.known(r"zwp_tablet_v2\d+\.id", "Rust calls the vendor the product and the other way round")
    w.known(r"zwp_tablet_v21\.|zwp_tablet_seat_v21.tablet_added.zwp_tablet_v21", "Rust announces a tablet that was there before it only once a pen comes near")
    w.known(r"pressure\(0\)", "Rust tells the surface that the pen leaves how hard it is pressed, and Blood the one it comes to")
    w.known(r"wl_pointer1", "a pointer whose last button goes up is on what is under it at once, in Rust once it moves")
    for c in (a, b):
        c.seat = c.bind("wl_seat")
        c.pointer = c.seat.get_pointer()
    a.pens = a.bind("zwp_tablet_manager_v2").get_tablet_seat(a.seat)
    w.look("a hears of the tablet")
    m = w.machine
    m.pen(NEAR, 0.2, 0.5, near=1, changed=0x0c, distance=0.5, pressure=0.0)
    w.look("a pen comes near")
    m.pen(MOVED, 0.25, 0.4, changed=0x3c, distance=0.0, pressure=0.25, tilt=(10.0, -20.5))
    m.pen(TIP, 0.25, 0.4, tip=1)
    w.look("it writes")
    a.late = a.bind("zwp_tablet_manager_v2").get_tablet_seat(a.seat)
    w.look("a asks again")
    a.late.destroy()
    m.pen(MOVED, 0.26, 0.41, tip=1, changed=0x1c4, pressure=1.0, more=(45.0, -0.5, 15.0, 1.0))
    m.pen(MOVED, 0.8, 0.5, tip=1, changed=4, pressure=0.5)
    w.look("over b, still down")
    m.pen(TIP, 0.8, 0.5)
    w.look("up, over b")
    b.pens = b.bind("zwp_tablet_manager_v2").get_tablet_seat(b.seat)
    w.look("b asks while it hovers there")
    m.pen(BUTTON, 0.8, 0.5, button=0x14b, down=1)
    m.pen(BUTTON, 0.8, 0.5, button=0x14b, down=0)
    w.look("its button")
    m.pen(BUTTON, 0.8, 0.5, button=0x14c, down=1)
    m.pen(MOVED, 0.2, 0.5, changed=4, pressure=0.0)
    w.look("back over a, the button held")
    m.pen(NEAR, 0.2, 0.5, near=0)
    w.look("away")
    m.PEN = (2, 78, 0x0c)
    m.pen(NEAR, 0.2, 0.5, near=1, changed=4)
    w.look("the other end")
    m.pen(NEAR, 0.2, 0.5, near=0)
    m.unplug_device(3)
    w.look("the tablet is pulled out")
    m.plug_device(3)
    w.look("and is back")
    m.pen(NEAR, 0.2, 0.5, near=1, changed=4)
    m.pen(TIP, 0.2, 0.5, tip=1)
    w.look("it writes again")


def pen_cursor(w):
    a, = _windows(w, "a")
    a.seat = a.bind("wl_seat")
    a.pens = a.bind("zwp_tablet_manager_v2").get_tablet_seat(a.seat)
    w.known(r"zwp_tablet_v2|zwp_tablet_seat_v21.tablet_added", "see pens")
    a.sync()
    m = w.machine
    m.pen(NEAR, 0.2, 0.5, near=1)
    w.look("near")
    tool = next(t for t in a.things.values() if t.iface == "zwp_tablet_tool_v2")
    cursor = a.compositor.create_surface()
    cursor.attach(a.buffer(20, 20, 0xffff0000), 0, 0)
    cursor.commit()
    tool.set_cursor(12345, cursor, 3, 4)
    w.shown("not with that serial")
    tool.set_cursor(a.value("zwp_tablet_tool_v2", "proximity_in"), cursor, 3, 4)
    w.shown("a red one")
    w.look("cursors")
    tool.set_cursor(a.value("zwp_tablet_tool_v2", "proximity_in"), a.surface, 0, 0)
    w.look("a window is no cursor")


def pads(w):
    a, b = _windows(w, "a", "b")
    for c in (a, b):
        c.pointer = c.bind("wl_seat").get_pointer()
        g = c.bind("zwp_pointer_gestures_v1")
        c.swipe, c.pinch, c.hold = g.get_swipe_gesture(c.pointer), g.get_pinch_gesture(c.pointer), g.get_hold_gesture(c.pointer)
    m = w.machine
    m.point(0.2, 0.5)
    w.look("over a")
    m.swipe(4, [(1.5, -2), (3, 4)])
    w.look("a swipe that is not the desktop's")
    m.swipe(4, [], cancel=True)
    w.look("one given up")
    m.pinch(2, [(1, 1, 1.25, 5.5), (0, -1, 0.5, -10)])
    m.pinch(2, [], cancel=True)
    m.hold(3)
    m.hold(1, cancel=True)
    w.look("pinches and holds")
    m.feel(803, 2, (0, 0, 1.0), (2,))
    m.point(0.8, 0.5)
    m.feel(804, 2, (1, 1, 1.1, 0), (2,))
    m.feel(805, 2, (0, 0, 1.1), (2, 0))
    w.look("the pointer goes to b in the middle")
    m.feel(800, 2, i=(4,))
    m.feel(801, 2, (1, 1), (4,))
    m.feel(800, 2, i=(4,))
    m.feel(800, 2, i=(3,))
    m.feel(802, 2, i=(3, 0))
    w.look("begun three times")
    a.swipe.destroy()
    b.pinch.destroy()
    m.point(0.2, 0.5)
    m.swipe(4, [(1, 1)])
    m.pinch(2, [(1, 1, 1.25, 5.5)])
    w.look("without the one or the other")
    b.sock.close(); b.gone = True
    m.point(0.8, 0.5)
    m.pinch(2, [(1, 1, 1.25, 5.5)])
    w.look("b is gone")


pads.config = "[gestures]\nclient_gestures = true\n"


def no_pads(w):
    a, = _windows(w, "a")
    w.note("offered", "zwp_pointer_gestures_v1" in a.globals)
    w.machine.pinch(2, [(1, 1, 1.25, 5.5)])
    w.machine.swipe(4, [(1, 1)])
    w.look("nothing")


def swipes(w):
    _windows(w, "a", "b", "c", "d")
    m = w.machine
    w.shown("four")
    # Each held still in the middle, to be looked at.
    for name, steps, cancel in [
        ("right a little", [(10, 0), (30, 2)], False),
        ("right a lot", [(20, 0), (200, 0), (300, 5)], False),
        ("given up", [(20, 0), (200, 0)], True),
        ("past the end", [(100, 0)] * 30, False),
        ("back", [(-20, 0), (-300, 0), (-120, 0)], False),
        ("not even begun", [(5, 5), (5, 5)], False),
        ("past the other end", [(-100, 3)] * 40, False),
        ("up", [(0, -60), (0, -60)], False),
        ("down", [(0, 60), (30, 60)], False),
        ("down too little", [(0, 60), (30, 39)], False),
    ]:
        m.feel(800, 2, i=(3,))
        for x, y in steps:
            m.feel(801, 2, (x, y), (3,))
            time.sleep(0.01)
        w.shown(name + ", held")
        time.sleep(0.15)
        m.feel(802, 2, i=(3, int(cancel)))
        w.shown(name)
    m.swipe(3, [(12, 0), (12, 0), (12, 0)], wait=0.005)
    w.shown("a flick")
    m.swipe(3, [(-12, 0), (-12, 0), (-12, 0)], wait=0.005)
    w.shown("a flick back")
    # Another's window comes, and one is made to cover all, in the middle.
    m.feel(800, 2, i=(3,))
    m.feel(801, 2, (200, 0), (3,))
    w.room.msg("action", "toggle-fullscreen")
    w.shown("covered in the middle")
    m.feel(801, 2, (200, 0), (3,))
    m.feel(802, 2, i=(3, 0))
    w.shown("and let go")
    m.swipe(3, [(100, 0), (100, 0)])
    w.shown("nothing to pull")
    w.look("all")


def swipe_ways(w):
    _windows(w, "a", "b", "c")
    m = w.machine
    m.swipe(3, [(0, 200)])
    m.swipe(4, [(0, -200)])
    w.shown("three fingers do nothing, four go to another window")
    m.feel(800, 2, i=(4,))
    m.feel(801, 2, (60, 0), (4,))
    w.shown("half as far, the other way")
    m.feel(802, 2, i=(4, 0))
    r = w.room.reload("[gestures]\nswipe_fingers = 3\nvertical = 'none'\nhorizontal = 'none'\nsensitivity = 99\nclient_gestures = true\n")
    w.note("reload", r)
    m.swipe(3, [(300, 0)])
    m.swipe(3, [(0, 300)])
    w.shown("none")
    w.note("reload", w.room.reload("[gestures]\nswipe_fingers = 7\nvertical = 5\nnatural = 'x'\nsensitivity = 'y'\n"))
    m.swipe(3, [(0, 300)])
    w.shown("odd words are the usual")


swipe_ways.config = "[gestures]\nswipe_fingers = 4\nvertical = 'focus-window'\nnatural = false\nsensitivity = 0.5\n"

SCENES = {f.__name__: f for f in (pens, pen_cursor, pads, no_pads, swipes, swipe_ways)}
PLUGS = {n: f for m in (compositor_plug_scenes, seat_plug_scenes) for n, f in vars(m).items() if n.startswith("plug_")}
SCENES |= PLUGS


def handed(lines):
    """Blood says where the pointer is also to whom a hand just brought it: an enter alone may be a
    window that came to a resting pointer. So does Rust with #1430, in one frame; before, for neither."""
    out = []
    for l in lines:
        out.append(l)
        said = [re.fullmatch(r"(\w+: wl_pointer\d+)\.(\w+)\((.*)\)", x) for x in out[-4:]]
        if [m and m[2] for m in said] == ["enter", "frame", "motion", "frame"] and len({m[1] for m in said}) == 1 and said[0][3].split(", ")[-2:] == said[2][3].split(", ")[-2:]:
            del out[-2:]
        said = said[-3:]
        if [m and m[2] for m in said] == ["enter", "motion", "frame"] and len({m[1] for m in said}) == 1 and said[0][3].split(", ")[-2:] == said[1][3].split(", ")[-2:]:
            del out[-2]
    return out


def run(scoot, scene):
    w = World(scoot, getattr(scene, "config", ""), three if scene.__name__ in PLUGS else None)
    try:
        scene(w)
    except Exception as e:
        w.lines.append(f"the scene broke: {type(e).__name__} {e}")
    w.lines.append("the compositor is " + ("GONE" if w.room.dead() else "up"))
    # The stand-ins' own complaints are Blood's alone to answer for.
    wrong = [] if scoot == sys.argv[1] else w.machine.wrong[:]
    if not w.room.dead():
        w.room.stop()
    w.room.clear()
    lines = [l for l in w.lines if not any(re.search(p, l) for p, _ in w.knows)]
    return handed(lines) + wrong, w.knows


if __name__ == "__main__":
    bad = 0
    for n in sys.argv[3:] or SCENES:
        (a, _), (b, knows), (c, _) = (run(s, SCENES[n]) for s in (sys.argv[1], sys.argv[2], sys.argv[1]))
        ok = b in (a, c)
        bad += not ok
        print(f"{'same' if ok else 'DIFFERENT'}  {n}: {len(a)} lines{'' if a == c else ' (Rust differs from itself)'}", flush=True)
        for _, why in knows:
            print(f"      but {why}")
        if os.environ.get("SHOW"):
            print("\n".join("    " + l[:220] for l in a))
        if not ok:
            print("\n".join("    " + l[:220] for l in difflib.unified_diff(a, b, "rust", "blood", lineterm="", n=3)))
    print(f"{bad} different")
    sys.exit(bad > 0)
