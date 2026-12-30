#!/usr/bin/env python3
"""picbomb.py PROBE: pictures that claim much, for the readers of the lock screen, the
greeter and the launcher (soft) and of the notifier (back)."""
import sys, zlib
import limits
from pictures import chunk, inter, jpeg, png

M = 8192, 5120
small = png(64, 64, 6, 8); head, rest = small[:33], small[33:]
def texts(): z = zlib.compress(b'x' * (200 << 20), 9); return head + chunk(b'zTXt', b'k\0\0' + z) * 100 + chunk(b'iCCP', b'k\0\0' + z) + rest
CASES = {
    'png, plain': lambda: small,
    'png, a bit a pixel': lambda: png(*M), 'png, 8 bits': lambda: png(*M, 6, 8), 'png, 16 bits': lambda: png(*M, 6, 16), 'png with one row of all': lambda: png(*M, 6, 16, 1),
    'png, interlaced': lambda: inter(*M), 'png with more data than rows': lambda: png(64, 64, 6, 8, 4000000), 'png of 3000000 empty parts': lambda: head + chunk(b'IDAT', b'') * 3000000 + rest, 'png with 20 GB of text': texts,
    'jpeg, progressive': lambda: jpeg(*M, 1), 'jpeg of 600 scans': lambda: jpeg(*M, 600), 'jpeg, 8 wide, of 60000 scans': lambda: jpeg(8, 8192, 60000),
}
HERE = limits.folder('picture')
def read(name, way):
    data = CASES[name](); f = HERE + '/picture'
    with open(f, 'wb') as out: out.write(data)
    r = limits.Ran([sys.argv[1], way, f], 40)
    # What is right must be read, or the refusals show nothing.
    faults = r.faults(5, 500, (0,))
    if not r.said.startswith(('backdrop ', 'softened ') if name == 'png, plain' else ('backdrop ', 'softened ', 'refused: ', 'no file, ')): faults.append('it says nothing of the picture')
    return faults, f'{len(data) >> 10} KB, {r}'
for name in CASES:
    for way in ('back', 'soft')[name.startswith('jpeg'):]: limits.case(f'{name} ({way})', lambda: read(name, way))
limits.finish()
