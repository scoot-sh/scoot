#!/usr/bin/env python3
"""What a window is told to draw in while a screen could read its buffers as
they are, by Rust and by Blood, and what the log says of the card.
    vkms-steer.py RUST_SCOOT|- BLOOD_SCOOT
Needs what vkms-screens.py needs."""
import importlib.util, mmap, os, re, struct, sys, time

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('screens', HERE + '/vkms-screens.py'); v = importlib.util.module_from_spec(spec); spec.loader.exec_module(v)
d, W, H = v.d, v.W, v.H
RUST, BLOOD = sys.argv[1:3]
PAGES = ['renderer chosen requested=gpu source=flag tier=gpu reason=requested driver=vkms gl_renderer=', 'drm: driving this device path=/dev/dri/CARD connector=Virtual-', ' scanout=gpu', 'drm: hdr probe: HDR cannot turn on for this connector (output is 8-bit SDR) connector=Virtual-', "dmabuf feedback: advertising the renderer's importable formats pairs=", 'dmabuf feedback main device device=']


def raw(a): return struct.pack(f'={len(a)}I', *a) if any(x > 255 for x in a) else bytes(a)


def groups(c, f, since):
    """The groups that this object was told since then, each time it was."""
    fd, size = c.last[f.label, 'format_table']; table = mmap.mmap(fd, size, mmap.MAP_PRIVATE, mmap.PROT_READ)[:]; out, now, all = [], {}, []
    for t, name, a in c.got[since:]:
        if t is not f: continue
        if name == 'tranche_target_device': now['on'] = 'the card' if struct.pack('=2I', *a[0]) == struct.pack('=Q', os.stat('/dev/dri/' + v.CARD).st_rdev) else 'another'
        elif name == 'tranche_flags': now['flags'] = a[0]
        elif name == 'tranche_formats': now['takes'] = sorted(('%s %x' % (struct.pack('=I', f).decode(), m)) for f, m in (struct.unpack_from('=I4xQ', table, i * 16) for i, in struct.iter_unpack('=H', raw(a[0]))))
        elif name == 'tranche_done': out.append((now['flags'], now['on'], ' '.join(now['takes']) if now['flags'] & 1 else 'all')); now = {}
        elif name == 'done': all.append(out); out = []
    return all


