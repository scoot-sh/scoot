#!/usr/bin/env python3
"""control.py SCOOT: programs that ask the control socket too much, each against a
compositor of its own, while a window waits for its answers."""
import os, select, socket, sys, time
from limits import Slow
from storms import apart, cases, reap, run, waits

IDLE = b'{"type":"wait_idle","quiet_ms":3000,"timeout_ms":3000}\n'
WORST = 300  # ms. One screenshot takes 30.


def call(world):
    s = socket.socket(socket.AF_UNIX); s.connect(world.dir + '/s'); return s


def flood(w, line, first=b''):
    """A megabyte of it at once, by one who reads what comes."""
    o = w.client('o'); s = call(w); report = w.dir + '/flood'
    def play():
        s.setblocking(False); data = first + line * (1_000_000 // len(line)); got = at = 0; start = last = time.time(); shut = False
        while time.time() < start + 12:
            r, x, _ = select.select([s], [s] if at < len(data) else [], [], 4)
            if not r and not x: break
            try:
                if x: at += s.send(data[at:at + 65536])
                if r:
                    d = s.recv(1 << 20)
                    if not d: shut = True; break
                    got += len(d); last = time.time()
            except BlockingIOError: pass
            except OSError: shut = True; break
        with open(report, 'w') as f: f.write(f'{at} {got} {last - start:.1f} {int(shut)}')
    p = apart(play); s.close()
    waits(w, o, 5, worst=WORST)
    # Somebody else on the same socket has his turn too.
    if w.proc.poll() is None:
        t = time.time(); w.ask(type='version'); took = (time.time() - t) * 1000
        if took > WORST: w.faults.append(Slow(f'another caller waits {took:.0f} ms, over {WORST}'))
    reap(p); at, got, took, shut = open(report).read().split()
    w.notes.append(f'{int(at) >> 10} KB asked, {int(got) >> 10} KB answered in {took} s{", then hung up" if shut == "1" else ""}')


def empty_lines(w): flood(w, b'\n')
def empty_lines_behind_a_wait(w): flood(w, b'\n', IDLE)
def looks(w): flood(w, b'{"type":"looks"}\n')
def looks_behind_a_wait(w): flood(w, b'{"type":"looks"}\n', IDLE)
def screenshots(w): flood(w, b'{"type":"screenshot"}\n')
def windows(w):
    c = w.client('h')
    for i in range(60): c.window('n' * 500)
    flood(w, b'{"type":"windows"}\n')


def odd_requests(w):
    """Deep, long and wrong JSON; each is answered at once."""
    o = w.client('o'); back = bytes([92])
    for name, text in {
        'brackets': b'[' * 1000000, 'objects': b'{"a":' * 200000, 'keys': b'{' + b','.join(b'"k%d":1' % i for i in range(80000)) + b'}',
        'digits': b'{"type":"scroll","dx":' + b'9' * 900000 + b',"dy":1}', 'fraction': b'{"type":"scroll","dx":0.' + b'1' * 900000 + b'e5,"dy":1e308}',
        'the same key': b'{"type":"version"' + b',"type":"version"' * 50000 + b'}', 'subscribe': b'{"type":"subscribe","events":[' + b','.join([b'"output"'] * 60000) + b']}',
        'escapes': b'{"type":"type","text":"' + (back + b'u0041') * 16000 + b'"}', 'half a pair': b'{"type":"type","text":"' + back + b'ud800' + back + b'udfff' + back + b'ud800"}',
        'far scroll': b'{"type":"scroll","dx":1e308,"dy":-1e308}', 'far move': b'{"type":"pointer_move","x":1e308,"y":-1e308}',
        'toast': b'{"type":"toast","source":"a","message":"b","value":1e308,"max":1e-308}', 'over the size': b'x' * (3 << 20),
    }.items():
        s = call(w); s.settimeout(10); t = time.time()
        try: s.sendall(text + b'\n')
        except TimeoutError: pass
        except OSError: pass
        try: s.recv(200)
        except TimeoutError: w.faults.append(f'{name}: no answer')
        except OSError: pass
        took = (time.time() - t) * 1000; s.close()
        if w.proc.poll() is not None: w.faults.append(f'{name}: it died'); return
        if took > WORST: w.faults.append(Slow(f'{name}: {took:.0f} ms, over {WORST}'))
    waits(w, o, .3)


if __name__ == '__main__': run(cases(globals()), sys.argv[1])
