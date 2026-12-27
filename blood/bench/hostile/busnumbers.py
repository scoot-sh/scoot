#!/usr/bin/env python3
"""busnumbers.py BIN: every number and length that a bus brings, at the ends of its type,
to the notifier, the bar, the portal, the locker and scoot in the folder BIN, on buses of
this script's own. Needs dbus-daemon, SCOOT_TEST_FONTS and in BIN bench/probes/lock-check,
the locker without PAM."""
import itertools, math, os, socket, struct, subprocess, sys, time
import limits
from busworld import FONT, World, judge
from fakebus import PROPS, Conn, Thing, V
BIN = os.path.abspath(sys.argv[1]) + '/'
SCOOT, NOTE, BAR, PORTAL, LOCKER = (limits.held(BIN + x) for x in ('scoot', 'scootnotify', 'scootbar', 'scoot-globalshortcuts-portal', 'lock-check'))

I32, U32 = (-2 ** 31, -1, 0, 1, 2 ** 31 - 1), (0, 1, 2 ** 31, 2 ** 32 - 1)
ENDS = {'y': (0, 1, 2, 127, 128, 255), 'n': (-2 ** 15, -1, 0, 1, 2 ** 15 - 1), 'q': (0, 1, 2 ** 15, 2 ** 16 - 1), 'i': I32, 'u': U32,
        'x': (-2 ** 63, -1, 0, 1, 2 ** 63 - 1), 't': (0, 1, 2 ** 63, 2 ** 64 - 1), 'b': (False, True),
        'd': (0.0, -0.0, 1.0, -1.0, 5e-324, 1.8e19, 9.3e18, -9.3e18, 1.7e308, -1.7e308, math.inf, -math.inf, math.nan)}
EVERY = [V(t, x) for t, all_ in ENDS.items() for x in all_]
# A list says its own length, which the bus checks; that it is empty or odd is up to the sender.
LISTS = [V('a' + t, all_ if t != 'y' else bytes(all_)) for t, all_ in ENDS.items() if t != 'b'] + [V('a' + t, []) for t in 'nqiuxtd'] + [V('ay', b'')]

N, NP = 'org.freedesktop.Notifications', '/org/freedesktop/Notifications'
def note(c, rep=0, hints=None, stay=0, wait=False, app='a'): return c.call(N, NP, N, 'Notify', 'susssasa{sv}i', (app, rep, '', 's', 'b', [], hints or {}, stay), wait=wait)
def first(c):
    """The number of a card on the screen: what replaces it is shown, however fast it comes."""
    return note(c, 0, wait=True)[0]
def hinted(c):
    i = first(c)
    for k in ('urgency', 'value', 'x', 'y', 'transient', 'resident', 'image-data', 'image_data', 'icon_data', 'image-path', 'category', 'suppress-sound', 'sound-file', 'sender-pid'):
        for v in EVERY + LISTS: note(c, i, {k: v})
def ids(c):
    i = first(c)
    for stay in I32 + (-2, 1000, 86400001): note(c, i, {}, stay)
    for stay in I32 + (-2, 1000, 86400001): note(c, 0, {'urgency': V('y', stay % 3)}, stay)
    for rep, stay in itertools.product(U32 + (2 ** 32 - 2,), I32): note(c, rep, {}, stay); note(c, rep, {'transient': V('b', True)}, stay, app='b')
    for i in U32 + (2 ** 32 - 2,): c.call(N, NP, N, 'CloseNotification', 'u', (i,), wait=False)
    got = note(c, 2 ** 32 - 1, wait=True)
    if not isinstance(got, list): raise RuntimeError(f'the last one was not taken: {got!r}')
def pictures(c):
    i = first(c)
    sides = (-2 ** 31, -1, 0, 1, 2, 4096, 65536, 2 ** 31 - 1)
    for w, h, stride in itertools.product(sides, sides, sides + (4, 8, 2 ** 30)):
        for ch, bits in ((4, 8), (3, 8)): note(c, i, {'image-data': V('(iiibiiay)', (w, h, stride, ch == 4, bits, ch, b'x' * 64))})
    for bits, ch in itertools.product(I32 + (3, 4, 8, 16, 32), repeat=2):
        for n in (0, 1, 15, 16, 17): note(c, i, {'image-data': V('(iiibiiay)', (2, 2, 8, True, bits, ch, b'x' * n))})
    for w, h in ((4096, 1), (1, 4096), (4095, 3), (2, 2)): note(c, i, {'image-data': V('(iiibiiay)', (w, h, w * 4, True, 8, 4, b'x' * (w * h * 4)))})

