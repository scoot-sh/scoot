#!/usr/bin/env python3
"""busbomb.py SCOOT SCOOTNOTIFY SCOOTBAR: hostile programs on a session bus of this
script's own, against the notifier and the bar. Needs dbus-daemon and SCOOT_TEST_FONTS."""
import subprocess, sys, time
import limits
from busworld import FONT, World, judge
from fakebus import V, Thing
SCOOT, NOTE, BAR = map(limits.held, sys.argv[1:4])
N = 'org.freedesktop.Notifications'; NP = '/org/freedesktop/Notifications'
def note(c, app='a', rep=0, icon='', summ='s', body='b', acts=(), hints=None, wait=False): return c.call(N, NP, N, 'Notify', 'susssasa{sv}i', (app, rep, icon, summ, body, list(acts), hints or {}, 0), wait=wait)
MARK = chr(0x301); R = ''.join(map(chr, [0x202e, 0x301, 0x200d, 0x1F469, 0x200d, 0x1F4BB, 0x628, 0x5d0, 0xe33]))
def img(w, h, stride, n, bits=8, ch=4): return {'image-data': V('(iiibiiay)', (w, h, stride, True, bits, ch, b'x' * n))}
NOTES = {
 'one': lambda c: note(c), '20000 cards': lambda c: [note(c, 'app%d' % (i % 3000), 0, '', 's%d' % i, 'b' * 200) for i in range(20000)],
 '20000 urgent cards': lambda c: [note(c, 'app%d' % i, 0, '', 's%d' % i, 'b' * 200, (), {'urgency': V('y', 2)}) for i in range(20000)],
 '1 card, 20000 times other words': lambda c: [note(c, 'a', 1, '', 's%d' % i, ('<b>x</b>&amp; ' * 700)[:8000]) for i in range(20000)],
 'body of 4 MB': lambda c: [note(c, body='<b>' * 1300000) for _ in range(10)], 'body of 40 MB': lambda c: note(c, body='x' * 40000000), 'no spaces': lambda c: [note(c, 'a%d' % i, body='W' * 8192) for i in range(200)], 'marks': lambda c: [note(c, 'a%d' % i, summ='a' + MARK * 500, body=R * 300) for i in range(200)], 'lines': lambda c: [note(c, 'a%d' % i, body=chr(10) * 8192) for i in range(200)],
 '200000 actions': lambda c: [note(c, acts=['k', 'l'] * 200000) for _ in range(5)], '100000 hints': lambda c: [note(c, hints={'h%d' % i: V('i', i) for i in range(100000)}) for _ in range(5)],
 'picture 700x700 x 200': lambda c: [note(c, 'p%d' % i, hints=img(700, 700, 2800, 1960000)) for i in range(200)], 'picture says too much': lambda c: [note(c, hints=img(*q)) for q in [(2147483647, 2147483647, 2147483647, 100), (-1, -1, -1, 0), (2048, 2048, 0, 100), (1, 2048, 2147483647, 100), (2147483647, 1, 4, 4), (0, 0, 0, 0), (2, 2, 8, 16, 16, 4), (2, 2, 6, 11, 8, 3), (2, 2, -8, 16)]],
 'pictures by path': lambda c: [note(c, 'q%d' % i, icon='/dev/zero' if i % 2 else 'file:///dev/tty', hints={'image-path': V('s', '/proc/self/environ')}) for i in range(500)], 'wrong types': lambda c: [note(c, hints={k: V('s', 'x' * 60000)}) for k in ('urgency', 'image-data', 'transient', 'resident', 'x', 'y', 'desktop-entry', 'category', 'sound-file', 'value')],
 'closes': lambda c: [c.call(N, NP, N, 'CloseNotification', 'u', (i,), wait=False) for i in range(50000)], 'questions': lambda c: [c.call(N, NP, N, 'GetCapabilities', wait=False) for i in range(50000)],
 'close and open': lambda c: [(note(c, 'z', 7, summ=str(i)), c.call(N, NP, N, 'CloseNotification', 'u', (7,), wait=False)) for i in range(20000)],
}
W = 'org.kde.StatusNotifierWatcher'; WP = '/StatusNotifierWatcher'; I = 'org.kde.StatusNotifierItem'; PL = 'org.mpris.MediaPlayer2.Player'; MP = '/org/mpris/MediaPlayer2'
def tray(n, props):
    def go(w):
        t = Thing(w.d + '/bus', {'/i%d' % i: {I: props} for i in range(n)}); t.menu = (0, {}, [])
        for i in range(n): t.call(W, WP, W, 'RegisterStatusNotifierItem', 's', ('/i%d' % i,), wait=False)
        time.sleep(1); return t
    return go
