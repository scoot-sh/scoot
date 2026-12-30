"""Enough of D-Bus to play the programs a bar listens to: players, BlueZ and
tray items. Standard library only, and none of scoot's own code, so that it can
judge both bars."""
import os, socket, struct, threading, time

ALIGN = dict(h=4, y=1, b=4, n=2, q=2, i=4, u=4, x=8, t=8, d=8, s=4, o=4, g=1, v=1, a=4)
CODE = dict(h="I", y="B", n="h", q="H", i="i", u="I", x="q", t="Q", d="d")
PROPS = "org.freedesktop.DBus.Properties"
BUS = "org.freedesktop.DBus"


class V:
    """A value sent as a variant of its own type."""

    def __init__(self, sig, value):
        self.sig, self.value = sig, value

    def __repr__(self):
        return f"<{self.sig} {self.value!r}>"


def one(sig):
    """Splits the first whole type off `sig`."""
    if sig[0] == "a":
        first, rest = one(sig[1:])
        return "a" + first, rest
    if sig[0] in "({":
        depth = 0
        for i, c in enumerate(sig):
            depth += (c in "({") - (c in ")}")
            if depth == 0:
                return sig[: i + 1], sig[i + 1 :]
    return sig[0], sig[1:]


def types(sig):
    out = []
    while sig:
        first, sig = one(sig)
        out.append(first)
    return out


def pad(out, n):
    out.extend(b"\0" * (-len(out) % n))


def put(out, sig, v):
    c = sig[0]
    if c in "({":
        pad(out, 8)
        for t, x in zip(types(sig[1:-1]), v):
            put(out, t, x)
    elif c == "a":
        pad(out, 4)
        at = len(out)
        out.extend(b"\0" * 4)
        inner = sig[1:]
        pad(out, 8 if inner[0] in "({" else ALIGN[inner[0]])
        start = len(out)
        if inner == "y":
            out.extend(v)
        else:
            for x in v.items() if isinstance(v, dict) else v:
                put(out, inner, x)
        struct.pack_into("<I", out, at, len(out) - start)
    elif c in "so":
        pad(out, 4)
        b = v if isinstance(v, bytes) else v.encode()
        out.extend(struct.pack("<I", len(b)) + b + b"\0")
    elif c == "g":
        out.extend(bytes([len(v)]) + v.encode() + b"\0")
    elif c == "v":
        put(out, "g", v.sig)
        put(out, v.sig, v.value)
    elif c == "b":
        pad(out, 4)
        out.extend(struct.pack("<I", 1 if v else 0))
    else:
        pad(out, ALIGN[c])
        out.extend(struct.pack("<" + CODE[c], v))


def get(d, at, sig, e="<"):
    c = sig[0]
    if c in "({":
        at += -at % 8
        out = []
        for t in types(sig[1:-1]):
            x, at = get(d, at, t, e)
            out.append(x)
        return tuple(out), at
    if c == "a":
        at += -at % 4
        n = struct.unpack_from(e + "I", d, at)[0]
        at += 4
        inner = sig[1:]
        at += -at % (8 if inner[0] in "({" else ALIGN[inner[0]])
        end = at + n
        if inner == "y":
            return bytes(d[at:end]), end
        out = []
        while at < end:
            x, at = get(d, at, inner, e)
            out.append(x)
        return (dict(out) if inner[0] == "{" else out), at
    if c in "so":
        at += -at % 4
        n = struct.unpack_from(e + "I", d, at)[0]
        return d[at + 4 : at + 4 + n].decode("utf-8", "replace"), at + 5 + n
    if c == "g":
        n = d[at]
        return d[at + 1 : at + 1 + n].decode(), at + 2 + n
    if c == "v":
        s, at = get(d, at, "g", e)
        x, at = get(d, at, s, e)
        return x, at
    if c == "b":
        at += -at % 4
        return struct.unpack_from(e + "I", d, at)[0] != 0, at + 4
    at += -at % ALIGN[c]
    f = e + CODE[c]
    return struct.unpack_from(f, d, at)[0], at + struct.calcsize(f)


