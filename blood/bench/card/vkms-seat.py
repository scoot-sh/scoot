#!/usr/bin/env python3
"""Stands in for seatd in vkms-room.sh, with a seat that a test takes away and
gives back when it wants, as another terminal would. While it is away, another
program has the card: it is in charge of it and shows a color of its own, on
an overlay plane as well.
    vkms-seat.py CONTROL_SOCKET CARD [seatd's own words, which are ignored]
CONTROL_SOCKET takes one word at a time: away, back, steal (the card obeys
someone else though the seat is given), and answers with what was done."""
import array, fcntl, mmap, os, select, socket, struct, sys

CONTROL, CARD = sys.argv[1:3]
SET_MASTER, DROP_MASTER = 0x641e, 0x641f


def ask(fd, n, form, *words):
    b = bytearray(struct.pack(form, *words)); fcntl.ioctl(fd, 3 << 30 | len(b) << 16 | 0x64 << 8 | n, b); return struct.unpack(form, b)


class Other:
    """Whoever has the screen meanwhile: all of it in one color."""

    def __init__(self):
        self.fd = os.open(CARD, os.O_RDWR | os.O_CLOEXEC)
        try: fcntl.ioctl(self.fd, DROP_MASTER)
        except OSError: pass
        lists = [array.array('I', bytes(256)) for _ in range(4)]; at = [x.buffer_info()[0] for x in lists]
        n = ask(self.fd, 0xa0, '=4Q8I', *at, 64, 64, 64, 64, 0, 0, 0, 0)
        self.ways, spare = [], array.array('I', bytes(256)); n_ = ask(self.fd, 0xb5, '=QII', spare.buffer_info()[0], 64, 0)[1]; self.spare = spare[n_ - 1] if n_ else 0
        for connector, controller in zip(lists[2][:n[6]], lists[1][:n[5]]):
            modes = array.array('B', bytes(68 * 128)); props = [array.array('Q', bytes(1024)) for _ in range(3)]
            got = ask(self.fd, 0xa7, '=4Q12I', props[0].buffer_info()[0], modes.buffer_info()[0], props[1].buffer_info()[0], props[2].buffer_info()[0], 128, 64, 64, 0, connector, 0, 0, 0, 0, 0, 0, 0)
            mode = bytes(modes[:68]); w, h = struct.unpack_from('=H', mode, 4)[0], struct.unpack_from('=H', mode, 14)[0]
            if not w: continue
            d = ask(self.fd, 0xb2, '=6IQ', h, w, 32, 0, 0, 0, 0); frame = ask(self.fd, 0xae, '=7I', 0, w, h, d[5], 32, 24, d[4])[0]
            m = mmap.mmap(self.fd, d[6], offset=ask(self.fd, 0xb3, '=IIQ', d[4], 0, 0)[2]); m[:] = b'\x30\x10\xd0\xff' * (d[6] // 4)
            self.ways.append((array.array('I', [connector]), controller, frame, mode))

    def take(self):
        fcntl.ioctl(self.fd, SET_MASTER)
        for c, controller, frame, mode in self.ways: ask(self.fd, 0xa2, '=Q7I68s', c.buffer_info()[0], 1, controller, frame, 0, 0, 0, 1, mode)
        # On another plane too, which it leaves there.
        if self.spare: ask(self.fd, 0xb7, '=12I', self.spare, controller, frame, 0, 300, 200, 200, 200, 0, 0, 200 << 16, 200 << 16)

    def leave(self): fcntl.ioctl(self.fd, DROP_MASTER)


class Seat:
    def __init__(self):
        self.other, self.client, self.have, self.devices, self.active, self.acked, self.last = Other(), None, b'', {}, True, True, 0

    def say(self, op, body=b'', fd=None):
        self.client.sendmsg([struct.pack('=HH', op | 0x8000, len(body)) + body], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, struct.pack('i', fd))] if fd is not None else [])

    def master(self, on):
        for path, fd in self.devices.values():
            if path == CARD:
                try: fcntl.ioctl(fd, SET_MASTER if on else DROP_MASTER)
                except OSError as e: print('master', on, e, file=sys.stderr)

    def hear(self):
        more = self.client.recv(4096)
        if not more: self.client = None; return
        self.have += more
        while len(self.have) >= 4:
            op, n = struct.unpack_from('=HH', self.have)
            if len(self.have) < 4 + n: return
            body, self.have = self.have[4:4 + n], self.have[4 + n:]
            print('asked', op, file=sys.stderr, flush=True)
            if op == 1: self.say(1, struct.pack('=H', 5) + b'seat0'); self.active and self.say(6)
            elif op == 2: self.say(2)
            elif op == 3:
                path = body[2:].split(b'\0')[0].decode()
                if not self.active: self.say(0x7fff, struct.pack('=i', 1)); continue
                try: fd = os.open(path, os.O_RDWR | os.O_CLOEXEC | os.O_NONBLOCK | os.O_NOCTTY)
                except OSError as e: self.say(0x7fff, struct.pack('=i', e.errno)); continue
                self.last += 1; self.devices[self.last] = (path, fd); path == CARD and self.master(True); self.say(3, struct.pack('=i', self.last), fd)
            elif op == 4:
                x = self.devices.pop(struct.unpack('=i', body)[0], None)
                if x:
                    # As seatd does: the program may have a copy that lives on.
                    try: x[0] == CARD and fcntl.ioctl(x[1], DROP_MASTER)
                    except OSError: pass
                    os.close(x[1])
                self.say(4)
            elif op == 5: self.acked = True; self.say(9)
            elif op == 6: self.say(8)
            elif op == 7: self.say(7)

    def told(self, word):
        """What a test wants; an answer when it is done."""
        if word == 'away':
            if not self.active: return 'is away'
            # The card is taken before the program hears of it.
            self.active = self.acked = False; self.master(False); self.say(5); return 'ok'
        if word == 'acked': return 'yes' if self.acked else 'no'
        if word == 'other': self.other.take(); return 'ok'
        if word == 'leave': self.other.leave(); return 'ok'
        if word == 'back':
            if self.active: return 'is here'
            if not self.acked: return 'not let go'
            self.active = True; self.master(True); self.say(6); return 'ok'
        if word == 'steal': self.master(False); return 'ok'
        if word == 'mend': self.master(True); return 'ok'
        return 'what?'


def main():
    for p in ('/run/seatd.sock', CONTROL):
        if os.path.exists(p): os.unlink(p)
    door, control = socket.socket(socket.AF_UNIX), socket.socket(socket.AF_UNIX)
    door.bind('/run/seatd.sock'); door.listen(4); os.chmod('/run/seatd.sock', 0o666); control.bind(CONTROL); control.listen(4); os.chmod(CONTROL, 0o666)
    seat, tests = Seat(), []
    while True:
        ready, _, _ = select.select([door, control, *([seat.client] if seat.client else []), *tests], [], [])
        for s in ready:
            if s is door: seat.client = door.accept()[0]; seat.have = b''
            elif s is control: tests.append(control.accept()[0])
            elif s is seat.client: seat.hear()
            elif s in tests:
                word = s.recv(64).decode().strip()
                if not word: tests.remove(s); s.close(); continue
                s.sendall((seat.told(word) + '\n').encode())


main()
