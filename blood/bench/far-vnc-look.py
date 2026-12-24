#!/usr/bin/env python3
"""What a VNC client sees: the checksum of the picture, once it is the same
twice. vncdotool's capture waits forever: wayvnc's first answer has no pixels.
    far-vnc-look.py PORT"""
import hashlib, socket, struct, sys, time
s = socket.create_connection(('127.0.0.1', int(sys.argv[1])), 10)
def take(n):
    b = b''
    while len(b) < n:
        part = s.recv(n - len(b))
        if not part: sys.exit('the VNC server hung up')
        b += part
    return b
take(12); s.sendall(b'RFB 003.008\n'); take(take(1)[0]); s.sendall(b'\1'); take(4); s.sendall(b'\1')
w, h = struct.unpack('>HH', take(4)); take(16); take(struct.unpack('>I', take(4))[0])
s.sendall(struct.pack('>BxxxBBBBHHHBBBxxx', 0, 32, 24, 0, 1, 255, 255, 255, 16, 8, 0)); s.sendall(struct.pack('>BxHi', 2, 1, 0))
picture = bytearray(w * h * 4)
def look():
    s.sendall(struct.pack('>BBHHHH', 3, 0, 0, 0, w, h)); got = 0
    while take(1)[0] != 0: sys.exit('something other than a picture')
    for _ in range(struct.unpack('>xH', take(3))[0]):
        x, y, rw, rh, kind = struct.unpack('>HHHHi', take(12))
        if kind != 0: sys.exit(f'encoding {kind}')
        for row in range(rh): picture[((y + row) * w + x) * 4:((y + row) * w + x + rw) * 4] = take(rw * 4)
        got += rw * rh
    for i in range(3, len(picture), 4): picture[i] = 0
    return hashlib.sha256(picture).hexdigest() if got else None
last = None
for _ in range(20):
    now = look()
    if now and now == last: print(w, h, len(set(bytes(picture[i:i + 3]) for i in range(0, len(picture), 4))), 'colors', now); sys.exit()
    last = now; time.sleep(.2)
sys.exit('never still')