base = {'Id': V('s', 'i'), 'Status': V('s', 'Active'), 'Category': V('s', 'x'), 'Title': V('s', 't'), 'IconName': V('s', ''), 'Menu': V('o', '/m'), 'ItemIsMenu': V('b', False)}
def px(l): return {**base, 'IconPixmap': V('a(iiay)', l)}
def storm(props, member, n=20000):
    def go(w):
        t = tray(8, props)(w); [t.signal('/i%d' % (i % 8), I, member) for i in range(n)]; return t
    return go
def flap(w):
    for i in range(1500):
        t = w.conn(); t.own('org.kde.StatusNotifierItem-%d-1' % i); t.call(W, WP, W, 'RegisterStatusNotifierItem', 's', ('org.kde.StatusNotifierItem-%d-1' % i,), wait=False); t.close()
def players(meta, n=1, times=1):
    def go(w):
        out = []
        for k in range(n):
            t = Thing(w.d + '/bus', {MP: {PL: {'PlaybackStatus': V('s', 'Playing'), 'Metadata': V('a{sv}', meta), 'CanPlay': V('b', True)}, 'org.mpris.MediaPlayer2': {'Identity': V('s', 'x')}}}); t.own('org.mpris.MediaPlayer2.p%d' % k); out.append(t)
        time.sleep(.3)
        for i in range(times): out[0].set(MP, PL, Metadata=V('a{sv}', {**meta, 'xesam:title': V('s', 't%d' % i)}))
        return out
    return go
BARS = {
 'tray: one': tray(1, base), 'tray: 5000 items of one program': tray(5000, base), 'tray: 256x256 icons': tray(8, px([(256, 256, b'x' * 262144)] * 3)), 'tray: icon sizes that lie': tray(8, px([(2147483647, 2147483647, b'x'), (-1, -1, b''), (0, 0, b''), (256, 256, b'x'), (65536, 65536, b'x' * 4), (1, 100000, b'x' * 400000)])),
 'tray: 50000 pixmaps': tray(4, px([(1, 1, b'abcd')] * 50000)), 'tray: 60000 properties': tray(4, {**base, **{'P%d' % i: V('i', 1) for i in range(30000)}}), 'tray: long words': tray(8, {**base, 'Title': V('s', R * 20000), 'IconName': V('s', '../' * 20000)}), 'tray: icon paths': tray(8, {**base, 'IconName': V('s', '/dev/zero'), 'IconThemePath': V('s', '/proc/self')}),
 'tray: new icon storm': storm(px([(64, 64, b'x' * 16384)]), 'NewIcon'), 'tray: new title storm': storm(base, 'NewTitle'), 'tray: names come and go': flap,
 'media: plain': players({}), 'media: 100 players': players({}, 100), 'media: title storm': players({}, 1, 20000), 'media: long title': players({'xesam:title': V('s', R * 15000), 'xesam:artist': V('as', ['x' * 100] * 3000)}, 3), 'media: 30000 entries': players({'k%d' % i: V('i', 1) for i in range(30000)}, 3), 'media: 1 MB titles': players({'xesam:title': V('s', 'W' * 1100000)}, 2, 50),
}
def played(prog, conf, go, f, conn):
    w = World(SCOOT, [prog, 'daemon', '--font', FONT], conf)
    try:
        c = w.conn() if conn else w; k = go(c); time.sleep(.3); faults, text = judge(w, f)
        if conn:
            shown = subprocess.run([prog, 'msg', 'stack'], env=w.env, capture_output=True, text=True, timeout=5).stdout; text += f', {shown.count(chr(34) + "id" + chr(34))} cards'; c.close()
        else:
            things = k if isinstance(k, list) else [k] if k else []; asked = sum(len(x.calls) for x in things); text += f', asked {asked} times'
            # What nobody asked for was not read, and shows nothing.
            if things and not asked: faults.append('the bar asked for nothing')
            for x in things: x.close()
        return faults, text
    finally: w.close()
for name, go in NOTES.items(): limits.case(name, lambda: played(NOTE, '', go, lambda c: c.call(N, NP, N, 'GetServerInformation'), True))
for name, go in BARS.items(): limits.case(name, lambda: played(BAR, 'left = ["media"]\nright = ["tray", "clock"]\n', go, lambda c: c.call(W, WP, 'org.freedesktop.DBus.Properties', 'Get', 'ss', (W, 'ProtocolVersion')), False))
limits.finish()
