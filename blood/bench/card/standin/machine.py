"""A pretended machine: one card with its controllers and connectors, a seat, a
keyboard, a mouse and more, for one program that runs with standin.so.

What it answers is written from the kernel's drm_mode.h and the sources of its
DRM core and atomic helpers, and from the headers of libseat and libinput. It
refuses what they refuse. What they would let pass, though a person would see
or lose something by it, goes to 'wrong'.
"""
import errno as E
import mmap
import os
import select
import socket
import struct
import threading
import time
import tty
import zlib

OPEN_SEAT, CLOSE_SEAT, DISABLE, SWITCH, OPEN_DEVICE, CLOSE_DEVICE, IOCTL, MMAP, ASSIGN, WRONG, LED, INPUT_GONE, DELIVERED, UEVENTS, LISTEN = range(1, 16)
KINDS = {"VGA": 1, "DVI-I": 2, "DVI-D": 3, "LVDS": 7, "DP": 10, "HDMI-A": 11, "eDP": 14, "Virtual": 15, "DSI": 16, "USB": 20}
NAMES = {0x00: "VERSION", 0x09: "GEM_CLOSE", 0x0c: "GET_CAP", 0x0d: "SET_CLIENT_CAP", 0x1e: "SET_MASTER", 0x1f: "DROP_MASTER", 0x3a: "WAIT_VBLANK", 0xa0: "GETRESOURCES", 0xa1: "GETCRTC", 0xa2: "SETCRTC", 0xa3: "CURSOR", 0xa4: "GETGAMMA", 0xa5: "SETGAMMA", 0xa6: "GETENCODER", 0xa7: "GETCONNECTOR", 0xaa: "GETPROPERTY", 0xab: "SETPROPERTY", 0xac: "GETPROPBLOB", 0xad: "GETFB", 0xae: "ADDFB", 0xaf: "RMFB", 0xb0: "PAGE_FLIP", 0xb1: "DIRTYFB", 0xb2: "CREATE_DUMB", 0xb3: "MAP_DUMB", 0xb4: "DESTROY_DUMB", 0xb5: "GETPLANERESOURCES", 0xb6: "GETPLANE", 0xb8: "ADDFB2", 0xb9: "OBJ_GETPROPERTIES", 0xba: "OBJ_SETPROPERTY", 0xbb: "CURSOR2"}
# The kernel's table of ioctls: the size it knows each by.
SIZES = {0x00: 64, 0x09: 8, 0x0c: 16, 0x0d: 16, 0x1e: 0, 0x1f: 0, 0xa0: 64, 0xa1: 104, 0xa2: 104, 0xa3: 28, 0xa4: 32, 0xa5: 32, 0xa6: 20, 0xa7: 80, 0xaa: 64, 0xab: 16, 0xac: 16, 0xad: 28, 0xae: 28, 0xaf: 4, 0xb0: 24, 0xb1: 24, 0xb2: 32, 0xb3: 16, 0xb4: 4, 0xb5: 16, 0xb6: 32, 0xb8: 104, 0xb9: 32, 0xba: 24, 0xbb: 36}
# Only who has the screen may.
MASTER = {0xa2, 0xa3, 0xa5, 0xab, 0xb0, 0xb1, 0xba, 0xbb}
DPMS, TYPE = 2, 9
FILE, SEAT = "the program", "the seat"


class Mode:
    def __init__(self, width, height, hz=60, preferred=False):
        self.width, self.height, self.hz, self.preferred = width, height, hz, preferred
        self.name = f"{width}x{height}"

    def packed(self):
        across, down = self.width + 160, self.height + 30
        return struct.pack("<I10HIII32s", across * down * self.hz // 1000, self.width, self.width + 48, self.width + 80, across, 0,
                           self.height, self.height + 3, self.height + 8, down, 0, self.hz, 5, 0x48 if self.preferred else 0x40, self.name.encode())


class Connector:
    def __init__(self, number, kind, n, reaches, modes, plugged=True, encoder=None):
        self.id, self.kind, self.n, self.modes, self.plugged = number, kind, n, modes, plugged
        self.encoder = encoder or number + 100
        self.reaches = reaches
        # What the kernel last read from the screen.
        self.known, self.said = [], plugged
        # An old plug that cannot tell whether a screen is on it: the kernel
        # then offers sizes all the same.
        self.doubtful = False
        self.crtc = None
        self.on = True
        # The number of the screen that is on it; 0 says nothing of itself.
        self.screen = 0

    @property
    def edid(self):
        """The first block of an EDID: the maker "ABC", a kind, the number, week 12 of 2021."""
        if not self.screen or not self.said:
            return b""
        block = b"\0" + b"\xff" * 6 + b"\0" + struct.pack(">H", 0x0441) + struct.pack("<HIBB", 0x1234, self.screen, 12, 31)
        block += b"\1\4" + bytes(107)
        return block + bytes([-sum(block) & 255])

    @property
    def name(self):
        return f"{self.kind}-{self.n}"


class Crtc:
    def __init__(self, number):
        self.id = number
        self.fb = self.next = self.mode = None
        self.active = False
        self.user = 0
        self.seq = 100
        # What programs may set its colors with, and when its flips were.
        self.size = 256
        self.table = None
        self.times = []
        self.phase = 0.0
        self.sums = {}


