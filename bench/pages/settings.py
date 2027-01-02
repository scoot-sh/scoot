"""The settings of bar.toml, notify.toml and launch.toml: each value that a page names is taken, each
range ends where the page puts it, the usual value looks as nothing said, and another one shows, as in Rust."""
import concurrent.futures, json, os, re, subprocess, time
import blocks, commands, config, read

# Which rows are settings: page, heading, file, table. In [None] the row names the table itself.
SPOTS = [('scootbar/configure.md', 'Colors', 'bar.toml', 'colors'), ('scootbar/configure.md', 'Popup and tooltip states', 'bar.toml', 'colors'), ('scootbar/configure.md', 'Spacing|Shape, opacity|Effects over', 'bar.toml', None), ('scootbar/modules.md', "The active workspace's pill", 'bar.toml', 'workspaces'), ('scootbar/modules.md', 'Column minimap', 'bar.toml', 'minimap'),
         ('scootbar/modules.md', 'Looks', 'bar.toml', 'looks'), ('scootnotify/configure.md', 'Rules', 'notify.toml', 'rule'), ('scootnotify/configure.md', 'Effects over', 'notify.toml', None), ('scootnotify/configure.md', 'Placement|Timeouts|Limits|Do not|The bar feed', 'notify.toml', ''), ('scootnotify/center.md', 'Configure it', 'notify.toml', 'center'), ('scootlaunch/panel.md', 'Effects over', 'launch.toml', 'effects')]
NAMED = {'bg': 'background', 'fg': 'foreground'}
# Another value than the usual one, where the words of the page give none that would show.
OTHER = {'bar.toml bar.padding': '20', 'bar.toml bar.spacing': '9', 'bar.toml clock.margin': '25', 'bar.toml workspaces.margin': '25', 'bar.toml minimap.margin': '25', 'bar.toml looks.margin': '25', 'bar.toml looks.icon': '"L"', 'bar.toml looks.icon-path': '"M0 0h24v24H0z"', 'bar.toml looks.icon-viewbox': '"0 0 48 48"', 'bar.toml minimap.max-width': '120',
         'bar.toml workspaces.item-gap': '8', 'bar.toml workspaces.pill-inset': '9', 'bar.toml workspaces.pill-radius': '0', 'bar.toml bar.radius': '10', 'bar.toml bar.opacity': '0.4', 'notify.toml output': '"headless-2"', 'notify.toml body_lines': '1', 'notify.toml max_visible': '2', 'notify.toml max_live': '3', 'notify.toml history_max': '2', 'notify.toml rate_burst': '2', 'notify.toml rate_per_sec': '1',
         'notify.toml card.app-accent': 'false', 'notify.toml card.mark': ['"stripe"', '"dot"'], 'notify.toml rule.app_name': '"Mail"', 'notify.toml rule.desktop_entry': '"firefox"', 'notify.toml rule.category': '"email."', 'notify.toml rule.summary_contains': '"New"', 'notify.toml rule.urgency': '"critical"', 'notify.toml rule.output': '"headless-2"', 'notify.toml rule.timeout_ms': '30000',
         'notify.toml title.spacing': '6', 'notify.toml title.weight': '800', 'notify.toml effects.backdrop-tint': '0.1', 'notify.toml effects.backdrop-blur': '4'}
# What a setting is seen with.
WITH = {'bar.toml clock.margin': {'': dict(left='["clock", "window-title"]', center='[]')}, 'bar.toml workspaces.pill-radius': dict(workspaces={'pill-shape': '"rect"'}), 'bar.toml workspaces.disc': dict(workspaces={'pill-shape': '"circle"'}, bar={'padding': '2'}), 'bar.toml workspaces.active-color': {}, 'bar.toml looks.icon-viewbox': dict(looks={'icon-path': '"M0 0h24v24H0z"'}), 'notify.toml timeout_max_ms': {'': dict(timeout_low_ms='1', timeout_normal_ms='1')}, 'notify.toml dnd_from': {'': dict(dnd_to='"07:00"')}, 'notify.toml dnd_to': {'': dict(dnd_from='"07:00"')}, 'notify.toml history_max': {'': dict(timeout_normal_ms='100')}, 'notify.toml time_format': {'': dict(time_style='"absolute"')}, 'notify.toml effects.backdrop-tint': dict(effects={'backdrop': '"frosted"'}), 'notify.toml effects.backdrop-blur': dict(effects={'backdrop': '"frosted"', 'backdrop-tint': '0.2'}),
        'notify.toml rule.app_name': dict(rule={'hide': 'true'}), 'notify.toml rule.desktop_entry': dict(rule={'hide': 'true'}), 'notify.toml rule.category': dict(rule={'hide': 'true'}), 'notify.toml rule.summary_contains': dict(rule={'hide': 'true'}), 'notify.toml rule.urgency': dict(rule={'hide': 'true'}), 'notify.toml rule.dnd_bypass': {'': {'dnd_from': '"00:00"', 'dnd_to': '"23:59"'}}, 'notify.toml dnd_allows_critical': {'': {'dnd_from': '"00:00"', 'dnd_to': '"23:59"'}}, 'notify.toml rule.history': dict(rule={'hide': 'true'})}
