#!/usr/bin/env python3
"""stuck-apps.py SCOOT SCOOTBAR SCOOTNOTIFY SCOOTBG SCOOTLAUNCH: files on a disk that does not answer
cost what is in them, and never the program.

The bar and the notifier start with the built-in settings and take their file as soon as the
disk lets go of whoever waits for it; so does the wallpaper daemon with what it kept, under what was chosen
since. With the whole home there, or the time zone by a link, each starts, answers and ends, and the
launcher opens and closes.
The disk is that of stuck-disk.py, which says what it takes. Ends with 1 if something is
wrong, and with 75 where there can be no such disk."""

import importlib.util, json, os, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("stuck", HERE + "/stuck-disk.py")
stuck = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stuck)
Wrong = stuck.storm.Wrong
SOON = 5
FONT = os.environ.get("SCOOT_TEST_FONTS")
WITH_FONT = ["--font", FONT + "/dejavu/DejaVuSans.ttf"] if FONT else []


def once(took):
    """Each stands still for half a second for a disk, and not again for the next file there."""
    if took > 0.95:
        raise Wrong(f"it stands still for {took * 1000:.0f} ms")
    return took


class Scene:
    def __init__(self, room, program):
        self.room, self.program, self.disk, self.links, self.bus = room, program, None, [], None

    def lose(self, path):
        """What is at `path` is on the disk, and here again when that answers."""
        os.makedirs(os.path.dirname(path), exist_ok=True)
        if os.path.exists(path):
            os.rename(path, path + ".kept")
        os.symlink(self.room.dir + "/disk/looked-up", path)
        self.links.append(path)

    def lose_home(self):
        for name in [n for n in self.room.env if n.startswith("XDG_") and n != "XDG_RUNTIME_DIR"]:
            del self.room.env[name]
        self.room.env["HOME"] = self.room.dir + "/disk/looked-up"

    def lose_zone(self):
        """The file is here, and leads there."""
        os.symlink(self.room.dir + "/disk/looked-up", self.room.dir + "/zone")
        self.room.env["TZ"] = ":" + self.room.dir + "/zone"

    def asks_for_zone(self):
        self.room.wait(lambda: "looked-up" in self.disk.asked, "nobody asks the disk for the zone", SOON)

    def answers(self):
        for path in self.links:
            os.unlink(path)
            os.rename(path + ".kept", path)
        self.disk.close()
        self.disk = None

    def up(self, *words):
        """How long until it answers a request."""
        began = time.monotonic()
        room = self.room
        room.daemon = subprocess.Popen([self.program, *words], env=room.env, stdout=room.said, stderr=room.said)
        room.wait(lambda: room.daemon.poll() is not None or self.answered(), "it does not answer", SOON)
        if room.daemon.poll() is not None:
            raise Wrong("it ended: " + self.said())
        return once(time.monotonic() - began)

    def answered(self):
        try:
            return subprocess.run([self.program, *self.question], env=self.room.env | {"HOME": self.room.dir, "PATH": "/none"}, capture_output=True, timeout=SOON).returncode == 0
        except subprocess.TimeoutExpired:
            raise Wrong("no answer to " + " ".join(self.question))

    def said(self):
        with open(self.room.dir + "/said", errors="replace") as f:
            return f.read()

    def tells(self):
        if "looked-up" not in self.disk.asked:
            raise Wrong("nobody asks the disk")
        if "does not answer" not in self.said():
            raise Wrong("it does not say that the disk does not answer: " + self.said())

    def ends(self):
        if not self.answered():
            raise Wrong("it answers no more")
        self.room.daemon.terminate()
        try:
            self.room.daemon.wait(stuck.SOON)
        except subprocess.TimeoutExpired:
            raise Wrong("it does not end")

    def close(self):
        if self.disk:
            self.disk.close()
        if self.bus:
            self.bus.kill()
            self.bus.wait()
        self.room.close()


