#!/usr/bin/env python3
"""Both programs against a compositor that is slow, stuck or goes away: how each ends, what it
says and what of the request came through. A socket of macOS holds 8 kB, so there both sides
have to wait for each other.

usage: stuck.py RUST BLOOD"""

import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time

PATIENCE = 4  # seconds after which one that still waits is ended
LOCKED = 12  # and of `lock --wait`, which gives up by itself after 10
# More than the sockets of either system hold; Linux takes no longer word than this.
WORDS = ["scoot " * 20_000] * 4


def read_line(peer, pause=0.0):
    got = b""
    while not got.endswith(b"\n"):
        piece = peer.recv(65_536)
        if not piece:
            break
        got += piece
        time.sleep(pause)
    return got


def silent(peer, held):
    held.append(read_line(peer))
    time.sleep(LOCKED + 2)


def deaf(peer, held):
    time.sleep(PATIENCE + 2)


def half(peer, held):
    held.append(read_line(peer))
    peer.sendall(b'{"type":"o')
    time.sleep(PATIENCE + 2)


def closes(peer, held):
    pass


def closes_after(peer, held):
    held.append(read_line(peer))


def closes_within(peer, held):
    held.append(read_line(peer))
    peer.sendall(b'{"type":"o')


def slow_reader(peer, held):
    held.append(read_line(peer, 0.005))
    peer.sendall(b'{"type":"ok"}\n')


def slow_writer(peer, held):
    held.append(read_line(peer))
    reply = json.dumps({"type": "error", "message": "x" * 200_000}).encode() + b"\n"
    for at in range(0, len(reply), 9_000):
        peer.sendall(reply[at : at + 9_000])
        time.sleep(0.005)


CASES = [
    (silent, ["version"]),
    (silent, ["subscribe", "lock"]),
    (silent, ["lock", "--wait"]),
    (half, ["version"]),
    (deaf, ["version"]),
    (deaf, ["type", *WORDS]),
    (closes, ["version"]),
    (closes, ["type", *WORDS]),
    (closes_after, ["version"]),
    (closes_after, ["subscribe", "lock"]),
    (closes_within, ["version"]),
    (slow_reader, ["type", *WORDS]),
    (slow_writer, ["version"]),
]


def run(program, server, words, folder):
    path = os.path.join(folder, "s")
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(path)
    listener.listen(4)
    held, peers = [], []

    def serve():
        try:
            while True:
                peer = listener.accept()[0]
                peers.append(peer)
                server(peer, held)
                peer.close()
        except OSError:
            pass

    threading.Thread(target=serve, daemon=True).start()
    child = subprocess.Popen(
        [program, "msg", *words],
        env={"SCOOT_SOCKET": path, "HOME": folder},
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )  # fmt: skip
    try:
        out, err = child.communicate(timeout=LOCKED if "--wait" in words else PATIENCE)
        code = child.returncode
    except subprocess.TimeoutExpired:
        child.kill()
        out, err = child.communicate()
        code = "still waits"
    listener.close()
    os.unlink(path)
    return code, out, err, list(held)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    wrong, codes = 0, set()
    for server, words in CASES:
        with tempfile.TemporaryDirectory(dir="/tmp", prefix="stuck.") as folder:
            rust, blood = (run(program, server, words, folder) for program in sys.argv[1:])
        codes.add(rust[0])
        name = f"{server.__name__}: {' '.join(words)[:20]}"
        said = f"{rust[0]}, {rust[2].decode(errors='replace').strip()[:70]!r}"
        if rust == blood:
            print(f"same    {name}: {said}")
            continue
        # As in cli.pl: what is no JSON is refused in other words.
        if rust[0] == blood[0] == 1 and blood[2].startswith(b"scoot: not a message") and rust[1::2] == blood[1::2]:
            print(f"in other words {name}: {said}")
            continue
        wrong += 1
        print(f"differs {name}")
        for who, r in (("rust", rust), ("blood", blood)):
            print(f"  {who}: {r[0]}, {r[1][:80]}, {r[2][:120]}, heard {[len(h) for h in r[3]]}")
    if len(codes) < 3:
        print("too few kinds of ends: proves nothing")
        sys.exit(75)
    sys.exit(1 if wrong else 0)


main()
