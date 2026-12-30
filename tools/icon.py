"""Draws res/app.ico: white sound bars on a blue rounded square."""
import struct, sys, zlib
def png(n):
    def inside(x, y, x0, y0, x1, y1, r):
        cx, cy = min(max(x, x0 + r), x1 - r), min(max(y, y0 + r), y1 - r)
        return x0 <= x <= x1 and y0 <= y <= y1 and (x - cx) ** 2 + (y - cy) ** 2 <= r * r
    bars = [(0.18, .16), (0.34, .34), (0.50, .56), (0.66, .34), (0.82, .16)]
    k, rows = 4, b''
    for j in range(n):
        rows += b'\0'
        for i in range(n):
            a = w = 0
            for v in range(k):
                for u in range(k):
                    x, y = (i + (u + .5) / k) / n, (j + (v + .5) / k) / n
                    if inside(x, y, .02, .02, .98, .98, .2):
                        a += 1
                        w += any(inside(x, y, c - .05, .5 - h / 2, c + .05, .5 + h / 2, .05) for c, h in bars)
            t = w / a if a else 0
            rows += bytes(round(c + (255 - c) * t) for c in (37, 99, 235)) + bytes([255 * a // (k * k)])
    ch = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + ch(b'IHDR', struct.pack('>IIBBBBB', n, n, 8, 6, 0, 0, 0)) + ch(b'IDAT', zlib.compress(rows, 9)) + ch(b'IEND', b'')
sizes = [16, 20, 24, 32, 48, 64, 256]; data = [png(n) for n in sizes]
out, off = struct.pack('<HHH', 0, 1, len(sizes)), 6 + 16 * len(sizes)
for n, d in zip(sizes, data):
    out += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(d), off); off += len(d)
open(sys.argv[1], 'wb').write(out + b''.join(data))
