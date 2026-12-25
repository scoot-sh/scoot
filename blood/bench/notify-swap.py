#!/usr/bin/env python3
"""notify-swap.py PROGRAM...: whether each scootnotify tells a bar that takes the
place of the one it is asking, and one in a runtime folder that was made anew.
On a bus and in folders of its own. Stops with 1 if a bar is left empty."""
import json, os, shutil, socket, subprocess, sys, tempfile, time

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

def answer(asked):
    call, lines = asked
    try:
        while lines:
            for line in lines: call.sendall(b'{"type":"layout","outputs":[]}\n' if b'"layout"' in line else b'{"type":"ok"}\n')
            lines = heard(call)
    except (BrokenPipeError, ConnectionResetError, TimeoutError): pass
    call.close()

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
        if scene == "swapped":
            old = listen(path)
        kids.append(subprocess.Popen([program, "daemon"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        until = time.time() + 10
        while subprocess.run([program, "msg", "version"], env=env, capture_output=True).returncode and time.time() < until: time.sleep(.05)
        if scene == "swapped":
            notify()
            count, call = asked(old)
            while count != 1:
                answer(call); count, call = asked(old)
            new = listen(path); answer(call)
        else:
            notify(); time.sleep(.3)
            os.rename(run, run + ".old"); os.mkdir(run, 0o700)
            notify(); time.sleep(.3)
            new = listen(path)
        try: count, call = asked(new)
        except TimeoutError: return "the new bar hears nothing"
        answer(call)
        want = 1 if scene == "swapped" else 2
        return "ok" if count == want else "the new bar shows %s, not %d" % (count, want)
    finally:
        for k in reversed(kids): k.kill(); k.wait()
        shutil.rmtree(top)

bad = False
for program in sys.argv[1:] or sys.exit(__doc__):
    for scene in ["swapped", "folder made anew"]:
        said = tried(os.path.realpath(program), scene); bad |= said != "ok"
        print("%s, %s: %s" % (program, scene, said), flush=True)
sys.exit(bad)
