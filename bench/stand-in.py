#!/usr/bin/env python3
"""stand-in.py: a program that starts, answers and does nothing, for red-test.sh, which copies it under
the name of each program: what a script says of it must be bad. As scoot it opens both its sockets,
takes every connection, and says {} to each line of the control socket; nobody ever sees a window."""
import os, select, signal, socket, sys, time

name, args = os.path.basename(sys.argv[0]), sys.argv[1:]
signal.signal(signal.SIGTERM, lambda *_: os._exit(0))
# There is no checker in it, and it asks nobody: the scripts of the lock may go on.
if name == "lock-probe" and args == ["--pretended"]: print("pretended checker"); sys.exit()
if {"--version", "-V"} & set(args): print(name, "0.0.0"); sys.exit()
if name == "scoot" and args[:1] != ["msg"] and {"--headless", "--nested", "--tty"} & set(args):
    room = os.environ.get("XDG_RUNTIME_DIR", ".")
    ipc = args[args.index("--socket") + 1] if "--socket" in args[:-1] else room + "/scoot.sock"
    ears = []
    for path in (room + "/wayland-1", ipc):
        if os.path.exists(path): os.unlink(path)
        ears.append(socket.socket(socket.AF_UNIX)); ears[-1].bind(path); ears[-1].listen(64)
    asks = []
    while True:
        for s in select.select(ears + asks, [], [])[0]:
            if s in ears:
                c, _ = s.accept(); c.setblocking(False)
                asks.append(c) if s is ears[1] else ears.append(c)
            else:
                try: said = s.recv(65536)
                except OSError: said = b""
                if s in ears[2:]:
                    if not said: ears.remove(s)
                elif not said: asks.remove(s)
                else:
                    try: s.send(b"{}\n" * said.count(b"\n"))
                    except OSError: asks.remove(s)
# One that was asked something says something; a daemon, a panel or a lock stays.
word = args[0] if args else ""
if not name.startswith("scoot") or (word and word[0] != "-" and word != "daemon") or {"--help", "-h", "--check", "--run-id", "--looks-msg", "--list"} & set(args): print("{}"); sys.exit()
while True: time.sleep(1000)