def scene(scoot):
    w = v.Screen(scoot, '--renderer', 'gpu'); got = []
    try:
        c = d._client(w); s = d._window(c, W, H); f = c.dma.get_surface_feedback(s); at = 0
        def look(what, *more):
            nonlocal at
            c.sync(); w.still(60); c.sync(); now = at; at = len(c.got)
            for g in more or [f]: got.append(f'{what}: ' + ('; then '.join(' + '.join(f'flags {x[0]} on {x[1]}: {x[2]}' for x in one) for one in groups(c, g, now)) or 'nothing'))
        look('at first')
        s.top.set_fullscreen(None); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure'))
        bs = [d._params(c, (d.dmabuf(bytes([60 * k, 90, 200, 255]) * (W * H))[0], 0, W * 4)).create_immed(W, H, d.XR, 0) for k in range(3)]
        def play(n, wait=0.02):
            for k in range(n): d._show(s, bs[k % 3]); c.sync(); w.still(20); time.sleep(wait)
        play(6); look('it covers the screen'); play(6); look('still')
        late = c.dma.get_surface_feedback(s); look('who asks later', late)
        c2 = w.client('b'); c2.shm = c2.bind('wl_shm')
        def strip():
            p = c2.bind('wl_compositor').create_surface(); l = c2.bind('zwlr_layer_shell_v1').get_layer_surface(p, None, 3, 'x'); l.set_size(200, 40); l.set_anchor(1); p.commit(); c2.sync(); l.ack_configure(c2.value(l.label, 'configure')); p.attach(c2.buffer(200, 40, 0xffff0000), 0, 0); p.commit(); c2.sync(); return l, p
        l, p = strip(); play(6); l.destroy(); p.destroy(); c2.sync(); play(4); look('a strip over it for a moment')
        e = d._client(w, 'e'); o = d._window(e, W, H); o.top.set_fullscreen(None); e.sync(); w.still(); e.sync(); o.xdg.ack_configure(e.value(o.xdg.label, 'configure'))
        d._show(o, d._params(e, (d.dmabuf(bytes([9, 9, 9, 255]) * (W * H))[0], 0, W * 4)).create_immed(W, H, d.XR, 0)); e.sync(); w.still(60); g = e.dma.get_surface_feedback(o); e.sync(); w.still(60); e.sync()
        got.append('another over all of it, asking then: ' + '; then '.join(' + '.join(f'flags {x[0]} on {x[1]}: {x[2]}' for x in one) for one in groups(e, g, 0))); look('and the first')
        e.sock.close(); w.still(100); play(4); look('it is back')
        l, p = strip(); play(12, 0.25); look('a strip over it for three seconds'); l.destroy(); p.destroy(); c2.sync(); play(4); look('and gone')
        s.top.unset_fullscreen(); c.sync(); w.still(); c.sync(); s.xdg.ack_configure(c.value(s.xdg.label, 'configure')); s.top.destroy(); s.xdg.destroy(); s.destroy(); c.sync()
        s = d._window(c, 400, 300); f = c.dma.get_surface_feedback(s); bs = [d._params(c, (d.dmabuf(bytes([60 * k, 90, 200, 255]) * (400 * 300))[0], 0, 1600)).create_immed(400, 300, d.XR, 0) for k in range(3)]; w.act('toggle-floating'); play(30); look('a small one that plays')
    except Exception as x: got.append(f'the scene broke: {type(x).__name__} {x}')
    code, said = w.end()
    got.append(f'ends with {code if scoot == BLOOD else "-"}')
    lines = [f"the log has '{p}': {p.replace('CARD', v.CARD) in said}" for p in PAGES]
    return got, lines, [l for l in said.splitlines() if re.search('renderer chosen|drm: |dmabuf feedback', l)]


def rejected():
    """A card without a screen: that is said, and why it does not start."""
    p = v.subprocess.run(['bash', HERE + '/vkms-room.sh', 'timeout', '10', BLOOD, '--tty', '--gpu', os.environ['ALSO'], '--socket', '/tmp/blood-nothing'], env=dict(os.environ, RUST_LOG='info'), capture_output=True, text=True)
    return f"the log names a card without a screen: {'drm: device unusable path=' + os.environ['ALSO'] + ' reason=' in p.stderr + p.stdout and p.returncode == 1}"


bad = 0; rust = scene(RUST) if RUST != '-' else None; blood = scene(BLOOD)
if rust:
    # Blood's table has a few formats more: those say nothing about the rule.
    more = {f + ' 0' for f in re.findall(r'(....) 0', ' '.join(blood[0]))} - {f + ' 0' for f in re.findall(r'(....) 0', ' '.join(rust[0]))}
    for x in more: blood = ([l.replace(x + ' ', '') for l in blood[0]], *blood[1:])
    print('formats that only Blood offers:', ', '.join(sorted(more)) or 'none')
for i, l in enumerate(blood[0]):
    same = rust is None or rust[0][i:i + 1] == [l] or l.startswith('ends with 0'); bad += not same or 'broke' in l
    print(l if same else f'DIFFERENT\n  rust  {(rust[0][i:i + 1] or ["-"])[0]}\n  blood {l}')
for l in blood[1] + ([rejected()] if os.environ.get('ALSO') else []): bad += l.endswith('False'); print(l)
if '-v' in sys.argv or bad: print('\n'.join((rust[2] if rust else []) + blood[2]))
print(f'{bad} wrong'); sys.exit(bool(bad))
