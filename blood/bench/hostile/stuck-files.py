#!/usr/bin/env python3
"""stuck-files.py SCOOT: clients hand over files whose close or first read never ends: of a
disk of their own (FUSE, for which a user namespace is enough), and network connections that
linger. Everyone else must be answered meanwhile, by few helpers, and the session must end when asked. Each
against a compositor of its own. It uses up what the system counts by user, files on their
way, so it runs as a user that nobody is (as-other.sh, which asks sudo), from a copy that such
a one may read. ONLY=CASE,...: only these. It ends with 75 where nobody may mount or be another."""
import array, atexit, importlib.util, os, pwd, resource, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('stuck', HERE + '/stuck-disk.py')
stuck = importlib.util.module_from_spec(spec); spec.loader.exec_module(stuck)


def as_other(scoot):
    """All this as another user, and what it says."""
    if subprocess.run(['sudo', '-n', 'true'], capture_output=True).returncode != 0: print('no sudo here: not run'); return 75
    with tempfile.TemporaryDirectory(prefix='stuck-open.', dir='/tmp') as at:
        shutil.copytree(HERE + '/..', at + '/blood/bench', ignore=shutil.ignore_patterns('__pycache__', '.blood', 'planted')); shutil.copy(scoot, at + '/scoot')
        shutil.copytree(HERE + '/../../scoot-protocols/xml', at + '/blood/scoot-protocols/xml')
        subprocess.run(['chmod', '-R', 'a+rX', at], check=True)
        return subprocess.run(['bash', at + '/blood/bench/as-other.sh', 'env', 'ONLY=' + os.environ.get('ONLY', ''), 'PYTHONDONTWRITEBYTECODE=1',
                               'timeout', '-k', '5', '170', sys.executable, at + '/blood/bench/hostile/stuck-files.py', at + '/scoot']).returncode


if __name__ == '__main__' and 'STUCK_APART' not in os.environ and pwd.getpwuid(os.getuid()).pw_name != f'u{os.getuid()}':
    if len(sys.argv) != 2: sys.exit(__doc__)
    sys.exit(as_other(os.path.abspath(sys.argv[1])))
if __name__ == '__main__': stuck.apart([os.path.abspath(p) for p in sys.argv[1:]])
from limits import NotRun
from storms import cases, refused, run

GETATTR, READ, STATFS, FLUSH = 3, 15, 17, 25
kept = []


def disk():
    """A disk that answers until `mute` says what not."""
    leave(); at = tempfile.mkdtemp(prefix='stuck-files.'); d = stuck.Disk(at + '/d'); kept.append(d)
    # Who is killed while it waits for the disk ends only when that is gone.
    t = threading.Timer(15, let_go, [d]); t.daemon = True; t.start()
    return d


def let_go(d):
    if not d.over: d.close()


@atexit.register
def leave():
    while kept: d = kept.pop(); let_go(d); os.rmdir(d.at); os.rmdir(os.path.dirname(d.at))


def file(d, mute=(GETATTR, READ, STATFS, FLUSH)):
    """One of its files, open."""
    d.mute = (); fd = os.open(d.at + '/read', os.O_RDWR); d.mute = mute
    return fd


def lingering():
    """A connection whose last close waits for a reader that never reads."""
    door = socket.create_server(('127.0.0.1', 0)); s = socket.create_connection(door.getsockname()); far, _ = door.accept()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack('ii', 1, 600)); s.setblocking(False)
    try:
        while True: s.send(bytes(65536))
    except BlockingIOError: pass
    kept_ends.append((door, far)); return s


kept_ends = []


