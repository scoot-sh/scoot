#!/usr/bin/env python3
"""lookbomb.py SCOOTCTL LOOKS: look packs made by hand to cost their reader much. LOOKS is
the folder of the looks that come with scoot; scootbg lies beside scootctl."""
import io, os, shutil, sys, tarfile
import limits
from pictures import gif, png, webp
EXE, LOOKS = map(os.path.abspath, sys.argv[1:3])
OK = 'schema = 1\nname = "gift"\ntitle = "Gift"\npolarity = "light"\nlicense = "MIT"\nextends = "linen"\n'
WALL = OK + '[wallpaper]\nimage = "w.%s"\n'
def tar(members, raw=b''):
    b = io.BytesIO(); t = tarfile.open(fileobj=b, mode='w', format=tarfile.USTAR_FORMAT)
    for n, d, kind in members: i = tarfile.TarInfo(n); i.size = len(d); i.type = kind; t.addfile(i, io.BytesIO(d))
    t.close(); return raw + b.getvalue()
R = tarfile.REGTYPE
def head(name, size, kind=b'0'):
    h = bytearray(512); h[:len(name)] = name; h[100:108] = b'0000644\0'; h[124:136] = size; h[156:157] = kind; h[257:265] = b'ustar\x0000'; h[148:156] = b' ' * 8; h[148:156] = b'%06o\0 ' % sum(h); return bytes(h)
