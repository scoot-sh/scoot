"""Pictures that claim much and cost their maker little."""
import struct, zlib
def chunk(kind, data): return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
def png(w, h, kind=0, bits=1, rows=None, plte=b''):
    per = (w * {0: 1, 2: 3, 3: 1, 6: 4}[kind] * bits + 7) // 8 + 1; c = zlib.compressobj(9); n = per * h if rows is None else per * rows; d = b''
    while n > 0: k = min(n, 1 << 20); d += c.compress(b'\0' * k); n -= k
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, bits, kind, 0, 0, 0)) + (chunk(b'PLTE', plte) if plte else b'') + chunk(b'IDAT', d + c.flush()) + chunk(b'IEND', b'')
def gif(w, h, frames):
    out = b'GIF89a' + struct.pack('<HHBBB', w, h, 0x80, 0, 0) + b'\0\0\0\xff\xff\xff'
    one = b'\x21\xf9\x04\0\x02\0\0\0' + b'\x2c' + struct.pack('<HHHHB', 0, 0, w, h, 0) + b'\x02\x02\x44\x01\0'
    return out + one * frames + b';'
def webp(w, h):
    bits = 0x2f | (w - 1) << 8 | (h - 1) << 22; d = struct.pack('<Q', bits)[:5] + b'\x88\x88\x08\x08' + b'\0' * 40
    d += b'\0' * (len(d) % 2); return b'RIFF' + struct.pack('<I', 12 + len(d)) + b'WEBPVP8L' + struct.pack('<I', len(d)) + d
def inter(w, h):
    raw = b''.join((b'\0' * (((a * 4) + 1) * b)) for a, b in [((w + 7) // 8, (h + 7) // 8), ((w + 3) // 8, (h + 7) // 8), ((w + 3) // 4, (h + 3) // 8), ((w + 1) // 4, (h + 3) // 4), ((w + 1) // 2, (h + 1) // 4), (w // 2, (h + 1) // 2), (w, h // 2)])
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 1)) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b'')
def jpeg(w, h, scans):
    q = b'\xff\xdb\0\x43\0' + b'\1' * 64; sof = b'\xff\xc2' + struct.pack('>HBHHB', 17, 8, h, w, 3) + b'\1\x11\0\2\x11\0\3\x11\0'
    dht = lambda c: b'\xff\xc4' + struct.pack('>HB', 20, c) + b'\1' + b'\0' * 15 + b'\0'
    n = ((w + 7) // 8) * ((h + 7) // 8)
    one = b'\xff\xda' + struct.pack('>HB', 12, 3) + b'\1\0\2\0\3\0' + b'\0\0\0' + b'\0' * (n * 3 // 8 + 1)
    ac = lambda k: b'\xff\xda' + struct.pack('>HB', 8, 1) + bytes([1, 0, k, k, 0]) + b'\0' * (n // 8 + 1)
    return b'\xff\xd8' + q + sof + dht(0) + dht(0x10) + one + b''.join(ac(1 + i % 63) for i in range(scans)) + b'\xff\xd9'