def hand(sock, data, fds, flags=0):
    try: sock.sendmsg([data], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', fds))], flags); return True
    except OSError: return False  # It was cut off, or takes none.


def answered(w, o, why):
    """Somebody else is, within a second."""
    began = time.time(); o.sock.settimeout(1); o.log.clear()
    o.sync(); took = time.time() - began
    if took > 1 or 'no answer' in o.log or o.gone: w.faults.append(f'nobody is answered after {why}'); raise SystemError('it stands still')
    w.worst = max(getattr(w, 'worst', 0), took)


def rest(w, o, why):
    time.sleep(.2); answered(w, o, why); w.still(); answered(w, o, why)
    n = len(open(f'/proc/{w.proc.pid}/task/{w.proc.pid}/children').read().split())
    if n > 4: w.faults.append(f'{n} helpers')
    w.notes.append(f'others wait {w.worst * 1000:.0f} ms at worst, {n} helpers')


def pool(w):
    c, o = w.client('c'), w.client('o'); fd = file(disk()); shm = c.bind('wl_shm')
    shm.create_pool(fd, 4096); rest(w, o, 'a pool'); c.sync(); w.notes.append(refused(c))


def clipboard(w):
    """Pasted into, from somebody who is there, and as a kind that nobody has."""
    c, o = w.client('c'), w.client('o'); d = disk()
    m = o.bind('zwlr_data_control_manager_v1'); src = m.create_data_source(); src.offer('text/plain'); m.get_data_device(o.bind('wl_seat')).set_selection(src); o.sync()
    c.bind('zwlr_data_control_manager_v1').get_data_device(c.bind('wl_seat')); c.sync()
    offer = c.last['zwlr_data_control_device_v1', 'selection'][0]
    for kind in ('text/plain', 'image/none'): offer.receive(kind, file(d)); answered(w, o, f'a paste of {kind}')
    rest(w, o, 'pastes')


def gamma(w):
    c, o = w.client('c'), w.client('o'); fd = file(disk())
    c.bind('zwlr_gamma_control_manager_v1').get_gamma_control(c.bind('wl_output')).set_gamma(fd)
    rest(w, o, 'a gamma table')


def keymap(w):
    c, o = w.client('c'), w.client('o'); fd = file(disk())
    if 'zwp_virtual_keyboard_manager_v1' not in c.globals: raise NotRun('no virtual keyboard')
    c.bind('zwp_virtual_keyboard_manager_v1').create_virtual_keyboard(c.bind('wl_seat')).keymap(1, fd, 200)
    rest(w, o, 'a keymap')


keymap.config = '[virtual_input]\nenabled = true\n'


def planes(w):
    """A picture of a GPU's that is none."""
    c, o = w.client('c'), w.client('o'); d = disk()
    if 'zwp_linux_dmabuf_v1' not in c.globals: raise NotRun('no dma-bufs')
    m = c.bind('zwp_linux_dmabuf_v1', 3)
    p = m.create_params(); p.add(file(d), 0, 0, 256, 0, 0); answered(w, o, 'a plane'); p.create(64, 64, 0x34325258, 0); answered(w, o, 'a picture'); p.destroy(); answered(w, o, 'planes that go')
    m.create_params().add(file(d), 0, 0, 256, 0, 0); c.sync(); c.sock.close(); c.gone = True; rest(w, o, 'a client that goes with a plane')


def timeline(w):
    c, o = w.client('c'), w.client('o'); fd = file(disk())
    if 'wp_linux_drm_syncobj_manager_v1' not in c.globals: raise NotRun('no explicit sync')
    c.bind('wp_linux_drm_syncobj_manager_v1').import_timeline(fd); rest(w, o, 'a timeline')


def unasked(w):
    """Beside a request that takes none; then the client goes, with more on their way."""
    c, o = w.client('c'), w.client('o'); d = disk(); fd = file(d); ask = struct.pack('=III', 1, 12 << 16, 900)
    hand(c.sock, ask, [fd] * 5); answered(w, o, 'files that nobody asked for')
    hand(c.sock, ask[:4], [fd] * 100); c.sock.close(); c.gone = True; rest(w, o, 'a client that goes')


def many(w):
    """A thousand files, by clients that come and go."""
    o = w.client('o'); d = disk(); fd = file(d)
    for k in range(40):
        c = w.client('c')
        hand(c.sock, struct.pack('=III', 1, 12 << 16, 900), [fd] * 25)
        c.sock.close(); c.gone = True
        if k % 8 == 7: answered(w, o, f'{k * 25} files')
    c = w.client('late'); s = c.window('late')
    if c.gone: w.faults.append('a client with nothing of the kind is not taken')
    rest(w, o, '1000 files')


def lend(w, sock, data, n, urgent=False):
    """Hands over `n` lingering connections after `data`, so that the compositor has the last of each."""
    s = [lingering() for _ in range(2)]; quiet = os.open('/dev/null', os.O_RDWR); os.kill(w.proc.pid, signal.SIGSTOP)
    try: took = hand(sock, data, [quiet] * n + [x.fileno() for x in s], socket.MSG_OOB if urgent else 0)
    finally:
        os.close(quiet)
        for x in s:
            if not took: x.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, bytes(8))
            x.close()
        os.kill(w.proc.pid, signal.SIGCONT)
    return took


