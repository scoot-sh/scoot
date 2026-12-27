#!/usr/bin/env python3
"""leaves.py COMMAND...: runs it and leaves nothing behind: what it began ends with it, also
when this is told to stop. A test that never ends outlives the `blood test` that is cut
off, and turns for hours. It has a process group of its own and, when it asks nothing of the
host, an empty environment, so it is found as what it is: a child of what began here.
What may not be ended, as it is another user's, is named.
LEAVES_MB: how much memory each program in it may ask for. One without end then fails by
itself, before the machine does."""
import sys; sys.path.pop(0)  # A file beside this one has the name of a module.
import ctypes, os, resource, signal, subprocess, time


def below():
    """Every process under this one."""
    kids = {}
    for p in filter(str.isdigit, os.listdir("/proc")):
        try: kids.setdefault(int(open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[1]), []).append(int(p))
        except OSError: pass
    found = [os.getpid()]
    for p in found: found += kids.get(p, [])
    return found[1:]


def named(p):
    try: return open(f"/proc/{p}/cmdline", errors="replace").read().replace("\0", " ").strip()[:100]
    except OSError: return "gone by now"


def sweep():
    """Ends all of them but those of another user, and says which those are."""
    ends = None
    # One that is just being born is seen the next time.
    while left := below():
        stay = []
        for p in left:
            try: os.kill(p, signal.SIGKILL)
            except ProcessLookupError: pass
            except PermissionError: stay.append(p)
        try:
            while os.waitpid(-1, os.WNOHANG)[0]: pass
        except ChildProcessError: pass
        # Some end by themselves once what they waited for is gone, as sudo does.
        if len(stay) < len(left): ends = None
        elif not ends: ends = time.monotonic() + 1
        elif time.monotonic() > ends:
            # Not with print: this may have been told to stop in the middle of one.
            for p in stay: os.write(2, f"leaves.py: {p} ({named(p)}) is another user's and runs on\n".encode())
            return
        time.sleep(.01)


def main():
    if not sys.argv[1:]: sys.exit(__doc__)
    # Only Linux can: what loses its parent becomes a child of this one.
    if sys.platform != "linux": os.execvp(sys.argv[1], sys.argv[1:])
    PR_SET_CHILD_SUBREAPER = 36
    if ctypes.CDLL(None, use_errno=True).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0): sys.exit("leaves.py: " + os.strerror(ctypes.get_errno()))
    def told(number, _): sweep(); os._exit(128 + number)
    for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP): signal.signal(s, told)
    if mb := int(os.environ.pop("LEAVES_MB", 0)): resource.setrlimit(resource.RLIMIT_DATA, (mb << 20, mb << 20))
    try: child = subprocess.Popen(sys.argv[1:])
    except OSError as e: print(f"leaves.py: {sys.argv[1]}: {e.strerror}", file=sys.stderr); return 127
    # Orphans end here too, and one that nobody waits for still looks alive to who looks for it.
    while child.returncode is None:
        p, how = os.wait()
        if p == child.pid: child.returncode = os.waitstatus_to_exitcode(how)
    code = child.returncode
    sweep()
    return code if code >= 0 else 128 - code


if __name__ == "__main__": sys.exit(main())
