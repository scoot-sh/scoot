#!/usr/bin/env python3
"""What a compositor does while a client's GPU still draws: vgem, a module for
tests, attaches a fence to a buffer that nobody signals. Both compositors get
the same; it looks how long another client and a screenshot have to wait.
    compositor-fence.py RUST_SCOOT BLOOD_SCOOT VGEM_CARD [FLAGS ...]
"sudo modprobe vgem" first, and run it under no-card.sh with CARD=/dev/dri/cardN,
which it finds as /tmp/blood-fence-card."""
import fcntl, importlib.util, mmap, os, struct, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
spec = importlib.util.spec_from_file_location('talk', os.path.join(HERE, 'compositor-talk.py')); talk = importlib.util.module_from_spec(spec)
spec.loader.exec_module(talk)
import compositor_dmabuf_scenes as d
card = sys.argv[3]
flags = sys.argv[4:]
f = os.open(card, os.O_RDWR)
def vgem(w, h, color):
    b = bytearray(struct.pack('=IIIIIIQ', h, w, 32, 0, 0, 0, 0)); fcntl.ioctl(f, 0xC02064B2, b)
    handle, pitch, size = struct.unpack_from('=IIQ', b, 16)
    m = bytearray(struct.pack('=IIQ', handle, 0, 0)); fcntl.ioctl(f, 0xC01064B3, m)
    mm = mmap.mmap(f, size, offset=struct.unpack_from('=Q', m, 8)[0]); mm[:] = struct.pack('=I', color) * (size // 4)
    p = bytearray(struct.pack('=IIi', handle, 0x80002, -1)); fcntl.ioctl(f, 0xC00C642D, p)
    return handle, pitch, struct.unpack('=IIi', p)[2], mm
def attach(handle):
    a = bytearray(struct.pack('=IIII', handle, 1, 0, 0)); fcntl.ioctl(f, 0xC0106441, a); return struct.unpack('=IIII', a)[2]
def signal(fence): fcntl.ioctl(f, 0x40086442, struct.pack('=II', fence, 0))
at = lambda p, x, y: tuple(p[(y*1280+x)*3:(y*1280+x)*3+3])
for sc in sys.argv[1:3]:
    w = talk.World(sc, d.QUIET, flags); w.scoot = sys.argv[1]
    c = d._client(w); h, pitch, fd, mm = vgem(300, 200, 0xff2255aa); s = d._window(c, 300, 200)
    b = d._params(c, (fd, 0, pitch)).create_immed(300, 200, d.XR, 0); c.sync(); print(sc[-22:], flags, c.log[-1:], 'fdinfo', open(f'/proc/self/fdinfo/{fd}').read().split()[-2:])
    fence = attach(h); t = time.time(); d._show(s, b)
    c2 = w.client('b'); c2.sync(); print('  another client answered after', round(time.time()-t, 3), 's')
    t = time.time(); p = w.pixels(); print('  a screenshot after', round(time.time()-t, 3), 's shows', at(p, 50, 50))
    t = time.time()
    try: signal(fence)
    except OSError as e: print('  fence had expired:', e)
    w.still(); p = w.pixels(); print('  once drawn it shows', at(p, 50, 50), round(time.time()-t, 3)); print('  ', w.end()[-1])