def connection(w):
    """Unasked, more than libwayland sends in one message, and never read."""
    o = w.client('o')
    for n in (1, 60):
        c = w.client('c'); lend(w, c.sock, struct.pack('=III', 1, 12 << 16, 900), n)
        answered(w, o, f'connections after {n} files'); c.sock.close(); c.gone = True; answered(w, o, 'their client')
    # What is wrong comes first, so the rest is never read.
    c = w.client('c'); c.sock.sendall(struct.pack('=II', 1, 9 << 16 | 9) + bytes(20000)); lend(w, c.sock, bytes(8), 0)
    rest(w, o, 'a connection that is never read')


def stuffed(w):
    """With all helpers kept and thousands of files come: what is held has an end, whoever brings none is served, and all is taken again when the disk goes."""
    o = w.client('o'); s = o.window('o'); d = disk(); fd = file(d); most = 0; files = lambda: len(os.listdir(f'/proc/{w.proc.pid}/fd'))
    for k in range(60):
        cs = [w.client('c') for _ in range(4)]
        for c in cs: hand(c.sock, struct.pack('=III', 1, 12 << 16, 900), [fd] * 250)
        for c in cs: c.sock.close(); c.gone = True
        w.clients = [o]; most = max(most, files())
        if k % 10 == 9: answered(w, o, f'{(k + 1) * 1000} files')
    if most > 4096 + 1000 + 250: w.faults.append(f'it holds {most} files')
    s.damage(0, 0, 10, 10); s.commit(); rest(w, o, '60000 files')
    let_go(d); end = time.time() + 5
    try: os.close(fd)
    except OSError: pass  # Its disk is gone.
    while files() > 170 and time.time() < end: answered(w, o, 'the disk has gone'); time.sleep(.1)
    c = w.client('late'); c.window('late')
    if c.gone or files() > 170: w.faults.append(f'when the disk is gone it still holds {files()} files, and a new client is {refused(c)}')
    w.notes.append(f'{most} files at most, {files()} after')


def appears(w, name, why):
    """What was started has run, within a second."""
    end = time.time() + 1
    while not os.path.exists(f'{w.dir}/{name}') and time.time() < end: time.sleep(.01)
    if not os.path.exists(f'{w.dir}/{name}'): w.faults.append(f'nothing is started {why}')


def other(w, before):
    """A compositor of its own that a python of `before` becomes."""
    run = w.dir + '/run'; open(run, 'w').write(f'#!{sys.executable} -I\nimport ctypes, os, resource, struct, sys\n{before}\nos.execv({w.scoot!r}, [{w.scoot!r}, *sys.argv[1:]])\n'); os.chmod(run, 0o755)
    x = type(w)(run); x.faults, x.notes = w.faults, w.notes
    return x


def starts(w, o):
    """A program and the locker are."""
    lock = f'[lock]\ncommand = ["touch", "{w.dir}/locker"]\n'; open(w.dir + '/config/scoot/config.toml', 'w').write(lock); w.ipc.settimeout(3); w.ask(type='reload')
    for name, ask in (('ran', dict(action='spawn', command=['touch', w.dir + '/ran'])), ('locker', dict(action='lock'))):
        try: w.ask(type='action', **ask)
        except OSError: w.faults.append(f'no answer to {ask["action"]}'); return
        appears(w, name, f'by {ask["action"]}'); answered(w, o, ask['action'])


