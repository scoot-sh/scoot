#!/usr/bin/env python3
"""gone-reader.py SCOOT FOLDER: whether each program in FOLDER lives on when who reads its standard
error has gone. It must end by itself, with a code, when it is asked for what it does not know and
when its compositor goes; scoot, the compositor there, must stay. A signal (13, SIGPIPE) would show as a crash and,
where it is the compositor or the locker, take the session. What scootbar runs for its user must still
end so, as in any shell. scootlock and scootgreet are not started here, for they could ask this
machine's PAM: `scootkit/base_tests.blood` has what they share with the others. SCOOT, a good one, shows the others. Ends with 1 if one is wrong."""
import os, shutil, signal, subprocess, sys, tempfile, time

NONE = "unix:path=/nowhere"
WRONG = [("scoot", "--no-such"), ("scoot", "msg", "no-such"), ("scoot", "look", "no-such"), ("scootbar", "--no-such"), ("scootbg", "no-such"), ("scootnotify", "no-such"),
         ("scootlaunch", "--no-such"), ("scoot-look", "no-such"), ("scoot-globalshortcuts-portal", "--no-such")]
RUN = [("scootbar", "daemon", "--font", os.environ.get("FONT", "")), ("scootbg", "daemon"), ("scootnotify", "daemon", "--font", os.environ.get("FONT", "")), ("scootlaunch", "--font", os.environ.get("FONT", ""))]
bad, top, kids = 0, tempfile.mkdtemp(prefix="gone"), []

def world(name):
    d = os.path.join(top, name); os.makedirs(d, exist_ok=True)
    return {"PATH": os.environ["PATH"], "HOME": d, "LANG": "C.UTF-8", "XDG_RUNTIME_DIR": d, "XDG_CONFIG_HOME": d + "/f", "XDG_STATE_HOME": d + "/s", "XDG_CACHE_HOME": d + "/c", "XDG_DATA_HOME": d + "/d",
            "DBUS_SESSION_BUS_ADDRESS": NONE, "DBUS_SYSTEM_BUS_ADDRESS": NONE}

def start(words, env, unheard=True):
    """Its standard error is a pipe that nobody reads, unless `unheard` is false."""
    err = subprocess.DEVNULL
    if unheard: reads, err = os.pipe(); os.close(reads)
    kids.append(subprocess.Popen(words, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err, restore_signals=True))
    if unheard: os.close(err)
    return kids[-1]

def end(p, seconds=10):
    try: code = p.wait(seconds)
    except subprocess.TimeoutExpired: return "does not end"
    return "signal %d" % -code if code < 0 else "exit %d" % code

def say(good, what):
    global bad
    bad |= not good; print("%s %s" % ("ok  " if good else "BAD ", what), flush=True)

def ignores(pid):
    with open("/proc/%s/status" % pid) as f: return bool(int(next(l for l in f if l.startswith("SigIgn")).split()[1], 16) >> 12 & 1)

def compositor(program, env, unheard):
    p = start([program, "--headless", "--width", "800", "--height", "600"], env, unheard)
    for _ in range(200):
        there = [f for f in os.listdir(env["XDG_RUNTIME_DIR"]) if f.startswith("wayland-") and not f.endswith(".lock")]
        if there: time.sleep(.3); env["WAYLAND_DISPLAY"] = there[0]; return p
        time.sleep(.05)
    sys.exit("BAD  %s made no socket: %s" % (program, p.poll()))

def main():
    if len(sys.argv) != 3: sys.exit(__doc__)
    good, folder = sys.argv[1], sys.argv[2] + "/"
    for name, *words in WRONG:
        how = end(start([folder + name, *words], world("words"))); say(how.startswith("exit") and how != "exit 0", "%s %s: %s" % (name, " ".join(words), how))
    for name, *words in RUN:
        env = world(name); host = compositor(good, env, False); p = start([folder + name, *words], env); time.sleep(1.5)
        # The notifier has no bus here, and says so.
        ran = p.poll() is None; host.kill(); how = end(p); say(how.startswith("exit") and (ran or name == "scootnotify"), "%s, whose compositor goes%s: %s" % (name, "" if ran else " (it had ended)", how))
    env = world("guard"); out = env["HOME"] + "/said"
    host = compositor(good, env, False); settings = env["HOME"] + "/bar.toml"
    with open(settings, "w") as f: f.write('left = ["a"]\ncenter = []\nright = []\n[exec.a]\ncommand = ["sh", "-c", "grep SigIgn /proc/self/status > %s; sleep 9"]\nformat = "text"\n' % out)
    bar = start([folder + "scootbar", "daemon", "--config", settings, "--font", os.environ.get("FONT", "")], env)
    for _ in range(60):
        if os.path.exists(out) and os.path.getsize(out): break
        time.sleep(.05)
    said = open(out).read().split() if os.path.exists(out) else []
    say(len(said) == 2 and not int(said[1], 16) >> 12 & 1, "what scootbar runs for its user is ended by a closed pipe: %s" % " ".join(said))
    env = world("scoot"); p = compositor(folder + "scoot", env, True); time.sleep(1)
    say(p.poll() is None and ignores(p.pid), "scoot itself runs on"); p.terminate(); how = end(p); say(how == "exit 0", "and ends when it is told to: " + how)

try: main()
finally:
    for k in kids:
        if k.poll() is None: k.kill()
        k.wait()
    shutil.rmtree(top, ignore_errors=True)
sys.exit(bad)
