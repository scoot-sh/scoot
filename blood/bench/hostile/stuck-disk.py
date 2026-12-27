#!/usr/bin/env python3
"""stuck-disk.py SCOOT SCOOTBG SCOOTNOTIFY [SCOOTBAR]: a picture on a disk that does not answer, as a
network drive whose machine is gone, costs that picture and nothing else.

For each way to be stuck (looking the file up, opening it, reading it) the daemon
is asked for such a picture. It still has to answer, to show the next wallpaper
in a moment, and to end when it is told. The kernel cannot end a process that
waits for such a disk, so a daemon that waits for its helper hangs with it.

The notifier gets a card whose picture is on that disk, and then one with another
picture. It has to answer all the time, and to read the second one, though the
helper that reads the first never ends: it is given 20 s, so this takes a while. SCOOTNOTIFY can be "-", to leave that out.

A slideshow's folder on that disk, and a config that names a picture there, keep
the wallpaper daemon from nothing either. The bar runs a command that reads from
the disk, and is to take a config without it at once.

The disk is a FUSE file system of this script's own, in a mount namespace of its
own, so it needs no rights: `unshare` and /dev/fuse are enough. It ends with 1 if
something is wrong, and with 75 where there is no such namespace."""

import ctypes, importlib.util, json, os, signal, socket, struct, subprocess, sys, threading, time

import os, sys; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
from fakebus import V, Conn

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("storm", HERE + "/../wallpaper/bg-storm.py")
storm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(storm)

PROTOCOL = 1
# How long a daemon that is not stuck may take for any of this.
SOON = 3
KINDS = ["looked-up", "opened", "read"]


class Disk:
    """Files that are there, and at which it goes quiet: 1 when it is looked up,
    2 when it is opened, 3 when it is read."""

    def __init__(self, at):
        os.mkdir(at)
        self.at = at
        # Kinds of question that get no answer, by FUSE's numbers.
        self.fd, self.asked, self.mute = os.open("/dev/fuse", os.O_RDWR), set(), ()
        libc = ctypes.CDLL(None, use_errno=True)
        if libc.mount(b"stuck", at.encode(), b"fuse", 0, f"fd={self.fd},rootmode=40000,user_id=0,group_id=0".encode()) != 0:
            sys.exit("cannot mount: " + os.strerror(ctypes.get_errno()))
        self.over = False
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self):
        attr = lambda node: struct.pack("<6Q3I7I", node, 0 if node == 1 else 100000, 200, 0, 0, 0, 0, 0, 0, 0o40755 if node == 1 else 0o100644, 1, 0, 0, 0, 4096, 0)
        while not self.over:
            try:
                data = os.read(self.fd, 1 << 18)
            except OSError:
                return
            _, op, unique, node = struct.unpack_from("<IIQQ", data)
            answer, error = b"", 0
            if op in self.mute:
                continue
            if op == 26:
                # Without FUSE_ASYNC_READ: a read is waited for where nothing can end it.
                answer = struct.pack("<4I2H2I2H8I", 7, 31, 65536, 0, 12, 9, 65536, 1, 0, 0, *[0] * 8)
            elif op == 1:
                name = data[40:].split(b"\0")[0].decode()
                if name not in KINDS:
                    error = -2
                elif name == "looked-up":
                    self.asked.add(name)
                    continue
                else:
                    n = KINDS.index(name) + 2
                    answer = struct.pack("<4Q2I", n, 0, 1, 1, 0, 0) + attr(n)
            elif op == 3:
                answer = struct.pack("<Q2I", 1, 0, 0) + attr(node)
            elif op in (14, 27):
                if op == 14 and node == 3:
                    self.asked.add("opened")
                    continue
                answer = struct.pack("<Q2I", 1, 0, 0)
            elif op == 15:
                self.asked.add("read")
                continue
            elif op in (2, 36, 42):
                continue  # forget and interrupt have no answer
            elif op in (18, 25, 29):
                pass
            else:
                error = -38
            try:
                os.write(self.fd, struct.pack("<IiQ", 16 + len(answer), error, unique) + answer)
            except OSError:
                pass

    def close(self):
        """Whoever still waits for it is let go."""
        self.over = True
        # By force: to close it does nothing while the thread above still reads. And also where
        # files of it are open.
        libc = ctypes.CDLL(None)
        libc.umount2(self.at.encode(), 1)
        libc.umount2(self.at.encode(), 2)
        os.close(self.fd)


def send(room, what):
    s = socket.socket(socket.AF_UNIX)
    s.connect(f"{room.dir}/scootbg-{room.env['WAYLAND_DISPLAY']}.sock")
    s.sendall(json.dumps({"protocol": PROTOCOL, **what}).encode() + b"\n")
    return s