# Taken or refused here; what they do is seen elsewhere.
ELSEWHERE = [(r'motion|card\.(enter|exit)', 'only under way: notify/notify-look.sh, launch/launch-panel.py, scootkit/motion tests'), (r'pause_when_idle', 'needs nobody at the screen: notify/notify-soak.sh'), (r'hold_while_fullscreen', 'needs a fullscreen window: scootnotify/hold tests'), (r'(bar|center)\.edge|center\.side|center\.width', 'the center: notify/notify-center.sh'), (r'bar_icon_', 'told to the bar: notify/notify-around.sh'), (r'dnd_(from|to)', 'the quiet hours in which dnd_allows_critical and dnd_bypass are seen'), (r'rate_(per|burst)', 'counted for each sender, and here each card has its own: notify/notify.sh'), (r'^notify.toml look$', 'needs a look: notify/notify-look.sh'), (r'backdrop-blur', 'needs a wallpaper: notify/notify-look.sh'), (r'timeout_max_ms', 'asked by the app: notify/notify.sh'), (r'rule\.exec', 'it runs: notify/notify-around.sh'),
             (r'^launch.toml', 'launch/launch-looks.py'), (r'icon-image|on-', 'bar/icons.sh, bar/custom.sh'), (r'show-empty', 'an empty workspace: scootbar/minimap tests'), (r'shadow$|glow$', 'around a bar that has no place there: bar/looks.sh'), (r'state-pressed|state-selected', 'bar/popup_look_scene.py')]
BASE = {
    'bar.toml': {'': dict(left='["workspaces", "window-title"]', center='["clock"]', right='["hot", "quiet", "minimap", "looks"]'), 'bar': dict(height='34'), 'clock': dict(format='"noon"'), 'push.hot': {}, 'push.quiet': {}, 'looks': {'on-click': '"popup"'}},
    'notify.toml': {'': {}}, 'launch.toml': {'': {}}}


def settings(said):
    """(statement, file, table, key, the words about its values, the words about the usual one)"""
    for s in said:
        for page, under, name, table in SPOTS:
            if s.page != page or s.kind == 'block' or not re.match(under, s.under): continue
            at = table
            for c in read.codes(s.key):
                if m := re.fullmatch(r'\[([\w.]+)\](?: ([\w-]+))?', c):
                    at = m[1]
                    if not m[2]: continue
                    c = m[2]
                if not re.fullmatch(r'[\w-]+', c) or at is None: continue
                about = s.cells.get('Type') or s.cells.get('Values') or s.cells.get('Value') or s.cells.get('Takes') or s.cells.get('Unit') or ('a color' if at == 'colors' else ' '.join(list(s.cells.values())[1:2]))
                usual = s.cells.get('Default', ''); m = re.search(r'default `?([\w."-]+)', about); yield s, name, at, NAMED.get(c, c) if at == 'colors' else c, about, usual or (f'`{m[1]}`' if m else '')
                if at is None or s.kind == 'item' and ',' not in s.key: break


def values(about):
    """(those the page has taken, those it leaves out)"""
    about = re.sub(r'\(default [^)]*\)|\(`[^)]*\)', '', about)
    if m := re.search(r'(-?\d+) to (-?\d+)', about):
        a, b = int(m[1]), int(m[2])
        if 'string' in about: return ['"' + 'a' * n + '"' for n in (max(a, 1), b)], ['"' + 'a' * (b + 1) + '"', '""']
        return [str(a), str(b)], [str(a - 1), str(b + 1)]
    if 'HH:MM' in about: return ['"00:00"', '"23:59"'], ['"24:00"', '"noon"']
    if re.search('bool|on by default|true', about): return ['false', 'true'] if 'default `false`' not in about else ['true', 'false'], ['"nonsense"']
    if re.search(r'color|#rrggbb', about): return ['"#123456"', '"#12345678"'] if 'rrggbbaa' in about else ['"#123456"'], ['"#12345"', '"red"']
    words = [w if w[0] == '"' else f'"{w}"' for w in read.codes(about) if re.fullmatch(r'"?[a-z][\w-]*"?', w)]
    return (words, ['"nonsense"']) if len(words) > 1 else ([], [])


