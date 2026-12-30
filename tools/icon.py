"""Draws res/icon.svg and res/app.ico: a pen that has written sound. Needs a Mac (sips turns SVG into pixels)."""
import os, struct, subprocess, tempfile
RES = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'res')
def svg(small, px=256):
    # small: for the taskbar, with fewer and bolder strokes
    tip, scale, r = ((34, 172), 1.2, 2) if small else ((48, 178), 1.12, 8)
    slit = '<path d="M0 -20 V-88" stroke="#2059e6" stroke-width="15" stroke-linecap="round"/>' if small else \
           '<path d="M0 -12 V-84" stroke="#2059e6" stroke-width="7" stroke-linecap="round"/><circle cx="0" cy="-88" r="11" fill="#2059e6"/>'
    # the wave it has written, right to left
    bars = [(128, 26, 20), (165, 58, 20), (202, 32, 20)] if small else [(104, 22, 13), (130, 46, 13), (156, 28, 13), (182, 54, 13), (208, 24, 13)]
    y = 204 if small else 203
    s = f'''<svg xmlns="http://www.w3.org/2000/svg" width="{px}" height="{px}" viewBox="0 0 256 256">
<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5b95ff"/><stop offset="1" stop-color="#1a47cf"/></linearGradient></defs>
<rect x="{r}" y="{r}" width="{256 - 2 * r}" height="{256 - 2 * r}" rx="58" fill="url(#g)"/>
<g transform="translate({tip[0]} {tip[1]}) rotate(45) scale({scale})">
<path d="M0 0 C-10 -34 -44 -56 -44 -96 L-31 -146 Q-28 -154 -19 -154 H19 Q28 -154 31 -146 L44 -96 C44 -56 10 -34 0 0 Z" fill="#fff"/>{slit}
</g>
'''
    for x, h, w in bars:
        s += f'<rect x="{x - w / 2}" y="{y - h / 2}" width="{w}" height="{h}" rx="{w / 2}" fill="#fff"/>\n'
    return s + '</svg>\n'
def png(n):
    with tempfile.TemporaryDirectory() as d:
        open(d + '/i.svg', 'w').write(svg(n <= 32, 1024))
        subprocess.run(['sips', '-s', 'format', 'png', d + '/i.svg', '--out', d + '/i.png'], check=True, capture_output=True)
        subprocess.run(['sips', '-z', str(n), str(n), d + '/i.png'], check=True, capture_output=True)
        return open(d + '/i.png', 'rb').read()
open(RES + '/icon.svg', 'w').write(svg(False))
sizes = [16, 20, 24, 32, 40, 48, 64, 256]; data = [png(n) for n in sizes]
out, off = struct.pack('<HHH', 0, 1, len(sizes)), 6 + 16 * len(sizes)
for n, d in zip(sizes, data):
    out += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(d), off); off += len(d)
open(RES + '/app.ico', 'wb').write(out + b''.join(data))
