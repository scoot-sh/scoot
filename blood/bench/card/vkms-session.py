#!/usr/bin/env python3
"""A whole session on the kernel's pretended card, the same with Blood and Rust,
drawn by the CPU and by the GPU: windows, a bar and a menu, another terminal and
back, the plug, another mode and scale, fullscreen, a lock, a dark screen, and
the end. What programs are told, where windows are, what the card shows (read by
another program), and what is left on the card afterwards must be the same.
    REFUSE_SO=refuse.so vkms-session.py RUST_SCOOT BLOOD_SCOOT
Needs what vkms-storm.py needs, and the machine's udev for Rust to hear of the plug."""
import difflib, hashlib, importlib.util, os, re, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); os.environ['BESIDE'] = '1'; rust, blood = sys.argv[1:3]; sys.argv[1:] = [rust, 'points']
spec = importlib.util.spec_from_file_location('storm', HERE + '/vkms-storm.py'); s = importlib.util.module_from_spec(spec); spec.loader.exec_module(s)
from compositor_scenes import _known_lock
from compositor_plug_scenes import _all, _bars, _hung, _known_plugs, _lock, _met, _program, _window


class Session(s.Stage):
    machine = property(lambda self: self)  # It has connectors: a plug is one here.

    def __init__(self, scoot, how): s.SCOOT = scoot; super().__init__(how); self.here = True

    def card(self):
        """What the card shows, once it holds still."""
        end = time.time() + 2
        while True:
            try: p, facts = self.screen()
            except (ValueError, IndexError): return None
            if facts['still'] and facts['kernel agrees'] or time.time() > end: return p
            time.sleep(0.05)

    def still(self, quiet=200): return super().still(quiet) if self.proc.poll() is None else None

    def screens(self, what):
        p = self.card(); self.note('on the card', p and hashlib.sha256(p).hexdigest()[:16])
        if p and self.here:
            far = s.v.apart(p, self.pixels(cursor=True))
            if far[1] > (3 if self.how == 'gpu' else 0): self.note('from the screenshot', far)

    def leave(self):
        self.tell_seat('away'); self.until('it does not let go of the seat', lambda: self.tell_seat('acked') == 'yes'); self.here = False
        self.tell_seat('other'); time.sleep(0.1); p = self.card(); self.note('the other one', p and hashlib.sha256(p).hexdigest()[:16])

    def come(self): self.tell_seat('leave'); self.note('back', self.tell_seat('back')); self.here = True; time.sleep(0.2)

    def wire(self, there): self.plug(there); time.sleep(0.4); _met(self)

    def config(self, more):
        open(self.dir + '/config/scoot/config.toml', 'w').write(s.CONFIG + more); r = subprocess.run([self.scoot, 'msg', 'reload'], env=dict(os.environ, SCOOT_SOCKET=self.dir + '/s'), capture_output=True, text=True); self.note('reload', r.returncode); time.sleep(0.3)


def session(w):
    _known_plugs(w); _known_lock(w)
    w.known('^locker: wl_keyboard1.leave', 'Blood tells a lock surface that goes nothing more'); w.known('^ended with (143|0)$', 'Rust has no handler for SIGTERM (RUST-BUGS.md, S23)')
    name = w.ask(type='outputs')['outputs'][0]['name']; a = _program(w, 'a'); _bars(w); _window(w, a, 'one'); two = _window(w, a, 'two'); p = _hung(w, a, two); _all(w, 'a menu')
    w.leave(); w.come(); _all(w, 'away and back')
    w.leave(); _window(w, a, 'three'); w.key('a'); w.come(); _all(w, 'a window that came meanwhile')
    w.wire(False); _all(w, 'no plug'); w.wire(True); _all(w, 'the plug is back')
    for size in ('1280x800', '640x480'): w.config(f'[[outputs]]\nname = "{name}"\nmode = "{size}"\n'); _all(w, size)
    w.config(''); out = w.ask(type='outputs')['outputs'][0]['id']; w.ask(type='output_scale', output=out, scale=1.5)
    # Rust leaves the pointer on the logical place it had, on another pixel then (RUST-BUGS.md).
    w.move(200, 200); _all(w, 'at 1.5'); w.ask(type='output_scale', output=out, scale=1); w.move(400, 300); _all(w, 'at 1')
    two.top.set_fullscreen(None); _all(w, 'fullscreen'); w.leave(); w.come(); _all(w, 'fullscreen, away and back'); w.wire(False); w.wire(True); _all(w, 'fullscreen, the plug out and in')
    c = _lock(w); _all(w, 'locked'); w.leave(); w.key('b'); w.come(); _all(w, 'locked, away and back'); w.wire(False); w.note('locked', w.ask(type='locked')); w.wire(True); w.key('c'); _all(w, 'locked, the plug out and in')
    w.ask(type='output_power', output=out, powered=False); time.sleep(0.2); _all(w, 'dark'); w.ask(type='output_power', output=out, powered=True); time.sleep(0.2); _all(w, 'light')
    c.lock.unlock_and_destroy(); [c.left(n) for n in list(c.panes)]; c.met = lambda n: None; _all(w, 'open')


def play(scoot, how):
    w = Session(scoot, how); w.how = how; since = time.time()
    try: session(w)
    except Exception as e: w.lines.append(f'the scene broke: {type(e).__name__} {e}')
    if w.proc.poll() is None: w.ask_to_end()
    try: w.lines.append(f'ended with {w.proc.wait(15)}')
    except subprocess.TimeoutExpired: w.lines.append('it would not end')
    w.note('left on the card', 'nothing' if w.card() is None else 'a picture'); said = w.said(); w.ends()
    return [l for l in w.lines if not any(re.search(p, l) for p, _ in w.knows)], said, time.time() - since


# A GPU may round a channel by one: its pictures are held against its own screenshots only.
def without_pictures(lines): return [l for l in lines if not re.match('(picture|on the card|the other one)', l)]


if __name__ == '__main__':
    bad, first = 0, None
    for name, scoot, how in [('rust cpu', rust, 'cpu'), ('blood cpu', blood, 'cpu'), ('rust gpu', rust, 'gpu'), ('blood gpu', blood, 'gpu')]:
        if os.environ.get('ONLY') and name not in os.environ['ONLY'].split(','): continue
        lines, said, took = play(scoot, how); broken = any('the scene broke' in l for l in lines); first = first or lines
        a, b = (first, lines) if how == 'cpu' else (without_pictures(first), without_pictures(lines)); bad += a != b or broken
        print(f"{'same' if a == b else 'DIFFERENT'}  {name}: {len(lines)} lines in {took:.0f} s", flush=True)
        if a != b: print('\n'.join('    ' + l[:240] for l in difflib.unified_diff(a, b, 'rust cpu', name, lineterm='', n=3)))
        if os.environ.get('SHOW') or broken: print('\n'.join('    ' + l[:220] for l in (lines + said.splitlines()[-15:])))
    print(f'{bad} different'); sys.exit(bad > 0)