def starting(w):
    """A program and the locker are started while scoot holds such a file: with half a request, and as a plane. The same where it may have few files."""
    few = other(w, 'resource.setrlimit(resource.RLIMIT_NOFILE, (300, 300))')
    try:
        for x in (w, few):
            c, o = x.client('c'), x.client('o'); d = disk()
            hand(c.sock, struct.pack('=I', 1), [file(d)] * 3); answered(x, o, 'half a request')
            if 'zwp_linux_dmabuf_v1' in o.globals: o.bind('zwp_linux_dmabuf_v1', 3).create_params().add(file(d), 0, 0, 256, 0, 0); o.sync()
            starts(x, o); rest(x, o, 'two starts')
    finally: few.end()


def barred(w):
    """Where a filter refuses close_range, or an older kernel does not know it, programs are started all the same: ENOSYS, EPERM, and a yes that is none. (One that ends who calls it ends every Blood program as it starts.)"""
    for how in (0x50000 | 38, 0x50000 | 1, 0x50000):
        x = other(w, f"""f = ctypes.create_string_buffer(b''.join(struct.pack('=HBBI', *i) for i in ((0x20, 0, 0, 0), (0x15, 0, 1, 436), (6, 0, 0, {how}), (6, 0, 0, 0x7fff0000))))
p = ctypes.create_string_buffer(struct.pack('=HxxxxxxQ', 4, ctypes.addressof(f))); c = ctypes.CDLL(None, use_errno=True).prctl
if c(38, 1, 0, 0, 0) or c(22, 2, ctypes.c_void_p(ctypes.addressof(p)), 0, 0): sys.exit('no filter')""")
        try:
            o = x.client('o'); starts(x, o); rest(x, o, 'two starts')
            low = [n for n in os.listdir(f'/proc/{x.proc.pid}/fd') if 'memfd:low' in os.readlink(f'/proc/{x.proc.pid}/fd/{n}')]
            if low: x.faults.append(f'{how:#x}: {len(low)} numbers are kept for nothing')
        finally: x.end()


def urgent(w):
    """With a byte that is sent as urgent, which a reader may pass over: read, and not read any more."""
    o = w.client('o'); ask = struct.pack('=III', 1, 12 << 16, 900)
    for stays in (True, False):
        c = w.client('c'); lend(w, c.sock, ask[:1], 0, True); answered(w, o, 'an urgent byte'); c.sock.sendall(ask[1:]); answered(w, o, 'what follows it')
        c = w.client('c'); os.kill(w.proc.pid, signal.SIGSTOP); c.sock.sendall(struct.pack('=II', 1, 9 << 16 | 9) + bytes(20000)); lend(w, c.sock, b'x', 0, True)
        if not stays: c.sock.close(); c.gone = True
        answered(w, o, 'an urgent byte that nobody reads')
    rest(w, o, 'urgent bytes')


def full(w):
    """Others hold every descriptor it may have when files come that do not close: with 1024 in all, and with as many as it takes."""
    # The sender's own limit is how many may be on their way.
    ever = resource.getrlimit(resource.RLIMIT_NOFILE)[1]; resource.setrlimit(resource.RLIMIT_NOFILE, (ever, ever))
    for most in (1024, None):
        x = other(w, f'resource.setrlimit(resource.RLIMIT_NOFILE, ({most}, {most}))' if most else '')
        try:
            o = x.client('o'); late = x.client('late'); quiet = os.memfd_create('q', os.MFD_ALLOW_SEALING); held = []; files = lambda: len(os.listdir(f'/proc/{x.proc.pid}/fd'))
            # As many as a client may have wait for a request that takes them; half a message keeps them there.
            each, top = (125, 1) if most else (250, 4), 0
            for k in range(9 if most else 72):
                c = x.client(f'c{k}'); held.append(c)
                for i in range(each[1]): hand(c.sock, struct.pack('=II', 1, 12 << 16)[i * 2:i * 2 + 2], [quiet] * each[0])
                top = max(top, files())
                if k % 8 == 7: answered(x, o, f'{k + 1} clients with {each[0] * each[1]} files each')
            for c in held[-3:]: lend(x, c.sock, b'\0', 250); answered(x, o, 'files that do not fit')
            c = x.client('c'); lend(x, c.sock, struct.pack('=III', 1, 12 << 16, 900), 250); answered(x, o, 'files that do not fit')
            for c in held: c.sock.close(); c.gone = True
            x.clients = [o, late]; rest(x, o, 'they go'); late.window('late')
            if late.gone or o.gone: w.faults.append(f'of {most or "all"}: who did nothing wrong is {refused(late)}')
            w.notes.append(f'{top} of {most or "all"} open')
        finally: x.end()