def bar(s, home):
    s.question = ["msg", "version"]
    if home == "zone":
        s.lose_zone()
        config = s.room.dir + "/bar.toml"
        with open(config, "w") as f:
            f.write("left = ['clock']\n[clock]\nformat = '%H:%M:%S'\n")
        took = s.up("daemon", "--config", config, *WITH_FONT)
        s.asks_for_zone()
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    if home == "path":
        s.room.env["PATH"] = s.room.dir + "/disk/looked-up:" + s.room.env["PATH"]
        config, taken = s.room.dir + "/bar.toml", s.room.dir + "/taken"
        with open(config, "w") as f:
            f.write(f"left = ['own']\n[exec.own]\ncommand = ['touch', '{taken}']\n")
        took = s.up("daemon", "--config", config, *WITH_FONT)
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    if home:
        s.lose_home()
        took = s.up("daemon", *WITH_FONT)
        s.tells()
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    config, taken = s.room.dir + "/bar.toml", s.room.dir + "/taken"
    with open(config, "w") as f:
        f.write(f"left = ['own']\n[exec.own]\ncommand = ['touch', '{taken}']\n")
    s.lose(config)
    took = s.up("daemon", "--config", config, *WITH_FONT)
    s.tells()
    if subprocess.run([s.program, "msg", "reload"], env=s.room.env, capture_output=True, timeout=SOON).returncode == 0:
        raise Wrong("a reload is said to have gone well")
    s.answers()
    s.room.wait(lambda: os.path.exists(taken), "the config is not taken when the disk answers", SOON)
    s.ends()
    return f"up after {took * 1000:.0f} ms, and the config is taken when the disk answers"


