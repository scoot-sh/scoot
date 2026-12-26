#!/usr/bin/env python3
"""look install, target add and preview --capture of the Rust scoot and of
Blood's, side by side: each gets a home of its own that starts the same, and
the same helpers played by scripts, so nothing is ever fetched from anywhere.
What they print, how they exit and every file they leave must be the same.
  look-take.py RUST_SCOOT BLOOD_SCOOTCTL LOOKS_DIR [TEXT]
PART=K/N plays every Nth of them. ONCE=1 leaves out Rust against itself; SHOW=1 prints what was said;
DAMAGE=N gives each N damaged tar files as well."""
import difflib, gzip, hashlib, io, os, random, re, shutil, stat, struct, subprocess, sys, tarfile, tempfile, zlib
import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from verdict import judge, there
RUST, BLOOD, LOOKS = map(os.path.abspath, sys.argv[1:4])
there(RUST, BLOOD)
ONLY = sys.argv[4] if len(sys.argv) > 4 else ''
ONCE, SHOW, DAMAGE = os.environ.get('ONCE'), os.environ.get('SHOW'), int(os.environ.get('DAMAGE', '0'))
TOP = tempfile.mkdtemp(prefix='blood-look-take.', dir='/tmp')
def chunk(kind, data): return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
PNG = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 2, 2, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b'\0' + b'\x80' * 6 + b'\0' + b'\x40' * 6)) + chunk(b'IEND', b'')
PIN = hashlib.sha256(PNG).hexdigest()
ACUTE, TURN, THIN, LINE, HAN = map(chr, (0xe9, 0x202e, 0x200b, 0x2500, 0x4e2d))
OK = 'schema = 1\nname = "gift"\ntitle = "Gift"\npolarity = "light"\nlicense = "MIT"\nextends = "linen"\n'

def put(path, data, mode=None):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'wb') as f: f.write(data if isinstance(data, bytes) else data.encode())
    if mode: os.chmod(path, mode)

CURL = r'''#!/bin/sh
echo "curl $*" | sed "s|$HOME|HOME|g; s|part-[0-9a-f-]*|part|" >> "$HOME/log"
while [ "$1" != --output ]; do shift; done
case "$CURL" in
  big) exit 63;; no) echo "curl: (22) The requested URL returned error: 404" >&2; exit 22;;
  other) echo other > "$2";; text) printf text > "$2";; *) cp "$HOME/pic.png" "$2";;
esac
'''
# git as it is, but the address is a folder of ours: git itself would refuse it.
GIT = r'''#!/usr/bin/env bash
env | grep '^GIT_\|^SSH_\|^LD_\|^SECRET' | sort >> "$HOME/log"
echo "git $*" | sed "s|/tmp/[^ ]*/repo|REPO|g; s|cat-file blob .*|cat-file blob|" >> "$HOME/log"
case "$HOME" in *old-git*) echo "git version 2.31.9"; exit;; *odd-git*) echo "what"; exit;; esac
args=(); for a in "$@"; do case "$a" in https://git.test/*) a="file://$HOME/repos/${a#https://git.test/}";; protocol.allow=never) a=protocol.allow=always;; esac; args+=("$a"); done
export GIT_ALLOW_PROTOCOL=file
exec REALGIT "${args[@]}"
'''
REALGIT = shutil.which('git')

def world(name, side):
    home = f'{TOP}/{name}.{side}'
    os.makedirs(home)
    put(f'{home}/bin/curl', CURL, 0o755)
    put(f'{home}/bin/git', GIT.replace('REALGIT', REALGIT), 0o755)
    put(f'{home}/pic.png', PNG)
    os.makedirs(f'{home}/tmp'); os.makedirs(f'{home}/run', mode=0o700)
    return home

