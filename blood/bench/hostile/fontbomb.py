#!/usr/bin/env python3
"""fontbomb.py PROBE: fonts made by hand against the reader that the bar, the launcher, the
notifier, the lock screen and the greeter have in common. A look pack can bring one."""
import os, struct, sys
import limits
def simple(points=3):
    xs = [0, 1000, 0] ; ys = [0, 0, 1000]
    n = points
    return struct.pack('>hhhhh', 1, 0, 0, 1000, 1000) + struct.pack('>HH', n - 1, 0) + b'\x01' * n + b''.join(struct.pack('>h', 900 if i % 2 else -900) for i in range(n)) + b''.join(struct.pack('>h', 700 if i % 3 else -1400) for i in range(n))
def compound(parts): # glyph ids
    return struct.pack('>hhhhh', -1, 0, 0, 1000, 1000) + b''.join(struct.pack('>HHbb', 2 | (32 if i < len(parts) - 1 else 0), g, i % 100, 0) for i, g in enumerate(parts))
def font(glyphs, start, extra={}, axes=0):
    glyf = b''; loca = [0]
    for g in glyphs: glyf += g + b'\0' * (-len(g) % 4); loca.append(len(glyf))
    n = len(glyphs)
    head = bytearray(54); struct.pack_into('>H', head, 18, 1000); struct.pack_into('>H', head, 50, 1)
    hhea = bytearray(36); struct.pack_into('>hh', hhea, 4, 800, -200); struct.pack_into('>H', hhea, 34, 1)
    t = {b'head': bytes(head), b'hhea': bytes(hhea), b'maxp': struct.pack('>IH', 0x10000, n), b'hmtx': struct.pack('>HH', 600, 0) + b'\0\0' * n,
         b'loca': b''.join(struct.pack('>I', x) for x in loca), b'glyf': glyf,
         b'cmap': struct.pack('>HHHHI', 0, 1, 3, 10, 12) + struct.pack('>HHIIIIII', 12, 0, 28, 0, 1, 97, 97, start)}
    t.update(extra); out = struct.pack('>IHHHH', 0x10000, len(t), 0, 0, 0); at = 12 + 16 * len(t); body = b''
    for k in sorted(t): out += k + struct.pack('>III', 0, at + len(body), len(t[k])); body += t[k] + b'\0' * (-len(t[k]) % 4)
    return out + body
def gvar(tuples, points):
    # one glyph 1 (after .notdef) with many tuples, each with a peak of its own, all points
    fvar = struct.pack('>HHHHHHHH', 1, 0, 16, 2, 1, 20, 0, 8) + b'wght' + struct.pack('>iii', 100 << 16, 300 << 16, 900 << 16) + struct.pack('>HH', 0, 256)
    heads = b''.join(struct.pack('>HHh', 1, 0x8000, 16384) for _ in range(tuples))
    data = struct.pack('>HH', tuples, 4 + len(heads)) + heads
    data += b'\0' * 4
    g = struct.pack('>HHHHIHHI', 1, 0, 1, 0, 32, 2, 1, 32) + struct.pack('>III', 0, 0, len(data)) + data
    return {b'fvar': fvar, b'gvar': g}
CASES = {
    'plain': lambda: font([b'', simple()], 1),
    'chain 20000': lambda: font([b''] + [compound([i + 2]) for i in range(20000)] + [simple()], 1),
    'chain 65000': lambda: font([b''] + [compound([i + 2]) for i in range(65000)] + [simple()], 1),
    'laughs 10^3': lambda: font([b'', compound([2] * 10), compound([3] * 10), compound([4] * 10), simple()], 1),
    'laughs 10^7': lambda: font([b''] + [compound([i + 2] * 10) for i in range(7)] + [simple()], 1),
    'laughs 100^7': lambda: font([b''] + [compound([i + 2] * 100) for i in range(7)] + [simple()], 1),
    'laughs of nothing': lambda: font([b''] + [compound([i + 2] * 100) for i in range(6)] + [compound([0])], 1),
    'gvar 4095 of 65000 dots': lambda: font([b'', simple(65000)], 1, gvar(4095, 65000)),
}

HERE = limits.folder('font')
def read(name, way):
    data = CASES[name](); f = HERE + '/font.ttf'
    with open(f, 'wb') as out: out.write(data)
    r = limits.Ran([sys.argv[1], way, f]); faults = r.faults(1, 300, (0,))
    if name == 'plain' and (', ink ' not in r.said or ', ink 0,' in r.said): faults.append('no letter was drawn')
    if not faults and not r.said.startswith(('wide ', 'refused: ')): faults.append('it says nothing of the font')
    return faults, f'{len(data)} bytes, {r}'
for name in CASES:
    for way in ('lean', 'whole'): limits.case(f'{name} ({way})', lambda: read(name, way))
limits.finish()
