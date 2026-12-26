"""What scootnotify/ says of a notification: the table of the specification (index.md), urgency, the room of a
shadow and its other words (configure.md) and the keys of the center (center.md). Everything is told over a bus
of its own, as an app would, and read from what the daemon says of itself."""
import concurrent.futures, json, os, re, shutil, socket, struct, subprocess, time
import commands, read

INDEX, HOW, CENTER, BUS = 'scootnotify/index.md', 'scootnotify/configure.md', 'scootnotify/center.md', shutil.which('busctl')
N = 'org.freedesktop.Notifications'; AT = [N, '/org/freedesktop/Notifications', N]


class App:
    """One connection to the bus: only who told a notification may close it."""
    def __init__(self, path):
        self.s = socket.socket(socket.AF_UNIX); self.s.settimeout(5); self.s.connect(path); self.s.sendall(b'\0AUTH EXTERNAL ' + str(os.getuid()).encode().hex().encode() + b'\r\n'); self.s.recv(200); self.s.sendall(b'BEGIN\r\n'); self.n, self.f = 0, self.s.makefile('rb'); self.ask('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'Hello')
    def ask(self, to, path, face, member, kinds='', body=b''):
        """The kind of the answer (2 it is done, 3 an error) and its body."""
        self.n += 1; head = b''
        for code, kind, v in ((1, 'o', path), (2, 's', face), (3, 's', member), (6, 's', to)) + (((8, 'g', kinds),) if kinds else ()):
            head += b'\0' * (-len(head) % 8) + bytes([code, 1]) + kind.encode() + b'\0' + (bytes([len(v)]) if kind == 'g' else struct.pack('<I', len(v))) + v.encode() + b'\0'
        self.s.sendall(struct.pack('<4sIII', b'l\1\0\1', len(body), self.n, len(head)) + head + b'\0' * (-len(head) % 8) + body)
        while True:
            _, kind, _, _, size, _, h = struct.unpack('<BBBBIII', self.f.read(16)); fields = self.f.read(h + -h % 8); got = self.f.read(size)
            if kind in (2, 3) and struct.pack('<BBBBI', 5, 1, 117, 0, self.n) in fields: return kind, got
    def tell(self):
        text = lambda t: struct.pack('<I', len(t)) + t.encode() + b'\0'; body = b''
        for part in (text('mine'), struct.pack('<I', 0), text(''), text('Hello'), text(''), struct.pack('<I', 0), struct.pack('<I', 0)): body += b'\0' * (-len(body) % 4) + part
        return struct.unpack('<I', self.ask(*AT[:3], 'Notify', 'susssasa{sv}i', body + b'\0' * (-len(body) % 8) + struct.pack('<i', -1))[1])[0]
    def close(self, id): return self.ask(*AT[:3], 'CloseNotification', 'u', struct.pack('<I', id))


class Told(commands.House):
    """A desk with a notifier, and a listener on its bus."""
    def __init__(self, programs, config='', wait=True):
        super().__init__(programs, pictures=False); open(f'{self.at}/home/.config/scoot/notify.toml', 'w').write(config); self.desk()
        self.heard = open(self.at + '/signals', 'w'); self.kids.append(subprocess.Popen([BUS, '--address=' + self.env['DBUS_SESSION_BUS_ADDRESS'], 'monitor', '--json=short', '--match', f"type='signal',interface='{N}'"], stdout=self.heard, stderr=subprocess.DEVNULL)); time.sleep(0.4); self.up()

    def up(self): self.daemon = self.start('scootnotify', 'daemon', there='run/scootnotify-wayland-1.sock')
    def call(self, *words):
        r = subprocess.run([BUS, '--address=' + self.env['DBUS_SESSION_BUS_ADDRESS'], '--json=short', 'call', '--', *words], capture_output=True, text=True, timeout=10); return json.loads(r.stdout)['data'] if not r.returncode and r.stdout.strip() else [] if not r.returncode else 'error'
    def tell(self, summary='Hello', body='', app='foot', old=0, icon='', acts=(), hints=(), wait=-1):
        """hints are (name, signature, value...)."""
        r = self.call(*AT, 'Notify', 'susssasa{sv}i', app, str(old), icon, summary, body, str(len(acts)), *acts, str(len(hints)), *(str(x) for h in hints for x in h), str(wait)); return r[0] if r != 'error' else r
    def msg(self, *words):
        r = subprocess.run([self.programs + '/scootnotify', 'msg', *words], env=self.env, capture_output=True, text=True, timeout=10)
        try: return json.loads(r.stdout)
        except ValueError: return r.stdout + r.stderr
    def scoot(self, *words): subprocess.run([self.programs + '/scoot', 'msg', *map(str, words)], env=self.env, capture_output=True, timeout=10)
    def live(self): return self.msg('list', '--json')['notifications']
    def card(self, id): return next((c for c in self.live() if c['id'] == id), None)
    def kept(self): return self.msg('history', '--json')['history']
    def shown(self, id): return self.until(lambda: (c := self.card(id)) and c['shown'] and c)
    def until(self, ask, end=4):
        end += time.time()
        while not (got := ask()) and time.time() < end: time.sleep(0.05)
        return got
    def signals(self, name): return [m['payload']['data'] for l in open(self.at + '/signals') if l.startswith('{') and (m := json.loads(l)).get('member') == name]
    def order(self): return [json.loads(l)['member'] for l in open(self.at + '/signals') if l.startswith('{')]
    def why(self, id): return self.until(lambda: next((r for i, r in self.signals('NotificationClosed') if i == id), None))
    def click(self, box): x, y, w, h = box; self.scoot('pointer', 'click', x + w // 2, y + h // 2)
    def place(self, id): return self.until(lambda: next((c for c in self.msg('stack')['cards'] if c['id'] == id), None))
    def body(self, id): x, y, w, h = self.place(id)['global']; self.click([x + w // 2, y + 14, 4, 4])


def done(programs, scene, config=''):
    h = Told(programs, config)
    try: return scene(h)
    except Exception as e: return f'the scene broke: {type(e).__name__} {e}'
    finally: h.heard.close(); h.end()


def long(h): c = h.card(h.tell('s' * 3000, 'b' * 20000, 'a' * 300, acts=[x for i in range(20) for x in (f'k{i}', f'L{i}')])); return [len(c['app_name']), len(c['summary']), len(c['body']), len(c['actions'])]
def closed(h):
    a = App(h.at + '/bus'); i = a.tell(); h.shown(i); stranger = h.call(*AT, 'CloseNotification', 'u', str(i)); there = h.card(i) is not None; return [stranger, there, a.close(i), h.why(i), h.card(i), a.close(999)[0], a.close(999)[1].strip(b'\0') in (b'', b'\1')]
def reasons(h):
    a, b = h.tell(wait=150), h.tell(app='b'); h.msg('dismiss', str(b)); one = [h.why(a), h.why(b)]; h.msg('dnd', 'on'); c, d = h.tell('held'), h.tell('held too', app='c'); return one + [h.why(c), any(i == d for i, _ in h.signals('NotificationClosed'))]
def invoked(h):
    i = h.tell(acts=['default', 'Open', 'a', 'A']); h.shown(i); h.click(h.place(i)['buttons'][0]['global']); h.why(i); j = h.tell('b', acts=['default', 'Open']); h.shown(j); h.body(j); h.why(j); k = h.tell('c', acts=['a', 'A']); h.msg('invoke', str(k), 'a'); h.why(k); return [x == [y, z] for x, y, z in zip(h.signals('ActionInvoked'), (i, j, k), ('a', 'default', 'a'))]
def token(h): i = h.tell(acts=['a', 'A']); h.shown(i); h.click(h.place(i)['buttons'][0]['global']); h.why(i); t = h.signals('ActivationToken'); return [m for m in h.order() if m != 'NotificationClosed'] + [len(t) == 1 and t[0][0] == i and len(t[0][1]) > 8]
def replaced(h):
    i = h.tell('one', wait=60000); c = h.shown(i); time.sleep(0.3); j = h.tell('two', old=i, wait=60000); d = h.card(i); k = h.tell('three', app='other', old=i); return [i == j, len(h.live()), d['summary'], h.until(lambda: h.card(i)['expires'] > c['expires']), k != i]
def ids(h): i = h.tell(); h.daemon.terminate(); h.daemon.wait(); h.up(); j = h.tell(app='b'); return [i > 0, j > i]
def waits(h): return [round((c['expires'] - c['shown']) / 100) if c['expires'] else None for w in (-1, 0, 2000, 99999999) for c in [h.shown(h.tell(str(w), app=f'a{w}', wait=w))]]
def urgent(h): return [round((c['expires'] - c['shown']) / 100) if c['expires'] else None for u, w in ((0, -1), (1, -1), (2, -1), (2, 3000)) for c in [h.shown(h.tell(f'{u} {w}', app=f'a{u}{w}', hints=[('urgency', 'y', u)], wait=w))]]
def six(h):
    i = h.tell(acts=['default', 'Open'] + [x for n in range(6) for x in (f'k{n}', f'L{n}')], hints=[('resident', 'b', 'true')]); h.shown(i); b = [x['key'] for x in h.place(i)['buttons']]; h.click(h.place(i)['buttons'][1]['global']); return [b, bool(h.until(lambda: h.signals('ActionInvoked') == [[i, 'k1']])), h.card(i) is not None]
def markup(h): return h.card(h.tell('x', '<b>bold</b> <i>it</i> <u>un</u> <a href="x">link</a> <img src="a" alt="pic"/> <blink>odd</blink> &lt;&amp;&#65;'))['body']
def picture(w, h, name='image-data'): return (name, '(iiibiiay)', w, h, w * 3, 'false', 8, 3, w * h * 3, *['200'] * (w * h * 3))
def icons(h):
    p = lambda n: ('image-path', 's', n); out = []
    for icon, hints in (('own', []), ('own', [p('path')]), ('own', [p('path'), picture(8, 6)]), ('', [p('path')]), ('own', [('image_path', 's', 'old')]), ('own', [picture(5, 4, 'image_data')]), ('own', [picture(4, 4, 'icon_data')]), ('own', [p('path'), picture(4, 4, 'icon_data')]), ('', [])): c = h.card(h.tell(icon=icon, hints=hints, app=f'a{len(out)}')); out.append(c.get('icon', {}).get('value'))
    return out
def small(h): i = h.tell(hints=[picture(200, 100)]); j = h.tell(hints=[('image-data', '(iiibiiay)', 9, 9, 3, 'false', 8, 3, 3, 1, 2, 3)], app='b'); return [h.card(i)['icon']['value'], h.card(j).get('icon')]
def hints(h):
    c = h.card(h.tell(hints=[('category', 's', 'email.arrived'), ('desktop-entry', 's', 'org.x.Mail'), ('urgency', 'y', 2), ('x-odd', 's', 'a'), ('sound-name', 's', 'bell'), ('suppress-sound', 'b', 'true')])); d = h.card(h.tell(app='b', hints=[('urgency', 's', 'high'), ('category', 'u', 3), ('value', 's', 'half')])); return [c['category'], c['desktop_entry'], c['urgency'], d['urgency'], d['category']]
def transient(h):
    a, b = h.tell('gone', wait=150, hints=[('transient', 'b', 'true')]), h.tell('stays', app='b', wait=150); h.why(a), h.why(b); return [e['summary'] for e in h.kept()]
def ruled(h): a, b = h.tell(hints=[('category', 's', 'chat')]), h.tell(app='b', hints=[('desktop-entry', 's', 'org.x.Mail')]); return [h.card(a)['urgency'], h.card(b)['urgency']]
def same_name(h): return [h.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'RequestName', 'su', N, '6'), h.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'NameHasOwner', 's', N)]


RULES = '[[rule]]\ncategory = "chat"\nset_urgency = "critical"\n[[rule]]\ndesktop_entry = "org.x.Mail"\nset_urgency = "critical"\n'
POPUP = 'low_urgency = "popup"\nmax_visible = 9\n'
# The row, what is seen of it, the scene, what must come of it, the notifier's settings.
SPEC = [
    ('Bus name, object, interface (§2)', 'nobody takes the name from it', same_name, [[3], [True]], ''),
    ('`GetCapabilities` (§9.1.1)', 'the four', lambda h: h.call(*AT, 'GetCapabilities'), [['body', 'body-markup', 'actions', 'icon-static']], ''),
    ('`Notify` (§9.1.2)', 'the longest name, summary and body, and 16 actions', long, [128, 1024, 8192, 16], ''),
    ('`CloseNotification` (§9.1.3)', 'reason 3, an error without words for none, and not by a stranger', closed, ['error', True, (2, b''), 3, None, 3, True], ''),
    ('`GetServerInformation` (§9.1.4)', 'its name, maker and the specification', lambda h: [x for i, x in enumerate(h.call(*AT, 'GetServerInformation')) if i != 2], ['scootnotify', 'scoot', '1.3'], ''),
    ('`NotificationClosed` (§9.2.1)', 'expired, dismissed, evicted, and one held says nothing', reasons, [1, 2, 4, False], 'history_max = 1\n'),
    ('`ActionInvoked` (§9.2.2)', 'a click on a button, one on the body, and msg invoke', invoked, [True] * 3, ''),
    ('`ActivationToken` (§9.2.3)', 'before the action', token, ['ActivationToken', 'ActionInvoked', True], ''),
    ('`replaces_id` (§9.1.2)', "in place, its time anew; not another app's", replaced, [True, 2, 'two', True, True], ''),
    ('Ids (§9.1.2)', 'not 0, and none again after a restart', ids, [True, True], ''),
    ('`expire_timeout` (§9.1.2)', '-1, 0, 2 s and more than an hour, in tenths of a second', waits, [100, None, 20, 36000], POPUP),
    ('Urgency (§7)', 'low, normal, critical, critical with a time', urgent, [50, 100, None, 30], POPUP),
    ('Actions (§2)', 'four buttons without the default, and a resident stays', six, [['k0', 'k1', 'k2', 'k3'], True, True], ''),
    ('Body markup (§4)', 'tags off, words, alt and entities kept', markup, 'bold it un link pic odd <&A', ''),
    ('Icons and images (§5.1)', 'data over path over the icon, by the old names too', icons, ['own', 'path', '8x6', 'path', 'old', '5x4', 'own', 'path', None], POPUP),
    ('`image-data` (§5.2)', 'made smaller, and none that does not add up', small, ['128x64', None], ''),
    ('Hints (§8)', 'read, passed over, or taken for not there', hints, ['email.arrived', 'org.x.Mail', 'critical', 'normal', ''], ''),
    ('`transient` (§8)', 'not kept', transient, ['stays'], ''),
    ('Categories (§6), `desktop-entry` (§8)', 'a rule meets each', ruled, ['critical', 'critical'], RULES),
]


def quiet(h): i = h.tell(hints=[('urgency', 'y', 0)]); time.sleep(0.3); return [h.card(i), [(e['id'], e['open'], e['seen']) for e in h.kept()] == [(i, True, False)]]
def passes(h): i = h.tell(); c = h.shown(i); return [round((c['expires'] - c['shown']) / 100), h.why(i), [(e['id'], e['open'], e['seen']) for e in h.kept()] == [(i, False, False)]]
def loud(h): h.msg('dnd', 'on'); a, b, c = h.tell('n'), h.tell('c', app='b', hints=[('urgency', 'y', 2)]), h.tell('t', app='c', hints=[('urgency', 'y', 2)], wait=300); return [h.card(a), h.shown(b)['expires'], h.why(c), h.card(b) is not None]


URGENCY = {'low': (quiet, [None, True], ''), 'normal': (passes, [4, 1, True], 'timeout_normal_ms = 400\n'), 'critical': (loud, [None, None, 1, True], '')}


def keyed(h):
    """The center with two apps, walked by each key: what is in focus after it, by its place among the rows."""
    h.msg('dnd', 'on'); [h.tell(f'{a} {n}', app=a, acts=['x', 'X', 'y', 'Y']) for a in ('one', 'two', 'three') for n in range(4)]; h.msg('center', 'open'); h.until(lambda: (c := h.msg('center')).get('shown') and c.get('keyboard')); out = {}
    def at():
        c = h.msg('center')
        if not c['open']: return 'closed'
        f = c['focus']; rows = [[{k: v for k, v in t.items() if k not in ('rect', 'global', 'label')} for t in r['targets']] for r in c['rows']]
        return next(([i, r.index(f)] for i, r in enumerate(rows) if f in r), None), len(rows)
    def press(name, *keys):
        for k in keys: h.scoot('key', k); time.sleep(0.05)
        time.sleep(0.1); out[name] = at()
    out['at first'] = at(); press('down', 'Home', 'Down'); press('down again', 'Down'); press('up', 'Up'); press('end', 'End'); press('home', 'Home'); press('page down', 'Page_Down'); press('page up', 'Page_Up')
    press('entry', 'Home', 'Down', 'Down'); press('tab', 'Tab'); press('tabs', 'Tab', 'Tab'); press('tab over', 'Tab'); press('back', 'shift+Tab'); press('entry again', 'Home', 'Down', 'Down'); press('right', 'Right'); press('left', 'Left')
    n = len(h.kept()); press('delete', 'Delete'); out['fewer'] = n - len(h.kept()); press('group', 'Home', 'Down'); n = len(h.kept()); press('fold', 'space'); press('delete group', 'BackSpace'); out['fewer by a group'] = n - len(h.kept())
    press('act', 'Home', 'Down', 'Down', 'Tab', 'Return'); out['acted'] = [k for _, k in h.signals('ActionInvoked')]; h.msg('center', 'open'); h.until(lambda: h.msg('center').get('keyboard')); press('escape', 'Escape'); return out


# Which rows of the table of keys show in what, by what is in focus: [row, target], rows.
KEYS = {
    'Down / Up': lambda o: o['at first'][0] is None and o['down again'][0][0] == o['down'][0][0] + 1 and o['up'][0] == o['down'][0],
    'Tab / Shift+Tab': lambda o: (e := o['entry'][0]) and [o['tab'][0], o['tabs'][0], o['tab over'][0], o['back'][0]] == [[e[0], 1], [e[0], 3], [e[0] + 1, 0], [e[0], 3]],
    'Right / Left': lambda o: o['right'][0] == [o['entry'][0][0], 1] and o['left'][0] == o['entry'][0],
    'Home / End': lambda o: o['end'][0][0] == o['end'][1] - 1 and o['home'][0][0] == 0,
    'Page Down / Page Up': lambda o: o['page down'][0][0] == 5 and o['page up'][0][0] == 0,
    'Enter, Space': lambda o: o['fold'][1] < o['group'][1] and o['acted'] == ['x'],
    'Delete, Backspace': lambda o: o['fewer'] == 1 and o['fewer by a group'] >= 3,
    'Escape': lambda o: o['escape'] == 'closed',
}


def room(h):
    """Where a card stands on its surface, and how much the surface is larger than it: [left, above, right, below]."""
    i = h.tell(); h.shown(i); time.sleep(0.2); s = h.msg('stack'); x, y, w, t = s['cards'][0]['rect']; return [x, y, s['size'][0] - x - w, s['size'][1] - y - t]


def check(rust, blood, said, tell):
    pool = concurrent.futures.ThreadPoolExecutor(int(os.environ.get('SCENES_AT_ONCE', 12))); both = lambda *a: [pool.submit(done, p, *a) for p in (rust, blood)]; hand = read.ByHand('cards.py'); todo = []; walk = both(keyed)
    rows = {(s.page, s.key): s for s in said if s.kind == 'row' and s.page in (INDEX, HOW, CENTER)}
    def put(page, key, what, two, right): todo.append((rows[page, key], what, two, right)); hand.row(rows[page, key])
    for key, what, scene, want, config in SPEC: put(INDEX, key, what, both(scene, config), lambda g, want=want: g == want)
    for key, (scene, want, config) in URGENCY.items(): put(HOW, key, f'{key}: on screen, and when it goes', both(scene, config), lambda g, want=want: g == want)
    for key, right in KEYS.items(): put(CENTER, key, f'{key} in the center', walk, lambda g, right=right: isinstance(g, dict) and bool(right(g)))
    for s in said:
        if s.kind != 'row' or s.page != HOW: continue
        k = (read.codes(s.key) or [s.key])[0]
        if 'Room it needs' in s.cells:
            text = s.cells['Room it needs']; n = [int(x) for x in re.findall(r'(\d+) px', text)]; todo.append((s, f'the room of {k}: {text}', both(room, f'[effects]\nshadow = "{k}"\n'), lambda g, want=[0] * 4 if text == 'none' else n * 4 if len(n) == 1 else [n[1], n[0], n[1], n[2]]: g == want))
        elif s.under in ('Look layer', 'The look layer') or 'Element' in s.cells or k in ('solid', 'gradient', 'none', 'stripe', 'dot', 'badge', 'rounded', 'pill') or 'Does' in s.cells: tell(s, None, f'{k}: pictures, held against those of Rust by notify/notify-look.sh and notify-shapes.sh')
    tell(rows[INDEX, 'D-Bus activation'], None, 'a file of the packages')
    for s, what, two, right in todo:
        r, b = (f.result() for f in two); ok = right(b) if not isinstance(b, str) or not b.startswith('the scene') else False; tell(s, ok, what + ('' if ok else f': NOT SO: {str(b)[:600]}'), not str(r).startswith('the scene') and right(r))
        same = not re.search('the room|in the center', what) and r != b; same and tell(s, False, f'{what}, as in Rust: NOT SO: {str(r)[:200]} and here {str(b)[:200]}')
    hand.end(tell)