MP, PL, IT, IP = '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player', 'org.kde.StatusNotifierItem', '/StatusNotifierItem'
W, WP = 'org.kde.StatusNotifierWatcher', '/StatusNotifierWatcher'
def bar(w, *words): return subprocess.run([BAR, 'msg', *words], env=w.env, capture_output=True, text=True, timeout=5).stdout
def shows(w, text):
    """Waits for the bar to say so: it read all that came before."""
    end = time.time() + 5
    while text not in bar(w, 'query'):
        if time.time() > end: raise RuntimeError(f'the bar never shows {text!r}: {bar(w, "query")[:600]}')
        time.sleep(.05)
def media(w):
    t = Thing(w.d + '/bus', {MP: {PL: {'PlaybackStatus': V('s', 'Playing'), 'Metadata': V('a{sv}', {'xesam:title': V('s', 'first')})}}}); t.own('org.mpris.MediaPlayer2.p'); shows(w, 'first')
    for v in EVERY + LISTS:
        for k in ('Position', 'Volume', 'Rate', 'MinimumRate', 'MaximumRate', 'PlaybackStatus', 'CanGoNext', 'CanGoPrevious', 'CanControl', 'Metadata'): t.changed(MP, PL, {k: v})
        t.changed(MP, PL, {'Metadata': V('a{sv}', {'xesam:title': V('s', 'x'), **{k: v for k in ('mpris:length', 'mpris:trackid', 'xesam:trackNumber', 'xesam:userRating', 'xesam:autoRating')}})})
        t.changed(MP, PL, {'Metadata': V('a{sv}', {'xesam:title': v, 'xesam:artist': v})})
    for x in ENDS['x']: t.signal(MP, PL, 'Seeked', 'x', (x,))
    # And as it says when it is asked.
    t.set(MP, PL, Position=V('x', 2 ** 63 - 1), Volume=V('d', math.nan), CanControl=V('b', True), CanGoNext=V('b', True), PlaybackStatus=V('s', 'Playing'), Metadata=V('a{sv}', {'xesam:title': V('s', 'last'), 'mpris:length': V('x', -2 ** 63)}))
    shows(w, 'last')
    return [t]

def tray(w, k, props, serve=None):
    """An item of a program of its own, asked by the bar."""
    t = Thing(w.d + '/bus', {IP: {IT: {'Id': V('s', 'i'), 'Status': V('s', 'Active'), 'Title': V('s', 't%d' % k), **props}}})
    if serve: t.serve = lambda *a: serve(*a) or t.answer(*a)
    t.call(W, WP, W, 'RegisterStatusNotifierItem', 's', (IP,))
    return t
def trays(w, all_):
    """An item for each, 20 at once: the bar takes 32."""
    for at in range(0, len(all_), 20):
        here = [tray(w, at + i, x) for i, x in enumerate(all_[at:at + 20])] + [tray(w, 9000 + at, {})]
        shows(w, f't{9000 + at}')
        for t in here: t.close()
def items(w):
    keys = ('WindowId', 'Status', 'Title', 'IconName', 'IconPixmap', 'OverlayIconPixmap', 'AttentionIconPixmap', 'ToolTip', 'Menu', 'ItemIsMenu', 'IconThemePath')
    trays(w, [{k: v for k in keys} for v in EVERY + LISTS])
def icons(w):
    sides = I32 + (2, 64, 65, 255, 256, 257, 65536)
    lie = [(a, b, b'x' * n) for a, b in itertools.product(sides, sides) for n in (0, 4, 16)]
    trays(w, [{'IconPixmap': V('a(iiay)', lie[i:i + 60]), 'ToolTip': V('(sa(iiay)ss)', ('', lie[i:i + 60], 'a', 'b'))} for i in range(0, len(lie), 60)])
    true = [(a, b, b'\x80' * (a * b * 4)) for a, b in itertools.product((1, 2, 64, 65, 255, 256), repeat=2)]
    trays(w, [{'IconPixmap': V('a(iiay)', [one])} for one in true])
