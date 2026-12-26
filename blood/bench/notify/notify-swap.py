#!/usr/bin/env python3
"""notify-swap.py PROGRAM...: whether each scootnotify tells a bar that takes the
place of the one it is asking, whatever that one says and also behind a link, one
in a runtime folder that was made anew, and one whose coming was lost among too
many files; and whether it calls nobody for the files of others. On a bus and in
folders of its own. Stops with 1 if one does not."""
import json, os, shutil, signal, socket, subprocess, sys, tempfile, time

def listen(path):
    s = socket.socket(socket.AF_UNIX)
    s.bind(path + ".new"); s.listen(8); s.settimeout(4)
    os.rename(path + ".new", path)
    return s

def heard(call):
    """The next whole lines; Blood sends all of its call at once."""
    text = b""
    while not text.endswith(b"\n"):
        more = call.recv(4096)
        if not more: break
        text += more
    return text.splitlines()

def asked(bar):
    """The count in the next call that sets one, and that call, not answered yet."""
    while True:
        call, _ = bar.accept(); call.settimeout(4); lines = heard(call)
        for line in lines:
            if b'"set"' in line: return json.loads(line)["value"]["count"], (call, lines)
        answer((call, lines))

def answer(asked, ok=b'{"type":"ok"}\n'):
    call, lines = asked
    try:
        while lines:
            for line in lines: call.sendall(b'{"type":"layout","outputs":[]}\n' if b'"layout"' in line else ok)
            lines = heard(call)
    except (BrokenPipeError, ConnectionResetError, TimeoutError): pass
    call.close()

def hung_up(bar, seconds):
    """How often the bar is called in that time; it hangs up on every call."""
    n, until = 0, time.time() + seconds
    while time.time() < until:
        bar.settimeout(max(until - time.time(), .01))
        try: bar.accept()[0].close(); n += 1
        except TimeoutError: pass
    return n

def woken(pid):
    with open("/proc/%d/status" % pid) as f: return sum(int(l.split()[1]) for l in f if "ctxt" in l)

SWAPS = {"swapped": b'{"type":"ok"}\n', "swapped behind a link": b'{"type":"ok"}\n', "swapped by one with no bell": b'{"type":"error","message":"module notifications is not placed"}\n', "swapped by one that fails": b'{"type":"error","message":"boom"}\n'}

def tried(program, scene):
    top = tempfile.mkdtemp(prefix="swap"); run = top + "/run"; os.mkdir(run, 0o700)
    env = dict(os.environ, XDG_RUNTIME_DIR=run, WAYLAND_DISPLAY="nowhere", XDG_CONFIG_HOME=top, XDG_STATE_HOME=top, DBUS_SESSION_BUS_ADDRESS="unix:path=" + top + "/bus")
    with open(top + "/bus.conf", "w") as f:
        f.write('<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path=%s/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>' % top)
    kids = [subprocess.Popen(["dbus-daemon", "--nofork", "--config-file", top + "/bus.conf"], stderr=subprocess.DEVNULL)]
    def notify():
        subprocess.run(["busctl", "--address=" + env["DBUS_SESSION_BUS_ADDRESS"], "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "--", "a", "0", "", "s", "b", "0", "0", "0"], check=True, stdout=subprocess.DEVNULL, timeout=10)
    try:
        while not os.path.exists(top + "/bus"): time.sleep(.02)
        path = run + "/scootbar-nowhere.sock"
        if scene == "swapped behind a link": os.symlink(run + "/real.sock", path); path = run + "/real.sock"
        if scene == "nothing behind a link": os.symlink(run + "/nothing", path)
        if scene in SWAPS or scene == "files of others": old = listen(path)
        kids.append(subprocess.Popen([program, "daemon"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        until = time.time() + 10
        while subprocess.run([program, "msg", "version"], env=env, capture_output=True).returncode and time.time() < until: time.sleep(.05)
        if scene == "nothing behind a link":
            notify(); time.sleep(.5); was = woken(kids[-1].pid); time.sleep(1); n = woken(kids[-1].pid) - was
            return "ok" if n < 20 else "it woke %d times in a second" % n
        if scene == "files of others":
            notify(); first = hung_up(old, 8)
            for n in range(20): open("%s/other%d" % (run, n), "w").close(); time.sleep(.01)
            again = hung_up(old, 1)
            # One, a second at once, and a few more a second apart.
            if not 2 <= first <= 10 or again: return "%d calls at first, %d for files of others" % (first, again)
            new = listen(path)
        elif scene == "lost among files":
            notify(); time.sleep(.3); kids[-1].send_signal(signal.SIGSTOP)
            # Two names by turns: an event like the one before it is not kept.
            for n in range(int(open("/proc/sys/fs/inotify/max_queued_events").read()) + 100):
                name = run + "/other%d" % (n % 2)
                if os.path.exists(name): os.unlink(name)
                open(name, "w").close()
            new = listen(path); kids[-1].send_signal(signal.SIGCONT)
        elif scene in SWAPS:
            old_says = SWAPS[scene]
            notify()
            count, call = asked(old)
            while count != 1:
                answer(call); count, call = asked(old)
            new = listen(path); answer(call, old_says)
        else:
            notify(); time.sleep(.3)
            os.rename(run, run + ".old"); os.mkdir(run, 0o700)
            notify(); time.sleep(.3)
            new = listen(path)
        try: count, call = asked(new)
        except TimeoutError: return "the new bar hears nothing"
        answer(call)
        want = 2 if scene == "folder made anew" else 1
        return "ok" if count == want else "the new bar shows %s, not %d" % (count, want)
    finally:
        for k in reversed(kids): k.kill(); k.wait()
        shutil.rmtree(top)

bad = False
for program in sys.argv[1:] or sys.exit(__doc__):
    for scene in [*SWAPS, "folder made anew", "lost among files", "files of others", "nothing behind a link"]:
        said = tried(os.path.realpath(program), scene); bad |= said != "ok"
        print("%s, %s: %s" % (program, scene, said), flush=True)
sys.exit(bad)
