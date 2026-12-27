#!/usr/bin/env python3
"""entrybomb.py PROBE: key files of many short names, such as .desktop files and the
index of an icon theme. The launcher reads up to 4096 of the first."""
import itertools, string, sys
import limits

HERE = limits.folder('entry')
def keys(size):
    letters = string.ascii_letters + string.digits + '-'; out = ['[Desktop Entry]\n']; n = len(out[0])
    for k in itertools.chain.from_iterable(map(''.join, itertools.product(letters, repeat=r)) for r in (1, 2, 3)):
        if n + len(k) + 2 > size: return ''.join(out)
        out.append(k + '=\n'); n += len(k) + 2
def read(size, seconds, fine):
    with open(HERE + '/f', 'w') as f: f.write(keys(size))
    r = limits.Ran([sys.argv[1], 'entry', HERE + '/f']); return r.faults(seconds, 100, (0,)) + ([] if r.said.startswith(fine) else ['it did not read it']), r
limits.case('a .desktop file of 64 KB', lambda: read(65536, .02, 'notes '))
# One of so many names may be refused.
limits.case('an icon index of 256 KB', lambda: read(262144, .1, ('notes ', 'no entry')))
limits.finish()
