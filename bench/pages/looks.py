"""What reference/look-format.md says of each key of look.toml: each value it names is taken and changes the
files that are made of the look, what lies past a range is refused, the usual value makes what none makes,
and both programs make the same files, byte for byte."""
import concurrent.futures, glob, os, re, shutil, tempfile
import blocks, effects, read, settings

SHELL = ['scootnotify', 'scootlaunch', 'scootgreet']
OWNERS = [(r'appearance\.|wallpaper\.', ['scoot']), (r'(bar|colors|workspaces|window-title|minimap)\.', ['scootbar'])]
ANY = {'colors.*': 'colors.accent', 'appearance.*_color': 'appearance.focus_ring_active_color', 'workspaces.*-color': 'workspaces.inactive-color'}
# Sections whose keys stand in one row with their ranges.
SECTIONS = 'opacity shape effects cursor night fonts icons wallpaper'.split()
# A value that stands beside another key's; and what the row names that is no key of look.toml.
WITH = {'effects.motion-bounce': 'motion = "spring"', 'effects.backdrop-tint': 'backdrop = "frosted"', 'effects.backdrop-blur': 'backdrop = "frosted"'}
ODD = [(r'wallpaper\.(image|position|variant|times|aspects|duration|feather|glow)', 'more than one value: blocks.py and look/look-make.pl')]

# Only a target of the reader's own is given it.
OWN = {'cursor.body'}


def asked(said):
    """(statement, table, key, the words about its values)"""
    for s in said:
        if s.page != 'reference/look-format.md' or s.kind != 'row': continue
        if 'Section' in s.cells and (m := re.fullmatch(r'`([\w-]+)`', s.key)) and m[1] in SECTIONS:
            for keys, about in re.findall(r'((?:`[\w-]+`(?:, | or | and )?)+): ((?:[^.;]|\.(?=\d))*)', list(s.cells.values())[1]):
                for k in read.codes(keys) if not about.startswith('`') else []: yield s, m[1], k, about
        elif s.under.startswith('Per-app'):
            words = read.codes(s.key); apps = [w for w in words if w.startswith('scoot')] or (SHELL if 'shell' in s.key and len(words) == 1 else [])
            for k in (w for w in words if not w.startswith('scoot')):
                k = ANY.get(k, k); own = next((a for p, a in OWNERS if re.match(p, k)), None)
                for app in ([own[0]] if own else apps or SHELL):
                    if app != 'scootbar' or '.' in k: yield s, f'apps.{app}', k, s.cells['Value']
        elif s.under == 'State ladder': yield s, 'state', s.key.strip('`'), 'a step'


def made(program, part):
    """The files made of linen with this part in it, or why not."""
    with tempfile.TemporaryDirectory(prefix='blood-pages-', dir='/dev/shm') as d:
        shutil.copytree(blocks.LOOKS + '/linen', d + '/mine'); open(d + '/mine/look.toml', 'w').write(re.sub('(?m)^name *=.*', 'name = "mine"', blocks.whole(part)))
        how, said = effects.run([program + '/scoot-look', 'build', d + '/mine', '--out', d + '/out', '--wallpaper-abs', '/w.webp', '--ui-font-file', '/f.ttf'], dict(PATH=os.environ['PATH'], HOME=d, LANG='C.UTF-8'))
        if how: return 'refused', re.sub(r'line \d+.*', 'line N', said.replace(d, 'AT'))[-300:]
        return 'taken', {f[len(d) + 5:]: open(f, errors='replace').read().replace(d, 'AT') for f in glob.glob(d + '/out/**/*', recursive=True) if os.path.isfile(f)}


def drawn(files):
    """What is made, without the number that follows each letter of the look."""
    return {f: re.sub(r'"source_hash":"\w+"', '', t) for f, t in files.items()} if isinstance(files, dict) else files


def check(rust, blood, said, tell):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); done, todo = {}, []
    def both(part):
        if part not in done: done[part] = [pool.submit(made, p, part) for p in (rust, blood)]
        return done[part]
    for s, table, key, about in asked(said):
        full = f'{table}.{key}'; why = next((w for p, w in ODD if re.search(p, full)), None)
        name = f'"{key}"' if '.' in key else key; put = lambda v: f'[{table}]\n' + (WITH.get(full, '') + '\n' if full in WITH else '') + f'{name} = {v}\n'
        if table == 'state':
            usual = s.cells['Default'].strip('`'); good, bad = [usual, '{ role = "accent", alpha = 0.5 }', '{ alpha = 1.0 }'], ['{ role = "accent", alpha = 1.1 }', '{ role = "red", alpha = 0.5 }', '{ role = "accent" }']
            todo.append((s, full, None, [(None, True, both('[state]\n'))] + [(v, True, both(put(v))) for v in good] + [(v, False, both(put(v))) for v in bad], usual)); continue
        good, bad = settings.values(about)
        if why or not good: tell(s, None, f'{full}: {why or "a name, or words only"}'); continue
        todo.append((s, full, about, [(v, True, both(put(v))) for v in good] + [(v, False, both(put(v))) for v in bad], None))
    plain = drawn(both('')[1].result()[1])
    for s, full, about, tries, usual in todo:
        files = {}
        for v, well, two in tries:
            (rh, r), (bh, b) = (f.result() for f in two); ok = (bh == 'taken') == well; files[v] = drawn(b)
            tell(s, ok, f'{full} = {v} is ' + ('taken' if well else 'refused') + ('' if ok else f': NOT SO: {b if bh == "refused" else ""}'), (rh == 'taken') == well)
            if rh == bh == 'taken': tell(s, r == b, f'{full} = {v} makes the same files' + ('' if r == b else f': NOT SO: {[f for f in r.keys() | b.keys() if r.get(f) != b.get(f)]}'))
        shows = any(f != plain for (_, well, _), f in zip(tries, files.values()) if well) or full in OWN; tell(s, shows, f'{full} shows in what is made' + ('' if shows else ': NOTHING CHANGES'))
        if usual: tell(s, files[None] == files[usual], f'{full} = {usual} is the usual value' + ('' if files[None] == files[usual] else ': NOT SO'))
