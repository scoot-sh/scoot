#!/usr/bin/env python3
"""Night light on a card with a color matrix, which vkms has not: vkms-refuse.c
gives it one and says what it is set to.
    REFUSE_SO=refuse.so vkms-colors.py SCOOT
What it must be set to is what tty/ctm.rs reckons (the Rust compositor calls
the kernel by itself, past what is loaded before it). The ways to set a screen
are looked at as well: in one change, and when the card refuses that, as
before."""
import importlib.util, os, re, struct, sys, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.argv[2:2] = ['points']
spec = importlib.util.spec_from_file_location('storm', HERE + '/vkms-storm.py'); s = importlib.util.module_from_spec(spec); spec.loader.exec_module(s)
BLOOD = s.SCOOT


def ramp(size, white, bend=1.0): return b''.join(struct.pack(f'={size}H', *[round((i / (size - 1)) ** bend * w) for i in range(size)]) for w in white)


def stage(scoot, matrix, how='gpu', rules=()):
    s.SCOOT = scoot
    if matrix: os.environ['CTM'] = matrix
    try: w = s.Stage(how)
    finally: os.environ.pop('CTM', None)
    return w


def told(w, since=[0]):
    """What the card was told of colors since the last look."""
    time.sleep(0.15); all = [l.strip() for l in open(w.err.name, errors='replace') if re.match(r'  (matrix|table)\b', l)]; new = all[w.seen:] if hasattr(w, 'seen') else all; w.seen = len(all); return new


def night(scoot, matrix):
    """Every step, and what the card heard."""
    w = stage(scoot, matrix); out = []; by = s.Shm(w); by.draw(); w.still(); told(w)
    say = lambda what: out.append((what, told(w)))
    try:
        c = w.client('night'); m = c.bind('zwlr_gamma_control_manager_v1'); o = c.bind('wl_output'); g = m.get_gamma_control(o); c.sync(); size = c.value(g.label, 'gamma_size'); out.append(('size', size))
        def give(white, bend=1.0):
            fd = os.memfd_create('ramp'); os.write(fd, ramp(size, white, bend)); os.lseek(fd, 0, 0); g.set_gamma(fd); os.close(fd); c.sync(); w.still(); c.sync()
        give((65535, 40000, 20000)); say('warm'); give((65535, 65535, 65535)); say('white'); give((0, 1, 65534)); say('odd'); give((60000, 50000, 30000), 0.7); say('bent')
        w.tell_seat('away'); w.until('it does not let go', lambda: w.tell_seat('acked') == 'yes'); w.tell_seat('back'); time.sleep(0.3); by.draw(); w.still(); say('away and back')
        w.plug(False); time.sleep(0.2); w.plug(True); time.sleep(0.3); by.draw(); w.still(); c.sync(); say('unplugged and plugged')
        if ('failed' in [n for t, n, _ in c.got]): out.append(('the control failed', True))
        c.sock.close(); w.clients.remove(c); w.still(); say('it leaves')
        s.right(w, [], by, 'drawn')
    except (s.Wrong, OSError, ValueError, KeyError, RuntimeError) as e: out.append(('WRONG', repr(e)))
    code, said = w.ends(); out.append(('ends', code)); return out, said


bad = 0
def check(what, ok, more=''):
    global bad; bad += not ok; print(f"{what} | {'right' if ok else 'WRONG'} {more}", flush=True)


ours, said = night(BLOOD, 'only')
if os.environ.get('SHOW'): print(*ours, sep='\n')
steps = dict(ours); fixed = lambda *w: 'matrix %x %x %x, beside it 0' % tuple(((x << 32) + 32767) // 65535 for x in w); last = fixed(60000, 50000, 30000)
for name, want in (('warm', fixed(65535, 40000, 20000)), ('white', fixed(65535, 65535, 65535)), ('odd', fixed(0, 1, 65534)), ('bent', last), ('away and back', last), ('unplugged and plugged', last), ('it leaves', 'matrix none')): check(f'only a matrix, {name}', steps.get(name, [])[-1:] == [want], str(steps.get(name)))
check('only a matrix, the end', steps['ends'] == 0 and 'WRONG' not in steps and 'the control failed' not in steps, str(steps.get('WRONG', '')))
kept = [int(n) for n in re.findall('matrices kept: (\\d+)', said)]; check('of the matrices none stays that is not used', kept and max(kept) <= 1, str(kept))
both, _ = night(BLOOD, '1'); heard = [l for n, x in both if isinstance(x, list) for l in x]
check('a table and a matrix: never both', 'table' in heard and not any(l.startswith('matrix ') and l != 'matrix none' for l in heard) and not any(n == 'WRONG' for n, _ in both), str([x for n, x in both if n == 'WRONG'] or ''))
for how in ('gpu', 'cpu'):
    for k in range(9):  # The last time whatever is tried.
        w = stage(BLOOD, None, how); wrong = ''
        try:
            by = s.Shm(w); s.ready(w, [], by, 'drawn'); w.tell_seat('away'); w.until('it does not let go', lambda: w.tell_seat('acked') == 'yes'); w.no.map[:512] = bytes(512); w.no.n = 0; w.no.add(s.v.CHANGE, [22, 95, 16, 13][k % 4], [1, 2, 1 << 20][k // 4], [0, 1, 0][k // 4]); w.tell_seat('back'); time.sleep(0.4); s.right(w, [], by, 'drawn')
        except (s.Wrong, OSError, ValueError, RuntimeError) as e: wrong = repr(e)
        code, said = w.ends(); check(f'{how}, setting it is refused {k}', not wrong and code == 0, wrong)
        if wrong: print(said[-900:])
print(f'{bad} wrong'); sys.exit(bool(bad))
