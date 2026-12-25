#!/usr/bin/env python3
"""bg-storm.py SCOOT SCOOTBG FIRST COUNT: whatever is done with the wallpaper in
whatever order, scootbg lives and answers, and once at rest both screens show
what a daemon shows that starts just now with what the first one kept.

Each seed draws `STEPS` (12) commands: pictures, colors, ways in that are still
under way when the next comes, a config whose picture is missing, workspaces and
scales. It ends with 1 and the seed's commands if one goes wrong; that seed as
FIRST with COUNT 1 plays it again. It runs a headless scoot of its own, and foot
for windows that one sees through, so that there are workspaces to go to."""

import json, os, random, shutil, signal, struct, subprocess, sys, tempfile, time, zlib

WAYS = ["fade", "wipe", "grow", "bloom", "curtain", "dawn", "dusk"]


def png(path, width, height, seed):
    rows = b"".join(b"\0" + bytes(v & 255 for x in range(width) for v in (x * 5 + seed * 60, y * 7, x + y + seed * 90)) for y in range(height))
    chunk = lambda name, data: struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


class Wrong(Exception):
    pass


class Room:
    """A scoot with two outputs, and the daemon in it."""

    def __init__(self, scoot, program):
        self.scoot, self.program, self.daemon, self.windows = scoot, program, None, []
        self.dir = tempfile.mkdtemp(prefix="bg-storm.")
        os.chmod(self.dir, 0o700)
        self.env = {"PATH": os.environ["PATH"], "HOME": self.dir, "XDG_RUNTIME_DIR": self.dir, "XDG_CONFIG_HOME": self.dir + "/config", "XDG_CACHE_HOME": self.dir + "/cache", "XDG_STATE_HOME": self.dir + "/state"}
        if "SCOOT_TEST_FONTS" in os.environ:
            with open(self.dir + "/fonts.conf", "w") as f:
                f.write(f"<fontconfig><dir>{os.environ['SCOOT_TEST_FONTS']}</dir><cachedir>{self.dir}/fonts</cachedir></fontconfig>")
            self.env["FONTCONFIG_FILE"] = self.dir + "/fonts.conf"
        for i, size in enumerate([(64, 48), (300, 200), (90, 160)]):
            png(f"{self.dir}/{i}.png", *size, i)
        self.said = open(self.dir + "/said", "ab")
        self.server = subprocess.Popen([scoot, "--headless", "--outputs", "2", "--width", "640", "--height", "360", "--socket", self.dir + "/ipc.sock"], env=self.env, stdout=self.said, stderr=self.said)

    def furnish(self):
        self.wait(lambda: [n for n in os.listdir(self.dir) if n.startswith("wayland-") and "." not in n], "scoot does not start")
        self.env["WAYLAND_DISPLAY"] = [n for n in os.listdir(self.dir) if n.startswith("wayland-") and "." not in n][0]
        self.env["SCOOT_SOCKET"] = self.dir + "/ipc.sock"
        self.wait(lambda: os.path.exists(self.dir + "/ipc.sock"), "scoot has no socket")
        for output in "12":
            for index in "12":
                self.msg("action", "focus-output", output)
                self.msg("action", "focus-workspace-index", index, "--output", output)
                self.windows.append(subprocess.Popen(["foot", "-o", "colors-dark.alpha=0", "-o", "cursor.unfocused-style=none", "sleep", "infinity"], env=self.env, stdout=self.said, stderr=self.said))
                self.wait(lambda: len(json.loads(self.msg("windows").stdout)["windows"]) == len(self.windows), "a window does not open")

    def wait(self, ready, why, seconds=10):
        end = time.monotonic() + seconds
        while not ready():
            if time.monotonic() > end:
                raise Wrong(why)
            time.sleep(0.01)

    def run(self, *words):
        try:
            return subprocess.run(words, env=self.env, capture_output=True, timeout=20)
        except subprocess.TimeoutExpired:
            raise Wrong("no answer in 20 s to " + " ".join(words[1:]))

    def msg(self, *words):
        return self.run(self.scoot, "msg", *words)

    def up(self):
        self.daemon = subprocess.Popen([self.program, "daemon"], env=self.env, stdout=self.said, stderr=self.said)
        self.wait(lambda: os.path.exists(f"{self.dir}/scootbg-{self.env['WAYLAND_DISPLAY']}.sock") or self.daemon.poll() is not None, "the daemon has no socket")

    def down(self):
        self.run(self.program, "kill")
        try:
            if self.daemon.wait(5) != 0:
                raise Wrong(f"the daemon ended with {self.daemon.returncode}")
        except subprocess.TimeoutExpired:
            raise Wrong("the daemon does not end")

    def query(self):
        if self.daemon.poll() is not None:
            raise Wrong(f"the daemon ended with {self.daemon.returncode}")
        answer = self.run(self.program, "query")
        if answer.returncode != 0:
            raise Wrong("query: " + answer.stderr.decode(errors="replace"))
        return answer.stdout

    def shots(self):
        out = []
        for output in "12":
            path = f"{self.dir}/shot{output}.png"
            made = self.msg("screenshot", "--no-cursor", "--output", output, "--out", path)
            if made.returncode != 0:
                raise Wrong("no screenshot: " + made.stderr.decode(errors="replace"))
            with open(path, "rb") as f:
                out.append(f.read())
        return out

    def players(self):
        with open(f"/proc/{self.daemon.pid}/task/{self.daemon.pid}/children") as f:
            return f.read().split()

    def ticks(self):
        with open(f"/proc/{self.daemon.pid}/stat") as f:
            return sum(int(n) for n in f.read().rsplit(")", 1)[1].split()[11:13])

    def rest(self):
        """What both screens show once nothing moves any more."""
        said, last = self.query(), self.shots()
        end = time.monotonic() + 15
        while time.monotonic() < end:
            time.sleep(0.12)
            now, shots = self.query(), self.shots()
            if now == said and shots == last and not self.players():
                return shots
            said, last = now, shots
        raise Wrong("it does not come to rest")

    def close(self):
        for p in (self.daemon, *self.windows, self.server):
            if p and p.poll() is None:
                p.send_signal(signal.SIGTERM)
                try:
                    p.wait(5)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()
        shutil.rmtree(self.dir, ignore_errors=True)


