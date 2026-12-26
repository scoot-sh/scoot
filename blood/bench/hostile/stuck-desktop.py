#!/usr/bin/env python3
"""stuck-desktop.py SCOOT: settings on a disk that does not answer never stop the desktop.

A reload keeps what runs, a start has the built-in settings, and both take the file
as soon as the disk lets go of whoever waits for it. A folder of PATH and a cursor theme
there keep nobody from anything, and a keyboard layout of the user's own comes when it can. Each time scoot has to answer, to start a program, and
to end when it is told. The disk is that of stuck-disk.py, which says what it takes. Ends
with 1 if something is wrong, and with 75 where there can be no such disk."""

import importlib.util, os, shutil, subprocess, sys, tempfile, time
sys.path.append(os.path.dirname(os.path.abspath(__file__)) + "/.."); import stopped

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("stuck", HERE + "/stuck-disk.py")
stuck = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stuck)
Wrong = stuck.storm.Wrong
SOON = 5


class Desk:
    def __init__(self, scoot):
        self.scoot, self.server, self.dir = scoot, None, tempfile.mkdtemp(prefix="stuck-desktop.")
        os.chmod(self.dir, 0o700)
        os.makedirs(self.dir + "/config/scoot")
        self.config = self.dir + "/config/scoot/config.toml"
        self.env = {"PATH": os.environ["PATH"], "HOME": self.dir, "XDG_RUNTIME_DIR": self.dir, "XDG_CONFIG_HOME": self.dir + "/config", "XDG_STATE_HOME": self.dir + "/state", "SCOOT_SOCKET": self.dir + "/ipc.sock"}
        self.disk = stuck.Disk(self.dir + "/disk")

    def write(self, text):
        with open(self.dir + "/new", "w") as f:
            f.write(text)
        os.replace(self.dir + "/new", self.config)

    def lose(self, kind):
        """The config is on the disk now."""
        os.symlink(self.dir + "/disk/" + kind, self.dir + "/new")
        os.replace(self.dir + "/new", self.config)

    def start(self):
        """How long until it answers."""
        began = time.monotonic()
        with open(self.dir + "/said", "wb") as said:
            self.server = subprocess.Popen([self.scoot, "--headless", "--socket", self.dir + "/ipc.sock"], env=self.env, stdout=said, stderr=said, preexec_fn=stopped.tied())
        self.wait(lambda: os.path.exists(self.dir + "/ipc.sock"), "scoot has no socket")
        self.msg("outputs")
        return time.monotonic() - began

    def wait(self, ready, why):
        end = time.monotonic() + SOON
        while not ready():
            if self.server.poll() is not None:
                raise Wrong("scoot ended: " + self.said())
            if time.monotonic() > end:
                raise Wrong(why)
            time.sleep(0.01)

    def msg(self, *words):
        # The one who asks is not to look for anything on the disk himself.
        try:
            done = subprocess.run([self.scoot, "msg", *words], env={"PATH": "/none", "SCOOT_SOCKET": self.dir + "/ipc.sock"}, capture_output=True, text=True, timeout=SOON)
        except subprocess.TimeoutExpired:
            raise Wrong("no answer to " + " ".join(words))
        return done.returncode, done.stdout + done.stderr

    def said(self):
        with open(self.dir + "/said", errors="replace") as f:
            return f.read()

    def works(self):
        """It starts a program, and ends when it is told."""
        self.msg("action", "spawn", "touch", self.dir + "/works")
        self.wait(lambda: os.path.exists(self.dir + "/works"), "it starts no program")
        self.server.terminate()
        try:
            self.server.wait(3)
        except subprocess.TimeoutExpired:
            raise Wrong("scoot does not end")

    def answers(self):
        """The disk lets go, and there is a config: it is taken without being asked."""
        self.write(f"[autostart]\ncommands = ['spawn touch {self.dir}/taken']\n")
        self.disk.close()
        self.disk = None
        self.wait(lambda: os.path.exists(self.dir + "/taken"), "the config is not taken when the disk answers")

    def close(self):
        if self.disk:
            self.disk.close()
        if self.server:
            self.server.kill()
            self.server.wait()
        shutil.rmtree(self.dir, ignore_errors=True)


