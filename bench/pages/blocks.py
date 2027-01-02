"""The examples of settings files and the messages in the pages: each is given to the program that reads
it, and must be taken without a word of complaint, by both."""
import concurrent.futures, json, os, re, shutil, subprocess, tempfile
import commands, config, effects

LOOKS = os.path.join(effects.HERE, '../../looks')
CHECK = {'bar.toml': ('scootbar', 'daemon', '--check', '--config'), 'notify.toml': ('scootnotify', 'daemon', '--check', '--config'), 'launch.toml': ('scootlaunch', '--check', '--config')}
HELD = {'/etc/greetd/config.toml': 'greetd reads it', '/etc/scoot/greet.toml': 'the login screen reads it: lock/greet-parity.sh', 'lock.toml': 'the lock screen reads it: lock/lock-parity.sh', '.cargo/config.toml': 'cargo reads it', '~/.config/scoot/look-targets/kitty-colors/target.toml': 'run in commands.py'}
BUILT_IN = 'workspaces clock battery volume microphone brightness window-title minimap network media bluetooth tray power looks agent activities'.split()
# What stands in an example for something of the reader's.
MINE = [(r'"/[^"]*\.(?:ttf|otf|ttc)"', lambda m: json.dumps(commands.FONT)), (r'"/[^"]*\.png"', lambda m: '"@/a.png"')]


def standing(text):
    """The modules that an example places and the reader is to have defined, and the table an example is of."""
    if text.startswith('on-'): return '[workspaces]\n' + text
    placed = {w for l in re.findall(r'(?m)^(?:left|center|right) = \[(.*)\]', text) for w in re.findall(r'"([\w-]+)"', l)} - {m for m in BUILT_IN}
    return text + ''.join('\n[bell.notifications]\n' if w == 'notifications' else f'\n[exec.{w}]\ncommand = ["true"]\n' for w in sorted(placed) if not re.search(rf'(?m)^\[\w+\.{w}\]', text))


def taken(program, title, text):
    """What the program that reads this file says of it: (how it ends, its words)."""
    with tempfile.TemporaryDirectory(prefix='blood-pages-', dir='/tmp') as d:
        for a, b in MINE: text = re.sub(a, b, text)
        env = dict(PATH=program + ':' + os.environ['PATH'], HOME=d, XDG_RUNTIME_DIR=d, XDG_CONFIG_HOME=d + '/cfg', LANG='C.UTF-8', DBUS_SESSION_BUS_ADDRESS=f'unix:path={d}/no', DBUS_SYSTEM_BUS_ADDRESS=f'unix:path={d}/no')
        if title == 'look.toml':
            shutil.copytree(LOOKS + '/linen', d + '/mine'); f = d + '/mine/look.toml'; words = [program + '/scoot-look', 'validate', d + '/mine']
            # A part of a look is tried on one that is whole.
            if not re.search('(?m)^name *=', text): text = whole(text)
            text = re.sub('(?m)^name *=.*', 'name = "mine"', text)
        else:
            if title == 'bar.toml': text = standing(text)
            f = f'{d}/{title}'; first, *more = CHECK[title]; words = [f'{program}/{first}', *more, f]
        open(f, 'w').write(text.replace('@', d)); how, said = effects.run(words, env); return how, re.sub(r' \(os error \d+\)', '', said.replace(d, 'AT').replace(program, 'PROGRAMS'))


def whole(part):
    """linen with the tables and keys of `part` in the place of its own."""
    base = open(LOOKS + '/linen/look.toml').read(); out, at, mine = [], '', {}
    for l in part.split('\n'):
        if m := re.match(r'\[+([^\]]+)\]+', l): at = l.split('#')[0].strip(); mine.setdefault(at, [])
        elif re.match(r'[\w."-]+ *=', l) or mine.get(at): mine.setdefault(at, []).append(l)
    table = ''
    for l in [*base.split('\n'), None]:
        if l is None or re.match(r'\[', l):
            out += mine.pop(table, [])
            if l is None: break
            table = l.split('#')[0].strip()
        key = re.match(r'([\w."-]+) *=', l)
        if not (key and any(re.match(re.escape(key[1]) + ' *=', x) for x in mine.get(table, []))): out.append(l)
    return '\n'.join(out + [x for t, ls in mine.items() for x in ([t] if t else []) + ls]) + '\n'


def check(rust, blood, said, tell):
    pool, todo = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))), []; pair = [config.Scoot(p + '/scoot') for p in (rust, blood)]
    try:
        for s in said:
            title = s.cells.get('title', '') if s.kind == 'block' else ''
            if title in HELD: tell(s, None, HELD[title])
            elif title in CHECK or title == 'look.toml': todo.append((s, title, [pool.submit(taken, p, title, s.text) for p in (rust, blood)]))
            elif title == 'config.toml':
                r, b = (p.load(s.text) for p in pair); good = not (b.get('message') or b.get('invalid')); [p.load('') for p in pair]
                tell(s, good, 'config.toml' + ('' if good else f': NOT SO: {b}'), not (r.get('message') or r.get('invalid')))
            elif s.kind == 'block' and s.key == 'json' and s.page.startswith('msg/'):
                for l in filter(None, map(str.strip, s.text.split('\n'))):
                    try: one = json.loads(l)
                    except ValueError: continue
                    if isinstance(one, dict) and one.get('type') and not re.search('nswer|repl', s.under.lower()): tell(s, None, f'{l[:60]}: its names are asked in messages.py')
        for s, title, both in todo:
            r, b = (f.result() for f in both); good = b[0] == 0; tell(s, good, title + ('' if good else f': NOT SO: {b[1][-300:]}'), r[0] == 0)
            alike = r == b or r[0] != 0 and b[0] != 0; tell(s, alike, f'{title}: as in Rust' + ('' if alike else f': NOT SO: {r[1][-200:]!r} and here {b[1][-200:]!r}'))
    finally:
        for p in pair: p.end()