def text(name, table, key, value, more):
    """The file with this one setting, and with what it is seen with."""
    out = {t: dict(ks) for t, ks in BASE[name].items()}
    for t, ks in more.items(): out.setdefault(t, {}).update(ks)
    if value is not None: out.setdefault(table, {})[key] = value
    head = lambda t: '' if not t else '[[rule]]\n' if t == 'rule' else f'[{t}]\n'
    return ''.join(head(t) + ''.join(f'{k} = {v}\n' for k, v in ks.items()) for t, ks in sorted(out.items()))


def seen(programs, name, file):
    """What stands on the screen with this file, and what the program answers."""
    h = commands.House(programs, pictures=False); out = []; env = lambda: h.env
    def msg(*words): return subprocess.run([programs + '/' + words[0], *words[1:]], env=h.env, capture_output=True, text=True, timeout=20).stdout
    def shot(what):
        f = f'{h.at}/{len(out)}.png'; msg('scoot', 'msg', 'screenshot', '--no-cursor', '--output', '1', '--out', f); out.append((what, subprocess.run(['magick', f, '-alpha', 'off', '-depth', '8', 'rgb:-'], capture_output=True).stdout))
    try:
        open(f'{h.at}/home/.config/scoot/config.toml', 'w').write('[virtual_input]\nenabled = true\n'); f = f'{h.at}/home/.config/scoot/{name}'; open(f, 'w').write(file); h.desk()
        if name == 'bar.toml':
            for _ in 'ab': h.start(commands.shutil.which('foot') or 'foot', '--override=font=monospace:size=8', '--title=words', 'sleep', '600')
            time.sleep(0.3); msg('scoot', 'msg', 'action', 'consume-or-expel', 'left'); h.start('scootbar', 'daemon', there='run/scootbar-wayland-1.sock')
            msg('scootbar', 'msg', 'set', 'hot', '{"text":"hot","class":"urgent"}'); msg('scootbar', 'msg', 'set', 'quiet', '{"text":"quiet","class":"muted"}'); time.sleep(0.7); shot('the bar')
            place = json.loads(msg('scootbar', 'msg', 'layout') or '{}'); out.append(('its places', json.dumps(place, sort_keys=True))); at = {m['id']: m['x'] for b in place.get('outputs', [])[:1] for m in b['modules']}
            msg('scoot', 'msg', 'pointer', 'move', str(at.get('looks', 1240) + 12), '16'); time.sleep(0.2); shot('under the pointer'); msg('scoot', 'msg', 'pointer', 'click', str(at.get('looks', 1240) + 12), '16'); time.sleep(0.4); msg('scoot', 'msg', 'pointer', 'move', '1200', '70'); time.sleep(0.3); shot('its menu')
        elif name == 'notify.toml':
            h.start('scootnotify', 'daemon', there='run/scootnotify-wayland-1.sock')
            for app, urgency, title, words, hints in (('Low', 0, 'Quiet', 'low', []), ('Mail', 1, 'New mail', 'letters', ['category', 's', 'email.arrived']), ('Fox', 1, 'Done', 'x', ['desktop-entry', 's', 'firefox']), ('Power', 2, 'Empty', 'plug it in', []), ('Mail', 1, 'New again', 'a line of words that goes on and on ' * 9, [])):
                subprocess.run([commands.shutil.which('busctl'), '--address=' + h.env['DBUS_SESSION_BUS_ADDRESS'], 'call', *['org.freedesktop.Notifications', '/org/freedesktop/Notifications'], 'org.freedesktop.Notifications', 'Notify', 'susssasa{sv}i', '--', app, '0', '', title, words, '0', str(1 + bool(hints)), 'urgency', 'y', str(urgency), *hints, '-1'], check=True, stdout=subprocess.DEVNULL, timeout=10)
                # Rust counts a card as shown that was covered before it was drawn (RUST-BUGS.md, N9).
                time.sleep(0.2)
            time.sleep(0.8); shot('the cards'); r = json.loads(msg('scootnotify', 'msg', 'list', '--json') or '{}')
            for one in r.get('notifications', r.get('live', [])) if isinstance(r, dict) else r: out.append((one.get('summary'), ' '.join(f'{k}={one.get(k)}' for k in ('app_name', 'urgency', 'output')) + (f" for {round((one['expires'] - one['shown']) / 1000, 1) if one['shown'] else 'not shown'}" if one.get('expires') else '')))
            out.append(('kept', re.sub(r'"(\w*(?:at|created|closed|shown|expires|time))": ?[\d.]+', r'"\1":N', msg('scootnotify', 'msg', 'history', '--json'))))
        out.append(('it is', 'up' if h.kids[-1 if name == 'bar.toml' else 2].poll() is None else 'GONE ' + open(f'{h.at}/log-{name[:-5].replace("bar", "scootbar").replace("notify", "scootnotify")}').read()[-300:]))
    except Exception as e: out.append(('the scene broke', f'{type(e).__name__} {e}'))
    finally: h.end()
    return out