MENU = 'com.canonical.dbusmenu'
def menus(w):
    asked = []
    def serve(path, interface, member, args, sender):
        if interface != MENU: return None
        asked.append((member, args[0]))
        if member == 'AboutToShow': return 'b', (True,)
        if member != 'GetLayout': return '', ()
        rows = [(i, {'label': V('s', f'row {i}'), 'toggle-type': V('s', 'checkmark'), 'toggle-state': V('i', s), 'children-display': V('s', 'submenu' if i % 2 else '')}, []) for i in I32 + (2, -2) for s in I32]
        rows += [(9, {k: v for k in ('label', 'enabled', 'visible', 'toggle-state', 'type', 'icon-data', 'shortcut', 'children-display')}, []) for v in (EVERY + LISTS)[len(asked) % 40:][:20]]
        return 'u(ia{sv}av)', (U32[len(asked) % 4], (args[0], {}, [V('(ia{sv}av)', r) for r in rows]))
    t = tray(w, 1, {'Menu': V('o', '/m'), 'ItemIsMenu': V('b', True)}, serve); shows(w, 't1')
    for turn in range(3):
        bar(w, 'invoke', 'tray', 'menu', '0'); time.sleep(.2)
        for r, p in itertools.product(U32, I32): t.signal('/m', MENU, 'LayoutUpdated', 'ui', (r, p))
        for i in I32: t.signal('/m', MENU, 'ItemActivationRequested', 'iu', (i, 2 ** 32 - 1))
        t.signal('/m', MENU, 'ItemsPropertiesUpdated', 'a(ia{sv})a(ias)', ([(i, {'toggle-state': V('i', i)}) for i in I32], [(i, ['label']) for i in I32]))
        for i in (*I32, 2, -2, 2 ** 31, 2 ** 32, -2 ** 63, 2 ** 63 - 1, 2 ** 64): bar(w, 'invoke', 'tray', 'menu-drill', str(i)); time.sleep(.03)
        for _ in range(3): bar(w, 'invoke', 'tray', 'menu-back')
        bar(w, 'invoke', 'tray', 'menu', '0'); time.sleep(.2)
        bar(w, 'invoke', 'tray', 'menu-select', str((-2 ** 31, 2, 0)[turn])); time.sleep(.1)
    for i in (*I32, 2 ** 32, 2 ** 63 - 1, -2 ** 63): bar(w, 'invoke', 'tray', 'menu', str(i))
    for want in (('GetLayout', 0), ('GetLayout', 2 ** 31 - 1), ('GetLayout', -1), ('Event', -2 ** 31)):
        if want not in asked: raise RuntimeError(f'the bar never sent {want}, only {sorted(set(asked))}')
    return [t]

HCI, AD, DV, BT = '/org/bluez/hci0', 'org.bluez.Adapter1', 'org.bluez.Device1', 'org.bluez.Battery1'
def bluez(w):
    def device(k, v): return {DV: {'Name': V('s', 'n%d' % k), 'Alias': V('s', 'n%d' % k), 'Connected': V('b', True), **{x: v for x in ('RSSI', 'TxPower', 'Class', 'Appearance', 'ManufacturerData', 'AdvertisingFlags')}}, BT: {'Percentage': v}}
    b = Thing(w.d + '/system', {HCI: {AD: {'Powered': V('b', True), **{x: V('u', 2 ** 32 - 1) for x in ('Class', 'DiscoverableTimeout', 'PairableTimeout')}}}, **{HCI + '/dev_%d' % k: device(k, v) for k, v in enumerate(EVERY + LISTS)}})
    b.own('org.bluez'); shows(w, 'n0')
    first = HCI + '/dev_0'
    for v in EVERY + LISTS:
        for k in ('RSSI', 'TxPower', 'Class', 'Connected', 'Name', 'Alias'): b.changed(first, DV, {k: v})
        for k in ('Powered', 'Class', 'DiscoverableTimeout'): b.changed(HCI, AD, {k: v})
        b.changed(first, BT, {'Percentage': v}); b.signal('/', 'org.freedesktop.DBus.ObjectManager', 'InterfacesAdded', 'oa{sa{sv}}', (HCI + '/dev_new', device(5, v)))
    for x in range(256): b.set(first, BT, Percentage=V('y', x))
    for k in list(b.objects)[2:]: b.changed(k, DV, {'Connected': V('b', False)})
    b.set(HCI, AD, Powered=V('b', True)); b.set(first, DV, Connected=V('b', True), Alias=V('s', 'last'), Name=V('s', 'last')); shows(w, 'last'); shows(w, '255')
    return [b]