class Buffer:
    def __init__(self, handle, width, height, pitch, size):
        self.handle, self.width, self.height, self.pitch, self.size = handle, width, height, pitch, size
        self.fd, self.view = os.memfd_create("dumb"), None
        os.ftruncate(self.fd, size)
        self.view = mmap.mmap(self.fd, size)

    def close(self):
        fd, self.fd = self.fd, None
        if fd is not None:
            if self.view:
                self.view.close()
            os.close(fd)

    # A frame may show it for longer than the program holds it.
    __del__ = close

    def sum(self):
        return zlib.crc32(self.view)


class Refused(Exception):
    def __init__(self, code, why=""):
        super().__init__(why)
        self.code, self.why = code, why


def modes(text):
    """'2560x1440@60* 1920x1080': the star is the screen's own choice."""
    all = []
    for word in text.split():
        size, _, hz = word.rstrip("*").partition("@")
        w, h = size.split("x")
        all.append(Mode(int(w), int(h), int(hz or 60), word.endswith("*")))
    return all


class Machine:
    def __init__(self, path, crtcs=3, connectors=None, driver="pretend", devices=None, probed=True):
        self.lock = threading.RLock()
        self.path = path
        self.crtcs = [Crtc(31 + 10 * i) for i in range(crtcs)]
        self.connectors = connectors or [Connector(70, "DP", 1, 7, modes("1280x720* 1024x768 800x600"))]
        ids = [c.id for c in self.connectors] + [c.id for c in self.crtcs] + [c.id + 1 for c in self.crtcs]
        assert len(ids) == len(set(ids)), "one number for two things of the card"
        self.driver = driver
        self.devices = devices or [("/dev/input/event0", "A keyboard", 1, 0), ("/dev/input/event1", "A mouse", 2, 0), ("/dev/input/event2", "A touchpad", 2 | 32, 1), ("/dev/input/event3", "A tablet", 8, 0)]
        # The text console asks the screens when the machine starts; one without
        # it leaves that to us.
        if probed:
            for c in self.connectors:
                c.known = c.modes if c.plugged or c.doubtful else []
        self.gone = set()
        self.log, self.wrong, self.refused, self.asked = [], [], [], {}
        self.started = time.monotonic()
        self.lights, self.pressed = None, set()
        # Answers to give in a real one's place: ioctl name -> [errno, times, only if].
        self.faults = []
        self.stuck = False
        self.dead = False
        self.most_pixels = None
        self.console = True
        self.vt = 2
        self.flips, self.shown_at = {}, {}
        # For how many seconds this card itself came too late, and the longest pause of a screen.
        self.behind, self.pause = 0.0, 0.0
        self.reset_card()
        self.reset_seat()
        self.server = socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET)
        self.server.bind(path)
        self.server.listen(4)
        self.running = True
        threading.Thread(target=self.serve, daemon=True).start()
        threading.Thread(target=self.beat, daemon=True).start()

    def reset_card(self):
        self.buffers, self.fbs = {}, {}
        self.next = 200
        self.master = False
        self.events = None
        self.holders = set()

    def reset_seat(self):
        self.seat = None
        self.active = self.told_off = self.owed = False
        self.opened = {}
        self.next_device = 0
        self.input = None
        self.kernel_events = None
        self.listens = False

    def note(self, text):
        self.log.append(f"{time.monotonic() - self.started:8.3f} {text}")

    def bad(self, text):
        self.wrong.append(text)
        self.note("WRONG: " + text)

    def close(self):
        self.running = False
        self.server.close()

    # The program's questions.

    def serve(self):
        while self.running:
            try:
                line, _ = self.server.accept()
            except OSError:
                return
            threading.Thread(target=self.hear, args=(line,), daemon=True).start()

    def hear(self, line):
        self.line = line
        while True:
            try:
                data = line.recv(1 << 18)
            except OSError:
                data = b""
            if not data:
                break
            op, a, b, c = struct.unpack_from("<IIQQ", data)
            fd = None
            with self.lock:
                try:
                    answer = self.answer(line, op, a, b, c, data[24:])
                    ret, fd = answer if isinstance(answer, tuple) else (answer or 0, None)
                    code = 0
                except OSError:
                    # Killed in the middle of its question.
                    break
                except Refused as r:
                    ret, code = -1, r.code
                    self.refused.append((NAMES.get(b & 0xff, "?") if op == IOCTL else op, r.code))
                    self.note(f"refused {NAMES.get(b & 0xff, hex(b)) if op == IOCTL else 'request ' + str(op)}: {E.errorcode.get(r.code, r.code)} {r.why}")
            out = struct.pack("<iiiIQ", 0, ret, code, 0, 0)
            try:
                if fd is None:
                    line.sendmsg([out])
                else:
                    line.sendmsg([out], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, struct.pack("i", fd[0]))])
            except OSError:
                pass
            if fd and fd[1]:
                os.close(fd[0])
        with self.lock:
            self.ended()

    def ended(self):
        """The program is gone, however that came: its files close."""
        self.note("the program ended")
        left = dict(seat=self.seat is not None, devices=[d[0] for d in self.opened.values()], console=self.console, buffers=len(self.buffers))
        self.leave_seat()
        self.exited = left

    def put(self, line, at, data):
        """copy_to_user."""
        while data:
            part, data = data[:200_000], data[200_000:]
            line.sendmsg([struct.pack("<iiiIQ", 1, 0, 0, len(part), at), part])
            if struct.unpack_from("i", line.recv(64))[0] != 1:
                raise Refused(E.EFAULT, f"{len(part)} bytes to {at:#x}")
            at += len(part)

    def get(self, line, at, n):
        if n == 0:
            return b""
        line.sendmsg([struct.pack("<iiiIQ", 2, 0, 0, n, at)])
        data = line.recv(1 << 18)
        if struct.unpack_from("i", data)[0] != 1:
            raise Refused(E.EFAULT, f"{n} bytes from {at:#x}")
        return data[4:]

    def answer(self, line, op, a, b, c, more):
        if op == IOCTL:
            return self.ioctl(line, a, b, c)
        if op == MMAP:
            for d in self.buffers.values():
                if b == d.handle << 28:
                    if c > (d.size + 4095) // 4096 * 4096:
                        raise Refused(E.EINVAL, "larger than the buffer")
                    return 0, (os.dup(d.fd), True)
            raise Refused(E.EINVAL, "no buffer at that offset")
        if op == WRONG:
            self.bad(more.decode())
            return 0
        if op == OPEN_SEAT:
            if self.seat is not None:
                raise Refused(E.EBUSY)
            r, self.seat = os.pipe2(os.O_NONBLOCK | os.O_CLOEXEC)
            self.note("the seat is taken")
            self.exited = None
            self.console = False
            if not getattr(self, "elsewhere", False):
                self.give_seat()
            return 0, (r, True)
        if op == DELIVERED:
            if a == ord("d"):
                self.told_off = True
            else:
                self.told_off = False
            return 0
        if op == CLOSE_SEAT:
            for number, (path, _) in self.opened.items():
                self.bad(f"{path} was still open when the seat was closed")
            if self.events is not None:
                self.maybe_closed()
            if self.events is not None:
                self.bad("a copy of the card's descriptor is left somewhere")
            self.leave_seat()
            return 0
        if op == DISABLE:
            if self.active or not self.owed:
                raise Refused(E.EINVAL, "the seat was not asked for")
            self.owed = False
            self.told_off = True
            self.note("the program lets go of the seat")
            self.others_draw()
            return 0
        if op == SWITCH:
            if not self.active:
                raise Refused(E.EPERM, "another session is shown")
            if a < 1 or a > 63:
                raise Refused(E.EINVAL)
            self.note(f"terminal {a} is asked for")
            if a != self.vt:
                self.wants = a
                threading.Timer(0.01, self.away).start()
            return 0
        if op == OPEN_DEVICE:
            return self.open_device(more.decode())
        if op == CLOSE_DEVICE:
            if a not in self.opened:
                self.bad(f"device {a} of the seat was closed and is not open")
                raise Refused(E.ENOENT)
            path, w = self.opened.pop(a)
            if path.startswith("/dev/dri"):
                self.holders.discard(SEAT)
                self.maybe_closed()
            else:
                os.close(w)
            return 0
        if op == ASSIGN:
            if more != b"seat0":
                raise Refused(E.EINVAL)
            r, self.input = os.pipe2(os.O_NONBLOCK | os.O_CLOEXEC)
            text = "\n".join(f"{p}|{n}|{caps}|{natural}" for p, n, caps, natural in self.devices)
            self.put(line, c, text.encode() + b"\0")
            return 0, (r, True)
        if op == INPUT_GONE:
            if self.input is None:
                return 0
            os.close(self.input)
            self.input = None
            return 0
        if op == LED:
            self.lights = b
            self.note(f"lights {b}")
            return 0
        if op == UEVENTS:
            self.kernel_events, theirs = socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM | (socket.SOCK_NONBLOCK if a else 0))
            self.kernel_events.setblocking(False)
            return 0, (theirs.detach(), True)
        if op == LISTEN:
            self.listens = a != 0
            if a == 0:
                self.bad("the kernel's events are listened for in no group")
            return 0
        raise Refused(E.ENOSYS)

    # The seat.

    def give_seat(self):
        self.active = True
        self.elsewhere = False
        self.master = SEAT in self.holders and not getattr(self, "loses_race", False)
        self.note("the seat is given")
        os.write(self.seat, b"e")

    def leave_seat(self):
        if self.seat is None:
            return
        os.close(self.seat)
        self.holders.discard(SEAT)
        self.holders.discard(FILE)
        self.close_card()
        for path, w in self.opened.values():
            if w is not None:
                try:
                    os.close(w)
                except OSError:
                    pass
        if self.input is not None:
            os.close(self.input)
        self.reset_seat()
        # The daemon sets the terminal back to text and lets the keyboard go.
        self.console = True
        self.note("the seat is free, the console is back")

    def open_device(self, path):
        if not self.active:
            raise Refused(E.EPERM, f"{path}: the seat is not ours")
        if path.startswith("/dev/dri/card"):
            if path != "/dev/dri/card0" or self.dead:
                raise Refused(E.ENOENT, path)
            self.on_order("OPEN", None)
            # A pipe that has a device's number, as Rust looks for.
            r, w = os.openpty()
            tty.setraw(w)
            os.set_blocking(r, False)
            os.set_blocking(w, False)
            self.reset_card()
            self.events = w
            self.master = True
            self.holders = {SEAT, FILE}
        elif path in [d[0] for d in self.devices] and path not in self.gone:
            r, w = os.pipe2(os.O_NONBLOCK | os.O_CLOEXEC)
        else:
            raise Refused(E.ENOENT, path)
        n = self.next_device
        # Numbers from 0 on, which are all good ones.
        self.next_device += 1
        self.opened[n] = (path, w)
        self.note(f"opened {path}")
        return n, (r, True)

    def away(self):
        """Another terminal is shown."""
        with self.lock:
            if not self.active:
                return
            self.active = False
            self.owed = True
            # seatd takes the card at once and tells afterwards.
            self.master = False
            self.finish_flips()
            self.pressed.clear()
            self.note("the seat is asked for")
            os.write(self.seat, b"d")

    def back(self):
        with self.lock:
            if self.owed:
                self.bad("the program did not let go of the seat in time")
                self.owed = False
                self.others_draw()
            self.give_seat()

    def others_draw(self):
        """Whoever is shown now sets the screens as it likes and leaves them so."""
        for c in self.crtcs:
            self.unwatch(c)
            c.fb = c.next = c.mode = None
            c.active = False
        for x in self.connectors:
            x.crtc = None
            x.on = True

    def lose_seat_daemon(self):
        with self.lock:
            os.close(self.seat)
            r, w = os.pipe()
            os.close(r)
            self.seat = w

    # The card.

    def maybe_closed(self):
        # Our end tells when the last copy of theirs is gone.
        if self.events is not None:
            p = select.poll()
            p.register(self.events, 0)
            if p.poll(0):
                self.holders.discard(FILE)
        if not self.holders:
            self.close_card()

    def close_card(self):
        if self.events is None:
            return
        os.close(self.events)
        for number in list(self.opened):
            if self.opened[number][0].startswith("/dev/dri"):
                self.opened[number] = (self.opened[number][0], None)
        for c in self.crtcs:
            self.unwatch(c)
            c.fb = c.next = c.mode = None
            c.active = False
        for b in self.buffers.values():
            b.close()
        self.reset_card()

    def of(self, all, number, what):
        for x in all:
            if x.id == number:
                return x
        raise Refused(E.ENOENT, f"no {what} {number}")

    def ioctl(self, line, device, request, at):
        nr, size = request & 0xff, request >> 16 & 0x3fff
        name = NAMES.get(nr)
        if name:
            self.asked[name] = self.asked.get(name, 0) + 1
        if self.dead:
            raise Refused(E.ENODEV)
        if name is None or nr not in SIZES:
            raise Refused(E.EINVAL, f"no such request {request:#x}")
        if size != SIZES[nr]:
            self.bad(f"{name} with a structure of {size} bytes, not {SIZES[nr]}")
        if nr in MASTER and not self.master:
            if self.told_off:
                self.bad(f"{name} while the screen is someone else's")
            raise Refused(E.EACCES, "not the master")
        data = bytearray(self.get(line, at, size))
        self.on_order(name, data)
        ret = getattr(self, "do_" + name.lower())(line, data)
        if request >> 30 & 2:
            self.put(line, at, bytes(data))
        return ret or 0

    def on_order(self, name, data):
        for f in self.faults:
            if f[0] == name and f[2] > 0 and (f[3] is None or f[3](self, data)):
                f[2] -= 1
                raise Refused(f[1], "on order")

    def refuse(self, name, code, times=1, when=None):
        with self.lock:
            self.faults.append([name, code, times, when])

    def do_version(self, line, d):
        n, at = struct.unpack_from("<QQ", d, 16)
        text = self.driver.encode()
        self.put(line, at, text[:n]) if n else None
        struct.pack_into("<iii", d, 0, 1, 0, 0)
        for k in (16, 32, 48):
            struct.pack_into("<Q", d, k, len(text) if k == 16 else 0)

    def do_set_master(self, line, d):
        raise Refused(E.EACCES)

    do_drop_master = do_set_master

    def do_get_cap(self, line, d):
        cap, = struct.unpack_from("<Q", d)
        known = {1: 1, 2: 1, 3: 24, 4: 1, 5: 0, 6: 1, 7: 0, 8: 64, 9: 64, 0x10: 0, 0x11: 0, 0x12: 1, 0x13: 0, 0x14: 0, 0x15: 0}
        if cap not in known:
            raise Refused(E.EINVAL)
        struct.pack_into("<Q", d, 8, known[cap])

    def do_set_client_cap(self, line, d):
        cap, value = struct.unpack_from("<QQ", d)
        # An older driver, which has no atomic requests.
        if cap == 3:
            raise Refused(E.EOPNOTSUPP)
        if cap not in (1, 2) or value > 1:
            raise Refused(E.EINVAL)

    def do_getresources(self, line, d):
        at, had = struct.unpack_from("<4Q", d), struct.unpack_from("<4I", d, 32)
        lists = [list(self.fbs), [c.id for c in self.crtcs], [c.id for c in self.connectors], sorted({c.encoder for c in self.connectors})]
        for k in range(4):
            part = lists[k][:had[k]]
            if part:
                self.put(line, at[k], struct.pack(f"<{len(part)}I", *part))
        struct.pack_into("<8I", d, 32, *[len(x) for x in lists], 0, 8192, 0, 8192)

    def do_getencoder(self, line, d):
        number, = struct.unpack_from("<I", d)
        for c in self.connectors:
            if c.encoder == number:
                struct.pack_into("<5I", d, 0, number, 2, c.crtc.id if c.crtc else 0, c.reaches, 0)
                return
        raise Refused(E.ENOENT, f"no encoder {number}")

    def do_getconnector(self, line, d):
        to = struct.unpack_from("<4Q", d)
        n_modes, n_props, n_encoders, _, number = struct.unpack_from("<5I", d, 32)
        c = self.of(self.connectors, number, "connector")
        if n_modes == 0 and self.master:
            # Asks the screen itself.
            c.said = c.plugged
            c.known = c.modes if c.plugged or c.doubtful else []
            self.probes = getattr(self, "probes", 0) + 1
        if c.known and n_modes >= len(c.known):
            self.put(line, to[1], b"".join(m.packed() for m in c.known))
        props = self.props_of(c.id)
        for k, (p, v) in enumerate(props[:n_props]):
            self.put(line, to[2] + 4 * k, struct.pack("<I", p))
            self.put(line, to[3] + 8 * k, struct.pack("<Q", v))
        if n_encoders >= 1:
            self.put(line, to[0], struct.pack("<I", c.encoder))
        struct.pack_into("<12I", d, 32, len(c.known), len(props), 1, c.encoder if c.crtc else 0, c.id, KINDS[c.kind], c.n, 1 if c.said else 3 if c.doubtful else 2, 600 if c.said else 0, 340 if c.said else 0, 1, 0)

    def do_getcrtc(self, line, d):
        c = self.of(self.crtcs, struct.unpack_from("<I", d, 12)[0], "controller")
        struct.pack_into("<5I", d, 16, self.id_of(c.fb), 0, 0, c.size, 1 if c.active else 0)
        d[36:104] = c.mode.packed() if c.mode else bytes(68)

    def id_of(self, fb):
        for number, f in self.fbs.items():
            if f is fb:
                return number
        return 0

    def do_create_dumb(self, line, d):
        h, w, bpp, flags = struct.unpack_from("<4I", d)
        if not w or not h or not bpp or flags:
            raise Refused(E.EINVAL)
        # Rows are longer than the pixels in them, as for most drivers.
        pitch = (w * ((bpp + 7) // 8) + 255) // 256 * 256
        size = (pitch * h + 4095) // 4096 * 4096
        if len(self.buffers) > 60:
            raise Refused(E.ENOMEM, "60 buffers are out")
        self.next += 1
        self.buffers[self.next] = Buffer(self.next, w, h, pitch, size)
        struct.pack_into("<IIQ", d, 16, self.next, pitch, size)

    def handle(self, number):
        if number not in self.buffers:
            raise Refused(E.ENOENT, f"no buffer {number}")
        return self.buffers[number]

    def do_map_dumb(self, line, d):
        struct.pack_into("<Q", d, 8, self.handle(struct.unpack_from("<I", d)[0]).handle << 28)

    def do_destroy_dumb(self, line, d):
        b = self.handle(struct.unpack_from("<I", d)[0])
        del self.buffers[b.handle]

    def do_gem_close(self, line, d):
        self.do_destroy_dumb(line, d)

    def add_fb(self, w, h, pitch, handle, offset=0):
        b = self.handle(handle)
        if not w or not h or w > 8192 or h > 8192 or pitch < w * 4 or offset + pitch * (h - 1) + w * 4 > b.size:
            raise Refused(E.EINVAL, "the framebuffer does not fit its buffer")
        self.next += 1
        self.fbs[self.next] = f = type("Frame", (), {})()
        f.width, f.height, f.pitch, f.buffer = w, h, pitch, b
        return self.next

    def do_addfb(self, line, d):
        _, w, h, pitch, bpp, depth, handle = struct.unpack_from("<7I", d)
        if (bpp, depth) != (32, 24):
            raise Refused(E.EINVAL, f"{bpp} bits, {depth} deep")
        struct.pack_into("<I", d, 0, self.add_fb(w, h, pitch, handle))

    def do_addfb2(self, line, d):
        _, w, h, form, flags = struct.unpack_from("<5I", d)
        if form != 0x34325258 or flags:
            raise Refused(E.EINVAL, f"format {form:#x}, flags {flags}")
        struct.pack_into("<I", d, 0, self.add_fb(w, h, struct.unpack_from("<I", d, 36)[0], struct.unpack_from("<I", d, 20)[0], struct.unpack_from("<I", d, 52)[0]))

    def frame(self, number):
        if number not in self.fbs:
            raise Refused(E.ENOENT, f"no framebuffer {number}")
        return self.fbs[number]

    def do_rmfb(self, line, d):
        number, = struct.unpack_from("<I", d)
        f = self.frame(number)
        del self.fbs[number]
        for c in self.crtcs:
            if c.next is f:
                self.latch(c)
            if c.fb is f:
                self.unwatch(c)
                c.fb = None
                c.active = False
                self.note(f"the framebuffer on controller {c.id} was removed: it is off")
                self.dark = getattr(self, "dark", 0) + 1

    def do_setcrtc(self, line, d):
        at, n, number, fb, x, y, _, valid = struct.unpack_from("<Q7I", d)
        c = self.of(self.crtcs, number, "controller")
        if n > len(self.connectors) or bool(valid) != bool(n) or valid and not fb:
            raise Refused(E.EINVAL, f"{n} connectors, a mode: {valid}, framebuffer {fb}")
        if not valid:
            self.finish(c)
            self.unwatch(c)
            for o in self.connectors:
                if o.crtc is c:
                    o.crtc = None
            c.fb = c.mode = None
            c.active = False
            self.note(f"controller {c.id} is off")
            return
        width, height = struct.unpack_from("<H", d, 40)[0], struct.unpack_from("<H", d, 50)[0]
        if struct.unpack_from("<I", d, 36)[0] == 0 or not width or not height:
            raise Refused(E.EINVAL, "not a mode")
        f = c.fb if fb == 0xffffffff else self.frame(fb)
        if f is None or x + width > f.width or y + height > f.height:
            raise Refused(E.ENOSPC, "the framebuffer is smaller than the mode")
        wanted = [self.of(self.connectors, k, "connector") for k in struct.unpack(f"<{n}I", self.get(line, at, 4 * n))]
        place = self.crtcs.index(c)
        for o in wanted:
            if not o.reaches >> place & 1:
                raise Refused(E.EINVAL, f"controller {c.id} does not reach {o.name}")
            for other in self.connectors:
                if other is not o and other not in wanted and other.encoder == o.encoder and other.crtc and other.crtc is not c:
                    raise Refused(E.EINVAL, f"{other.name} uses the encoder of {o.name}")
        if self.most_pixels:
            used = sum(k.mode.width * k.mode.height * k.mode.hz for k in self.crtcs if k.active and k is not c)
            if used + width * height * struct.unpack_from("<I", d, 60)[0] > self.most_pixels:
                raise Refused(E.EINVAL, "more pixels than the card can move")
        self.finish(c)
        self.unwatch(c)
        for o in self.connectors:
            if o.crtc is c and o not in wanted:
                o.crtc = None
            if o in wanted:
                if o.crtc and o.crtc is not c:
                    old = o.crtc
                    self.finish(old)
                    if not any(k.crtc is old for k in self.connectors if k is not o):
                        self.unwatch(old)
                        old.active = False
                        self.note(f"controller {old.id} lost its connector and is off")
                o.crtc = c
                o.on = True
                c.mode = next((m for m in [*o.modes, *o.known] if m.packed() == bytes(d[36:104])), None)
                if c.mode is None:
                    c.mode = Mode(width, height)
                    if o.plugged:
                        self.bad(f"{o.name} is driven at {width}x{height}, which it did not offer")
        c.fb = f
        c.active = True
        c.phase = time.monotonic()
        self.watch(c, f)
        self.shows(c, "set")

    def do_page_flip(self, line, d):
        number, fb, flags, reserved, user = struct.unpack_from("<IIIIQ", d)
        if flags & ~0xf or reserved or flags & 2:
            raise Refused(E.EINVAL, f"flags {flags:#x}")
        c = self.of(self.crtcs, number, "controller")
        if c.fb is None:
            raise Refused(E.EBUSY, "the controller shows nothing")
        f = self.frame(fb)
        if c.mode.width > f.width or c.mode.height > f.height:
            raise Refused(E.ENOSPC, "the framebuffer is smaller than the mode")
        if not c.active:
            raise Refused(E.EINVAL, "the controller is off")
        if c.next is not None:
            raise Refused(E.EBUSY, "a flip is under way")
        c.next, c.user = f, user if flags & 1 else None
        self.watch(c, f)

    def do_dirtyfb(self, line, d):
        self.frame(struct.unpack_from("<I", d)[0])

    def do_cursor(self, line, d):
        raise Refused(E.ENXIO, "no pointer plane")

    do_cursor2 = do_cursor

    def do_getgamma(self, line, d):
        raise Refused(E.EINVAL)

    def do_setgamma(self, line, d):
        number, size, *at = struct.unpack_from("<IIQQQ", d)
        c = self.of(self.crtcs, number, "controller")
        if size != c.size:
            raise Refused(E.EINVAL, f"a table of {size}")
        c.table = [struct.unpack(f"<{size}H", self.get(line, a, 2 * size)) for a in at]

    def do_getplaneresources(self, line, d):
        at, n = struct.unpack_from("<QI", d)
        all = [c.id + 1 for c in self.crtcs]
        if n >= len(all):
            self.put(line, at, struct.pack(f"<{len(all)}I", *all))
        struct.pack_into("<I", d, 8, len(all))

    def do_getplane(self, line, d):
        number, = struct.unpack_from("<I", d)
        for k, c in enumerate(self.crtcs):
            if c.id + 1 == number:
                n, at = struct.unpack_from("<IQ", d, 20)
                if n >= 1:
                    self.put(line, at, struct.pack("<I", 0x34325258))
                struct.pack_into("<6I", d, 0, number, c.id if c.fb else 0, self.id_of(c.fb), 1 << k, 0, 1)
                return
        raise Refused(E.ENOENT, f"no plane {number}")

    def props_of(self, number):
        for c in self.connectors:
            if c.id == number:
                return [(DPMS, 0 if c.on else 3), (1, 5000 + c.id if c.edid else 0)]
        for c in self.crtcs:
            if c.id + 1 == number:
                return [(TYPE, 1)]
            if c.id == number:
                return []
        raise Refused(E.ENOENT, f"no object {number}")

    def do_obj_getproperties(self, line, d):
        a, b, n, number = struct.unpack_from("<QQII", d)
        props = self.props_of(number)
        for k, (p, v) in enumerate(props[:n]):
            self.put(line, a + 4 * k, struct.pack("<I", p))
            self.put(line, b + 8 * k, struct.pack("<Q", v))
        struct.pack_into("<I", d, 16, len(props))

    def do_getproperty(self, line, d):
        at, names, number = struct.unpack_from("<QQI", d)
        n, m = struct.unpack_from("<II", d, 56)
        known = {DPMS: ("DPMS", 8, [(0, "On"), (1, "Standby"), (2, "Suspend"), (3, "Off")]), TYPE: ("type", 12, [(0, "Overlay"), (1, "Primary"), (2, "Cursor")]), 1: ("EDID", 20, [])}
        if number not in known:
            raise Refused(E.ENOENT, f"no property {number}")
        name, flags, values = known[number]
        if n >= len(values) > 0:
            self.put(line, at, struct.pack(f"<{len(values)}Q", *[v for v, _ in values]))
        if m >= len(values) > 0:
            self.put(line, names, b"".join(struct.pack("<Q32s", v, t.encode()) for v, t in values))
        struct.pack_into("<I32sII", d, 20, flags, name.encode(), len(values), len(values))

    def do_getpropblob(self, line, d):
        blob, n, to = struct.unpack_from("<IIQ", d)
        for c in self.connectors:
            if c.edid and 5000 + c.id == blob:
                if n == len(c.edid):
                    self.put(line, to, c.edid)
                struct.pack_into("<I", d, 4, len(c.edid))
                return
        raise Refused(E.ENOENT, "no blob")

    def do_setproperty(self, line, d):
        value, prop, number = struct.unpack_from("<QII", d)
        c = self.of(self.connectors, number, "connector")
        if prop != DPMS or value > 3:
            raise Refused(E.EINVAL, f"property {prop} to {value}")
        c.on = value == 0
        self.note(f"{c.name} is switched {'on' if c.on else 'off'}")
        if c.crtc is None:
            return
        self.finish(c.crtc)
        c.crtc.active = any(o.on for o in self.connectors if o.crtc is c.crtc) and c.crtc.fb is not None
        # One that is off reads nothing: its buffer may be drawn in.
        self.unwatch(c.crtc)
        if c.crtc.active:
            self.watch(c.crtc, c.crtc.fb)

    def do_obj_setproperty(self, line, d):
        value, prop, number, _ = struct.unpack_from("<QIII", d)
        self.do_setproperty(line, struct.pack("<QII", value, prop, number))

    # What the screens show.

    def watch(self, c, f):
        """Nobody may draw in what a screen reads."""
        c.sums[id(f)] = (f, f.buffer.sum())

    def unwatch(self, c, f=None):
        for key in list(c.sums):
            g, was = c.sums[key]
            if (f is None or f is g) and not g.buffer.view.closed:
                if g.buffer.sum() != was:
                    self.bad(f"the buffer that controller {c.id} reads was drawn in")
            if f is None or f is g:
                del c.sums[key]

    def shows(self, c, how):
        now = time.monotonic()
        self.flips[c.id] = self.flips.get(c.id, 0) + 1
        self.pause = max(self.pause, now - self.shown_at.get(c.id, now))
        self.shown_at[c.id] = now

    def latch(self, c):
        old, c.fb, c.next = c.fb, c.next, None
        if old is not None and old is not c.fb:
            self.unwatch(c, old)
        c.seq += 1
        self.shows(c, "flip")
        if c.user is not None and self.events is not None and not self.stuck:
            now = time.monotonic()
            c.times.append((int(now), int(now % 1 * 1e6) * 1000))
            del c.times[:-400]
            try:
                os.write(self.events, struct.pack("<IIQIIII", 2, 32, c.user, int(now), int(now % 1 * 1e6), c.seq, c.id))
            except OSError:
                pass

    def finish(self, c):
        if c.next is not None:
            self.latch(c)

    def finish_flips(self):
        for c in self.crtcs:
            self.finish(c)

    def beat(self):
        while self.running:
            now = time.monotonic()
            wait = 0.004
            with self.lock:
                for c in self.crtcs:
                    if not c.active or c.mode is None:
                        continue
                    period = 1 / c.mode.hz
                    if now >= c.phase + period:
                        c.phase += period * int((now - c.phase) / period)
                        if c.next is not None and not self.dead:
                            self.latch(c)
                    wait = min(wait, max(c.phase + period - now, 0.0005))
                if self.events is not None and SEAT not in self.holders:
                    self.maybe_closed()
            time.sleep(wait)
            self.behind += max(0, time.monotonic() - now - wait - 0.02)

    def connector(self, name):
        for c in self.connectors:
            if c.name == name:
                return c
        raise KeyError(name)

    def picture(self, name):
        """What the screen on that connector shows: width, height, rows of BGRX.
        None when it is dark."""
        with self.lock:
            c = self.connector(name)
            k = c.crtc
            if not c.plugged or not c.on or k is None or not k.active or k.fb is None:
                return None
            f, w, h = k.fb, k.mode.width, k.mode.height
            view = f.buffer.view
            return w, h, b"".join(view[y * f.pitch:y * f.pitch + w * 4] for y in range(h))

    # What happens to it.

    def tell(self, action="change", more=("HOTPLUG=1",)):
        self.uevents = getattr(self, "uevents", 0) + 1
        path = "/devices/platform/standin/drm/card0"
        words = [f"{action}@{path}", f"ACTION={action}", f"DEVPATH={path}", "SUBSYSTEM=drm", *more, "DEVNAME=dri/card0", "DEVTYPE=drm_minor", f"SEQNUM={self.uevents}", "MAJOR=226", "MINOR=0"]
        if self.kernel_events and self.listens:
            try:
                self.kernel_events.send(b"".join(w.encode() + b"\0" for w in words))
            except OSError:
                pass

    def plug(self, name, new=None, screen=None):
        with self.lock:
            c = self.connector(name)
            c.plugged = c.said = True
            if screen is not None:
                c.screen = screen
            if new:
                c.modes = modes(new)
            self.note(f"{name} is plugged in")
            self.tell()

    def unplug(self, name):
        with self.lock:
            c = self.connector(name)
            c.plugged = c.said = False
            self.note(f"{name} is unplugged")
            self.tell()

    def remodel(self, name, new):
        """The same connector with other sizes, as a virtual machine's window has them."""
        self.plug(name, new)

    def vanish(self, quietly=False):
        with self.lock:
            self.dead = True
            self.note("the card is gone")
            for c in self.crtcs:
                c.active = False
                self.unwatch(c)
            if not quietly:
                self.tell("remove", ())

    def feel(self, kind, device, v=(), i=()):
        v, i = list(v) + [0.0] * (16 - len(v)), list(i) + [0] * (8 - len(i))
        with self.lock:
            # Hands on another terminal's session are not ours to feel.
            if self.input is None or not self.active:
                return
            os.write(self.input, struct.pack("<IIQ16d8i", kind, device, int(time.monotonic() * 1e6), *v, *i))

    def key(self, code, down):
        self.feel(300, 0, i=(code, int(down)))

    def tap(self, *codes):
        for c in codes:
            self.key(c, True)
        for c in reversed(codes):
            self.key(c, False)

    def move(self, dx, dy):
        self.feel(400, 1, (dx, dy, dx, dy))

    def point(self, x, y):
        """From 0 to 1, as a pointer in a virtual machine has it."""
        self.feel(401, 1, (x, y))

    def button(self, code, down):
        self.feel(402, 1, i=(code, int(down)))

    def click(self, code=0x110):
        self.button(code, True)
        self.button(code, False)

    def wheel(self, down=0.0, across=0.0, clicks=0, source=404):
        self.feel(source, 1 if source == 404 else 2, (down, across, clicks * 120, 0), (int(down != 0 or source != 404), int(across != 0)))

    def swipe(self, fingers, steps, cancel=False, wait=0.01):
        self.feel(800, 2, i=(fingers,))
        for dx, dy in steps:
            time.sleep(wait)
            self.feel(801, 2, (dx, dy), (fingers,))
        time.sleep(wait)
        self.feel(802, 2, i=(fingers, int(cancel)))

    def pinch(self, fingers, steps, cancel=False):
        self.feel(803, 2, (0, 0, 1.0), (fingers,))
        for dx, dy, scale, angle in steps:
            self.feel(804, 2, (dx, dy, scale, angle), (fingers,))
        self.feel(805, 2, (0, 0, steps[-1][2] if steps else 1.0), (fingers, int(cancel)))

    def hold(self, fingers, cancel=False):
        self.feel(806, 2, i=(fingers,))
        self.feel(807, 2, i=(fingers, int(cancel)))

    PEN = (1, 77, 0x1fc)

    def pen(self, kind, x, y, near=1, tip=0, button=0, down=0, changed=0, pressure=0.0, distance=0.0, tilt=(0.0, 0.0), more=()):
        self.feel(kind, 3, (x, y, pressure, distance, *tilt, *more), (near, tip, button, down, *self.PEN, changed))

    def unplug_device(self, n):
        with self.lock:
            self.gone.add(self.devices[n][0])
            os.write(self.input, struct.pack("<IIQ16d8i", 2, n, 0, *[0.0] * 16, *[0] * 8))

    def plug_device(self, n):
        with self.lock:
            self.gone.discard(self.devices[n][0])
            os.write(self.input, struct.pack("<IIQ16d8i", 1, n, 0, *[0.0] * 16, *[0] * 8))
