#!/usr/bin/env python3
"""twin-ends.py SCOOT [FOLDER]: whether twin-storm.py leaves no compositor behind when it is cut
off in the middle of its sessions: told to end, hung up on, killed, or with nobody left who
reads what it says, which is all that a lost ssh does. FOLDER: where the twin-storm.py to try is."""
import os, signal, subprocess, sys, tempfile, time
SCOOT = os.path.realpath(sys.argv[1]); AT = os.path.realpath(sys.argv[2] if sys.argv[2:] else os.path.dirname(__file__))


def mine(mark):
    """The compositors of that storm: they have its mark in their environment."""
    found = {}
    for p in filter(str.isdigit, os.listdir('/proc')):
        try:
            words = open(f'/proc/{p}/cmdline', 'rb').read().split(b'\0')
            if b'--headless' in words and mark in open(f'/proc/{p}/environ', 'rb').read().split(b'\0'): found[int(p)] = os.path.dirname(words[words.index(b'--socket') + 1].decode())
        except OSError: pass
    return found


def tried(how):
    mark = f'TWIN_ENDS={os.getpid()}-{how}'
    with tempfile.TemporaryFile('w+') as said:
        # What it says goes to a pipe for the lost ssh, whose end is closed.
        storm = subprocess.Popen([sys.executable, AT + '/twin-storm.py', SCOOT, SCOOT, '1', '500'], env=dict(os.environ, JOBS='2', WHOLE='1', **dict([mark.split('=')])), stdout=subprocess.PIPE if how == 'a lost ssh' else said, stderr=subprocess.STDOUT)
        # Two sessions, each on two compositors, and well inside them.
        end = time.time() + 20; there = {}
        while len(there) < 4 and storm.poll() is None and time.time() < end: time.sleep(.05); there = mine(mark.encode())
        time.sleep(1); there |= mine(mark.encode())
        if len(there) < 4 or storm.poll() is not None: storm.kill(); storm.wait(); said.seek(0); last = said.read()[-200:]; wrong = f'only {len(there)} compositors came up: {last}'
        else:
            if how == 'a lost ssh': storm.stdout.close()
            else: storm.send_signal(getattr(signal, how))
            try: storm.wait(5); wrong = ''
            except subprocess.TimeoutExpired: wrong = 'it goes on'
            end = time.time() + 2
            while (left := mine(mark.encode())) and time.time() < end: time.sleep(.05)
            folders = [d for d in there.values() if os.path.exists(d)]
            if left: wrong += f' {len(left)} compositors are left'
            # Killed, it can take no folder away.
            if folders and how != 'SIGKILL': wrong += f' {len(folders)} folders are left'
        if storm.poll() is None: storm.kill(); storm.wait()
        for p, d in {**there, **mine(mark.encode())}.items():
            if p in mine(mark.encode()): os.kill(p, signal.SIGKILL)
            subprocess.run(['rm', '-rf', '--', d])
    print(f'{"BAD " if wrong else "ok  "} {how}, with {len(there)} compositors: {wrong.strip() or "none is left"}', flush=True)
    return bool(wrong)


sys.exit(any([tried(h) for h in ('SIGTERM', 'SIGHUP', 'SIGINT', 'SIGKILL', 'a lost ssh')]))