LOGIN, LP = 'org.freedesktop.login1', '/org/freedesktop/login1'
MANAGER = LOGIN + '.Manager'
def power(w):
    left = iter(EVERY + LISTS); c = w.conn(lambda p, i, m, a, s: (lambda v: (v.sig, (v.value,)))(next(left, V('s', 'yes'))), 'system'); c.own(LOGIN)
    for _ in range(40):
        bar(w, 'invoke', 'power', 'popup'); time.sleep(.02)
    if not any(x[2] == 'CanSuspend' for x in c.calls): raise RuntimeError('the bar asked logind nothing')
    return [c]
def said(w, what):
    s = socket.socket(socket.AF_UNIX); s.settimeout(5); s.connect(w.d + '/ipc.sock'); s.sendall(what.encode() + b'\n'); d = b''
    while not d.endswith(b'\n'):
        more = s.recv(4096)
        if not more: break
        d += more
    s.close(); return [d]
def sleep(w):
    """logind as scoot asks it, anew for each value of its longest delay."""
    now, got = [None], []
    def serve(path, interface, member, args, sender):
        if member == 'Get': got.append(now[0]); return 'v', (now[0],)
        if member == 'Inhibit': ours, theirs = os.pipe(); os.close(ours); return 'h', (0,), (theirs,)
        if member == 'ListInhibitors': return 'a(ssssuu)', ([('sleep', 'x', 'y', 'delay', u, p) for u in U32 for p in U32],)
        if member.startswith('GetSession'): return 'o', (LP + '/session/_31',)
        return LOGIN + '.No'
    c = w.conn(serve, 'system', True)
    for v in EVERY + LISTS:
        now[0] = v; n = len(got); c.own(LOGIN); end = time.time() + 5
        while len(got) == n:
            if time.time() > end: raise RuntimeError('scoot asked for no delay')
            time.sleep(.002)
        # With the largest and the smallest a sleep is timed.
        for falls in (True, False): c.signal(LP, MANAGER, 'PrepareForSleep', 'b', (falls,))
        for sig, x in (('u', 2 ** 32 - 1), ('t', 2 ** 64 - 1), ('d', math.nan)): c.signal(LP, MANAGER, 'PrepareForSleep', sig, (x,))
        c.release(LOGIN)
    return [c]

G, GP, GN = 'org.freedesktop.impl.portal.GlobalShortcuts', '/org/freedesktop/portal/desktop', 'org.freedesktop.impl.portal.desktop.scoot'
def portal(w):
    c = w.conn(); k = 0
    for v in EVERY + LISTS:
        k += 1; odd = {'handle_token': v, 'session_handle_token': v}
        c.call(GN, GP, G, 'CreateSession', 'oosa{sv}', (f'/r/{k}', f'/s/{k}', 'org.a', odd))
        got = c.call(GN, GP, G, 'BindShortcuts', 'ooa(sa{sv})sa{sv}', (f'/r/{k}', f'/s/{k}', [(f'id{k}', {'description': v, 'preferred_trigger': v})], '', odd))
        if not isinstance(got, list): raise RuntimeError(f'no shortcut with {v}: {got!r}')
        c.call(GN, GP, G, 'ConfigureShortcuts', 'osa{sv}', (f'/s/{k}', '', {'activation_token': v})); c.call(GN, GP, PROPS, 'Set', 'ssv', (G, 'version', v))
        c.call(GN, f'/s/{k}', 'org.freedesktop.impl.portal.Session', 'Close')
    return [c]