def run(home, exe, words, env):
    e = {'HOME': home, 'PATH': f'{home}/bin:{os.path.dirname(RUST)}:/run/current-system/sw/bin', 'SCOOT_LOOKS_DIR': LOOKS, 'TMPDIR': f'{home}/tmp', 'XDG_RUNTIME_DIR': f'{home}/run', 'LANG': 'C.UTF-8', 'SECRET': 'x', **env}
    r = subprocess.run([exe, 'look', *words], env=e, cwd=home, stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
    return r.returncode, r.stdout, r.stderr

def plain(home, b):
    t = b.decode('utf-8', 'replace').replace(home, 'HOME')
    t = re.sub(r'(add|install-[a-z]+)-\d+', r'\1-PID', t)
    # Blood has no numbers beside what the system says, and other words for what is no TOML.
    t = re.sub(r' \(os error \d+\)', '', t)
    t = re.sub(r'((look|target).toml: )?(TOML parse error|line \d|(?<=.toml: )(unknown|missing) field)[\s\S]*', 'NO TOML', t)
    return re.sub(r'(clone|git|preview)[.-][0-9a-f]+(-[0-9a-f]+)*', 'TMP', t)

def tree(home):
    out = {}
    for d, ds, fs in os.walk(home):
        if d == home: ds[:] = [x for x in ds if x not in ('bin', 'in', 'repos')]
        for n in ds + fs:
            p = os.path.join(d, n); s = os.lstat(p); rel = os.path.relpath(p, home)
            if stat.S_ISLNK(s.st_mode): out[rel] = 'link ' + os.readlink(p).replace(home, 'HOME')
            elif stat.S_ISDIR(s.st_mode): out[rel] = 'folder'
            elif stat.S_ISREG(s.st_mode): out[rel] = open(p, 'rb').read().replace(home.encode(), b'HOME')
            else: out[rel] = 'other'
    return out

def folder(files):
    def make(home):
        for n, v in files.items():
            p = f'{home}/in/{n}'
            if callable(v): os.makedirs(os.path.dirname(p), exist_ok=True); v(p, home)
            else: put(p, v)
    return make

def member(name, data=b'', kind=tarfile.REGTYPE, link='', size=None):
    t = tarfile.TarInfo(name); t.type = kind; t.linkname = link; t.size = len(data) if size is None else size
    return t, data

def tar(*members, fmt=tarfile.USTAR_FORMAT, end=True):
    b = io.BytesIO()
    for t, data in members:
        b.write(t.tobuf(fmt, 'utf-8', 'surrogateescape')); b.write(data); b.write(b'\0' * (-len(data) % 512))
    if end: b.write(b'\0' * 1024)
    return b.getvalue()

def tarred(data): return lambda home: put(f'{home}/in/gift.tar', data)

def repo(files, extra=None):
    def make(home):
        d = f'{home}/repos/r'; os.makedirs(d)
        env = {'HOME': home, 'PATH': os.environ['PATH'], 'GIT_AUTHOR_NAME': 'a', 'GIT_AUTHOR_EMAIL': 'a@test', 'GIT_COMMITTER_NAME': 'a', 'GIT_COMMITTER_EMAIL': 'a@test', 'GIT_AUTHOR_DATE': '1700000000 +0000', 'GIT_COMMITTER_DATE': '1700000000 +0000', 'GIT_CONFIG_GLOBAL': '/dev/null'}
        g = lambda *a: subprocess.run([REALGIT, '-C', d, *a], env=env, check=True, capture_output=True)
        g('init', '-q', '-b', 'main')
        for n, v in files.items():
            if callable(v): os.makedirs(os.path.dirname(f'{d}/{n}'), exist_ok=True); v(f'{d}/{n}', home)
            else: put(f'{d}/{n}', v)
        g('add', '-A')
        if extra: g(*extra)
        if files: g('commit', '-q', '-m', 'x')
    return make

link = lambda to: lambda p, home: os.symlink(to, p)
hard = lambda p, home: (put(home + '/other', PNG), os.link(home + '/other', p))
fifo = lambda p, home: os.mkfifo(p)
IN = ['install', 'in/gift']
cases = {}
def case(name, make, words=IN, **env): cases[name] = (make, words, env)
def fold(name, files, words=IN, **env): case(name, folder({f'gift/{k}': v for k, v in files.items()}), words, **env)
def tarc(name, data, words=('install', 'in/gift.tar'), **env): case('tar-' + name, tarred(data), list(words), **env)
L = {'look.toml': OK}
APPS = {**L, 'apps/btop.theme': 'theme[main_bg]="#000000"\n', 'apps/tmux.conf': 'set -g status on\n', 'fonts/a.ttf': 'font', 'LICENSE': 'mit', 'README.md': 'hello', 'COPYING.txt': 'c'}
fold('good', L); fold('good-json', L, IN + ['--json']); fold('apps', APPS); fold('apps-json', APPS, IN + ['--json'])
fold('trusted', APPS, IN + ['--trust']); fold('trusted-json', APPS, IN + ['--trust', '--json'])
fold('empty', {'README.md': 'x'}); fold('broken', {'look.toml': 'schema = = 1'}); fold('wrong-key', {'look.toml': OK + 'what = 1\n'})
fold('bad-values', {'look.toml': OK + '[palette]\naccent = "red"\n[shape]\nradius = -4\n'})
fold('unreadable-ink', {'look.toml': OK + '[palette]\nforeground = "#f5f1f4"\n'})
fold('no-name', {'look.toml': 'schema = 1\ntitle = "x"\n'}); fold('path-name', {'look.toml': OK.replace('gift', '../gift')})
fold('shipped-name', {'look.toml': OK.replace('gift', 'linen')}); fold('no-base', {'look.toml': OK.replace('linen', 'nobody')})
fold('link-file', {**L, 'preview.png': link('/etc/passwd')}); fold('hard-file', {**L, 'preview.png': hard}); fold('pipe', {**L, 'preview.png': fifo})
fold('link-folder', {**L, 'fonts': link('/etc')}); fold('stray', {**L, 'run.sh': 'x'}); fold('stray-folder', {**L, 'src/a.png': PNG}); fold('deep', {**L, 'fonts/x/a.ttf': 'f'})
fold('font-name', {**L, 'fonts/a.sh': 'f'}); fold('hidden', {**L, '.a.png': PNG}); fold('slash', {**L, 'a\\b.png': PNG}); fold('odd-name', {**L, 'a\nb.png': PNG})
fold('case-name', {**L, 'A.PNG': PNG}); fold('wide-name', {**L, ACUTE + '.png': PNG})
fold('many', {**L, **{f'p{i:02}.png': PNG for i in range(64)}}); fold('just-enough', {**L, **{f'p{i:02}.png': PNG for i in range(63)}})
fold('large-look', {'look.toml': OK + '#' * (1 << 21)}); fold('large-text', {**L, 'LICENSE': 'x' * (1 << 21)}); fold('large-font', {**L, 'fonts/a.ttf': b'x' * (33 << 20)})
fold('large-all', {**L, **{f'p{i}.png': b'x' * (30 << 20) for i in range(4)}})
fold('no-preview', {'look.toml': OK + 'preview = "preview.png"\n'}); fold('preview', {'look.toml': OK + 'preview = "preview.png"\n', 'preview.png': PNG})
W = OK + '[wallpaper]\nimage = "%s"\n'
fold('no-wallpaper', {'look.toml': W % 'wall.png'}); fold('wallpaper', {'look.toml': W % 'wall.png', 'wall.png': PNG}); fold('not-picture', {'look.toml': W % 'wall.png', 'wall.png': 'text'})
fold('font-files', {'look.toml': OK + '[fonts]\nui = "Mine"\n[fonts.files]\nui = "fonts/mine.ttf"\n'})
web = lambda url, pin=PIN: {'look.toml': W % url + (f'sha256 = "{pin}"\n' if pin else '')}
# 16843009 is an address in one number: it resolves without asking anybody.
U = 'https://16843009/a.png'
for n, u, p, e in [('ok', U, PIN, ''), ('capital-pin', U, PIN.upper(), ''), ('big', U, PIN, 'big'), ('gone', U, PIN, 'no'), ('other', U, PIN, 'other'), ('text', U, hashlib.sha256(b'text').hexdigest(), 'text'), ('no-pin', U, '', ''), ('short-pin', U, 'abc', ''),
        ('home', 'https://2130706433/a.png', PIN, ''), ('localhost', 'https://localhost/a.png', PIN, ''), ('dotted', 'https://1.1.1.1/a.png', PIN, ''), ('six', 'https://[::1]/a.png', PIN, ''), ('port', 'https://16843009:8/a.png', PIN, ''), ('user', 'https://a@16843009/a.png', PIN, ''), ('plain', 'http://16843009/a.png', PIN, ''), ('none', 'https:///a.png', PIN, ''), ('office', 'https://168430081/a.png', PIN, '')]:
    fold('web-' + n, web(u, p), IN + ['--json'] if n == 'ok' else IN, CURL=e)
def twice(home): folder({f'gift/{k}': v for k, v in L.items()})(home); os.makedirs(f'{home}/.local/share/scoot/installed-looks/gift')
case('there', twice)
def full(home): folder({f'gift/{k}': v for k, v in L.items()})(home); put(f'{home}/.local/share/scoot/installed-looks/gift/look.toml', OK)
case('again', full)
def mine(home): folder({f'gift/{k}': v for k, v in L.items()})(home); put(f'{home}/.local/share/scoot/user-looks/gift/look.toml', OK)
case('mine', mine)
case('link-source', folder({'real/look.toml': OK, 'gift': link('real')})); case('nothing', folder({})); case('a-text', folder({'gift': 'hello' * 100})); case('a-pipe', folder({'gift': fifo}))
# Tar files, by hand: the kinds no honest tool writes.
T = member('look.toml', OK.encode())
D = lambda n: member(n, kind=tarfile.DIRTYPE)
tarc('good', tar(T)); tarc('top', tar(D('gift/'), member('gift/look.toml', OK.encode()), D('gift/fonts/'), member('gift/fonts/a.ttf', b'f')))
tarc('dot', tar(D('./'), member('./look.toml', OK.encode()), D('./fonts'), member('./fonts/a.ttf', b'f'))); tarc('dot-top', tar(D('./gift'), member('./gift/look.toml', OK.encode())))
tarc('climb', tar(T, member('../evil.png', PNG))); tarc('climb-top', tar(member('../look.toml', OK.encode()), member('../evil.png', PNG))); tarc('climb-in', tar(T, member('fonts/../../a.ttf', b'f'))); tarc('root', tar(T, member('/tmp/evil.png', PNG))); tarc('root-all', tar(member('/look.toml', OK.encode())))
tarc('slash', tar(T, member('fonts\\a.ttf', b'f'))); tarc('slash-climb', tar(T, member('..\\evil.png', PNG))); tarc('double', tar(T, member('fonts//a.ttf', b'f'))); tarc('top-double', tar(member('g//look.toml', OK.encode())))
tarc('link', tar(T, member('preview.png', kind=tarfile.SYMTYPE, link='/etc/passwd'))); tarc('hard', tar(T, member('preview.png', kind=tarfile.LNKTYPE, link='look.toml'))); tarc('link-folder', tar(T, member('fonts', kind=tarfile.SYMTYPE, link='/tmp'), member('fonts/a.ttf', b'f')))
for k, n in [(tarfile.FIFOTYPE, 'pipe'), (tarfile.CHRTYPE, 'device'), (tarfile.BLKTYPE, 'disk')]: tarc(n, tar(T, member('preview.png', kind=k)))
tarc('contiguous', tar(T, member('preview.png', PNG, kind=tarfile.CONTTYPE))); tarc('sparse', tar(T, member('preview.png', PNG, kind=tarfile.GNUTYPE_SPARSE))); tarc('odd-kind', tar(T, member('preview.png', PNG, kind=b'Z')))
tarc('twice', tar(T, T)); tarc('twice-dot', tar(T, member('./look.toml', OK.encode()))); tarc('other-folder', tar(T, D('src/'))); tarc('folder-climb', tar(T, D('../x/'))); tarc('stray', tar(T, member('run.sh', b'x'))); tarc('two-tops', tar(member('a/look.toml', OK.encode()), member('b/x.png', PNG)))
tarc('many', tar(T, *[member(f'p{i:02}.png', PNG) for i in range(64)])); tarc('many-folders', tar(T, *[D('fonts/') for _ in range(200)]))
tarc('long', tar(T, member('p' * 150 + '.png', PNG), fmt=tarfile.GNU_FORMAT)); tarc('long-pax', tar(T, member('p' * 150 + '.png', PNG), fmt=tarfile.PAX_FORMAT)); tarc('gnu', tar(T, fmt=tarfile.GNU_FORMAT)); tarc('wide', tar(T, member(ACUTE + '.png', PNG), fmt=tarfile.PAX_FORMAT))
tarc('empty', tar()); tarc('no-end', tar(T, end=False)); tarc('cut', tar(T)[:700]); tarc('cut-head', tar(T, T)[:1300]); tarc('small', b'x' * 100); tarc('text', b'x' * 5000)
tarc('claims', tar(T, member('fonts/a.ttf', b'x' * 512, size=40 << 20))); tarc('claims-all', tar(T, member('fonts/a.ttf', b'', size=(1 << 33) - 1))); tarc('large-text', tar(T, member('LICENSE', b'x' * (2 << 20)))); tarc('large-all', tar(T, *[member(f'p{i}.png', b'x' * (30 << 20)) for i in range(4)]))
tarc('gzip', gzip.compress(tar(T))); tarc('sum', tar(T)[:148] + b'0000000\0' + tar(T)[156:]); tarc('apps', tar(T, member('apps/tmux.conf', b'set -g status on\n')), ['install', 'in/gift.tar', '--trust']); tarc('null-name', tar(T, member('a\0b.png', PNG)))
G = ['install', 'https://git.test/r']
def gitc(name, files, extra=None, words=G, **env): case('git-' + name, repo(files, extra), words, **env)
gitc('good', APPS); gitc('trust', APPS, words=G + ['--trust', '--json']); gitc('link', {**L, 'preview.png': link('/etc/passwd')}); gitc('stray', {**L, 'Makefile': 'x'}); gitc('deep', {**L, 'src/a.png': PNG}); gitc('none', {}); gitc('run', {**L, 'preview.png': lambda p, h: put(p, PNG, 0o755)})
gitc('module', L, ['update-index', '--add', '--cacheinfo', '160000,' + '1' * 40 + ',sub']); gitc('odd-name', {**L, 'a\nb.png': PNG}); gitc('wide', {**L, f'a{TURN}b.png': PNG}); gitc('many', {**L, **{f'p{i:02}.png': PNG for i in range(70)}}); gitc('large', {**L, 'LICENSE': 'x' * (2 << 20)})
gitc('gone', L, words=['install', 'https://git.test/other']); case('git-old-git', repo(L), G); case('git-odd-git', repo(L), G)
for i, u in enumerate(['-x', 'a:b', 'ext::sh', 'git@github.test:x/y', 'http://h/x', 'file:///x', 'git://h/x', 'https://h', 'https://h/', 'https://h//', 'https://u@h/x', 'https://u:p@h/x', 'ssh://u:p@h/x', 'ssh://-u@h/x', 'ssh://@h/x', 'ssh://u!v@h/x', 'https://-h/x', 'https://.h/x', 'https:///x', 'https://[::1]/x', 'https://h:0/x', 'https://h:65536/x', 'https://h:/x', 'https://h:9a/x', 'https://h:000001/x', 'https://h/x?y', 'https://h/x#y', 'https://h/x y', 'https://h/x\\y', f'https://h/{ACUTE}', 'https://h/x\ty', 'https://h/x\ny', 'https://h/x\x01y', 'https://h/x\x7fy', 'https://h_h/x', 'https://' + 'h' * 254 + '/x', 'https://h/' + 'x' * 2048, f'e{TURN}vil://x', 'x' * 60 + ':y', 'a\n:b', './a:b', 'a/b:c', f'{THIN}://x', '']):
    case(f'url-{i:02}', folder({}), ['install', u])
P = 'name = "%s"\noutput = "%s"\ntemplate = "t"\n'
R = '[reload]\nargv = %s\n'
def pack(name, files, words=('target', 'add', 'in/pack', '--trust'), **env): case('add-' + name, folder({f'pack/{k}': v for k, v in files.items()}), list(words), **env)
one = {'target.toml': P % ('pack', 'pack.conf'), 't': 'bg = {{ palette.background | nohash }}\n'}
two = {'a/target.toml': P % ('a', 'a.conf') + R % '["pkill", "-USR1", "a b", "q\\"\\\\"]' + 'timeout_secs = 5\n', 'a/t': f'{{{{ palette.accent | rgba(0.5) }}}}\ttab{THIN}hid{TURN}den\x1b[31m {ACUTE} {LINE} {HAN}\n\nend', 'b/target.toml': P % ('b', 'dir/b.conf'), 'b/t': '', 'README.md': 'x', 'LICENSE-MIT': 'x'}
for n, f in [('one', one), ('two', two)]:
    pack(n, f); pack(n + '-json', f, ['target', 'add', 'in/pack', '--trust', '--json']); pack(n + '-asks', f, ['target', 'add', 'in/pack']); pack(n + '-asks-json', f, ['target', 'add', 'in/pack', '--json'])
pack('no-looks', one, SCOOT_LOOKS_DIR='/nowhere'); pack('no-looks-odd', {**one, 't': '{{ what.is }}'}, SCOOT_LOOKS_DIR='/nowhere')
pack('token', {**one, 't': '{{ what.is }}'}); pack('filter', {**one, 't': '{{ fonts.ui | rgb }}'}); pack('open', {**one, 't': '{{ palette.accent'}); pack('nul', {**one, 't': 'a\0b'}); pack('bytes', {**one, 't': b'\xff'}); pack('large', {**one, 't': 'x' * (2 << 20)}); pack('at-cap', {**one, 't': 'x' * (1 << 20)}); pack('over-cap', {**one, 't': 'x' * ((1 << 20) + 1)})
pack('name', {**one, 'target.toml': P % ('other', 'x')}); pack('climb', {**one, 'target.toml': P % ('pack', '../x')}); pack('root', {**one, 'target.toml': P % ('pack', '/x')}); pack('template-path', {**one, 'target.toml': (P % ('pack', 'x')).replace('"t"', '"a/t"')}); pack('stray', {**one, 'x': ''}); pack('no-template', {'target.toml': P % ('pack', 'x')}); pack('bad-toml', {**one, 'target.toml': 'x = ['}); pack('unknown', {**one, 'target.toml': P % ('pack', 'x') + 'y = 1\n'}); pack('reload-path', {**one, 'target.toml': P % ('pack', 'x') + R % '["./x"]'}); pack('reload-none', {**one, 'target.toml': P % ('pack', 'x') + R % '[]'})
pack('look', {**one, 'look.toml': OK}); pack('none', {'README': 'x'}); pack('stray-top', {**two, 'x.txt': ''}); pack('link-top', {**two, 'c': link('a')}); pack('link-template', {'target.toml': P % ('pack', 'x'), 't': link('/etc/passwd')}); pack('link-manifest', {'target.toml': link('/etc/passwd')}); pack('no-manifest', {'a/t': ''})
pack('same', {**two, 'c/target.toml': P % ('c', 'A.conf'), 'c/t': ''}); pack('inside', {**two, 'c/target.toml': P % ('c', 'a.conf/x'), 'c/t': ''}); pack('many', {f't{i:02}/{k}': v for i in range(33) for k, v in {'target.toml': P % (f't{i:02}', f'x{i}'), 't': ''}.items()}); pack('heavy', {f't{i}/{k}': v for i in range(5) for k, v in {'target.toml': P % (f't{i}', f'x{i}'), 't': 'x' * 1000000}.items()})
case('add-gone', folder({}), ['target', 'add', 'in/pack']); case('add-file', folder({'pack': 'x'}), ['target', 'add', 'in/pack']); case('add-link', folder({'real/target.toml': '', 'pack': link('real')}), ['target', 'add', 'in/pack'])
def had(name, out):
    def make(home):
        folder({f'pack/{k}': v for k, v in one.items()})(home)
        put(f'{home}/.config/scoot/look-targets/{name}/target.toml', P % (name, out)); put(f'{home}/.config/scoot/look-targets/{name}/t', '')
    return make
A = ['target', 'add', 'in/pack', '--trust']
case('add-again', had('pack', 'q'), A); case('add-clash', had('q', 'pack.conf'), A); case('add-beside', had('q', 'q'), A); case('add-old-broken', had('q', '../q'), A); case('add-asks-clash', had('q', 'PACK.conf'), A[:3])
S = lambda n, *w: case('shot-' + n, folder({'gift/look.toml': OK, 'bad/look.toml': 'x'}), ['preview', *w, '--capture'])
S('path', './in/gift', '--width', '640', '--height', '400'); S('json', './in/gift', '--width', '320', '--height', '200', '--json'); S('out', 'afterglow', '--out', 'x/y/z.png', '--width', '640', '--height', '400'); S('bad', './in/bad'); S('nobody', 'nobody'); S('own-size', 'linen', '--out=big.png')

if DAMAGE:
    rnd = random.Random(7); good = tar(D('gift/'), member('gift/look.toml', OK.encode()), D('gift/fonts/'), member('gift/fonts/a.ttf', b'f' * 600), member('gift/preview.png', PNG), member('gift/LICENSE', b'x' * 1000))
    heads = [i for i in range(0, len(good) - 1024, 512) if good[i + 257:i + 262] == b'ustar']
    # Each header carries a sum of itself, so half of the damaged ones get theirs right again.
    for i in range(DAMAGE):
        b = bytearray(good)
        for _ in range(rnd.randint(1, 3)):
            h = rnd.choice(heads); at = h + rnd.choice([rnd.randrange(0, 40), rnd.randrange(124, 136), 156, rnd.randrange(157, 257), rnd.randrange(257, 265), rnd.randrange(345, 500)])
            b[at] = rnd.choice([0, ord('/'), ord('.'), ord('7'), ord('0'), ord('1'), ord('2'), 0x80, 0xff, rnd.randrange(256)])
            if i % 2: b[h + 148:h + 156] = b'        '; b[h + 148:h + 156] = b'%06o\0 ' % sum(b[h:h + 512])
        if rnd.random() < .1: b = b[:rnd.randrange(len(b))]
        cases[f'damage-{i:04}'] = (tarred(bytes(b)), ['install', 'in/gift.tar'], {})

def once(name, side, exe):
    make, words, env = cases[name]; home = world(name, side); make(home)
    try:
        code, out, err = run(home, exe, words, env)
        return code, plain(home, out), plain(home, err).replace('scoot: ', '', 1), tree(home)
    except subprocess.TimeoutExpired: return 'late', '', '', {}
    finally: shutil.rmtree(home, ignore_errors=True)

READER = 'cannot read the tarball: '
def differs(a, b):
    out = []
    for k, x, y in zip(('exit', 'out', 'err'), a, b):
        # What is wrong with a damaged tar has as many words as there are readers.
        # Blood also asks how large a file says it is before it reads one that is cut off.
        if x != y and not (k == 'err' and a[0] == b[0] != 0 and READER in x and (READER in y or ' byte cap)' in y)): out.append(f'{k}\n    {x!r}\n    {y!r}'[:1500])
    for p in sorted(set(a[3]) | set(b[3])):
        if p == 'log' and a[3].get(p) and b[3].get(p): out += [f'log: {l}' for l in difflib.unified_diff(*[x[3][p].decode().splitlines() for x in (a, b)], n=0, lineterm='') if a[3][p] != b[3][p]]
        elif a[3].get(p) != b[3].get(p): out.append(f'{p}: {str(a[3].get(p))[:300]} / {str(b[3].get(p))[:300]}')
    return out

names = [n for n in cases if ONLY in n]
if os.environ.get('PART'): k, m = map(int, os.environ['PART'].split('/')); names = names[k - 1::m]
bad = {'rust': [], 'blood': []}; codes = {}; damage = {}
try:
    for n in names:
        want = once(n, 'a', RUST); codes[want[0]] = codes.get(want[0], 0) + 1
        for side, exe in [('blood', BLOOD)] if ONCE else [('rust', RUST), ('blood', BLOOD)]:
            got = once(n, 'b', exe); d = differs(want, got)
            if n.startswith('damage-'):
                # Each may refuse what it likes, but Blood may take no more than Rust, and must make the same of it.
                how = 'same' if want[0] == got[0] and want[3] == got[3] else 'stricter' if got[0] else 'laxer'
                damage[how] = damage.get(how, 0) + 1
                if how != 'laxer': d = []
            if d: bad[side].append(n); print(f'{n}: {side} differs: ' + '\n  '.join(d), flush=True)
        if SHOW: print(n, *want[:3])
finally: shutil.rmtree(TOP, ignore_errors=True)
if damage: print('damaged tar files: ' + ', '.join(f'{v} {k}' for k, v in damage.items()))
print(f'{len(names)} cases (Rust ended with {codes}); ' + ('' if ONCE else f'Rust against itself differs in {len(bad["rust"])}, ') + f'Blood in {len(bad["blood"])}')
# Some are taken and some refused, or it does not look at them.
sys.exit(judge(len(names), bad['rust'], bad['blood'], len(names) == 1 or len(codes) > 1))