def ask(room, what, seconds):
    s = send(room, what)
    s.settimeout(seconds)
    try:
        return s.makefile().readline()
    except TimeoutError:
        raise storm.Wrong(f"no answer in {seconds} s to {what}")


def furnish(room):
    room.wait(lambda: [n for n in os.listdir(room.dir) if n.startswith("wayland-") and "." not in n], "scoot does not start")
    room.env["WAYLAND_DISPLAY"] = [n for n in os.listdir(room.dir) if n.startswith("wayland-") and "." not in n][0]
    room.env["SCOOT_SOCKET"] = room.dir + "/ipc.sock"
    room.wait(lambda: os.path.exists(room.dir + "/ipc.sock"), "scoot has no socket")
    return Disk(room.dir + "/disk")


def cards(scoot, program):
    """How long the picture of the second card waits."""
    name, path = "org.freedesktop.Notifications", "/org/freedesktop/Notifications"
    room = storm.Room(scoot, program)
    disk = bus = None
    try:
        disk = furnish(room)
        with open(room.dir + "/bus.conf", "w") as f:
            f.write(f'<busconfig><type>session</type><auth>EXTERNAL</auth><listen>unix:path={room.dir}/bus</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')
        bus = subprocess.Popen(["dbus-daemon", "--nofork", "--config-file", room.dir + "/bus.conf"], stdout=room.said, stderr=room.said)
        room.wait(lambda: os.path.exists(room.dir + "/bus"), "no bus")
        room.env["DBUS_SESSION_BUS_ADDRESS"] = f"unix:path={room.dir}/bus"
        font = os.environ.get("SCOOT_TEST_FONTS")
        room.daemon = subprocess.Popen([program, "daemon", *(["--font", font + "/dejavu/DejaVuSans.ttf"] if font else [])], env=room.env, stdout=room.said, stderr=room.said)
        c = Conn(room.dir + "/bus")
        answers = lambda: isinstance(c.call(name, path, name, "GetCapabilities"), (list, tuple))
        room.wait(answers, "the notifier does not start")
        tell = lambda kind: c.call(name, path, name, "Notify", "susssasa{sv}i", ("a", 0, "", kind, "", [], {"image-path": V("s", f"{room.dir}/disk/{kind}")}, 0))
        tell("opened")
        room.wait(lambda: "opened" in disk.asked, "nobody asks the disk for the first picture")
        began = time.monotonic()
        tell("read")
        while "read" not in disk.asked:
            asked = time.monotonic()
            if not answers() or time.monotonic() - asked > 1:
                raise storm.Wrong("the notifier does not answer")
            if asked - began > 26:
                raise storm.Wrong("the second picture is never read")
            time.sleep(0.05)
        return time.monotonic() - began
    finally:
        if disk:
            disk.close()
        if bus:
            bus.kill()
            bus.wait()
        room.close()


def folder(scoot, program):
    """How long the daemon is held by a config with a picture on the disk."""
    room = storm.Room(scoot, program)
    disk = None
    try:
        disk = furnish(room)
        room.up()
        ask(room, {"type": "set", "color": "#204060"}, SOON)
        before = room.shots()
        send(room, {"type": "set", "directory": f"{room.dir}/disk/looked-up", "every": "60s"})
        room.wait(lambda: disk.asked, "nobody asks the disk for the folder", SOON)
        ask(room, {"type": "query"}, 1)
        if '"ok"' not in ask(room, {"type": "set", "color": "#a03010"}, SOON):
            raise storm.Wrong("the next wallpaper is refused")
        room.wait(lambda: room.shots() != before, "the next wallpaper does not show", SOON)
        began = time.monotonic()
        section = {"image": f"{room.dir}/disk/looked-up", "workspace": {"2": {"image": room.dir + "/1.png"}}}
        said = subprocess.run([program, "apply-config", json.dumps(section)], env=room.env, capture_output=True, timeout=5).stderr.decode()
        took = time.monotonic() - began
        if "does not answer" not in said or "1.png" in said:
            raise storm.Wrong("the config that names a picture there is answered with: " + said)
        room.daemon.send_signal(signal.SIGTERM)
        room.daemon.wait(SOON)
        return took
    except subprocess.TimeoutExpired:
        raise storm.Wrong("the daemon does not end, or not answer")
    finally:
        if disk:
            disk.close()
        room.close()


