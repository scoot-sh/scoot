#!/usr/bin/env python3
"""flood.py: N org.freedesktop.Notifications.Notify calls over SECS seconds
from ONE bus connection (one sender), paced on an absolute schedule, with
the replies counted. Used by bench.sh's flood row; stdlib only, speaks the
D-Bus wire protocol by hand so no dbus binding is needed on the box.

Usage: python3 -I flood.py N SECS [DRAIN_SECS]
Env:   DBUS_SESSION_BUS_ADDRESS (unix:path=... or unix:abstract=...)

Every call is a fresh notification (replaces_id 0, distinct summary, the
daemon's default expiry), the shape of a runaway sender. Prints one line
of key=value pairs: calls sent, replies and errors received, the first
error name, reply latency (ms: median, p99, max), the send window's real
length, and how many calls never got an answer within DRAIN_SECS (5)
after the last send. Exit 0 whenever the run completed; the numbers are
the verdict.
"""
import os
import select
import socket
import struct
import sys
import time

DEST = "org.freedesktop.Notifications"
OPATH = "/org/freedesktop/Notifications"


def pad(buf, n):
    while len(buf) % n:
        buf.append(0)


def put_u32(buf, v):
    pad(buf, 4)
    buf += struct.pack("<I", v)


def put_str(buf, s, sig=False):
    b = s.encode()
    if sig:
        buf.append(len(b))
    else:
        put_u32(buf, len(b))
    buf += b
    buf.append(0)


def field(buf, code, sig, value):
    pad(buf, 8)
    buf.append(code)
    buf.append(1)
    buf += sig.encode()
    buf.append(0)
    if sig == "g":
        put_str(buf, value, sig=True)
    else:
        put_str(buf, value)


def message(serial, path, iface, member, dest, sig, body):
    fields = bytearray()
    field(fields, 1, "o", path)
    field(fields, 2, "s", iface)
    field(fields, 3, "s", member)
    field(fields, 6, "s", dest)
    if sig:
        field(fields, 8, "g", sig)
    head = bytearray(b"l\x01\x00\x01")
    head += struct.pack("<II", len(body), serial)
    head += struct.pack("<I", len(fields))
    head += fields
    pad(head, 8)
    return bytes(head) + bytes(body)


def notify_body(i):
    b = bytearray()
    put_str(b, "flood")
    put_u32(b, 0)
    put_str(b, "")
    put_str(b, "flood %d" % i)
    put_str(b, "body text here")
    put_u32(b, 0)  # empty actions array
    put_u32(b, 0)  # empty hints array (a{sv})
    pad(b, 8)  # an array's length is followed by padding to its element alignment even when empty
    b += struct.pack("<i", -1)  # expire_timeout: the daemon's default
    return b


def connect():
    addr = os.environ["DBUS_SESSION_BUS_ADDRESS"].split(",")[0]
    kind, _, val = addr.partition(":")
    kv = dict(p.split("=", 1) for p in val.split(","))  # only the first transport
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    if "path" in kv:
        s.connect(kv["path"])
    else:
        s.connect(b"\0" + kv["abstract"].encode())
    s.sendall(b"\0AUTH EXTERNAL " + str(os.getuid()).encode().hex().encode() + b"\r\nBEGIN\r\n")
    return s


class Reader:
    def __init__(self, sock):
        self.sock = sock
        self.buf = bytearray()
        self.authed = False

    def feed(self, data):
        self.buf += data

    def messages(self):
        """Yield (type, reply_serial, error_name) for each whole message."""
        if not self.authed:
            i = self.buf.find(b"\r\n")
            if i < 0:
                return
            if not self.buf.startswith(b"OK"):
                raise SystemExit("flood: bus refused auth: %r" % bytes(self.buf[:i]))
            del self.buf[: i + 2]
            self.authed = True
        while len(self.buf) >= 16:
            blen, serial, flen = struct.unpack_from("<III", self.buf, 4)
            total = 16 + flen + (-(16 + flen)) % 8 + blen
            if len(self.buf) < total:
                return
            mtype = self.buf[1]
            reply, err = None, None
            p, end = 16, 16 + flen
            while p < end:
                p += (-p) % 8
                code = self.buf[p]
                sl = self.buf[p + 1]
                sig = bytes(self.buf[p + 2 : p + 2 + sl]).decode()
                p += 3 + sl
                if sig == "u":
                    p += (-p) % 4
                    (v,) = struct.unpack_from("<I", self.buf, p)
                    p += 4
                    if code == 5:
                        reply = v
                elif sig in ("s", "o"):
                    p += (-p) % 4
                    (n,) = struct.unpack_from("<I", self.buf, p)
                    s = bytes(self.buf[p + 4 : p + 4 + n]).decode()
                    p += 5 + n
                    if code == 4:
                        err = s
                else:  # g (signature)
                    p += 2 + self.buf[p]
            del self.buf[:total]
            yield mtype, reply, err


def main():
    n = int(sys.argv[1])
    secs = float(sys.argv[2])
    drain = float(sys.argv[3]) if len(sys.argv) > 3 else 5.0
    sock = connect()
    rd = Reader(sock)
    sent_at = {}
    lat = []
    errors = 0
    first_err = "-"
    got = 0

    def pump(timeout):
        nonlocal errors, first_err, got
        r, _, _ = select.select([sock], [], [], timeout)
        if not r:
            return
        data = sock.recv(1 << 16)
        if not data:
            raise SystemExit("flood: bus closed the connection")
        rd.feed(data)
        now = time.monotonic()
        for mtype, reply, err in rd.messages():
            if reply in sent_at:
                lat.append((now - sent_at.pop(reply)) * 1000.0)
                got += 1
                if mtype == 3:
                    errors += 1
                    if first_err == "-":
                        first_err = err or "?"

    sock.sendall(message(1, "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", "org.freedesktop.DBus", "", b""))
    sent_at[1] = time.monotonic()
    while 1 in sent_at:
        pump(2.0)
    lat.clear()
    got = 0
    errors = 0

    period = secs / n
    t0 = time.monotonic()
    for i in range(n):
        due = t0 + i * period
        while True:
            now = time.monotonic()
            if now >= due:
                break
            pump(min(due - now, 0.05))
        serial = i + 2
        sent_at[serial] = time.monotonic()
        sock.sendall(message(serial, OPATH, DEST, "Notify", DEST, "susssasa{sv}i", notify_body(i)))
    t_end = time.monotonic()
    deadline = t_end + drain
    while sent_at and time.monotonic() < deadline:
        pump(0.05)
    lat.sort()

    def pct(p):
        return lat[min(len(lat) - 1, int(len(lat) * p))] if lat else -1

    print(
        "sent=%d replies=%d errors=%d first_error=%s unanswered=%d reply_ms_median=%.1f reply_ms_p99=%.1f reply_ms_max=%.1f window_s=%.2f"
        % (n, got, errors, first_err, len(sent_at), pct(0.5), pct(0.99), lat[-1] if lat else -1, t_end - t0)
    )


main()
