#!/usr/bin/env python3
"""order-mac.py [LIST]: writes order/mac/scoot.txt again, on a Mac: the functions that the client
runs at its start and in its common commands, for the linker to lay side by side. macOS
reads a program by pages of 16 kB, and strewn over the file they were 55 pages of memory.

The client is built once more with a note at the entry of each function (clang's coverage), as
the package builds it but for that, and plays the commands below, those for a compositor to a
socket of its own. Functions of more commands come first. Needs blood, its packages and clang
(BLOOD_CC, else the one on PATH). An old list breaks nothing: `mac-symbols.py` says how
many of its names are gone."""

import bisect
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.realpath(__file__))
BLOOD = os.path.dirname(os.path.dirname(HERE))
LOOKS = os.path.join(os.path.dirname(BLOOD), "looks")
EAR = r"""
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
extern const char start __asm("__mh_execute_header");
void __sanitizer_cov_trace_pc_guard_init(uint32_t *a, uint32_t *b) { if (a != b && !*a) while (a < b) *a++ = 1; }
void __sanitizer_cov_trace_pc_guard(uint32_t *new) {
    const char *path = getenv("HEARD");
    if (!*new || !path) return;
    *new = 0;
    char s[24];
    int n = snprintf(s, 24, "%lx\n", (long)((char *)__builtin_return_address(0) - &start)), fd = open(path, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600);
    if (fd < 0 || write(fd, s, n) != n) abort();
    close(fd);
}
"""
REPLIES = {
    "version": '{"type":"version","version":"0.9.0","protocol":18}',
    "windows": '{"type":"windows","windows":[{"id":4,"app_id":"mail","focused":true,"output":1,"workspace":1,"floating":false,"rect":{"x":0,"y":0,"width":400,"height":300}}]}',
    "outputs": '{"type":"outputs","outputs":[]}',
    "wait-idle": '{"type":"idle","waited_ms":213}',
}
SCENES = [
    "--version", "--help", "--headless", "msg help", "msg --help", "msg help windows", "msg help --json",
    "msg version", "msg windows", "msg windows", "msg outputs", "msg action focus-column left", "msg action focus-window-id 5", "msg action close",
    "msg key super+l", "msg type hello", "msg wait-idle", "msg pointer move 10 20", "msg toast hello", "msg no-such-word",
    "look --help", "look list", "look current", "look show linen", "look apply linen", "look apply ginger", "look current", "look revert",
]


def serve(door):
    while True:
        try:
            peer, _ = door.accept()
        except OSError:
            return
        line = b""
        while not line.endswith(b"\n") and (piece := peer.recv(65536)):
            line += piece
        kind = re.search(rb'"type":\s*"([^"]+)"', line)
        peer.sendall(REPLIES.get(kind[1].decode().replace("_", "-") if kind else "", '{"type":"ok"}').encode() + b"\n")
        peer.close()


def built(folder):
    """The program that listens to itself, and where each of its functions begins."""
    clang = shutil.which(os.environ.get("BLOOD_CC", "clang"))
    with open(os.path.join(os.path.dirname(BLOOD), "nix/blood-apps.nix"), encoding="utf-8") as file:
        level = re.search(r'optOnMac = "(.)"', file.read())[1]
    ear, cc, names = f"{folder}/ear.o", f"{folder}/cc", f"{folder}/map"
    with open(f"{folder}/ear.c", "w", encoding="utf-8") as file:
        file.write(EAR)
    subprocess.run([clang, "-O2", "-mmacosx-version-min=15.0", "-c", f"{folder}/ear.c", "-o", ear], check=True)
    with open(cc, "w", encoding="utf-8") as file:
        file.write(f"""#!/bin/bash
for w in "$@"; do [ "$w" != -c ] || exec '{clang}' -fsanitize-coverage=func,trace-pc-guard "$@"; done
exec '{clang}' "$@" '{ear}' '-Wl,-map,{names}'
""")
    os.chmod(cc, 0o755)
    env = dict(os.environ, BLOOD_CC=cc, BLOOD_DB=f"{folder}/store", BLOOD_CACHE_DIR=f"{folder}/cache")
    env.setdefault("BLOOD_PKG_CACHE", os.path.expanduser("~/.cache/blood/v1/pkgs"))
    program = f"{folder}/scoot"
    subprocess.run(["blood", "build", "scoot.main", "--release", f"--opt={level}", "-o", program], cwd=BLOOD, env=env, stdout=sys.stderr, check=True)
    with open(names, encoding="utf-8", errors="replace") as file:
        rows = re.findall(r"^0x([0-9A-F]+)\t0x([0-9A-F]+)\t\[ *\d+\] (\S+)$", file.read().split("# Dead Stripped")[0], re.M)
    places = sorted((int(at, 16) - (1 << 32), int(size, 16), name) for at, size, name in rows if int(size, 16))
    return program, places


def main():
    if sys.platform != "darwin" or len(sys.argv) > 2:
        sys.exit(__doc__)
    to = os.path.abspath(sys.argv[1]) if sys.argv[1:] else os.path.join(BLOOD, "order/mac/scoot.txt")
    with tempfile.TemporaryDirectory(dir="/tmp") as folder:
        program, places = built(folder)
        door = socket.socket(socket.AF_UNIX)
        door.bind(f"{folder}/s")
        door.listen(8)
        threading.Thread(target=serve, args=(door,), daemon=True).start()
        env = {"HOME": f"{folder}/home", "XDG_RUNTIME_DIR": f"{folder}/run", "SCOOT_SOCKET": f"{folder}/s", "SCOOT_LOOKS_DIR": LOOKS,
               # No `ps`: a helix of yours is not told of these looks.
               "PATH": "/none", "HEARD": f"{folder}/heard"}
        os.mkdir(env["HOME"])
        os.mkdir(env["XDG_RUNTIME_DIR"], 0o700)
        ran = {}
        for number, scene in enumerate(SCENES):
            open(env["HEARD"], "w", encoding="utf-8").close()
            subprocess.run([program, *scene.split()], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60)
            with open(env["HEARD"], encoding="utf-8") as file:
                heard = [int(line, 16) for line in file]
            if len(heard) < 50:
                sys.exit(f"order-mac: `{scene}` ran only {len(heard)} functions")
            for turn, at in enumerate(heard):
                place = places[bisect.bisect_right(places, (at, 1 << 60, "")) - 1]
                if not place[0] <= at < place[0] + place[1]:
                    sys.exit(f"order-mac: nothing is known at {at:x}")
                ran.setdefault(place[2], (number, turn, set()))[2].add(scene)
        names = sorted(ran, key=lambda name: (-len(ran[name][2]), ran[name][:2]))
        with open(to, "w", encoding="utf-8") as file:
            file.write("".join(f"{name}\n" for name in names))
        print(f"{len(names)} functions of {len(SCENES)} commands, {sum(size for _, size, name in places if name in ran)} bytes")


if __name__ == "__main__":
    main()