N = 65000
TOML = {
    'arrays in arrays': 'a = ' + '[' * (N // 2) + ']' * (N // 2), 'arrays not closed': 'a = ' + '[' * N, 'tables in tables': 'a = ' + '{b=' * (N // 4) + '1' + '}' * (N // 4),
    'a dotted key': '.'.join('a' * (N // 2)) + ' = 1', 'a dotted table': '[' + '.'.join('a' * (N // 2)) + ']\nx = 1',
    'one deep name after another': ''.join('[%s]\n' % '.'.join('a' * k) for k in range(1, 240)), 'many keys': ''.join('k%d=1\n' % i for i in range(7800)), 'many keys of one table': ''.join('a.%d=1\n' % i for i in range(7000)),
    'many tables': ''.join('[t%d]\n' % i for i in range(7800)), 'array of tables': '[[a]]\n' * 10000, 'the same key': 'a=1\n' * 16000, 'digits': 'a = ' + '9' * N, 'fraction': 'a = 0.' + '1' * N, 'exponent': 'a = 1e' + '9' * 1000,
    'escapes': 'a = "' + '\\U0001F600' * 6400 + '"', 'string not closed': 'a = "' + 'x' * N, 'long string': 'a = """' + '\\\n' * (N // 2) + '"""', 'commas': 'a = [' + '1,' * (N // 2) + ']', 'comments': '#\n' * (N // 2), 'nul': 'a = "\0"', 'dates': 'a = [' + '1979-05-27T07:32:00.999999999Z,' * 2000 + ']',
}
CASES = {'plain': {'look.toml': OK}}
for n, t in TOML.items(): CASES['toml: ' + n] = {'look.toml': (OK + t).encode()[:65536].decode(errors='ignore')}
CASES['list of credits'] = {'look.toml': OK + 'credits = [' + '"",' * 21000 + ']'}
for n, p in {'png 16384x16384 of a bit': lambda: png(16384, 16384), 'png 16384x16384 rgba 16': lambda: png(16384, 16384, 6, 16, 1), 'png 8192x8192 rgba': lambda: png(8192, 8192, 6, 8), 'png 60000x60000': lambda: png(60000, 60000, 0, 1, 1), 'png 1x1000000': lambda: png(1, 1000000), 'gif 65535x65535': lambda: gif(65535, 65535, 1), 'gif 4000x4000 of 100000': lambda: gif(4000, 4000, 100000), 'webp 16384x16384': lambda: webp(16384, 16384)}.items():
    ext = n[:4].strip(); CASES['wallpaper ' + n] = {'look.toml': WALL % ext, 'w.' + ext: p}
TARS = {
    'plain': lambda: tar([('look.toml', OK.encode(), R)]), 'members without end': lambda: tar([('a%d' % i, b'', R) for i in range(100000)]), 'one name 100000 times': lambda: tar([('look.toml', OK.encode(), R)] * 40000),
    'folders': lambda: tar([('fonts/', b'', tarfile.DIRTYPE)] * 100000 + [('look.toml', OK.encode(), R)]), 'dots': lambda: tar([('./' * 45 + 'look.toml', OK.encode(), R)]),
    'size of all': lambda: head(b'look.toml', b'77777777777\0') + b'x' * 1024, 'size below zero': lambda: head(b'look.toml', b'\xff' * 12) + b'x' * 1024, 'size beyond 64 bits': lambda: head(b'look.toml', b'\x80' + b'\xff' * 11) + b'x' * 1024, 'size near 64 bits': lambda: head(b'look.toml', b'\x80\0\0\0' + b'\xff' * 8) + b'x' * 1024, 'size near 63 bits': lambda: head(b'look.toml', b'\x80\0\0\0\x7f' + b'\xff' * 7) + b'x' * 1024,
    'long name 90 MB': lambda: head(b'././@LongLink', b'%011o\0' % (90 << 20), b'L') + b'a/' * (45 << 20) + tar([('x', b'', R)]), 'pax 1 MB': lambda: head(b'pax', b'%011o\0' % 1048576, b'x') + (b'1048576 path=' + b'./' * 524281 + b'\n')[:1048576].ljust(1048576, b'x') + tar([('x', b'', R)]),
    'zeros of 100 MB': lambda: tar([('look.toml', OK.encode(), R)]) + b'\0' * (99 << 20), 'image of 32 MB, three': lambda: tar([('look.toml', OK.encode(), R)] + [('%d.png' % i, b'\0' * (32 << 20), R) for i in range(3)]),
}
HERE = limits.folder('look')
def go(files, words, seconds=1, codes=(0, 1, 2)):
    """In a home of its own, where `files` lie."""
    home = HERE + '/home'; shutil.rmtree(home, True); os.makedirs(home + '/run', 0o700); os.makedirs(home + '/gift')
    for n, v in files.items():
        v = v() if callable(v) else v
        with open(f'{home}/gift/{n}', 'wb') as f: f.write(v if isinstance(v, bytes) else v.encode())
    env = {'HOME': home, 'PATH': os.path.dirname(EXE) + ':' + os.environ['PATH'], 'SCOOT_LOOKS_DIR': LOOKS, 'TMPDIR': home, 'XDG_RUNTIME_DIR': home + '/run', 'LANG': 'C.UTF-8'}
    r = limits.Ran([EXE, *(w.replace('IN', home + '/gift') for w in words)], env=env, cwd=home)
    faults = r.faults(seconds, 500, codes)
    if codes == (0,) and 'gift' not in r.said: faults.append('it does not say which look')
    return faults, r
for name, files in CASES.items():
    # What is right must be taken, or the refusals show nothing.
    codes = (0,) if name == 'plain' else (0, 1, 2)
    limits.case(name + ' (validate)', lambda: go(files, ['look', 'validate', 'IN'], 1, codes))
    if name == 'plain' or 'wallpaper' in name: limits.case(name + ' (install)', lambda: go(files, ['look', 'install', 'IN'], 1, codes))
    if 'wallpaper' in name: limits.case(name + ' (from image)', lambda: go(files, ['look', 'new', 'made', '--from-image', 'IN/w.' + name.split()[1]]))
for name, make in TARS.items(): limits.case('tar: ' + name, lambda: go({'in.tar': make}, ['look', 'install', 'IN/in.tar'], 1, (0,) if name == 'plain' else (0, 1, 2)))
limits.finish()
