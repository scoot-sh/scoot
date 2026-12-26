"""A desktop with buses of this folder's own and one program under test, and the word
on it: what busbomb.py and busnumbers.py share. Needs dbus-daemon and SCOOT_TEST_FONTS."""
import glob, os, shutil, subprocess, sys, time
import limits
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
from fakebus import Conn
# fakebus.py has threads, beside which nothing may be run between fork and exec.
BUS = limits.held(shutil.which('dbus-daemon'))
FONT = os.environ['SCOOT_TEST_FONTS'] + '/dejavu/DejaVuSans.ttf'
HERE = limits.folder('bus')
RULES = '<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>'
class World:
    """`words` start the program; none, and it is scoot itself that is judged. Without
    `system` there is no system bus."""
    def __init__(s, scoot, words, bar='', scoots='', system=False, more=None):
        d = s.d = HERE + '/w'; os.mkdir(d, 0o700); s.kids = []
        for x in ('cfg/scoot', 'state', 'data'): os.makedirs(d + '/' + x)
        open(d + '/cfg/scoot/bar.toml', 'w').write(bar); open(d + '/cfg/scoot/config.toml', 'w').write(scoots)
        s.env = {'PATH': os.environ['PATH'], 'HOME': d, 'LANG': 'C.UTF-8', 'XDG_RUNTIME_DIR': d, 'XDG_CONFIG_HOME': d + '/cfg', 'XDG_STATE_HOME': d + '/state', 'XDG_DATA_HOME': d + '/data', 'XDG_DATA_DIRS': d + '/data', 'SCOOT_SOCKET': d + '/ipc.sock', 'DBUS_SESSION_BUS_ADDRESS': 'unix:path=' + d + '/bus', 'DBUS_SYSTEM_BUS_ADDRESS': 'unix:path=' + d + '/' + ('system' if system else 'none'), **(more or {})}
        if system: s.serve('system')
        s.p = s.start([scoot, '--headless', '--width', '1280', '--height', '720', '--socket', d + '/ipc.sock']); s.until(lambda: os.path.exists(d + '/ipc.sock') and glob.glob(d + '/wayland-?')); s.env['WAYLAND_DISPLAY'] = os.path.basename(glob.glob(d + '/wayland-?')[0])
        s.serve('bus')
        if words: s.p = s.start(words); time.sleep(1)
    def serve(s, name):
        f = s.d + '/' + name; open(f + '.conf', 'w').write(RULES % f)
        s.start([BUS, '--nofork', '--config-file', f + '.conf']); s.until(lambda: os.path.exists(f))
    def start(s, a): p = subprocess.Popen(a, env=s.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(s.d + '/log', 'a')); s.kids.append(p); return p
    def until(s, f):
        end = time.time() + 10
        while not f():
            if time.time() > end: raise RuntimeError('not up: ' + open(s.d + '/log').read()[-800:])
            time.sleep(.01)
    def conn(s, serve=None, bus='bus', files=False): return Conn(s.d + '/' + bus, serve, files)
    def said(s): return open(s.d + '/log', errors='replace').read()
    def hwm(s): return int([l for l in open('/proc/%d/status' % s.p.pid) if 'VmHWM' in l][0].split()[1]) >> 10 if s.p.poll() is None else -1
    def close(s):
        for p in reversed(s.kids):
            if p.poll() is None: p.kill()
        for p in s.kids: p.wait()
        shutil.rmtree(s.d, ignore_errors=True)
def ping(w, f):
    """How long an honest program waits for its answers; what is wrong."""
    c = w.conn(); worst = 0; end = time.time() + 1.5
    try:
        while time.time() < end:
            t = time.time(); r = f(c); worst = max(worst, time.time() - t)
            if r is None or isinstance(r, str): return [f'no answer ({r!r}) after {time.time() - t:.1f} s'], ''
            time.sleep(.02)
    finally: c.close()
    said = f'others wait {worst * 1000:.0f} ms at worst'
    return ([limits.Slow(said + ', over 250')] if worst > .25 else []), said
def judge(w, f):
    code = w.p.poll(); said = w.said()
    if code is not None: return [f'GONE, exit {code}: {limits.trap(said)}'], ''
    faults, text = ping(w, f); mb = w.hwm()
    if mb > 100: faults.append(f'used {mb} MB, over 100')
    if 'blood trap' in said: faults.append(limits.trap(said))
    return faults, f'{text}, {mb} MB'