def reload(kind):
    def scene(d):
        d.start()
        d.lose(kind)
        began = time.monotonic()
        code, said = d.msg("reload")
        took = time.monotonic() - began
        if kind not in d.disk.asked:
            raise Wrong("nobody asks the disk")
        if code == 0 or "does not answer" not in said:
            raise Wrong("it does not say that the disk does not answer: " + said)
        d.answers()
        d.works()
        return f"told after {took * 1000:.0f} ms"

    return scene


def start(d):
    d.lose("looked-up")
    took = d.start()
    if "does not answer" not in d.said():
        raise Wrong("it does not say that the disk does not answer: " + d.said())
    d.answers()
    d.works()
    return f"up after {took * 1000:.0f} ms"


def path(d):
    d.env["PATH"] = d.dir + "/disk/looked-up:" + d.env["PATH"]
    d.start()
    began = time.monotonic()
    d.works()
    return f"a program is started and all ended after {(time.monotonic() - began) * 1000:.0f} ms"


def cursors(d):
    d.env["XCURSOR_PATH"] = d.dir + "/disk"
    d.write("[appearance]\ncursor_theme = 'looked-up'\n")
    took = d.start()
    if "looked-up" not in d.disk.asked:
        raise Wrong("nobody asks the disk")
    d.works()
    return f"up after {took * 1000:.0f} ms"


def whole(d):
    """The home folder itself, and nothing says that the rest is elsewhere."""
    d.env = {k: v for k, v in d.env.items() if k in ("PATH", "XDG_RUNTIME_DIR", "SCOOT_SOCKET")} | {"HOME": d.dir + "/disk/looked-up"}
    took = d.start()
    began = time.monotonic()
    code, said = d.msg("reload")
    if code == 0 or "does not answer" not in said:
        raise Wrong("it does not say that the disk does not answer: " + said)
    told = time.monotonic() - began
    code, said = d.msg("type", "aé")
    if "no key for" not in said:
        raise Wrong("it does not say that the layout has no such sign: " + said)
    d.works()
    return f"up after {took * 1000:.0f} ms, a reload told after {told * 1000:.0f} ms"


MINE = """default partial alphanumeric_keys
xkb_symbols "basic" { include "us(basic)" name[Group1] = "Mine"; key <AD01> { [ eacute, Eacute ] }; };
"""


def keymap(d):
    """A layout of the user's own: the plain one stands in, until it can be had."""
    own = d.dir + "/config/xkb"
    os.symlink(d.dir + "/disk/looked-up", own)
    d.env["XKB_DEFAULT_LAYOUT"] = "mine"
    took = d.start()
    sign = lambda: "no key for" not in d.msg("type", "é")[1]
    if sign():
        raise Wrong("the layout is there before its disk answers")
    if d.msg("type", "abc")[0] != 0:
        raise Wrong("it cannot type plain letters")
    os.makedirs(d.dir + "/mine/symbols")
    with open(d.dir + "/mine/symbols/mine", "w") as f:
        f.write(MINE)
    os.unlink(own)
    os.rename(d.dir + "/mine", own)
    d.disk.close()
    d.disk = None
    d.wait(sign, "the user's own layout does not come when its disk answers")
    d.works()
    return f"up after {took * 1000:.0f} ms, and the own layout comes"


SCENES = [("a reload, with a config that cannot be looked up", reload("looked-up")), ("a reload, with a config that cannot be read", reload("read")), ("a start without the config", start), ("a folder of PATH", path), ("a cursor theme", cursors), ("the whole home", whole), ("a keyboard layout of the user's own", keymap)]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__.split("\n")[0])
    scoot = os.path.abspath(sys.argv[1])
    stuck.apart([scoot])
    bad = 0
    for name, scene in SCENES:
        d = Desk(scoot)
        try:
            print(f"{name}: ok, {scene(d)}", flush=True)
        except (Wrong, OSError) as e:
            bad = 1
            print(f"{name}: BAD, {e}", flush=True)
        finally:
            d.close()
    sys.exit(bad)


if __name__ == "__main__":
    main()