def helpers(p): return [int(x) for x in open(f'/proc/{p}/task/{p}/children').read().split()]


def alive(p):
    try: return open(f'/proc/{p}/stat').read().rsplit(')', 1)[1].split()[0] != 'Z'
    except OSError: return False


def ending(w):
    """Told to end, or killed, with all helpers kept: they go, and hold no file of the session's meanwhile."""
    for how in (signal.SIGTERM, signal.SIGKILL):
        for slow in ('connection', 'disk'):
            x = type(w)(w.scoot); x.faults, x.notes = w.faults, w.notes
            try:
                c = x.client('c')
                if slow == 'disk': hand(c.sock, struct.pack('=III', 1, 12 << 16, 900), [file(disk())] * 9)
                else:
                    for k in range(4): lend(x, c.sock, struct.pack('=III', 1, 12 << 16, 900 + k), 0); x.still()
                c.sock.close(); c.gone = True; o = x.client('o'); answered(x, o, 'its files'); time.sleep(.2); answered(x, o, 'its files'); all = helpers(x.proc.pid)
                # Of a client that goes, what nobody read is one file, whatever is in it.
                if len(all) != 4 and slow == 'disk' or not all: w.faults.append(f'{len(all)} helpers for a {slow}, not 4')
                began = time.time(); x.proc.send_signal(how); x.proc.wait(3); took = time.time() - began; time.sleep(.3)
                left = [p for p in all if alive(p)]; held = set()
                for p in left:
                    try: held |= {os.readlink(f'/proc/{p}/fd/{f}') for f in os.listdir(f'/proc/{p}/fd')}
                    except OSError: pass
                held = {h for h in held if '/d/read' not in h}
                if slow == 'connection' and left: w.faults.append(f'{len(left)} helpers outlive it')
                # Its own pipes, and where it writes to.
                if how == signal.SIGTERM and [h for h in held if not any(k in h for k in ('pipe:', 'eventfd', 'signalfd', '/dev/null', '/err', '/memfd:low'))]: w.faults.append(f'the session has ended, and these are open: {sorted(held)}')
                w.notes.append(f'{slow}, {how.name}: ended in {took * 1000:.0f} ms, {len(left)} left')
                if slow == 'disk':
                    leave(); time.sleep(1)
                    if [p for p in left if alive(p)]: w.faults.append('the disk is gone, and a helper is not')
            finally: x.end()


def caller(w):
    """Beside a request to the control socket, which takes none."""
    # SO_PASSRIGHTS: until Linux 6.16 whoever listens cannot refuse them.
    with socket.socket(socket.AF_UNIX) as s:
        try: s.getsockopt(socket.SOL_SOCKET, 83)
        except OSError: raise NotRun('this kernel is older than 6.16')
    o = w.client('o'); s = socket.socket(socket.AF_UNIX); s.connect(w.dir + '/s')
    w.notes.append('taken' if lend(w, s, b'{"type":"version"}\n', 0) else 'not to be sent')
    time.sleep(.2); answered(w, o, 'a call'); s.close(); rest(w, o, 'a caller that goes')


if __name__ == '__main__':
    run(cases(globals()), sys.argv[1])