A, ROOT = 'org.a11y.atspi.', '/org/a11y/atspi/accessible/'
ASKS = [('Accessible', 'GetChildAtIndex', 'i')] + [('Text', m, s) for m, s in (('GetText', 'ii'), ('GetCharacterAtOffset', 'i'), ('GetStringAtOffset', 'iu'), ('GetTextAtOffset', 'iu'), ('GetTextBeforeOffset', 'iu'), ('GetTextAfterOffset', 'iu'), ('GetSelection', 'i'), ('GetAttributes', 'i'), ('GetAttributeRun', 'ib'), ('GetCharacterExtents', 'iu'), ('GetRangeExtents', 'iiu'), ('GetOffsetAtPoint', 'iiu'), ('SetCaretOffset', 'i'), ('SetSelection', 'iii'), ('AddSelection', 'ii'), ('RemoveSelection', 'i'))]
ASKS += [('Component', m, s) for m, s in (('Contains', 'iiu'), ('GetAccessibleAtPoint', 'iiu'), ('GetExtents', 'u'), ('SetSize', 'ii'), ('ScrollToPoint', 'uii'))]
def reader(w):
    """A screen reader that asks the locker, which holds a password of four letters."""
    apps = w.apps = []
    def serve(path, interface, member, args, sender):
        if member == 'GetAddress': return 's', ('unix:path=' + w.d + '/bus',)
        if member == 'Embed': apps.append(sender); return '(so)', ((c.name, ROOT + 'root'),)
        if member == 'GetRegisteredEvents': return 'a(ss)', ([(c.name, 'object:'), (c.name, 'window:')],)
        if member.startswith('NotifyListeners'): return 'b', (False,)
        return '', ()
    c = w.conn(serve); c.own('org.a11y.atspi.Registry'); c.own('org.a11y.Bus')
    w.p = w.start([LOCKER, '--font', FONT]); w.until(lambda: apps and b'true' in said(w, '{"type":"locked"}')[0]); time.sleep(.5)
    said(w, '{"type":"type","text":"four"}'); time.sleep(.3); app, held = apps[0], 0
    for node in ('root', *map(str, range(1, 9)), '0', '65535', '65536', '4294967296', '18446744073709551616'):
        for interface, member, sig in ASKS:
            for given in itertools.product(*(ENDS[t] for t in sig)):
                got = c.call(app, ROOT + node, A + interface, member, sig, given)
                if got is None: raise RuntimeError(f'no answer to {member}{given} of {node}')
                if member == 'GetText' and isinstance(got, list): held = max(held, len(got[0]))
        for v in EVERY + LISTS:
            if c.call(app, ROOT + node, PROPS, 'Set', 'ssv', (A + 'Application', 'Id', v)) is None: raise RuntimeError(f'no answer to Id = {v}')
            if isinstance(got := c.call(app, ROOT + node, PROPS, 'GetAll', 's', (A + 'Application',)), type(None)): raise RuntimeError('no answer to GetAll')
    if not held: raise RuntimeError('no node had a text')
    return [c]

def played(words, go, ask, bars='', scoots='', system=False, more=None):
    w = World(SCOOT, words, bars, scoots, system, more); things = []
    try: things = go(w) or []; time.sleep(.3); return judge(w, ask(w))
    except Exception:
        # That it died is the news, not what the case then waited for.
        if w.p.poll() is None: raise
        return judge(w, None)
    finally:
        for t in things: t.close()
        w.close()
def noted(go):
    def run(w): c = w.conn(); go(c); return [c]
    return lambda: played([NOTE, 'daemon', '--font', FONT], run, lambda w: lambda c: c.call(N, NP, N, 'GetServerInformation'))
def barred(go, modules, system=False): return lambda: played([BAR, 'daemon', '--font', FONT], go, lambda w: lambda c: c.call(W, WP, PROPS, 'Get', 'ss', (W, 'ProtocolVersion')), f'left = {modules}\nright = ["tray"]\n', '', system)
CASES = {
 'notify: hints': noted(hinted), 'notify: ids and times': noted(ids), 'notify: pictures': noted(pictures),
 'media': barred(media, '["media"]'), 'tray: items': barred(items, '[]'), 'tray: icons': barred(icons, '[]'), 'tray: menus': barred(menus, '[]'),
 'bluetooth': barred(bluez, '["bluetooth"]', True), 'power': barred(power, '["power"]', True),
 'sleep': lambda: played([], sleep, lambda w: lambda c: said(w, '{"type":"locked"}'), '', '[lock]\ncommand = ["true"]\n', True, {'SCOOT_TEST_LOGIND': '1'}),
 'portal': lambda: played([PORTAL], portal, lambda w: lambda c: c.call(GN, GP, PROPS, 'Get', 'ss', (G, 'version'))),
 'reader': lambda: played([], reader, lambda w: lambda c: c.call(w.apps[0], ROOT + 'root', A + 'Accessible', 'GetRole')),
}
for name, play in CASES.items(): limits.case(name, play)
limits.finish()
