#!/usr/bin/env python3
"""look-hold.py LOOKS_DIR PROGRAM...: whether the end of a timed look holds the state
folder until its mark is gone: the kernel's word on what went first, the mark or
the hold. PROGRAM is `scoot` or `scootctl`. In folders of its own, with no
compositor to reach. Stops with 1 if one lets go too early."""
import ctypes, os, select, shutil, struct, subprocess, sys, tempfile, time

libc = ctypes.CDLL(None, use_errno=True)
CLOSE_WRITE, DELETE, OVERFLOW = 0x8, 0x200, 0x4000

def heard(watch, until):
    """What happened, in order, up to a little after the mark went."""
    out = []
    while time.time() < until:
        if not select.select([watch], [], [], .1)[0]: continue
        data, at = os.read(watch, 65536), 0
        while at < len(data):
            _, mask, _, size = struct.unpack_from("iIII", data, at)
            name = data[at + 16:at + 16 + size].rstrip(b"\0"); at += 16 + size
            if mask & OVERFLOW: sys.exit("the kernel lost some of it")
            if name == b"look.lock" and mask & CLOSE_WRITE: out.append("the hold ended")
            if name == b"look-preview.json" and mask & DELETE: out.append("the mark went"); until = min(until, time.time() + 1)
    return out

def tried(looks, program, first):
    top = tempfile.mkdtemp(prefix="hold"); state = top + "/state"
    env = {"PATH": "/none", "HOME": top, "XDG_RUNTIME_DIR": top, "XDG_STATE_HOME": top + "/s", "XDG_CACHE_HOME": top + "/c", "XDG_CONFIG_HOME": top + "/f", "XDG_DATA_HOME": top + "/d",
           "SCOOT_LOOKS_DIR": looks, "SCOOT_LOOK_STATE": state, "SCOOT_SOCKET": top + "/none", "DBUS_SESSION_BUS_ADDRESS": "unix:path=" + top + "/none"}
    def look(*words): subprocess.run([program, "look", *words], env=env, check=True, capture_output=True, timeout=30)
    try:
        if first: look("apply", first)
        look("apply", "linen", "--for", "2")
        watch = libc.inotify_init1(os.O_CLOEXEC)
        if watch < 0 or libc.inotify_add_watch(watch, state.encode(), CLOSE_WRITE | DELETE) < 0: sys.exit("cannot watch " + state)
        if not os.path.exists(state + "/look-preview.json"): return ["the trial ended too soon"]
        out = heard(watch, time.time() + 15); os.close(watch)
        return out
    finally: shutil.rmtree(top)

if len(sys.argv) < 3: sys.exit(__doc__)
bad = False
for program in sys.argv[2:]:
    for first in ["afterglow", None]:
        got = tried(os.path.realpath(sys.argv[1]), os.path.realpath(program), first)
        well = got == ["the mark went", "the hold ended"]; bad |= not well
        print("%s, back to %s: %s" % (program, first or "no look", "ok" if well else ", ".join(got) or "nothing happened"), flush=True)
sys.exit(bad)