def notifier(s, home):
    s.question = ["msg", "version"]
    room = s.room
    with open(room.dir + "/bus.conf", "w") as f:
        f.write(f'<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path={room.dir}/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
    s.bus = subprocess.Popen(["dbus-daemon", "--nofork", "--config-file", room.dir + "/bus.conf"], stdout=room.said, stderr=room.said)
    room.wait(lambda: os.path.exists(room.dir + "/bus"), "no bus")
    room.env["DBUS_SESSION_BUS_ADDRESS"] = f"unix:path={room.dir}/bus"
    name, path = "org.freedesktop.Notifications", "/org/freedesktop/Notifications"
    tell = lambda: stuck.Conn(room.dir + "/bus").call(name, path, name, "Notify", "susssasa{sv}i", ("a", 0, "", "b", "", [], {}, 0))
    if home == "zone":
        s.lose_zone()
        config = room.dir + "/notify.toml"
        with open(config, "w") as f:
            f.write("dnd_from = '03:00'\ndnd_to = '05:00'\n")
        took = s.up("daemon", "--config", config, *WITH_FONT)
        s.asks_for_zone()
        tell()
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    if home:
        s.lose_home()
        took = s.up("daemon", *WITH_FONT)
        s.tells()
        tell()
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    config, taken = room.dir + "/notify.toml", room.dir + "/taken"
    with open(config, "w") as f:
        f.write(f"[[rule]]\nexec = ['touch', '{taken}']\n")
    if home == "path":
        room.env["PATH"] = room.dir + "/disk/looked-up:" + room.env["PATH"]
        took = s.up("daemon", "--config", config, *WITH_FONT)
        for _ in range(9):
            tell()
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    s.lose(config)
    took = s.up("daemon", "--config", config, *WITH_FONT)
    s.tells()
    tell()
    s.answers()

    def runs():
        tell()
        time.sleep(0.05)
        return os.path.exists(taken)

    room.wait(runs, "the config is not taken when the disk answers", SOON)
    s.ends()
    return f"up after {took * 1000:.0f} ms, and the config is taken when the disk answers"


def wallpaper(s, home):
    s.question = ["query"]
    if home == "zone":
        s.lose_zone()
        s.up("daemon")
        picture = s.room.dir + "/1.png"
        began = time.monotonic()
        said = s.room.run(s.program, "apply-config", json.dumps({"image": picture, "variant": {"a": {"image": picture, "time": "day"}}}))
        took = once(time.monotonic() - began)
        if said.returncode != 0:
            raise Wrong("apply-config: " + said.stderr.decode())
        s.asks_for_zone()
        s.ends()
        return f"a picture by the hour is taken after {took * 1000:.0f} ms"
    if home:
        s.lose_home()
        took = s.up("daemon")
        s.tells()
        if s.room.run(s.program, "set", "#a03010").returncode != 0:
            raise Wrong("it takes no wallpaper")
        s.ends()
        return f"up after {took * 1000:.0f} ms"
    s.up("daemon")
    first, second = [o["name"] for o in json.loads(s.room.msg("outputs").stdout)["outputs"]]
    for output, color in ((first, "#112233"), (second, "#445566")):
        done = s.room.run(s.program, "set", color, "--output", output)
        if done.returncode != 0:
            raise Wrong("set: " + done.stderr.decode())
    s.ends()
    s.lose(s.room.env["XDG_STATE_HOME"] + "/scootbg")
    took = s.up("daemon")
    s.tells()
    before = s.room.query().decode()
    if "112233" in before:
        raise Wrong("what was kept is there already")
    s.room.run(s.program, "set", "#778899", "--output", second)
    s.answers()
    s.room.wait(lambda: "112233" in s.room.query().decode(), "what was kept does not come when the disk answers", SOON)
    if "778899" not in s.room.query().decode() or "445566" in s.room.query().decode():
        raise Wrong("what was chosen since is gone: " + s.room.query().decode())
    s.ends()
    return f"up after {took * 1000:.0f} ms, and what was kept comes when the disk answers"


def launcher(s, home):
    s.lose_home()
    room = s.room
    before = room.shots()
    began = time.monotonic()
    room.daemon = subprocess.Popen([s.program, *WITH_FONT], env=room.env, stdout=room.said, stderr=room.said)
    room.wait(lambda: room.daemon.poll() is not None or room.shots() != before, "it does not open", SOON)
    if room.daemon.poll() is not None:
        raise Wrong("it ended: " + s.said())
    took = time.monotonic() - began
    once(took)
    s.tells()
    room.msg("key", "escape")
    try:
        room.daemon.wait(stuck.SOON)
    except subprocess.TimeoutExpired:
        raise Wrong("it does not close")
    return f"open after {took * 1000:.0f} ms"


SCENES = [("the bar's config", 0, bar, False), ("the bar with the whole home", 0, bar, True), ("the bar's command, with a folder of PATH there", 0, bar, "path"), ("the bar's time zone", 0, bar, "zone"), ("the notifier's config", 1, notifier, False), ("the notifier with the whole home", 1, notifier, True), ("the notifier's command, with a folder of PATH there", 1, notifier, "path"), ("the notifier's time zone", 1, notifier, "zone"), ("the wallpapers that were kept", 2, wallpaper, False), ("the wallpaper daemon with the whole home", 2, wallpaper, True), ("the wallpaper's time zone", 2, wallpaper, "zone"), ("the launcher with the whole home", 3, launcher, True)]


def main():
    if len(sys.argv) != 6:
        sys.exit(__doc__.split("\n")[0])
    scoot, *programs = [p if p == "-" else os.path.abspath(p) for p in sys.argv[1:]]
    stuck.apart([scoot, *programs])
    bad = 0
    for name, which, scene, home in SCENES:
        if programs[which] == "-":
            continue
        s = Scene(stuck.storm.Room(scoot, programs[which]), programs[which])
        try:
            s.disk = stuck.furnish(s.room)
            print(f"{name}: ok, {scene(s, home)}", flush=True)
        except (Wrong, OSError, subprocess.TimeoutExpired) as e:
            bad = 1
            print(f"{name}: BAD, {e}", flush=True)
        finally:
            s.close()
    sys.exit(bad)


if __name__ == "__main__":
    main()
