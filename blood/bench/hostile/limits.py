"""What a program may cost under hostile input, and the word on each case: ok or BAD.

Every program is held to 1 GB, is the first to go when memory runs out, and ends with
the script that started it. What is only slow is tried once more: the machine may have
been busy. `limits.py PROGRAM...` runs a program that way."""
import atexit, ctypes, os, resource, select, shutil, signal, subprocess, sys, tempfile, time

ROOM = 1 << 30
ONLY = [o for o in os.environ.get('ONLY', '').split(',') if o]
met = set()  # Which of these a case has in its name.
SEED = int(os.environ.get('SEED') or 1)
counts = {'ok': 0, 'BAD': 0, 'not run': 0}


# Who is stopped cleans up too.
signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))


class Slow(str):
    """A fault that a busy machine may have made."""


class NotRun(Exception):
    """The machine lacks what a case needs, and why."""


def hold():
    """Run in the child, before the program."""
    ctypes.CDLL(None).prctl(1, signal.SIGKILL)
    resource.setrlimit(resource.RLIMIT_AS, (ROOM, ROOM))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with open('/proc/self/oom_score_adj', 'w') as f: f.write('1000')


def folder(name):
    """One of our own, gone at the end. Short: a socket's path has 107 bytes at most."""
    d = tempfile.mkdtemp(prefix=f'hostile-{name}.', dir='/dev/shm' if os.access('/dev/shm', os.W_OK) else '/tmp')
    atexit.register(shutil.rmtree, d, True)
    return d


def held(program):
    """A file that starts `program` within the limits, for who can only be given a name."""
    f = folder('held') + '/' + os.path.basename(program)
    quoted = ' '.join("'" + x.replace("'", "'\\''") + "'" for x in (sys.executable, os.path.abspath(__file__), os.path.abspath(program)))
    with open(f, 'w') as out: out.write(f'#!/bin/sh\nexec {quoted} "$@"\n')
    os.chmod(f, 0o755)
    return f


def trap(said):
    """The line that says why, of all that a dying program says."""
    return next((l for l in said.splitlines() if 'trap' in l), said[-300:].strip())


class Ran:
    """A program run to its end: its exit code, or None after `seconds`."""

    def __init__(self, command, seconds=20, env=None, cwd=None, given=b''):
        start = time.time()
        with tempfile.TemporaryFile() as said, tempfile.TemporaryFile() as put:
            put.write(given); put.seek(0)
            p = subprocess.Popen(command, env=env, cwd=cwd, stdin=put, stdout=said, stderr=subprocess.STDOUT, preexec_fn=hold)
            # No thread for the clock: a fork beside one can hang before the program starts.
            end = os.pidfd_open(p.pid); over = not select.select([end], [], [], seconds)[0]; os.close(end)
            if over: p.kill()
            _, status, used = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
            said.seek(0); self.said = said.read().decode('utf-8', 'replace')
        self.code = None if over else p.returncode
        self.took, self.mb = time.time() - start, used.ru_maxrss >> 10

    def faults(self, seconds, mb=1024, codes=(0, 1, 2)):
        """What is wrong with it: a refusal is right, a trap or a long wait is not."""
        out = []
        if self.code is None: out.append(f'did not end in {self.took:.0f} s')
        elif self.code not in codes or 'blood trap' in self.said: out.append(f'died, exit {self.code}: {trap(self.said)}')
        elif self.took > seconds: out.append(Slow(f'took {self.took:.2f} s, over {seconds}'))
        if self.mb > mb: out.append(f'used {self.mb} MB, over {mb}')
        return out

    def __str__(self): return f'{self.took:.2f} s, {self.mb} MB, exit {self.code}: {self.said.strip().split(chr(10))[0][:110]!r}'


def case(name, play):
    """play() gives (faults, what to say)."""
    found = [o for o in ONLY if o in name]; met.update(found)
    if ONLY and not found: return
    for again in (False, True):
        try: faults, said = play()
        except NotRun as e: counts['not run'] += 1; print(f'not run {name}: {e}', flush=True); return
        except Exception as e: faults, said = [f'the case itself broke: {type(e).__name__}: {e}'], ''
        if again or not faults or not all(isinstance(f, Slow) for f in faults): break
    word = 'BAD' if faults else 'ok'
    counts[word] += 1
    print(f'{word:4}{name}: {"; ".join([*faults, str(said)] if said else faults)}', flush=True)


def finish():
    """The last line and the exit code. That nothing ran is a fault too, but 75 where the machine lacks what all of it needs."""
    strange = [o for o in ONLY if o not in met]
    for o in strange: print(f'BAD no case has "{o}" in its name', flush=True)
    print(f'    {counts["ok"]} ok, {counts["BAD"]} BAD' + (f', {counts["not run"]} not run' if counts['not run'] else ''), flush=True)
    if os.environ.get('ENDED'): open(os.environ['ENDED'], 'w').write('played')
    sys.exit(1 if counts['BAD'] or strange or not any(counts.values()) else 0 if counts['ok'] else 75)


if __name__ == '__main__':
    hold()
    os.execv(sys.argv[1], sys.argv[1:])
