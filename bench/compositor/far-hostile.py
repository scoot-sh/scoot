#!/usr/bin/env python3
"""Keymaps no keyboard has, one by one: does the compositor live, and how long
does everybody wait for it?

    far-hostile.py SCOOT [DAMAGED]

DAMAGED keymaps with random bytes changed come last (default 300)."""
import importlib.util, os, random, sys, time
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
import compositor_remote_scenes as far

def symbols(body): return b'xkb_keymap { xkb_keycodes { include "evdev" }; xkb_types { include "complete" }; xkb_compat { include "complete" }; xkb_symbols { ' + body + b' }; };'
def filled(one, n=(1 << 19) - 300): return one * (n // len(one))

MAPS = {
    'an ordinary one': far._map(),
    'two includes in half a mebibyte of nothing': far._map() + b' ' * ((1 << 19) - 300),
    '64 includes': symbols(b'include "us" ' * 60),
    '20000 includes': symbols(filled(b'include "us" ', 260000)),
    'one include of 50000 parts': symbols(b'include "' + filled(b'us+', 150000) + b'us"'),
    'half a mebibyte of keys': symbols(filled(b'key <AC01> {[a,b,c,d]};')),
    'half a mebibyte of brackets': symbols(b'key <AC01> { [ ' + filled(b'{') + b' ] };'),
    'a deep sum': symbols(b'x = ' + filled(b'(') + b'1;'),
    'half a mebibyte of minus': symbols(b'x = ' + filled(b'-') + b'1;'),
    'a key with 100000 symbols': symbols(b'key <AC01> { [ ' + filled(b'a,', 200000) + b'a ] };'),
    'a key with 5000 groups': symbols(b'key <AC01> { ' + filled(b'[a],', 20000) + b'[a] };'),
    '12000 kinds of keys': b'xkb_keymap { xkb_keycodes { include "evdev" }; xkb_types { ' + b''.join(b'type "T%d" { modifiers = Shift; };' % i for i in range(12000)) + b' }; xkb_compat { include "complete" }; xkb_symbols { include "us" }; };',
    '12000 keycodes': b'xkb_keymap { xkb_keycodes { minimum = 8; maximum = 4000000000; ' + b''.join(b'<K%d> = %d;' % (i % 4096, i * 1000 + 9) for i in range(12000)) + b' }; xkb_types { include "complete" }; xkb_compat { include "complete" }; xkb_symbols { key <K1> { [a] }; }; };',
    'a keycode far out': b'xkb_keymap { xkb_keycodes { minimum = 8; maximum = 4294967294; <A> = 4294967290; }; xkb_types { include "complete" }; xkb_compat { include "complete" }; xkb_symbols { key <A> { [a] }; }; };',
}

def start(scoot):
    w = talk.World(scoot, far.ON); return w, far._hands(w, keys=far._map())

def give(w, f, text, size=None):
    """How long another client waits meanwhile, in ms; None: it is gone."""
    far._give(f.k, text, size); t = time.time(); f.k.key(1, 30, 1); f.k.key(1, 30, 0); f.syncs = set(); cb = f.display.sync(); f.syncs.add(cb.label)
    while cb.label in f.syncs and not f.gone and time.time() < t + 60: f.hear(1)
    return None if f.gone or w.proc.poll() is not None else (time.time() - t) * 1000

def main():
    scoot = sys.argv[1]; sys.argv[1:] = [os.environ.get('MSG', scoot)]
    w, f = start(scoot); bad = 0
    def one(name, *a):
        nonlocal w, f, bad
        ms = give(w, f, *a)
        print(f'{name}: ' + ('THE COMPOSITOR IS GONE, ' + str(w.proc.wait(5)) if ms is None else f'{ms:.1f} ms'), flush=True)
        if ms is None: bad += 1; w.end(); w, f = start(scoot)
    for name, text in MAPS.items(): one(name, text)
    one('a file of 100 bytes that says 8 KB', far._map()[:100], 8192)
    one('one of 100 bytes that says 100 KB', far._map()[:100], 100_000)
    r = random.Random(4); worst = 0
    for i in range(int(os.environ.get('DAMAGED', 300))):
        t = bytearray(far._map() if i % 2 else far._own('a', 'b', 'Return'))
        for _ in range(r.randint(1, 6)):
            at = r.randrange(len(t))
            if r.random() < .5: t[at] = r.randrange(256)
            else: del t[at:at + r.randrange(20)]
        ms = give(w, f, bytes(t))
        if ms is None: print('damaged, GONE:', bytes(t)); bad += 1; w.end(); w, f = start(scoot)
        else: worst = max(worst, ms)
    print(f'damaged ones: {worst:.1f} ms at most'); print('memory:', [l for l in open(f'/proc/{w.proc.pid}/status') if 'VmRSS' in l][0].split()[1], 'KB')
    w.end(); sys.exit(1 if bad else 0)
main()
