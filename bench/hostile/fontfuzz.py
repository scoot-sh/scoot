#!/usr/bin/env python3
"""fontfuzz.py PROBE: real fonts with random damage, for SECONDS_EACH (60) from SEED. FONTS:
folders of them, with ":" between; else SCOOT_TEST_FONTS. What fails is kept in KEEP."""
import os, random, shutil, struct, sys, time
import limits

R = random.Random(limits.SEED); KEEP = os.environ.get('KEEP') or '/tmp/hostile-kept'; os.makedirs(KEEP, exist_ok=True)
roots = [d for d in (os.environ.get('FONTS') or os.environ.get('SCOOT_TEST_FONTS', '')).split(':') if d]
fonts = sorted(d + '/' + f for r in roots for d, _, fs in os.walk(r, followlinks=True) for f in fs if f.endswith(('.ttf', '.otf')))
if not fonts: sys.exit('no fonts: set FONTS or SCOOT_TEST_FONTS')
# Where a wrong number costs most: outlines, their places, variations and the letters' list.
WANT = (b'glyf', b'loca', b'gvar', b'CFF ', b'CFF2', b'cmap', b'maxp', b'fvar', b'avar', b'head', b'hmtx', b'HVAR')


def damage(data):
    b = bytearray(data); n = struct.unpack_from('>H', b, 4)[0]
    tables = [(bytes(b[p:p + 4]), *struct.unpack_from('>II', b, p + 8)) for p in range(12, 12 + 16 * min(n, 60), 16)]
    good = [t for t in tables if t[0] in WANT and t[2]]
    for _ in range(R.choice([1, 2, 5, 20, 200])):
        _, at, size = R.choice(good) if good and R.random() < .95 else (b'', 0, 12 + 16 * n)
        size = min(size, len(data) - at)
        if size < 70: continue
        # The start of a table says how much is in it.
        i = at + (R.randrange(60) if R.random() < .3 else R.randrange(size - 66)); k = R.randrange(4)
        if k == 0: b[i] = R.randrange(256)
        elif k == 1: b[i:i + 2] = struct.pack('>H', R.choice([0, 1, 0x7fff, 0x8000, 0xffff]))
        elif k == 2: j = at + R.randrange(size - 66); m = R.randrange(1, 64); b[i:i + m] = b[j:j + m]
        else: b[i] ^= 1 << R.randrange(8)
    return bytes(b)


f = limits.folder('fonts') + '/font'; faults = []; total = drawn = 0; slowest = 0
end = time.time() + float(os.environ.get('SECONDS_EACH') or 60)
small = [p for p in fonts if os.path.getsize(p) < 2 << 20] or fonts
while time.time() < end and len(faults) < 20:
    with open(R.choice(small), 'rb') as o: data = o.read()
    with open(f, 'wb') as o: o.write(damage(data))
    way = R.choice(['lean', 'whole'])
    for _ in range(2):
        r = limits.Ran([sys.argv[1], way, f]); bad = r.faults(1, 300, (0,))
        if not bad or not all(isinstance(x, limits.Slow) for x in bad): break
    total += 1; drawn += 'mark' in r.said; slowest = max(slowest, r.took)
    if bad: to = f'{KEEP}/font-{limits.SEED}-{len(faults)}'; shutil.copy(f, to); faults.append(f'{way}: {"; ".join(bad)}, {to}')
if total and not drawn: faults.append('not one was drawn')
limits.case(f'seed {limits.SEED}', lambda: (faults, f'{total} damaged from {len(small)} fonts, {drawn} drawn, the slowest {slowest * 1000:.0f} ms'))
limits.finish()
