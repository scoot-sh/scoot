#!/usr/bin/env python3
"""Reads what a card shows, as another program than the one that shows it: the
framebuffers of all planes, put together here, and the checksum that vkms makes
of what it sent to the screen. Run by root, next to a compositor.
    vkms-see.py CARD_DEVICE CARD_NUMBER
A line "see FILE" on stdin writes the pixels of the screens to FILE0, FILE1 and
so on, and answers with JSON."""
import fcntl, json, mmap, os, struct, sys, zlib
import array

NAME, NUMBER = sys.argv[1], sys.argv[2]
card = os.open(NAME, os.O_RDWR | os.O_CLOEXEC)
try: fcntl.ioctl(card, 0x641f)  # Never to be the one in charge.
except OSError: pass


def ask(number, form, *words):
    b = bytearray(struct.pack(form, *words)); fcntl.ioctl(card, 3 << 30 | len(b) << 16 | 0x64 << 8 | number, b); return struct.unpack(form, b)


fcntl.ioctl(card, 0x4010640d, struct.pack('=QQ', 2, 1)); fcntl.ioctl(card, 0x4010640d, struct.pack('=QQ', 3, 1))
room = array.array('I', bytes(4096)); at = room.buffer_info()[0]
_, n, _ = ask(0xb5, '=QII', at, 1024, 0); PLANES = list(room[:n])


def places(plane):
    """Where it is shown, by the names of its properties."""
    ids, values = array.array('I', bytes(256)), array.array('Q', bytes(512)); a, b = ids.buffer_info()[0], values.buffer_info()[0]
    got = ask(0xb9, '=QQIIII', a, b, 64, plane, 0xeeeeeeee, 0); out = {}
    for i in range(got[2]):
        name = ask(0xaa, '=QQII32sII', 0, 0, ids[i], 0, b'', 0, 0)[4].split(b'\0')[0].decode(); v = values[i]
        out[name] = v - (1 << 64) if v >> 63 else v
    return out


def planes():
    got = []
    for p in PLANES:
        x = ask(0xb6, '=IIIIIIQ', p, 0, 0, 0, 0, 0, 0)
        if x[1] and x[2]: got.append(dict(places(p), id=p))
    return sorted(got, key=lambda p: (1, 0, 2)[p['type']])  # The first below, the pointer on top.


def pixels(frame):
    f = ask(0xce, '=IIIII4I4I4II4Q', frame, *[0] * 21)
    _, w, h, code, _, *rest = f; handle, pitch, offset, layout = rest[0], rest[4], rest[8], rest[13]
    assert layout == 0, 'only linear buffers are read here'
    fd = ask(0x2d, '=IIi', handle, 0x80000, -1)[2]
    fcntl.ioctl(card, 0x40086409, struct.pack('=II', handle, 0))
    m = mmap.mmap(fd, offset + pitch * h, prot=mmap.PROT_READ); data = m[:]; m.close(); os.close(fd)
    return w, h, struct.pack('=I', code).decode(), pitch, data[offset:]


def together(shown, W, H):
    out, fine = bytearray(W * H * 4), {}
    for p in shown:
        w, h, code, pitch, data = pixels(p['FB_ID']); alpha = code[0] == 'A' and p['type'] != 1
        x0, y0, sx, sy = p['CRTC_X'], p['CRTC_Y'], p['SRC_X'] >> 16, p['SRC_Y'] >> 16
        for y in range(max(0, y0), min(H, y0 + p['CRTC_H'])):
            a, b = max(0, x0), min(W, x0 + p['CRTC_W'])
            if a >= b: continue
            row = data[(y - y0 + sy) * pitch + (a - x0 + sx) * 4:][:(b - a) * 4]; to = (y * W + a) * 4
            if not alpha: out[to:to + len(row)] = row; continue
            if not any(row): continue
            for i in range(0, len(row), 4):
                k = 65535 - row[i + 3] * 257
                if k == 65535 and not any(row[i:i + 3]): continue
                # In 16 bits, as vkms does.
                fine[to + i] = v = [min(65535, (row[i + c] * 257 * 65535 + out[to + i + c] * 257 * k + 32767) // 65535) for c in range(3)]
                for c in range(3): out[to + i + c] = (v[c] + 128) // 257
    return bytes(out), fine


def checksum(data, fine, W, H):
    """As vkms makes it: each row in 16 bits a channel, alpha first."""
    crc = 0xffffffff
    for y in range(H):
        row = data[y * W * 4:][:W * 4]; o = bytearray(b'\xff' * (W * 8))
        for c, to in ((2, 2), (1, 4), (0, 6)): o[to::8] = row[c::4]; o[to + 1::8] = row[c::4]
        for x in range(W) if any(y * W * 4 <= k < (y + 1) * W * 4 for k in fine) else ():
            v = fine.get((y * W + x) * 4)
            if v: o[x * 8 + 2:x * 8 + 8] = struct.pack('=HHH', v[2], v[1], v[0])
        crc = zlib.crc32(o, crc)
    return crc ^ 0xffffffff


class Dark(Exception): pass


def told(nth):
    """What the kernel says of the nth controller; only vkms and a few others do."""
    base = f'/sys/kernel/debug/dri/{NUMBER}/crtc-{nth}/crc/'
    if not os.path.exists(base): return None
    with open(base + 'control', 'w') as f: f.write('auto')
    try:
        with open(base + 'data') as f: line = [f.readline() for _ in range(2)][-1]
    except OSError: raise Dark  # It has planes and shows none of them.
    return int(line.split()[-1], 16)


print('ready', flush=True)
for line in sys.stdin:
    out = line.split()[1]; screens = []
    # Without its first plane a screen is dark.
    for crtc in sorted({p['CRTC_ID'] for p in planes() if p['type'] == 1}):
        same = False; nth = len(screens)
        try:
            for _ in range(20):
                before = [p for p in planes() if p['CRTC_ID'] == crtc]; W, H = next((p['CRTC_W'], p['CRTC_H']) for p in before if p['type'] == 1)
                data, fine = together(before, W, H); crc = told(nth)
                if [p for p in planes() if p['CRTC_ID'] == crtc] == before: same = True; break
        except (Dark, StopIteration): continue
        open(f'{out}{nth}', 'wb').write(data)
        screens.append({'w': W, 'h': H, 'still': same, 'kernel agrees': crc is None or crc == checksum(data, fine, W, H), 'planes': [{k: p[k] for k in ('id', 'type', 'FB_ID', 'CRTC_X', 'CRTC_Y', 'CRTC_W', 'CRTC_H')} for p in before]})
    held = open(f'/sys/kernel/debug/dri/{NUMBER}/framebuffer').read().count('framebuffer[')
    print(json.dumps({'frames': held, 'screens': screens}), flush=True)
