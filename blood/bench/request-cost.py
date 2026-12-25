#!/usr/bin/env python3
"""What a request costs a compositor: one client sends small ones of many
protocols, and the compositor's processor time (all threads, the scheduler's
own count) is divided by how many there were. In turns; medians.
usage: request-cost.py ROUNDS BATCHES NAME=BINARY...   (each runs headless)"""
import os, shutil, socket, statistics, struct, subprocess, sys, tempfile, time

def msg(obj, op, body=b""): return struct.pack("<II", obj, (8 + len(body)) << 16 | op) + body
def text(s):
    b = s.encode() + b"\0"
    return struct.pack("<I", len(b)) + b + b"\0" * (-len(b) % 4)
u = lambda *a: struct.pack("<%dI" % len(a), *a)

class Client:
    def __init__(self, path):
        self.s = socket.socket(socket.AF_UNIX); self.s.connect(path); self.buf = b""; self.globals = {}
        self.s.sendall(msg(1, 1, u(2))); self.sync(3)
    def sync(self, new, rest=b""):
        self.s.sendall(rest + msg(1, 0, u(new)))
        while True:
            while len(self.buf) >= 8:
                obj, head = struct.unpack_from("<II", self.buf); size, op = head >> 16, head & 0xffff
                if len(self.buf) < size: break
                body, self.buf = self.buf[8:size], self.buf[size:]
                if obj == 1 and op == 0: sys.exit("refused: %r" % body)
                if obj == 2 and op == 0:
                    n, l = struct.unpack_from("<II", body); self.globals[body[8:7 + l].decode()] = n
                if obj == new: return
            self.buf += self.s.recv(1 << 16)

def spent(pid): return sum(int(open(f"/proc/{pid}/task/{t}/schedstat").read().split()[0]) for t in os.listdir(f"/proc/{pid}/task"))

def one(binary, batches):
    d = tempfile.mkdtemp(prefix="request-cost."); os.makedirs(d + "/c/scoot"); open(d + "/c/scoot/config.toml", "w").close()
    env = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "DISPLAY")}
    env.update(XDG_RUNTIME_DIR=d, XDG_CONFIG_HOME=d + "/c", HOME=d)
    p = subprocess.Popen([binary, "--headless", "--width", "640", "--height", "400", "--socket", d + "/ipc"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(200):
            if os.path.exists(d + "/ipc") and os.path.exists(d + "/wayland-1"): break
            time.sleep(.05)
        c = Client(d + "/wayland-1"); time.sleep(.5)
        bind = b""
        for i, (name, v) in enumerate((("wl_compositor", 4), ("wl_seat", 5), ("wl_data_device_manager", 3), ("wp_viewporter", 1), ("zwp_primary_selection_device_manager_v1", 1), ("xdg_wm_base", 2))):
            bind += msg(2, 0, u(c.globals[name]) + text(name) + u(v, 4 + i))
        # A surface to give a viewport to. New ids leave no gaps.
        c.sync(3, bind + msg(4, 0, u(10)))
        few = b"".join((
            msg(4, 1, u(11)), msg(11, 1, u(0, 0, 9, 9)), msg(11, 1, u(5, 5, 9, 9)), msg(10, 5, u(11)), msg(11, 0),
            msg(10, 2, u(0, 0, 1, 1)), msg(10, 9, u(0, 0, 1, 1)),
            msg(5, 0, u(12)), msg(12, 1),
            msg(6, 0, u(13)), msg(13, 0, text("text/plain")), msg(13, 1),
            msg(7, 1, u(14, 10)), msg(14, 2, u(9, 9)), msg(14, 0),
            msg(8, 0, u(15)), msg(15, 0, text("text/plain")), msg(15, 1),
            msg(9, 1, u(16)), msg(16, 1, u(9, 9)), msg(16, 0)))
        n, at = 0, 0
        while at < len(few): at += struct.unpack_from("<I", few, at + 4)[0] >> 16; n += 1
        # In pieces that fit in a socket, each answered before the next.
        c.sync(3, few * 20)
        t0 = spent(p.pid)
        for _ in range(batches): c.sync(3, few * 20)
        return (spent(p.pid) - t0) / (batches * (20 * n + 1))
    finally:
        p.terminate(); p.wait(); shutil.rmtree(d, ignore_errors=True)

rounds, batches = int(sys.argv[1]), int(sys.argv[2]); all = {}
for _ in range(rounds):
    for x in sys.argv[3:]:
        name, binary = x.split("=", 1); all.setdefault(name, []).append(one(binary, batches))
for name, xs in all.items(): print(f"{name}: {statistics.median(xs):.0f} ns a request ({min(xs):.0f} to {max(xs):.0f}, {len(xs)} rounds)")
