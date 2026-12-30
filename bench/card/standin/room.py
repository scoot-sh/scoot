"""One compositor on one pretended machine, and what tests want to do with it."""
import atexit
import ctypes
import fcntl
import glob
import json
import os
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time
import zlib

import machine

HERE = os.path.dirname(os.path.abspath(__file__))
SO = os.environ.get("STANDIN_SO", "/tmp/blood-seat-standin.so")
MSG = os.environ.get("MSG", os.path.expanduser("~/bar-rust-target/release/scoot"))
lib = ctypes.CDLL(SO)
# What draws for --renderer gpu.
DRIVER = os.environ.get("GPU_NODE") or os.environ.get("__EGL_VENDOR_LIBRARY_FILENAMES")
KEEP = os.environ.get("KEEP")
rooms = []


# Whoever is ended by a signal goes the usual way out, past every `finally`.
for number in (signal.SIGTERM, signal.SIGHUP):
    if signal.getsignal(number) is signal.SIG_DFL:
        signal.signal(number, lambda n, _: sys.exit(128 + n))


@atexit.register
def clear_all():
    for r in rooms[:]:
        r.clear()


def sweep():
    """Removes the folders of those that were killed outright: two hours old, held
    by no Room's lock, and named by no process, as each in a box names its own."""
    for old in glob.glob("/tmp/blood-seat-*"):
        try:
            if time.time() - os.stat(old).st_mtime < 7200 or subprocess.run(["pgrep", "-f", old], stdout=subprocess.DEVNULL).returncode != 1:
                continue
            held = os.open(old, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        except OSError:
            continue
        try:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
            shutil.rmtree(old, ignore_errors=True)
        except OSError:
            pass
        finally:
            os.close(held)


class Failed(Exception):
    pass


def png(path):
    """Width, height and rows of BGRX."""
    data = open(path, "rb").read()
    at, body = 8, b""
    while at < len(data):
        n, kind = struct.unpack_from(">I4s", data, at)
        part = data[at + 8:at + 8 + n]
        if kind == b"IHDR":
            w, h, depth, color = struct.unpack_from(">IIBB", part)
        if kind == b"IDAT":
            body += part
        at += 12 + n
    step = {2: 3, 6: 4}[color]
    raw = zlib.decompress(body)
    out = ctypes.create_string_buffer(w * h * step)
    lib.standin_unfilter(raw, out, w * step, h, step)
    pixels, bgrx = out.raw, bytearray(w * h * 4)
    bgrx[0::4], bgrx[1::4], bgrx[2::4] = pixels[2::step], pixels[1::step], pixels[0::step]
    return w, h, bytes(bgrx)


def without_x(pixels):
    p = bytearray(pixels)
    p[3::4] = bytes(len(p) // 4)
    return bytes(p)


class Room:
    def __init__(self, scoot, args=(), config="", start=True, env=None, **about):
        rooms or sweep()
        self.others, self.process, self.machine = [], None, None
        self.dir = tempfile.mkdtemp(prefix="blood-kept-" if KEEP else "blood-seat-", dir="/tmp")
        rooms.append(self)
        self.held = os.open(self.dir, os.O_RDONLY)
        fcntl.flock(self.held, fcntl.LOCK_EX)
        self.machine = machine.Machine(os.path.join(self.dir, "machine.sock"), **about)
        self.scoot, self.args = scoot, list(args)
        os.makedirs(self.dir + "/run", mode=0o700)
        os.makedirs(self.dir + "/config/scoot")
        os.makedirs(self.dir + "/config/foot")
        self.configure(config)
        open(self.dir + "/config/foot/foot.ini", "w").write("font=DejaVu Sans Mono:size=11\n[cursor]\nblink=no\n")
        self.socket = self.dir + "/run/ipc.sock"
        # Blood's programs name libxkbcommon and leave finding it to the system.
        keys = os.environ.get("XKB_LIBS") or os.path.dirname(sorted(glob.glob("/nix/store/*-libxkbcommon-1*/lib/libxkbcommon.so.0"))[-1])
        for library in ["linux-pam-1*/lib/libpam.so.0"] + ["libglvnd-*/lib/libEGL.so.1", "mesa-libgbm-*/lib/libgbm.so.1"] * bool(DRIVER):
            keys += "".join(":" + os.path.dirname(at) for at in glob.glob("/nix/store/*-" + library)[:1])
        self.env = {**os.environ, "LD_LIBRARY_PATH": keys, "STANDIN_SO": SO, "XDG_CONFIG_HOME": self.dir + "/config", "HOME": self.dir, "SCOOT_RENDERER": "cpu", "XDG_STATE_HOME": self.dir, **(env or {})}
        # /run is not there in the sandbox, and with it NixOS' usual PATH.
        self.env["PATH"] = ":".join(dict.fromkeys(os.path.dirname(os.path.realpath(shutil.which(x))) for x in ("foot", "bash", "cat", "env", "setsid", "sleep", "ln", "sed")))
        if start:
            self.start()

    def configure(self, text):
        open(self.dir + "/config/scoot/config.toml", "w").write(text)

    def box(self, *command, log="other.log"):
        return subprocess.Popen([HERE + "/box.sh", self.dir, *command], env=self.env, stdin=subprocess.DEVNULL, stdout=open(self.dir + "/" + log, "ab"), stderr=subprocess.STDOUT)

    def start(self, wait=True):
        self.process = self.box(self.scoot, "--tty", "--socket", self.socket, *self.args, log="log")
        if wait:
            try:
                self.until(lambda: self.process.poll() is not None or os.path.exists(self.socket) and self.said("version") is not None, "it answers", 15)
            except Failed as e:
                # Seen once and never again: say where it waits while it still does.
                raise Failed(f"{e}\n{self.waits()}") from None
            if self.process.poll() is not None:
                raise Failed("it ended at once: " + self.log() + "\n".join(self.machine.log))

    def pid(self):
        """The program's own number, inside setsid and bwrap. A Nix package's
        bin/scoot is a wrapper that turns into .scoot-wrapped beside it."""
        at, name = os.path.split(os.path.realpath(self.scoot))
        its = (f"{at}/{name}", f"{at}/.{name}-wrapped")
        def children(p):
            try:
                return [int(x) for x in open(f"/proc/{p}/task/{p}/children").read().split()]
            except OSError:
                return []
        todo = [self.process.pid]
        while todo:
            p = todo.pop()
            try:
                if os.readlink(f"/proc/{p}/exe") in its:
                    return p
            except OSError:
                pass
            todo += children(p)
        return None

    def kept_waiting(self):
        """For how many seconds the program and the card had work and got no processor, and
        that with all threads of the windows. Asleep with work to do is not in it."""
        def waited(p):
            return sum(int(open(f"/proc/{p}/task/{t}/schedstat").read().split()[1]) for t in os.listdir(f"/proc/{p}/task")) / 1e9
        todo, windows = [p.pid for p in self.others], 0
        while todo:
            p = todo.pop()
            try:
                windows += waited(p)
                todo += [int(x) for t in os.listdir(f"/proc/{p}/task") for x in open(f"/proc/{p}/task/{t}/children").read().split()]
            except (OSError, IndexError):
                pass
        own = waited(self.pid()) + self.machine.behind
        return own, own + windows

    def waits(self):
        """Where each thread of the program is, for one that does not answer."""
        p = self.pid()
        said = [f"its socket is {'' if os.path.exists(self.socket) else 'not '}there, load {open('/proc/loadavg').read().strip()}"]
        for t in sorted(os.listdir(f"/proc/{p}/task")) if p else []:
            for what in ("comm", "wchan", "syscall", "stack"):
                at = f"/proc/{p}/task/{t}/{what}"
                # The kernel shows a stack to root alone.
                r = subprocess.run(["sudo", "-n", "cat", at] if what == "stack" and shutil.which("sudo") else ["cat", at], capture_output=True, text=True)
                said.append(f"{t} {what}: {r.stdout.strip() or r.stderr.strip()}")
        if not p:
            said.append("no process of it was found: " + subprocess.run(["ps", "-o", "pid,ppid,stat,wchan,args", "--ppid", str(self.process.pid)], capture_output=True, text=True).stdout)
        return "\n".join(said + ["its log:", self.log()[-2000:]])

    def log(self):
        return open(self.dir + "/log", errors="replace").read()

    def until(self, what, name, seconds=5):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            r = what()
            if r:
                return r
            time.sleep(0.01)
        others = self.dir + "/other.log"
        raise Failed(f"waited {seconds} s in vain until {name}" + ("; " + open(others).read()[-400:] if os.path.exists(others) else ""))

    def msg(self, *words, check=False):
        return subprocess.run([MSG, "msg", *map(str, words)], env={**self.env, "SCOOT_SOCKET": self.socket}, capture_output=True, text=True, timeout=20)

    def said(self, *words):
        r = self.msg(*words)
        if r.returncode:
            return None
        try:
            return json.loads(r.stdout)
        except ValueError:
            return r.stdout or True

    def outputs(self):
        x = self.said("outputs")
        return x if isinstance(x, list) else x["outputs"] if x else []

    def windows(self):
        x = self.said("windows")
        return x if isinstance(x, list) else x["windows"] if x else []

    def still(self):
        self.msg("wait-idle", "--quiet-ms", 150, "--timeout-ms", 4000)
        time.sleep(0.05)

    def foot(self, name, command="exec cat", display="wayland-1"):
        script = f"printf '\\033]2;%s\\007' '{name}'; for i in 1 2 3 4 5 6; do echo \"{name} line $i\"; done; {command}"
        p = self.box("env", "WAYLAND_DISPLAY=" + display, "foot", "-a", name, "-T", name, "sh", "-c", script)
        self.others.append(p)
        self.until(lambda: any(w["app_id"] == name for w in self.windows()), f"{name} is there")
        self.still()

    def shot(self, output, cursor=True):
        path = f"{self.dir}/shot.png"
        r = self.msg("screenshot", "--output", output, *([] if cursor else ["--no-cursor"]), "--out", path)
        if r.returncode:
            raise Failed("no screenshot: " + r.stderr)
        return png(path)

    def same(self, name, output=None, tries=40):
        """The screen on that connector shows what a screenshot has."""
        output = output or next(o["id"] for o in self.outputs() if o["name"] == name)
        why = "?"
        for _ in range(tries):
            shown, shot = self.machine.picture(name), self.shot(output)
            if shown is None:
                why = "it is dark"
            elif shown[:2] != shot[:2]:
                why = f"it is {shown[0]}x{shown[1]}, the output {shot[0]}x{shot[1]}"
            else:
                a, b = without_x(shown[2]), without_x(shot[2])
                if a == b:
                    return a
                why = f"{sum(1 for i in range(0, len(a), 4) if a[i:i + 4] != b[i:i + 4])} pixels differ"
            time.sleep(0.05)
        raise Failed(f"{name}: {why}")

    def still_pictures(self, by_name=True):
        """Every lit screen shows what a screenshot of its output has, though
        what runs there may draw all the time."""
        for p in self.busy():
            os.kill(p, signal.SIGSTOP)
        time.sleep(0.1)
        if not by_name:
            free = [c.name for c in self.machine.connectors if c.plugged]
            for o in self.outputs():
                why = []
                for name in free:
                    try:
                        self.same(name, o["id"], 10)
                        break
                    except Failed as e:
                        why.append(str(e))
                else:
                    raise Failed(f"output {o['id']} is on no screen: {why}")
                free.remove(name)
        for o in self.outputs() if by_name else []:
            if o["name"] in [c.name for c in self.machine.connectors if c.plugged]:
                self.same(o["name"], o["id"])
        for p in self.busy():
            os.kill(p, signal.SIGCONT)

    def busy(self):
        """The shells that write without end."""
        def children(p):
            return [int(x) for x in subprocess.run(["pgrep", "-P", str(p)], capture_output=True, text=True).stdout.split()]
        todo, all = [p.pid for p in self.others], []
        while todo:
            p = todo.pop()
            try:
                if "while :" in open(f"/proc/{p}/cmdline").read() and os.readlink(f"/proc/{p}/exe").endswith("bash"):
                    all.append(p)
            except OSError:
                pass
            todo += children(p)
        return all

    def kill_others(self):
        for p in self.others:
            self.kill(p)
        self.others.clear()
        self.until(lambda: not self.windows(), "the windows are gone")

    def reload(self, config):
        self.configure(config)
        r = self.msg("reload")
        return json.loads(r.stdout)

    def kill(self, p):
        # bwrap takes what runs in it along.
        for c in subprocess.run(["pgrep", "-P", str(p.pid)], capture_output=True, text=True).stdout.split():
            try:
                os.kill(int(c), signal.SIGKILL)
            except OSError:
                pass
        p.kill()
        p.wait()

    def dead(self):
        return self.process.poll() is not None

    def stop(self):
        """Ends it as a session does, and gives its exit code."""
        p = self.pid()
        if p:
            os.kill(p, signal.SIGTERM)
        elif not self.dead():
            raise Failed("it runs, but no process of it was found to end")
        try:
            return self.process.wait(5)
        except subprocess.TimeoutExpired:
            raise Failed("it does not end")

    def clear(self):
        if self not in rooms:
            return
        rooms.remove(self)
        for p in [*self.others, self.process]:
            if p is None or p.poll() is not None:
                continue
            self.kill(p)
        if self.machine:
            self.machine.close()
        os.close(self.held)
        if KEEP:
            print("   kept", self.dir)
        else:
            shutil.rmtree(self.dir, ignore_errors=True)
