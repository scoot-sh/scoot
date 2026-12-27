#!/usr/bin/env python3
"""twin-storm.py RUST BLOOD FIRST [COUNT]: plays the same random session to both
compositors and compares what every client knows after each step, what happened to it in
that step, the answers of the control socket and what is told there, and the picture.

A number is a session of 20 to 60 steps (twin_steps.py). After each step everybody waits
until nobody has more to hear (twin_state.py keeps what they heard). What may differ is
one of the functions of twin_wanted.py, each with its reason and never a whole kind of event.

A session that fails is shortened to the fewest steps that still fail in the same place,
and printed; KEEP=FILE keeps those as lines of JSON, and REPLAY=FILE plays such lines, and shortens them further.
SECONDS=N ends after that long, JOBS=N plays so many at once, WHOLE=1 does not shorten, SHORTEN=N does so for that long (30),
SHOW=1 counts the wanted differences, TALLY=1 says in how many sessions each place differed,
TRACE=WORDS prints what has one of these words in its name after each step, PICTURES=DIR keeps
both pictures of the last failure. Outputs come and go only when RUST is built with debug
assertions ($SCOOT_TEST_HOTPLUG); else those steps are left out. Ends with 1 if any session differed."""
import base64, collections, concurrent.futures, functools, hashlib, importlib.util, itertools, json, os, socket, struct, subprocess, sys, time, zlib

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import twin_state, twin_steps, twin_wanted
spec = importlib.util.spec_from_file_location('talk', HERE + '/compositor-talk.py'); talk = importlib.util.module_from_spec(spec); spec.loader.exec_module(talk)
KINDS = ('output', 'keyboard', 'workspace', 'lock', 'columns', 'switcher', 'toast', 'look')
SIZE = (640, 400)


@functools.lru_cache(400)
def pixels(png):
    """The colors of a PNG of 8 bits a channel, or its own words if it is none. Most steps leave the picture as it was."""
    if png[:8] != b'\x89PNG\r\n\x1a\n': return png
    at, data, head = 8, b'', None
    while at < len(png):
        n, kind = struct.unpack('>I4s', png[at:at + 8]); body = png[at + 8:at + 8 + n]; at += n + 12
        if kind == b'IHDR': head = struct.unpack('>IIBB', body[:10])
        elif kind == b'IDAT': data += body
    w, h, _, color = head; raw = zlib.decompress(data); bpp = {2: 3, 6: 4}[color]; row = w * bpp
    if {1, 2} >= (kinds := {raw[i * (row + 1)] for i in range(h)} - {0}) and kinds:
        # Each byte is told as the difference to the one on its left (1) or above (2).
        low, high, above, rows = (int.from_bytes(bytes([x]) * row) for x in (0x7f, 0x80, 0, 0)); rows = []
        for i in range(h):
            line = raw[i * (row + 1) + 1:(i + 1) * (row + 1)]; kind = raw[i * (row + 1)]
            if kind == 1:
                line = bytearray(line)
                for c in range(bpp): line[c::bpp] = bytes(x & 255 for x in itertools.accumulate(line[c::bpp]))
            now = int.from_bytes(line)
            if kind == 2: now = (now & low) + (above & low) ^ (now ^ above) & high
            above = now; rows.append(b'\0' + now.to_bytes(row))
        raw = b''.join(rows)
    elif kinds:
        return subprocess.run(['magick', 'png:-', '-alpha', 'off', '-depth', '8', 'rgb:-'], input=png, capture_output=True).stdout
    flat = b''.join(raw[i * (row + 1) + 1:(i + 1) * (row + 1)] for i in range(h))
    if bpp == 4: out = bytearray(w * h * 3); out[0::3], out[1::3], out[2::3] = flat[0::4], flat[1::4], flat[2::4]; flat = bytes(out)
    return flat


