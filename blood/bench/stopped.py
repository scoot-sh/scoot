"""on_term(): a scene that is told to stop ends in order, with its atexit and its finally.

SIGTERM is answered between any two steps of Python, also in the middle of Popen.poll(),
just after it took its lock. It never gives that back then, and the wait() that cleans up
waits for good: 3 of 300 did, and one kept a whole machine waiting (2026-12-25)."""
import gc, signal, subprocess, sys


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
