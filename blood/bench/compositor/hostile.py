#!/usr/bin/env python3
"""hostile.py SPIKE: misbehaving clients against the release server while a foot lives in it.

Prints what each did, then the server's memory and descriptors before and after.
"""
import atexit, os, random, socket, struct, subprocess, sys, tempfile, time

run = tempfile.mkdtemp(prefix="blood-compositor-hostile.")
env = dict(os.environ, XDG_RUNTIME_DIR=run, WAYLAND_DISPLAY="wayland-1")
server = subprocess.Popen([sys.argv[1], "--socket", "wayland-1"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
time.sleep(0.5)
foot = subprocess.Popen(["foot", "sh", "-c", "while :; do date +%N; sleep .02; done"], env=env, stderr=subprocess.DEVNULL)
atexit.register(server.kill)
atexit.register(foot.kill)
time.sleep(1.5)


def msg(obj, op, *args):
    body = b"".join(
        struct.pack("<I", len(a) + 1) + a + b"\0" * (4 - len(a) % 4) if isinstance(a, bytes) else struct.pack("<I", a & 0xFFFFFFFF)
        for a in args
    )
    return struct.pack("<II", obj, (8 + len(body)) << 16 | op) + body


def join():
    s = socket.socket(socket.AF_UNIX)
    s.connect(run + "/wayland-1")
    s.settimeout(2)
    return s


def status():
    names = [l.split() for l in open(f"/proc/{server.pid}/status") if l.startswith("VmRSS")]
    return int(names[0][1]), len(os.listdir(f"/proc/{server.pid}/fd"))


def ended(s):
    """The server hung up on us."""
    try:
        while s.recv(65536):
            pass
        return True
    except ConnectionError:
        return True
    except TimeoutError:
        return False


def window(cut):
    """A real window, whose file is then cut to `cut` bytes and drawn again."""
    s = join()
    s.sendall(msg(1, 1, 2))
    time.sleep(0.02)
    names, data = {}, s.recv(65536)
    while data:
        size = struct.unpack_from("<I", data, 4)[0] >> 16
        if struct.unpack_from("<I", data)[0] == 2:
            name, n = struct.unpack_from("<II", data, 8)
            names[data[16 : 15 + n]] = name
        data = data[size:]
    for new, (what, version) in enumerate([(b"wl_compositor", 4), (b"wl_shm", 1), (b"xdg_wm_base", 1)], 3):
        s.sendall(msg(2, 0, names[what], what, version, new))
    fd = os.memfd_create("hostile")
    size = 400 * 300 * 4
    os.write(fd, b"\x90" * size)
    s.sendall(msg(3, 0, 6) + msg(5, 2, 7, 6) + msg(7, 1, 8) + msg(6, 6))
    socket.send_fds(s, [msg(4, 0, 9, size)], [fd])
    s.sendall(msg(9, 0, 10, 0, 400, 300, 1600, 1))
    time.sleep(0.05)
    data, serial = s.recv(65536), 0
    while data:
        obj, word = struct.unpack_from("<II", data)
        if obj == 7:
            serial = struct.unpack_from("<I", data, 8)[0]
        data = data[word >> 16 :]
    draw = msg(6, 1, 10, 0, 0) + msg(6, 2, 0, 0, 400, 300) + msg(6, 6)
    s.sendall(msg(7, 4, serial) + draw)
    time.sleep(0.05)
    os.ftruncate(fd, cut)
    s.sendall(draw)
    over = ended(s)
    s.close()
    os.close(fd)
    return over


before = status()
random.seed(7)
cut = [window(random.choice([0, 1, 4096, 100_000, 479_999])) for _ in range(40)]
print("cut pools:", len(cut), "clients cut off:", sum(cut))
noise = []
for _ in range(300):
    s = join()
    try:
        s.sendall(random.randbytes(random.randrange(1, 9000)))
        s.shutdown(socket.SHUT_WR)
    except OSError:
        pass
    noise.append(ended(s))
    s.close()
print("noise:", len(noise), "cut off:", sum(noise))
for _ in range(300):
    s = join()
    s.sendall(msg(1, 1, 2)[: random.randrange(1, 12)])
    s.close()
print("died halfway: 300")
a = join()
try:
    for _ in range(50):
        socket.send_fds(a, [b"\0"], [0] * 20)
    print("descriptor flood cut off:", ended(a))
except OSError as e:
    print("descriptor flood cut off: True", e.strerror)
quiet = join()
quiet.setblocking(False)
sent = 0
try:
    while sent < 200_000_000:
        sent += quiet.send(msg(1, 0, 2) * 1000)
        time.sleep(0.0005)
    print("a client that never reads: never stopped")
except OSError as e:
    print("a client that never reads stopped after", sent, "bytes:", e.strerror)
quiet.close()
time.sleep(1)
print("server alive:", server.poll() is None, "foot alive:", foot.poll() is None)
print("rss_kb, fds before", before, "after", status())
server.stdin.write("stats\n")
server.stdin.flush()
server.stdout.readline()
print(server.stdout.readline().strip())