def kept(said): return said[0] == 0 and ' refused' not in said[1]


def like(a, b, by=16):
    """Where two runs differ: pixels may by a few levels, as each program blends in its own way."""
    if len(a) != len(b): return f'{[w for w, _ in a]} and {[w for w, _ in b]}'
    for (what, x), (_, y) in zip(a, b):
        if x == y: continue
        if isinstance(x, str) or len(x) != len(y): return f'{what}: {str(x)[:200] if isinstance(x, str) else len(x)} and {str(y)[:200] if isinstance(y, str) else len(y)}'
        most = max(abs(p - q) for p, q in zip(x, y))
        if most > by: n = [i for i, (p, q) in enumerate(zip(x, y)) if abs(p - q) > by]; return f'{what}: {len(n)} bytes differ, by up to {most}, from {n[0] // 3 % 1280},{n[0] // 3840} to {n[-1] // 3 % 1280},{n[-1] // 3840}'


class Of:
    """The part about these files, as the page of this name has them."""
    def __init__(self, *files, page='configure.md'): self.files, self.page = files, page
    def check(self, rust, blood, said, tell): check(rust, blood, [s for s in said if re.search(self.page, s.page)], tell, self.files)


def check(rust, blood, said, tell, files):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); programs = (rust, blood); asked, todo = {}, []
    def both(f, *a):
        if (f, a) not in asked: asked[f, a] = [pool.submit(f, p, *a) for p in programs]
        return asked[f, a]
    for s, name, table, key, about, usual in settings(said):
        if name not in files: continue
        full = f'{name} {table + "." if table else ""}{key}'; more = WITH.get(full, {}); good, bad = values(about); first = config.literal(m[1] if (m := re.match(r'`([^`]+)`(?:,| \(|$)|(\d[\d.]*)$', usual)) and m[1] else usual) or ''
        if first and first[0] not in '"' and not re.match(r'-?\d|true|false', first): first = ''
        if m := re.search(r'`([^`]+)` \(default\)', about): first = config.literal(m[1]) or f'"{m[1]}"'
        if 'on by default' in about: first = 'true'
        if not first and re.fullmatch(r'`[a-z][\w-]*`( \(.*)?', usual) and good and good[0][0] == '"' and '#' not in good[0]: first = f'"{read.codes(usual)[0]}"'
        try_ = [(v, True, both(blocks.taken, name, text(name, table, key, v, more))) for v in good] + [(v, False, both(blocks.taken, name, text(name, table, key, v, more))) for v in bad]
        why = next((w for p, w in ELSEWHERE if re.search(p, full)), None); shows, again = [], {}
        if not why:
            other = ([o] if isinstance(o := OTHER[full], str) else o) if full in OTHER else [v for v in good[not first:] if v != first] if good and good[0][0] in '"tf' else good[-1:]
            again = {v: (name, text(name, table, key, v, more)) for v in dict.fromkeys([None, *([first] if first else []), *other])}; shows = [(v, both(seen, *a)) for v, a in again.items()]
        todo.append((s, full, first, try_, why, shows, again))
    for s, full, first, try_, why, shows, again in todo:
        if not try_ and not shows: tell(s, None, f'{full}: {why or "nothing to try"}')
        for v, well, two in try_:
            r, b = (f.result() for f in two); ok = kept(b) == well; tell(s, ok, f'{full} = {v[:40]} is ' + ('taken' if well else 'refused') + ('' if ok else f': NOT SO: {b[1][-200:]}'), kept(r) == well)
        said = judged(full, first, {v: [f.result() for f in two] for v, two in shows})
        # On a busy machine a moment is missed: what is not as it should be is done once more, with nothing beside it.
        if not all(good for good, _, _ in said): concurrent.futures.wait([f for two in asked.values() for f in two]); said = judged(full, first, {v: [pool.submit(seen, p, *a).result() for p in programs] for v, a in again.items()})
        for one in said: tell(s, *one)


def judged(full, first, got):
    out, bare = [], got.get(None)
    for v, (r, b) in got.items():
        if apart := like(r, b): out.append((False, f'{full} = {v}: Rust and Blood: {apart}', True))
        if v is None: continue
        same, usually = like(bare[1], b, 0), v == first
        out.append(((not same) == usually, f'{full} = {v} ' + ('looks as nothing said' if usually else 'shows') + ('' if (not same) == usually else f': NOT SO: {same or "nothing changes"}'), (not like(bare[0], r, 0)) == usually))
    return out
