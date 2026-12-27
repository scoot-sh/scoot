#!/usr/bin/env python3
"""in-flight.py COUNT COMMAND...: runs COMMAND while COUNT descriptors are on their way in sockets
that nobody reads. The system counts them for all programs of a user together, against the limit
(1024, mostly) of whichever sends the next one. Exits as COMMAND does.

Only as a user with nothing else running (as-other.sh), or every other program of this one fails."""
import array, os, pwd, resource, socket, subprocess, sys
try: who = pwd.getpwuid(os.getuid()).pw_name
except KeyError: who = f'u{os.getuid()}'
if who != f'u{os.getuid()}': sys.exit(f'in-flight.py: not as {who}, whose other programs could send no descriptor meanwhile; bench/as-other.sh runs it as nobody else')
soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE); resource.setrlimit(resource.RLIMIT_NOFILE, (hard, hard))
pairs = []; f = os.open('/dev/null', os.O_RDONLY); n = 0; most = int(sys.argv[1])
while n < most:
    pairs.append(socket.socketpair())
    for _ in range(4):
        k = min(200, most - n)
        if k: pairs[-1][0].sendmsg([b'x'], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', [f] * k))]); n += k
print(n, 'descriptors on their way', flush=True)
usual = lambda: resource.setrlimit(resource.RLIMIT_NOFILE, (soft, hard))
sys.exit(subprocess.run(sys.argv[2:], preexec_fn=usual).returncode)