class Picture:
    """Equal when every color is; a difference says where and how far."""

    def __init__(self, png): self.png, self.raw, self.w = png, pixels(png), struct.unpack('>I', png[16:20])[0]
    def __eq__(self, x): return isinstance(x, Picture) and self.raw == x.raw
    def __str__(self): return f'{self.w} wide, {hashlib.sha256(self.raw).hexdigest()[:12]}'

    def only_in(self, x, allowed):
        """Whether every pixel that differs is where `allowed` says."""
        a, b, row = self.raw, x.raw, self.w * 3
        if len(a) != len(b) or self.w != x.w: return False
        for y in range(len(a) // row):
            p, q = a[y * row:(y + 1) * row], b[y * row:(y + 1) * row]
            if p != q and any(p[i:i + 3] != q[i:i + 3] and not allowed(i // 3, y) for i in range(0, row, 3)): return False
        return True

    def far(self, x):
        """(pixels, x, y, right, bottom, the most a channel is off, the two colors at the first)"""
        a, b, row = self.raw, x.raw, self.w * 3
        if len(a) != len(b) or self.w != x.w: return None
        n, l, t, r, u, most, first = 0, self.w, len(a) // row, -1, -1, 0, None
        for y in range(len(a) // row):
            p, q = a[y * row:(y + 1) * row], b[y * row:(y + 1) * row]
            if p == q: continue
            for i in range(0, row, 3):
                if p[i:i + 3] != q[i:i + 3]:
                    n += 1; at = i // 3; l, r, t, u = min(l, at), max(r, at), min(t, y), max(u, y); most = max(most, *(abs(c - d) for c, d in zip(p[i:i + 3], q[i:i + 3]))); first = first or (p[i:i + 3].hex(), q[i:i + 3].hex())
        return n, l, t, r, u, most, first


class Side(twin_steps.Room):
    def __init__(self, scoot, screens):
        w = talk.World(scoot, twin_steps.BASE, ['--outputs', str(screens)], {'SCOOT_TEST_HOTPLUG': '1'}, SIZE)
        w.plugged = self.plugged; w.pasted = None; self.everybody, self.once_ever, self.answer, self.ears = [], set(), None, {}
        super().__init__(w, twin_state.Knows)
        for k in KINDS:
            s = socket.socket(socket.AF_UNIX); s.connect(w.dir + '/s'); s.sendall((json.dumps({'type': 'subscribe', 'events': [k]}) + '\n').encode()); s.setblocking(False); self.ears[k] = [s, b'', {}]
        self.rest()

    def plugged(self, what):
        os.write(self.w.plug, what.encode()); before = self.w.ask(type='outputs'); end = time.time() + .4
        while self.w.ask(type='outputs') == before and time.time() < end: time.sleep(.01)

    def heard(self):
        """The last word of each kind on each output, and that it was said at all."""
        out = {}
        for k, ear in self.ears.items():
            try:
                while x := ear[0].recv(65536): ear[1] += x
            except BlockingIOError: pass
            *lines, ear[1] = ear[1].split(b'\n')
            for l in lines:
                e = json.loads(l); ear[2][e.get('type'), e.get('output', '') if not isinstance(e.get('output'), dict) else e['output'].get('id')] = e
            for (kind, o), e in ear[2].items(): out[f'ear of {k}: {kind} {o}'] = e
        return out

    def look(self):
        """Everything there is to compare once a step is done."""
        self.rest()
        # Rust sees what has come under a resting pointer when it moves next.
        if not self.within(*self.at): self.at = (5, 5)
        self.w.ask(type='pointer_move', x=self.at[0], y=self.at[1]); self.rest()
        now = {'compositor': 'up' if self.w.proc.poll() is None else 'gone'}
        for n, k in self.knows.items():
            now |= k.told()
            self.once_ever |= {(x.split(' ', 1)[1].split(':')[0], y[0]) for x, all in now.items() if x.endswith(': this step') for y in all}
        for ask in ('outputs', 'windows', 'keyboard', 'locked', 'switcher'):
            r = self.w.ask(type=ask); inner = r.get(ask, r)
            if isinstance(inner, list): now |= {f'ipc {ask} {x.get("id", i)} {f}': v for i, x in enumerate(inner) for f, v in x.items()} | {f'ipc {ask}': len(inner)}
            else: now[f'ipc {ask}'] = r
        for i, o in enumerate(self.w.ask(type='outputs')['outputs']):
            # Rust takes one in 16 ms.
            if i: time.sleep(.02)
            r = self.w.ask(type='screenshot', output=o['id'], cursor=False); data = r.get('png') or r.get('data')
            png = base64.b64decode(data) if data else b''
            now[f'picture {o["id"]}'] = Picture(png) if data else r.get('message')
        now |= self.heard()
        said = self.w.lines[:]; self.w.lines.clear()
        if said: now['refused'] = said
        if self.answer: now['reload'] = self.answer; self.answer = None
        if self.w.pasted is not None: now['pasted'] = self.w.pasted; self.w.pasted = None
        own = self.w.dir
        return {k: json.loads(json.dumps(v).replace(own, 'ITS FOLDER')) if own in str(v) else v for k, v in now.items()}

    def end(self):
        for e in self.ears.values(): e[0].close()
        self.w.end()
        for c in self.everybody:
            c.sock.close()
            for fd in c.fds: os.close(fd)


def play(rust, blood, screens, steps, count=None, idle=None):
    """The first step after which something differs that is not wanted, and what. `idle` takes the
    numbers of the steps that had nothing to do."""
    with concurrent.futures.ThreadPoolExecutor(2) as both:
        sides = list(both.map(lambda s: Side(s, screens), (rust, blood))); before = {}
        try:
            for i, step in enumerate([['start', 'nothing'], *steps]):
                played = list(both.map(lambda s: s.play(step), sides)); a, b = both.map(lambda s: s.look(), sides)
                found = twin_state.differences(a, b, twin_wanted.WANTED, sides[1])
                found = [(k, x, f'{y}: pixels, box, most, colors {x.far(y)}' if isinstance(x, Picture) and isinstance(y, Picture) else y, why) for k, x, y, why in found]
                if idle is not None and not any(played): idle.append(i - 1)
                if played[0] != played[1]: found.append(('played', *played, None))
                if count is not None:
                    for x in found:
                        if x[3]: count[x[3]] += 1
                if 'TRACE' in os.environ: print(i, step, *(f'\n    {k}: {a.get(k)} | {b.get(k)}' for k in sorted({*a, *b}) if any(w in k for w in os.environ['TRACE'].split(','))))
                bad = [x for x in found if not x[3]]
                if bad:
                    bad.append(('where the windows are', *({v: all.get(k[:-6] + 'rect') for k, v in all.items() if k.startswith('ipc windows') and k.endswith('app_id')} for all in (a, b)), None))
                    if 'PICTURES' in os.environ: [open(f'{os.environ["PICTURES"]}/{who} {k}.png', 'wb').write(v.png) for who, all in (('rust', a), ('blood', b)) for k, v in all.items() if isinstance(v, Picture)]
                    return i, bad
            return None
        except Exception as e:
            import traceback
            return i, [('the storm itself', type(e).__name__, traceback.format_exc()[-700:], None)]
        finally: list(both.map(lambda s: s.end(), sides))


def place(found): return {'where'} if len(found[1]) == 1 else {k.split(': this step')[0].split(' ')[0] + ' ' + ' '.join(''.join(c for c in w if not c.isdigit()) for w in k.split(' ')[1:]) for k, *_ in found[1] if not k.startswith('where')}


def shorten(rust, blood, screens, steps, found):
    """Leaves out what the difference does not need, larger pieces first."""
    steps, want, size = steps[:found[0]], place(found), max(1, found[0] // 2); end = min(time.time() + float(os.environ.get('SHORTEN', 30)), shorten.end)
    while size and time.time() < end:
        at = 0
        while at < len(steps) and time.time() < end:
            less = steps[:at] + steps[at + size:]; now = play(rust, blood, screens, less)
            if now and place(now) & want: steps, found = less[:now[0]], now
            else: at += size
        size //= 2
    return steps, found


shorten.end = 1e99


def one(rust, blood, seed, session=None):
    screens, steps = session or twin_steps.session(seed); steps = steps if one.plugs else [s for s in steps if s[1] != 'plug']; count = collections.Counter(); idle = []; found = play(rust, blood, screens, steps, count, idle)
    if found:
        # Without what did nothing, if it still fails: some hang on how long a session takes.
        steps = steps[:found[0]]; lean = [s for i, s in enumerate(steps) if i not in idle]; again = play(rust, blood, screens, lean) if idle else None
        if again and place(again) & place(found): steps, found = lean[:again[0]], again
        if not os.environ.get('WHOLE'): steps, found = shorten(rust, blood, screens, steps, found)
    return seed, screens, steps, found, count


def main():
    if len(sys.argv) < 4: sys.exit(__doc__)
    rust, blood, first, n = *sys.argv[1:3], int(sys.argv[3]), int((sys.argv[4:] or [1])[0]); end = time.time() + float(os.environ.get('SECONDS', 1e9))
    shorten.end = end + 15; talk.stopped.at_once(talk.World.drop)
    jobs = [(s, None) for s in range(first, first + n)]
    if 'REPLAY' in os.environ: jobs = [(x['seed'], (x['screens'], x['steps'])) for x in map(json.loads, open(os.environ['REPLAY']))]
    # A Rust program that knows no plugs plays without them, and says so.
    try: probe = Side(rust, 1); probe.plugged('+'); plugs = len(probe.w.ask(type='outputs')['outputs']) > 1; probe.end()
    except Exception as e: sys.exit(f'BAD  {rust} does not play: {type(e).__name__} {e}')
    if not plugs: print('without outputs that come and go: RUST was built without debug assertions')
    bad, done, wanted, tally = 0, 0, collections.Counter(), {}; keep = open(os.environ['KEEP'], 'a') if 'KEEP' in os.environ else None
    one.plugs = plugs
    def work(job): return one(rust, blood, *job) if time.time() < end else None
    with concurrent.futures.ThreadPoolExecutor(int(os.environ.get('JOBS', 1))) as pool:
        for r in pool.map(work, jobs):
            if r is None: continue
            seed, screens, steps, found, count = r; done += 1; wanted += count
            if not found: continue
            bad += 1
            for p in place(found): tally[p] = (tally.get(p, (0, seed))[0] + 1, tally.get(p, (0, seed))[1])
            print(f'DIFFERENT  session {seed}, {screens} screens, {len(steps)} steps, after the last:')
            for s in steps[:found[0]]: print('    ' + json.dumps(s))
            for k, a, b, _ in found[1][:7] + found[1][7:][-1:]: print(f'  {k}\n      rust  {str(a)[:700]}\n      blood {str(b)[:700]}')
            sys.stdout.flush()
            if keep: keep.write(json.dumps({'seed': seed, 'screens': screens, 'steps': steps, 'places': sorted(place(found))}) + '\n'); keep.flush()
    if os.environ.get('TALLY'): print('\n'.join(f'  {n} sessions: {w}, first in {s}' for (w, (n, s)) in sorted(tally.items(), key=lambda x: -x[1][0])))
    if os.environ.get('SHOW'): print('\n'.join(f'  wanted {n} times: {w}' for w, n in wanted.most_common()))
    print(f'{done} sessions, {bad} different'); sys.exit(1 if bad or not done else 0)


if __name__ == '__main__': main()
