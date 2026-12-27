"""on_term(): a scene that is told to stop ends in order, with its atexit and its finally.

SIGTERM is answered between any two steps of Python, also in the middle of Popen.poll(),
just after it took its lock. It never gives that back then, and the wait() that cleans up
waits for good: 3 of 300 did, and one kept a whole machine waiting (2026-12-25)."""
import ctypes, gc, os, select, signal, subprocess, sys, threading

LIBC = ctypes.CDLL(None)


class Free:
    """A lock that keeps nobody out: only the main thread waits for programs."""
    def acquire(self, *_): return True
    def release(self): pass
    def __enter__(self): return True
    def __exit__(self, *_): pass


def over(*_):
    # Told twice, it still cleans up once.
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    for p in gc.get_objects():
        if isinstance(p, subprocess.Popen): p._waitpid_lock = Free()
    sys.exit("stopped")


def end(p):
    """Told to end, and made to when it does not listen."""
    p.terminate()
    try: p.wait(5)
    except subprocess.TimeoutExpired: p.kill(); p.wait()


def on_term(): signal.signal(signal.SIGTERM, over)


def tied(to=None):
    """For Popen's preexec_fn: the kernel ends the program with the thread that starts it, so also when
    this script is killed and cleans up nothing. That thread must live as long as it is needed."""
    to = to or os.getpid()
    def tie():
        if sys.platform != 'linux': return
        LIBC.prctl(1, signal.SIGKILL)
        # Gone before the kernel knew of it.
        if os.getppid() != to: os._exit(1)
    return tie


def at_once(clean):
    """Told to end, or when nobody can read what it says any more (a lost ssh tells it nothing
    else), a script calls `clean` and is gone: what is tied to it goes too. For one with threads,
    which on_term() would wait for."""
    def over(number, _):
        for s in told: signal.signal(s, signal.SIG_IGN)
        try: clean()
        finally: os._exit(128 + number)
    told = signal.SIGTERM, signal.SIGHUP, signal.SIGINT
    for s in told: signal.signal(s, over)
    def watch():
        ears = select.poll()
        for fd in (1, 2): ears.register(fd, 0)
        while found := ears.poll():
            if any(how & (select.POLLERR | select.POLLHUP) for _, how in found): os.kill(os.getpid(), signal.SIGHUP); return
            for fd, _ in found: ears.unregister(fd)
    threading.Thread(target=watch, daemon=True).start()
