#!/usr/bin/env python3
"""stuck-home.py SCOOT SCOOTLOCK: a home folder on a disk that does not answer keeps nobody out.

The locker has to show the field for the
password within a few seconds, to say what it does without, and to end when it is told.
It runs as a copy beside a password checker that only says it is ready, so PAM is not asked.
The disk is that of stuck-disk.py, which says what it takes. Ends with 1 if something is
wrong, and with 75 where there can be no such disk."""

import importlib.util, os, select, shutil, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("stuck", HERE + "/stuck-disk.py")
stuck = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stuck)
Wrong = stuck.storm.Wrong
# One disk is waited for once, for a second.
SOON = 5


def ends(program, what):
    program.terminate()
    try:
        program.wait(3)
    except subprocess.TimeoutExpired:
        raise Wrong(f"{what} does not end")


def dead_keys(kind):
    def scene(room, disk, program):
        os.mkdir(room.dir + "/home")
        os.symlink(room.dir + "/disk/" + kind, room.dir + "/home/.XCompose")
        return lock(room, disk, program, room.dir + "/home", kind)

    return scene


def link(name, told=True):
    def scene(room, disk, program):
        at = room.dir + "/home/" + name
        os.makedirs(os.path.dirname(at))
        os.symlink(room.dir + "/disk/looked-up", at)
        return lock(room, disk, program, room.dir + "/home", "looked-up", told)

    return scene


def zone(room, disk, program):
    """The clock then shows UTC's time, which is no reason to say anything."""
    os.mkdir(room.dir + "/home")
    return lock(room, disk, program, room.dir + "/home", "looked-up", told=False, TZ=":" + room.dir + "/disk/looked-up")


def whole(room, disk, program):
    return lock(room, disk, program, room.dir + "/disk/looked-up", "looked-up")


def lock(room, disk, program, home, kind, told=True, **more):
    """How long until the field is there. `told`: it has to say what is not there."""
    env = {k: v for k, v in room.env.items() if not k.startswith("XDG_") or k == "XDG_RUNTIME_DIR"}
    env.update(HOME=home, LANG="en_US.UTF-8", **more)
    os.mkdir(room.dir + "/bin")
    shutil.copy(program, room.dir + "/bin/scootlock")
    with open(room.dir + "/bin/scootlock-check", "w") as f:
        f.write("#!/bin/sh\nprintf R >&0\nexec cat > /dev/null\n")
    os.chmod(room.dir + "/bin/scootlock-check", 0o755)
    ours, theirs = os.pipe()
    began = time.monotonic()
    locker = subprocess.Popen([room.dir + "/bin/scootlock", "--ready-fd", str(theirs)], env=env, pass_fds=[theirs], stdout=room.said, stderr=subprocess.PIPE)
    os.close(theirs)
    try:
        there, _, _ = select.select([ours], [], [], SOON)
        if not there or not os.read(ours, 1):
            locked = "true" in room.msg("locked").stdout.decode()
            raise Wrong(f"the field does not show, and the session is {'locked' if locked else 'NOT LOCKED'}" if locker.poll() is None else "the locker ends: " + locker.stderr.read().decode())
        took = time.monotonic() - began
        # The first key reads them, where nothing did before.
        room.msg("type", "a")
        time.sleep(0.3)
        if kind not in disk.asked:
            raise Wrong("nobody asks the disk")
        ends(locker, "the locker")
        try:
            said = locker.communicate(timeout=1)[1].decode()
        except subprocess.TimeoutExpired:
            raise Wrong("what it left behind keeps its messages open")
        if told and "does not answer" not in said:
            raise Wrong("it does not say what it does without: " + said)
        if "without text" in said:
            raise Wrong("it draws no text: " + said)
        return f"the field is there after {took * 1000:.0f} ms"
    finally:
        locker.kill()


SCENES = [("a lock, with dead keys of the user's own that cannot be looked up", dead_keys("looked-up")), ("the same with ones that cannot be read", dead_keys("read")), ("a lock, with the look there", link(".local/state/scoot")), ("a lock, with the fonts there", link(".local/share/fonts", told=False)), ("a lock, with the whole home there", whole), ("a lock, with the time zone there", zone)]


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.split("\n")[0])
    scoot, program = map(os.path.abspath, sys.argv[1:])
    stuck.apart([scoot, program])
    bad = 0
    for name, scene in SCENES:
        room = stuck.storm.Room(scoot, "none")
        disk = None
        try:
            disk = stuck.furnish(room)
            print(f"{name}: ok, {scene(room, disk, program)}", flush=True)
        except (Wrong, OSError, subprocess.TimeoutExpired) as e:
            bad = 1
            print(f"{name}: BAD, {e}", flush=True)
        finally:
            if disk:
                disk.close()
            room.close()
    sys.exit(bad)


if __name__ == "__main__":
    main()
