#!/usr/bin/env python3
"""sleep-full.py SCOOT [PROCESSES]: the machine falls asleep while 64 processes hold every place and
descriptor that clients can take of a headless scoot: is the session locked when the delay is let
go of? With a locker that works and with one that never says anything, two nights each. The logind
is sleep.py's, the greedy ones are lock-in.py's; nothing here reaches the machine's own, and nothing
sleeps. FILES=n: as many descriptors scoot may have. HELD=n: n more are on their way, taken by nobody.

Only as a user with nothing else running (as-other.sh)."""
import importlib.util, os, select, subprocess, sys, time, warnings
warnings.simplefilter('ignore', DeprecationWarning)  # The children of a fork here touch no thread's lock.
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
SCOOT, N = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 64
def load(name, file): spec = importlib.util.spec_from_file_location(name, f'{HERE}/{file}'); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
full, night = load('full', '../lock/lock-in.py'), load('night', 'sleep.py')
if full.known(): sys.exit('sleep-full.py: not as somebody who works here; bench/as-other.sh runs it as nobody else')
few = os.environ.get('FILES', ''); wrap = f'{os.environ["TMPDIR"]}/scoot'
open(wrap, 'w').write(f'#!/usr/bin/env bash\n{f"ulimit -n {few}" if few else ""}\nexec "{SCOOT}" "$@"\n'); os.chmod(wrap, 0o755)

def trial(name, locker, most):
    d = night.Desk(wrap, locker); d.proc = d.p; os.symlink(d.dir + '/ipc', d.dir + '/s'); l = night.Logind(d.bus, most); away, pids = None, []; a, b = os.pipe()
    try:
        night.check(f'{name}: a delay is held before anybody comes', night.ready(l))
        if int(os.environ.get('HELD', 0)): away = subprocess.Popen([sys.executable, HERE + '/../in-flight.py', os.environ['HELD'], 'cat'], stdin=subprocess.PIPE, stdout=subprocess.PIPE); print(away.stdout.readline().decode().strip())
        for _ in range(N):
            pid = os.fork()
            if not pid:
                try: full.greedy(d.dir, b)
                finally: os._exit(0)
            pids.append(pid)
        ends, there = time.time() + 20, 0
        while there < N and (left := ends - time.time()) > 0:
            if select.select([a], [], [], left)[0]: there += len(os.read(a, N))
        time.sleep(1); print(f'{N} processes; {len(os.listdir(f"/proc/{d.p.pid}/fd"))} of {few or "the usual"} descriptors open')
        for n in (1, 2):
            took = l.sleep(); shut = full.is_locked(d)
            night.check(f'{name}, night {n}: locked when nobody holds the machine up any more', shut and took < most, f'{took * 1000:.0f} ms of {most} s, locked {shut}')
            l.falls(False); night.check('awake: locked still, and a delay is held for the next night', night.until(lambda: l.held() == 1, 10) and full.is_locked(d))
        night.check('scoot is up', d.p.poll() is None)
        if night.bad: print('\n'.join('   | ' + x[:160] for x in d.said().splitlines()[-8:]))
    finally:
        if away: away.kill()
        for p in pids: os.kill(p, 9); os.waitpid(p, 0)
        l.close(); d.close()

trial('a locker that works', ['/bin/sh', '-c', f'{sys.executable} {HERE}/../lock/lock-in.py --locker $XDG_RUNTIME_DIR; true'], 5)
trial('a locker that hangs', ['sleep', '60'], 3)
print('all as it should be' if not night.bad else f'{night.bad} WRONG'); sys.exit(night.bad != 0)
