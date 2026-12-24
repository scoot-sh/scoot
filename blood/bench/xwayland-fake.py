#!/usr/bin/env python3
"""An X server that is none, for xwayland-faults.sh: what it does wrong is in
the file 'mode' beside it. It is called as Xwayland is."""
import os, random, socket, struct, sys, time
a = sys.argv
mode = open(os.path.join(os.path.dirname(os.path.abspath(a[0])), 'mode')).read().split()
wm = socket.socket(fileno=int(a[a.index('-wm') + 1]))
line = int(a[a.index('-displayfd') + 1])
r = random.Random(int(mode[1]) if len(mode) > 1 else 1)
if mode[0] == 'exits': sys.exit(1)
if mode[0] == 'silent': time.sleep(1000)
os.write(line, b'0\n'); os.close(line)
if mode[0] == 'deaf': time.sleep(1000)
wm.recv(4096)
if mode[0] == 'refuses': wm.sendall(struct.pack('<BBHHH', 0, 4, 11, 0, 1) + b'gone'); time.sleep(1000)
if mode[0] == 'noise':
    while True: wm.sendall(r.randbytes(4096))
# A setup good enough to be believed: one screen, one format, one visual.
visual = struct.pack('<IBBHIIII', 33, 4, 8, 256, 0xff0000, 0xff00, 0xff, 0)
depth = struct.pack('<BBHI', 24, 0, 1, 0) + visual
screen = struct.pack('<IIIIIHHHHHHIBBBB', 100, 32, 0, 0, 0, 1280, 800, 300, 200, 1, 1, 33, 0, 0, 24, 1) + depth
body = struct.pack('<IIIIHHBBBBBBBBI', 1, 0x200000, 0x1fffff, 256, 0, 65535, 1, 1, 0, 0, 32, 32, 8, 255, 0) + struct.pack('<BBBBI', 24, 32, 32, 0, 0) + screen
wm.sendall(struct.pack('<BBHHH', 1, 0, 11, 0, len(body) // 4) + body)
if mode[0] == 'stops': time.sleep(1000)
wm.setblocking(False)
seq = 0
while True:
    # Answers and events that nobody asked for, with lengths that are wrong.
    try: seq += len(wm.recv(65536)) // 8
    except BlockingIOError: pass
    except OSError: sys.exit()
    kind = r.choice([0, 1, 1, 1, r.randrange(2, 36), r.randrange(256)])
    size = r.choice([0, 0, 1, 4, r.randrange(64), 0x3fffffff if r.random() < .001 else 2])
    b = bytes([kind, r.randrange(256)]) + struct.pack('<HI', seq & 0xffff if r.random() < .9 else r.randrange(65536), size)
    b += b''.join(struct.pack('<I', r.choice([0, 1, 100, 0x200001, r.randrange(1 << 32), 0x400000 + r.randrange(8)])) for _ in range(6))
    if kind in (1, 35) and size < 65536: b += r.randbytes(size * 4)
    try: wm.setblocking(True); wm.sendall(b); wm.setblocking(False)
    except OSError: sys.exit()
