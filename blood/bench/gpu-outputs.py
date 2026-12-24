#!/usr/bin/env python3
"""Two headless outputs with --renderer gpu: does the GPU draw both, and what the
CPU would? Counts how often GL is asked for its errors while one window changes.
    REFUSE_SO=refuse.so gpu-outputs.py RUST_SCOOT BLOOD_SCOOT      (under no-card.sh)
Rust's is only asked to talk to it."""
import importlib.util, os, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
rust, scoot = sys.argv[1:3]; sys.argv = [sys.argv[0], '-', '-']
spec = importlib.util.spec_from_file_location('screens', HERE + '/vkms-screens.py'); v = importlib.util.module_from_spec(spec); spec.loader.exec_module(v)
wrong, looks = 0, {}
for how in ('gpu', 'cpu'):
    # A rule that never fires, for what it has seen.
    no = v.Refusals([]); no.add(v.GL, 0x507, 1, 0xfffffff0)
    w = v.talk.World(scoot, '[animation]\nenabled = false\n', ['--outputs', '2', '--renderer', how], {'LD_PRELOAD': os.environ['REFUSE_SO'], 'REFUSE': no.path}); w.scoot = rust
    a = w.client('a'); s = a.window('a'); w.move(1700, 300); w.act('focus-output', 'right'); w.button(True); w.button(False); b = w.client('b'); t = b.window('b'); w.still()
    on = [x.get('output') for x in w.ask(type='windows')['windows']]
    if len(set(on)) != 2: print('the windows are not on two outputs:', on); wrong += 1
    for n, (c, x) in enumerate(((a, s), (b, t))):
        before = struct.unpack_from('=I', no.map, 24)[0]
        for i in range(10): x.attach(c.buffer(300, 200, 0xff000000 | (i + n) * 77777), 0, 0); x.damage_buffer(0, 0, 999, 999); x.commit(); w.still(10)
        asked = struct.unpack_from('=I', no.map, 24)[0] - before; bad = (asked >= 10) != (how == 'gpu'); wrong += bad
        looks[how, n] = w.pixels(output=on[n]); print(f"{'WRONG' if bad else 'ok   '} {how}, output {on[n]}: GL is asked {asked} times in 10 frames")
    w.end(); os.unlink(no.path)
for n in (0, 1):
    many, most = v.apart(looks['gpu', n], looks['cpu', n]); wrong += most > 0; print(f"{'WRONG' if most else 'ok   '} output {n}: {many} pixels differ from the CPU's")
print(f'{wrong} wrong'); sys.exit(wrong > 0)