def color(r):
    # Few, so that one is often gone back to while another is still on its way in.
    return r.choice(["#204060", "#a03010", "#80c040"])


def way(r):
    if r.random() < 0.3:
        return []
    out = ["--transition", r.choice(WAYS), "--duration-ms", str(r.choice([1, 40, 150, 400]))]
    return out + (["--angle", str(r.randrange(360))] if r.random() < 0.3 else [])


def place(r, maps):
    return (["--output", r.choice(["headless", "headless-2"])] if r.random() < 0.4 else []) + (["--workspace", str(r.randint(1, 3))] if maps and r.random() < 0.3 else [])


def table(r, room):
    if r.random() < 0.5:
        return {"color": color(r)}
    return {"image": f"{room.dir}/{r.choice(['0', '1', '2', 'none'])}.png", "mode": r.choice(["fill", "fit", "center", "tile"])}


def step(r, room, tale, maps):
    """One command. A plain `clear` over a workspace's own wallpaper is forgotten when
    the daemon starts again, as with Rust's: a storm that `maps` those has none."""
    kind = r.random()
    if kind < 0.6:
        what = color(r) if r.random() < 0.4 else f"{room.dir}/{r.randrange(3)}.png"
        words = ["set", what] + way(r) + place(r, maps)
        if not what.startswith("#") and r.random() < 0.5:
            words += ["--mode", r.choice(["fill", "fit", "center", "stretch", "tile"])]
    elif kind < 0.68:
        words = ["clear"] + (["--workspace", str(r.randint(1, 3))] if maps else place(r, maps))
    elif kind < 0.8:
        section = table(r, room)
        if r.random() < 0.5:
            section["output"] = {"headless-2": table(r, room)}
        if maps and r.random() < 0.4:
            section["workspace"] = {str(r.randint(1, 3)): table(r, room)}
        words = ["apply-config", json.dumps(section)]
    elif kind < 0.9:
        words = ["action", "focus-workspace-index", str(r.randint(1, 3)), "--output", r.choice("12")]
    else:
        words = ["output-scale", r.choice("12"), r.choice(["1", "1.25", "1.5", "2"])]
    tale.append(" ".join(words))
    if words[0] in ("action", "output-scale"):
        room.msg(*words)
        return None
    # A way in answers when it is over: the next command comes in between.
    return subprocess.Popen([room.program, *words], env=room.env, stdout=room.said, stderr=room.said)


def storm(room, seed, steps):
    r, tale, asked = random.Random(seed), [], []
    shutil.rmtree(room.dir + "/state", ignore_errors=True)
    for output in "12":
        room.msg("output-scale", output, "1")
        room.msg("action", "focus-workspace-index", "1", "--output", output)
    room.up()
    try:
        for _ in range(steps):
            asked.append(step(r, room, tale, seed % 2 == 1))
            if r.random() < 0.3:
                room.query()
            time.sleep(r.choice([0, 0.016, 0.03, 0.05, 0.1, 0.25, 0.4]))
        for p in asked:
            if p:
                try:
                    p.wait(20)
                except subprocess.TimeoutExpired:
                    raise Wrong("a command never heard back")
        for m in json.loads(room.rest() and room.query())["workspaces"]:
            # Kept is what each has, not whether a `set` came after it, as with Rust's.
            shows = m["shows"]
            words = [shows["color"]] if "color" in shows else [shows["image"], "--mode", shows["mode"]]
            room.run(room.program, "set", *words, "--workspace", m["workspace"], *(["--output", m["output"]] if m["output"] else []))
        was, said = room.rest(), room.query()
        before = room.ticks()
        time.sleep(0.3)
        if room.ticks() - before > 1:
            raise Wrong("it works though nothing moves")
        room.down()
        room.up()
        fresh, after = room.rest(), room.query()
        for output in range(2):
            if was[output] != fresh[output]:
                keep = os.environ.get("STORM_PICTURES")
                if keep:
                    for name, shot in (("was", was[output]), ("fresh", fresh[output])):
                        with open(f"{keep}/bg-{seed}-{output + 1}-{name}.png", "wb") as f:
                            f.write(shot)
                raise Wrong(f"output {output + 1} does not show what a fresh daemon does; query said\n{said.decode()}and a fresh one\n{after.decode()}")
        room.down()
    except Wrong as why:
        print("\n".join(tale))
        print(f"BAD seed {seed}: {why}")
        return False
    finally:
        for p in asked:
            if p and p.poll() is None:
                p.kill()
                p.wait()
        if room.daemon.poll() is None:
            room.daemon.kill()
            room.daemon.wait()
    return True


def main():
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    first, count = int(sys.argv[3]), int(sys.argv[4])
    room = Room(os.path.realpath(sys.argv[1]), os.path.realpath(sys.argv[2]))
    try:
        room.furnish()
        for seed in range(first, first + count):
            if not storm(room, seed, int(os.environ.get("STEPS", "12"))):
                return 1
    except Wrong as why:
        sys.exit(f"BAD: {why}")
    finally:
        room.close()
    print(f"ok: {count} storms from {first}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