class Conn:
    """One program on the bus. `serve(path, interface, member, args, sender)`
    answers calls with (signature, values), an error's name, or None for no
    answer at all; each call is kept in `calls`. With `files` an answer may have
    a third part, descriptors, which are closed here once sent."""

    def __init__(self, path, serve=None, files=False):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(path)
        self.s.sendall(b"\0AUTH EXTERNAL " + str(os.getuid()).encode().hex().encode() + b"\r\n")
        got = b""
        while b"\r\n" not in got:
            got += self.s.recv(4096)
        assert got.startswith(b"OK"), got
        if files:
            self.s.sendall(b"NEGOTIATE_UNIX_FD\r\n")
            assert self.s.recv(4096).startswith(b"AGREE"), "the bus passes no descriptors"
        self.s.sendall(b"BEGIN\r\n")
        self.serial, self.lock, self.answers, self.calls = 0, threading.Lock(), {}, []
        self.answered = threading.Condition()
        self.serve = serve
        self.heard = []
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()
        self.name = self.call(BUS, "/org/freedesktop/DBus", BUS, "Hello")[0]

    def send(self, kind, fields, sig="", values=(), files=(), flags=0):
        body = bytearray()
        for t, v in zip(types(sig), values):
            put(body, t, v)
        if sig:
            fields = fields + [(8, V("g", sig))]
        if files:
            fields = fields + [(9, V("u", len(files)))]
        with self.lock:
            self.serial += 1
            serial = self.serial
            head = bytearray(struct.pack("<BBBBII", ord("l"), kind, flags, 1, len(body), serial))
            put(head, "a(yv)", fields)
            pad(head, 8)
            try:
                if files:
                    socket.send_fds(self.s, [bytes(head + body)], files)
                else:
                    self.s.sendall(bytes(head + body))
            except OSError:
                pass
        for fd in files:
            os.close(fd)
        return serial

    def call(self, to, path, interface, member, sig="", values=(), wait=True):
        with self.answered:
            n = self.send(1, [(1, V("o", path)), (2, V("s", interface)), (3, V("s", member)), (6, V("s", to))], sig, values, flags=0 if wait else 1)
            if not wait:
                return None
            self.answered.wait_for(lambda: n in self.answers, 5)
            return self.answers.pop(n, None)

    def signal(self, path, interface, member, sig="", values=()):
        self.send(4, [(1, V("o", path)), (2, V("s", interface)), (3, V("s", member))], sig, values)

    def own(self, name, flags=0):
        return self.call(BUS, "/org/freedesktop/DBus", BUS, "RequestName", "su", (name, flags))

    def release(self, name):
        return self.call(BUS, "/org/freedesktop/DBus", BUS, "ReleaseName", "s", (name,))

    def match(self, rule):
        return self.call(BUS, "/org/freedesktop/DBus", BUS, "AddMatch", "s", (rule,))

    def changed(self, path, interface, props, gone=()):
        self.signal(path, PROPS, "PropertiesChanged", "sa{sv}as", (interface, props, list(gone)))

    def close(self):
        try:
            self.s.shutdown(2)
        except OSError:
            pass
        # Its number may go to the next one at once: nobody may still read it.
        if threading.current_thread() is not self.reader:
            self.reader.join()
        self.s.close()

    def read(self):
        buf = b""
        while True:
            while len(buf) < 16 or len(buf) < self.size(buf):
                try:
                    more = self.s.recv(1 << 20)
                except OSError:
                    more = b""
                if not more:
                    return
                buf += more
            n = self.size(buf)
            self.take(buf[:n])
            buf = buf[n:]

    @staticmethod
    def size(d):
        e = "<" if d[0] == 108 else ">"
        body, _, fields = struct.unpack_from(e + "III", d, 4)
        return 16 + fields + (-fields % 8) + body

    def take(self, d):
        e = "<" if d[0] == 108 else ">"
        kind, flags = d[1], d[2]
        body, serial, _ = struct.unpack_from(e + "III", d, 4)
        fields = dict(get(d, 12, "a(yv)", e)[0])
        sig, at, args = fields.get(8, ""), len(d) - body, []
        rest = d[at:]
        at = 0
        for t in types(sig):
            x, at = get(rest, at, t, e)
            args.append(x)
        if kind in (2, 3):
            with self.answered:
                self.answers[fields[5]] = args if kind == 2 else fields.get(4)
                self.answered.notify_all()
        elif kind == 4:
            self.heard.append((fields.get(7), fields[1], fields[2], fields[3], args))
        elif kind == 1:
            path, interface, member, sender = fields[1], fields.get(2, ""), fields[3], fields.get(7, "")
            self.calls.append((path, interface, member, args, sender))
            if not self.serve:
                return
            back = self.serve(path, interface, member, args, sender)
            if flags & 1 or back is None:
                return
            to = [(5, V("u", serial)), (6, V("s", sender))]
            if isinstance(back, str):
                self.send(3, [(4, V("s", back))] + to)
            else:
                self.send(2, to, *back)


class Thing(Conn):
    """A program with objects: {path: {interface: {property: V}}}."""

    def __init__(self, path, objects):
        self.objects, self.silent, self.broken, self.menu = objects, False, False, None
        super().__init__(path, self.answer)

    def answer(self, path, interface, member, args, sender):
        if self.silent:
            return None
        if interface == PROPS and member == "GetAll":
            if self.broken:
                return "org.freedesktop.DBus.Error.Failed"
            here = self.objects.get(path, {})
            if args[0] not in here:
                return "org.freedesktop.DBus.Error.UnknownInterface"
            return "a{sv}", (here[args[0]],)
        if member == "GetManagedObjects":
            return "a{oa{sa{sv}}}", (self.objects,)
        if member == "GetLayout" and self.menu is None:
            return "org.freedesktop.DBus.Error.UnknownObject"
        if member == "GetLayout":
            return "u(ia{sv}av)", (1, self.menu)
        return "", ()

    def set(self, path, interface, **props):
        """Changes properties and says so, as players and BlueZ do."""
        self.objects[path][interface].update(props)
        self.changed(path, interface, props)
