#!/usr/bin/env python3
"""Clients of the control socket that ask and never read: how long do they keep
everybody else out, and what do they cost meanwhile?

    stalled.py SCOOT [SECONDS]

64 of them, which is as many as there may be. Then one that waits for a still
screen and closes its end for writing: the compositor must not spin on it."""
import json, os, shutil, signal, socket, subprocess, sys, tempfile, time
sys.path.append(os.path.dirname(os.path.abspath(__file__)) + '/..'); import stopped

def ticks(pid): f = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split(); return int(f[11]) + int(f[12])

def main():
    scoot, most = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 30
    d = tempfile.mkdtemp(prefix='blood-desk-stall.', dir='/tmp')
    env = dict(os.environ, XDG_RUNTIME_DIR=d, XDG_CONFIG_HOME=d + '/config'); env.pop('WAYLAND_DISPLAY', None); env.pop('SCOOT_SOCKET', None)
    p = subprocess.Popen([scoot, '--headless', '--socket', d + '/s'], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, preexec_fn=stopped.tied())
    def call():
        for left in reversed(range(100)):
            s = socket.socket(socket.AF_UNIX); s.settimeout(5)
            try: s.connect(d + '/s'); return s
            except BlockingIOError:  # More wait at the door than fit there.
                if not left: raise
                time.sleep(.05)
    def ask():
        try:
            s = call(); s.sendall(b'{"type":"version"}\n'); r = s.makefile().readline(); s.close(); return json.loads(r)['type']
        except (OSError, ValueError) as e: return repr(e)
    try:
        end = time.time() + 10
        while not os.path.exists(d + '/s') and time.time() < end: time.sleep(.02)
        time.sleep(.5)
        waiting = call(); waiting.sendall(b'{"type":"wait_idle","quiet_ms":60000,"timeout_ms":60000}\n'); waiting.shutdown(socket.SHUT_WR)
        a = ticks(p.pid); time.sleep(3); spins = (ticks(p.pid) - a) / 3; print(f'one that waits and has closed its end: {spins:.0f}% of a core')
        bad = []
        for _ in range(63):
            try:
                s = call(); s.setblocking(False); bad.append(s)
                while True: s.send(b'{"type":"outputs"}\n' * 500)
            except OSError: pass
        time.sleep(1)
        print('with every place taken:', ask()); start = time.time(); a = ticks(p.pid)
        while (r := ask()) != 'version' and time.time() < start + most: time.sleep(.25)
        t = time.time() - start
        print(f'answered again after {t:.0f} s' if r == 'version' else f'still locked out after {t:.0f} s: {r}', f'({(ticks(p.pid) - a) / t:.1f}% of a core meanwhile)')
        print('alive' if p.poll() is None else 'GONE')
        return p.poll() is None and r == 'version' and spins < 20
    finally:
        p.send_signal(signal.SIGTERM); p.wait(10); shutil.rmtree(d, ignore_errors=True)
sys.exit(not main())