def bar(scoot, program):
    """How long the bar takes for a config without the command."""
    room = storm.Room(scoot, program)
    disk = None
    try:
        disk = furnish(room)
        config = room.dir + "/bar.toml"
        with open(config, "w") as f:
            f.write(f"left = ['own']\n[exec.own]\ncommand = ['cat', '{room.dir}/disk/read']\n")
        font = os.environ.get("SCOOT_TEST_FONTS")
        room.daemon = subprocess.Popen([program, "daemon", "--config", config, *(["--font", font + "/dejavu/DejaVuSans.ttf"] if font else [])], env=room.env, stdout=room.said, stderr=room.said)
        room.wait(lambda: "read" in disk.asked, "the bar's command does not read")
        with open(config, "w") as f:
            f.write("left = ['clock']\n")
        began = time.monotonic()
        said = subprocess.run([program, "msg", "reload"], env=room.env, capture_output=True, timeout=SOON)
        took = time.monotonic() - began
        if said.returncode != 0:
            raise storm.Wrong("the bar does not take another config: " + said.stderr.decode())
        room.daemon.send_signal(signal.SIGTERM)
        room.daemon.wait(SOON)
        return took
    except subprocess.TimeoutExpired:
        raise storm.Wrong("the bar does not answer, or not end")
    finally:
        if disk:
            disk.close()
        room.close()


def trial(scoot, program, kind):
    room = storm.Room(scoot, program)
    disk = None
    try:
        disk = furnish(room)
        room.up()
        ask(room, {"type": "set", "color": "#204060"}, SOON)
        before = room.shots()
        waits = send(room, {"type": "set", "image": f"{room.dir}/disk/{kind}"})
        try:
            room.wait(lambda: kind in disk.asked, "nobody asks the disk for the picture", SOON)
        except storm.Wrong as e:
            waits.settimeout(0.1)
            try:
                raise storm.Wrong(f"{e}: {waits.recv(4096).decode()}")
            except TimeoutError:
                raise e
        ask(room, {"type": "query"}, SOON)
        if room.shots() != before:
            raise storm.Wrong("the wallpaper before it is gone")
        began = time.monotonic()
        said = ask(room, {"type": "set", "color": "#a03010"}, SOON)
        took = time.monotonic() - began
        if '"ok"' not in said:
            raise storm.Wrong("the next wallpaper is refused: " + said)
        room.wait(lambda: room.shots() != before, "the next wallpaper does not show", SOON)
        ask(room, {"type": "set", "image": room.dir + "/1.png"}, SOON)
        room.daemon.send_signal(signal.SIGTERM)
        try:
            room.daemon.wait(SOON)
        except subprocess.TimeoutExpired:
            raise storm.Wrong("the daemon does not end")
        return took
    finally:
        if disk:
            disk.close()
        room.close()


def apart(words):
    """Begins this script anew with `words`, where it may mount."""
    if os.environ.get("STUCK_APART") == "1":
        return
    space = ["unshare", "-Urm", "--propagation", "private"]
    if not os.access("/dev/fuse", os.R_OK | os.W_OK) or subprocess.run([*space, "true"], capture_output=True).returncode != 0:
        print("no mount namespace or no /dev/fuse here: not run")
        sys.exit(75)
    os.environ["STUCK_APART"] = "1"
    os.execvp(space[0], [*space, sys.executable, os.path.abspath(sys.argv[0]), *words])


def main():
    if len(sys.argv) not in (4, 5):
        sys.exit(__doc__.split("\n")[0])
    apart([p if p == "-" else os.path.abspath(p) for p in sys.argv[1:]])
    bad = 0
    for kind in KINDS:
        try:
            print(f"a picture that cannot be {kind}: ok, the next shows after {trial(*sys.argv[1:3], kind) * 1000:.0f} ms", flush=True)
        except (storm.Wrong, OSError) as e:
            bad = 1
            print(f"a picture that cannot be {kind}: BAD, {e}", flush=True)
    try:
        print(f"a folder that cannot be looked up: ok, and a config that names it is answered after {folder(*sys.argv[1:3]) * 1000:.0f} ms", flush=True)
    except (storm.Wrong, OSError) as e:
        bad = 1
        print(f"a folder that cannot be looked up: BAD, {e}", flush=True)
    if len(sys.argv) == 5:
        try:
            print(f"a command of the bar's that cannot end: ok, the next config is worn after {bar(sys.argv[1], sys.argv[4]) * 1000:.0f} ms", flush=True)
        except (storm.Wrong, OSError) as e:
            bad = 1
            print(f"a command of the bar's that cannot end: BAD, {e}", flush=True)
    if sys.argv[3] == "-":
        sys.exit(bad)
    try:
        print(f"a card's picture that cannot be opened: ok, the next is read after {cards(sys.argv[1], sys.argv[3]):.0f} s", flush=True)
    except (storm.Wrong, OSError) as e:
        bad = 1
        print(f"a card's picture that cannot be opened: BAD, {e}", flush=True)
    sys.exit(bad)


if __name__ == "__main__":
    main()
