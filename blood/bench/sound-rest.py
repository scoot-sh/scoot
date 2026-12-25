#!/usr/bin/env python3
"""sound-rest.py SCOOT SCOOTBAR: how often a bar with volume and microphone wakes when there is no
sound server, and when there is a socket that takes nobody: such a one is tried a few times, and then
the bar must sleep, but for what one with neither module wakes for (a new minute). Each case in a scoot and folders of its own, all at once; needs FONT.
Ends with 1 if one wakes at rest, or a server that comes at last is not found."""
import os, shutil, socket, subprocess, sys, tempfile, time

TRIES, REST = 17, 30  # Seconds: all tries are over after 13.

def woken(pid):
    n = 0
    for task in os.listdir("/proc/%d/task" % pid):
        with open("/proc/%d/task/%s/status" % (pid, task)) as f: n += sum(int(l.split()[1]) for l in f if l.startswith("voluntary_ctxt"))
    return n

class Case:
    def __init__(self, name, scoot, program):
        self.name, self.kids, self.ear = name, [], None
        self.top = tempfile.mkdtemp(prefix="blood-sound-rest")
        self.path = self.top + "/pulse/native"
        self.env = dict(os.environ, XDG_RUNTIME_DIR=self.top, XDG_CONFIG_HOME=self.top + "/f", XDG_STATE_HOME=self.top + "/s", XDG_CACHE_HOME=self.top + "/c", HOME=self.top,
                        SCOOT_SOCKET=self.top + "/ipc.sock", DBUS_SESSION_BUS_ADDRESS="unix:path=" + self.top + "/none", DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + self.top + "/none")
        for k in ("WAYLAND_DISPLAY", "DISPLAY", "SCOOT_LOOK_STATE", "PULSE_SERVER"): self.env.pop(k, None)
        os.makedirs(self.top + "/f/scoot"); open(self.top + "/f/scoot/config.toml", "w").close()
        with open(self.top + "/f/scoot/bar.toml", "w") as f: f.write('left = []\ncenter = []\nright = []\n' if name == "neither module" else 'left = ["volume"]\ncenter = ["microphone"]\nright = []\n')
        if name != "no folder": os.mkdir(self.top + "/pulse")
        if name == "refused from the start": self.deaf()
        self.start(scoot, "--headless", "--width", "800", "--height", "300", "--socket", self.env["SCOOT_SOCKET"])
        for _ in range(200):
            if os.path.exists(self.top + "/wayland-1") and os.path.exists(self.env["SCOOT_SOCKET"]): break
            time.sleep(.05)
        self.bar = self.start(program, "daemon", "--font", os.environ["FONT"], WAYLAND_DISPLAY="wayland-1")
    def start(self, *words, **more):
        self.kids.append(subprocess.Popen(words, env=dict(self.env, **more), stdout=subprocess.DEVNULL, stderr=open(self.top + "/said", "a")))
        return self.kids[-1]
    def deaf(self):
        self.ear = socket.socket(socket.AF_UNIX); self.ear.bind(self.path)
    def found(self):
        """Now it listens; only news of it is heard, so its name is made anew."""
        self.ear.close(); os.unlink(self.path); self.deaf(); self.ear.listen(4); self.ear.settimeout(5)
        try: self.ear.accept(); return True
        except TimeoutError: return False
    def end(self):
        for k in reversed(self.kids):
            if k.poll() is None: k.kill()
            k.wait()
        shutil.rmtree(self.top, ignore_errors=True)

def main():
    scoot, program = sys.argv[1:3]; cases, bad = [], 0
    try:
        for name in ("neither module", "no folder", "no server", "refused from the start", "refused later"): cases.append(Case(name, scoot, program))
        time.sleep(3)
        for c in cases:
            if c.bar.poll() is not None: sys.exit("the bar ended: " + open(c.top + "/said").read()[-600:])
            if c.name == "refused later": c.deaf()
            c.first = woken(c.bar.pid)
        time.sleep(TRIES)
        for c in cases: c.then = woken(c.bar.pid)
        time.sleep(REST)
        for c in cases:
            n = woken(c.bar.pid) - c.then; note = ""
            if c is cases[0]: usual = n
            if n > usual or usual > 1: bad = 1; note = " BAD: it does not sleep"
            if c.ear and not c.found(): bad = 1; note += " BAD: a server that comes at last is not found"
            print("%s: %d wakes in the first %d s, then %d in %d s%s" % (c.name, c.then - c.first, TRIES, n, REST, note))
            if c.name == "refused later" and c.then - c.first < 8: bad = 1; print("BAD: too few tries to be all: the count is worth nothing")
    finally:
        for c in cases: c.end()
    sys.exit(bad)

if __name__ == "__main__": main()
