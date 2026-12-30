#!/usr/bin/env python3
"""flood.py SOCKET [SECONDS]: how long a client waits for an answer, alone and
beside one that never stops writing requests, which must be served too."""
import os, signal, socket, struct, sys, time

path, seconds = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 3


def join():
    s = socket.socket(socket.AF_UNIX)
    s.connect(path)
    s.settimeout(30)
    return s


def msg(obj, op, *args):
    return struct.pack("<II", obj, 8 + 4 * len(args) << 16 | op) + struct.pack("<%dI" % len(args), *args)


def waits(s, first):
    """Round trips for the given time, in ms."""
    out, n, until = [], first, time.monotonic() + seconds
    while time.monotonic() < until:
        at = time.monotonic()
        s.sendall(msg(1, 0, n))
        got = b""
        # wl_callback.done, then wl_display.delete_id.
        while len(got) < 24:
            more = s.recv(24 - len(got))
            if not more:
                sys.exit("the quiet client was hung up on")
            got += more
        out.append((time.monotonic() - at) * 1000)
        time.sleep(0.005)
    return sorted(out)


def say(what, w):
    print(f"{what}: {len(w)} answers, median {w[len(w) // 2]:.2f} ms, worst {w[-1]:.2f} ms", flush=True)


quiet = join()
say("alone", waits(quiet, 2))
pid = os.fork()
if pid == 0:
    # Syncs, each answered; what comes back is read, so only the writing is hostile.
    s = join()
    s.setblocking(False)
    lump = b"".join(msg(1, 0, 2) for _ in range(2000))
    # An id is free again once its answer came, which within one lump it has not
    # for the client but has for the server.
    left, sent, until = b"", 0, time.monotonic() + seconds + 0.5
    while time.monotonic() < until:
        left = left or lump
        try:
            n = s.send(left)
            sent += n
            left = left[n:]
        except BlockingIOError:
            pass
        except OSError as e:
            print("the flood was cut off:", e.strerror, "after", sent, "bytes")
            os._exit(1)
        try:
            while s.recv(1 << 20):
                pass
        except BlockingIOError:
            pass
        except OSError:
            pass
    print("the flood wrote", sent // 1_000_000, "MB", flush=True)
    os._exit(0)
time.sleep(0.3)
try:
    say("beside a flood", waits(quiet, 2))
finally:
    code = os.waitpid(pid, 0)[1]
sys.exit(1 if code else 0)
