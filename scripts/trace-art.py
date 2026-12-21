#!/usr/bin/env python3
"""Trace the television of the Tube mockup.

The result is crates/gatefold-render/art/tv.bin: the closed lines of each
colour of the television, in the pixels of the mockup x 32. video.rs
draws them.

Run from the top of the repository:

    python3 scripts/trace-art.py

Needs numpy, ImageMagick (magick) and potrace.
"""
import json
import os
import struct
import subprocess
import tempfile
from collections import deque

import numpy as np

MOCKUP = 'docs/planning/mockups/themes/tv-tube-television.png'
OUT = 'crates/gatefold-render/art/tv.bin'
TMP = tempfile.mkdtemp()
X0, Y0, CW, CH, Z = 80, 100, 540, 600, 3
W, H = CW * Z, CH * Z
raw = subprocess.run(['magick', MOCKUP, '-crop', f'{CW}x{CH}+{X0}+{Y0}', '+repage',
                      '-filter', 'Lanczos', '-resize', f'{W}x{H}!', '-depth', '8', 'rgb:-'],
                     capture_output=True, check=True).stdout
img = np.frombuffer(raw, np.uint8).reshape(H, W, 3).astype(np.int32)
PAL = {'black': (0, 0, 0), 'white': (245, 247, 244), 'blue': (45, 125, 188), 'navy': (33, 46, 99),
       'red': (205, 34, 43), 'yellow': (245, 204, 24), 'green': (34, 153, 80), 'dgreen': (25, 114, 60)}
names = list(PAL)
d = np.stack([((img - np.array(c)) ** 2).sum(2) for c in PAL.values()])
cls = d.argmin(0).astype(np.int8)
ix = {n: i for i, n in enumerate(names)}

def flood(seeds, allowed):
    ok = np.isin(cls, [ix[a] for a in allowed])
    out = np.zeros((H, W), bool)
    q = deque()
    for (x, y) in seeds:
        if ok[y, x] and not out[y, x]:
            out[y, x] = True; q.append((x, y))
    while q:
        x, y = q.popleft()
        for nx, ny in ((x+1, y), (x-1, y), (x, y+1), (x, y-1)):
            if 0 <= nx < W and 0 <= ny < H and ok[ny, nx] and not out[ny, nx]:
                out[ny, nx] = True; q.append((nx, ny))
    return out

def dil(m, r):
    o = m.copy()
    for s in range(1, r + 1):
        o[:, s:] |= m[:, :-s]; o[:, :-s] |= m[:, s:]
    m2 = o.copy()
    for s in range(1, r + 1):
        o[s:, :] |= m2[:-s, :]; o[:-s, :] |= m2[s:, :]
    return o
def ero(m, r): return ~dil(~m, r)

def P(x, y): return (int((x - X0) * Z), int((y - Y0) * Z))
# Background: the white wall from the top and side borders, the red floor from the bottom.
border_w = [(x, 0) for x in range(W)] + [(0, y) for y in range(H * 85 // 100)] + [(W-1, y) for y in range(H * 85 // 100)]
bg = flood(border_w, ['white'])
bg |= flood([(x, H-1) for x in range(W)] + [(0, H-5), (W-1, H-5)], ['red'])
# The picture on the screen.
seeds = [P(300, 360), P(350, 400), P(250, 455), P(460, 440), P(300, 560), P(440, 500), P(230, 520), P(400, 470)]
scr = np.zeros((H, W), bool)
for s in seeds:
    c = names[cls[s[1], s[0]]]
    scr |= flood([s], [c])
scr = ero(dil(scr, 5 * Z), 5 * Z)

def trace(mask, name, turd=20):
    pbm = b'P4\n%d %d\n' % (W, H) + np.packbits(mask, axis=1).tobytes()
    name = os.path.join(TMP, name)
    open(name + '.pbm', 'wb').write(pbm)
    subprocess.run(['potrace', '-b', 'geojson', '-t', str(turd), '-a', '1.0', '-O', '0.4',
                    name + '.pbm', '-o', name + '.json'], check=True)
    g = json.load(open(name + '.json'))
    polys = []
    for f in g['features']:
        geom = f['geometry']
        ps = [geom['coordinates']] if geom['type'] == 'Polygon' else geom['coordinates']
        for p in ps:
            # potrace: y up from the bottom of the image.
            polys.append([[(X0 + x / Z, Y0 + (H - y) / Z) for x, y in ring] for ring in p])
    return polys

body = ~bg
yy, xx = np.mgrid[0:H, 0:W]
my = Y0 + yy / Z; mx = X0 + xx / Z
# The floor that shows between the feet is not the TV.
body &= ~((cls == ix['red']) & (my > 645))
# The line between the wall and the floor is not the TV.
body &= ~((cls == ix['black']) & (mx < 91) & (my > 615))
def opened(m, r): return dil(ero(m, r), r)
layers = {'body': body, 'screen': scr}
for n in ['white', 'blue', 'navy', 'red']:
    m = (cls == ix[n]) & body & ~scr
    if n in ('blue', 'navy'):
        m = opened(m, 2)   # no fringe of a mixed colour at an edge
    layers[n] = m
def rdp(pts, eps):
    if len(pts) < 3: return pts
    keep = [0, len(pts) - 1]; st = [(0, len(pts) - 1)]
    P = np.array(pts)
    while st:
        a, b = st.pop()
        if b <= a + 1: continue
        d = P[b] - P[a]; L = np.hypot(*d) or 1.0
        dist = np.abs(d[0] * (P[a+1:b, 1] - P[a, 1]) - d[1] * (P[a+1:b, 0] - P[a, 0])) / L
        i = int(dist.argmax())
        if dist[i] > eps:
            m = a + 1 + i; keep.append(m); st += [(a, m), (m, b)]
    return [pts[i] for i in sorted(set(keep))]
def simp(ring, eps=0.22):
    ring = ring[:-1] if ring[0] == ring[-1] else ring
    h = len(ring) // 2
    r = rdp(ring[:h+1], eps)[:-1] + rdp(ring[h:] + [ring[0]], eps)[:-1]
    return r
out = {}
for n, m in layers.items():
    polys = trace(m, n, turd=30)
    rings = [simp(r) for p in polys for r in p]
    out[n] = [r for r in rings if len(r) >= 3]
INK = {'body': 0, 'screen': 1, 'white': 2, 'blue': 3, 'navy': 4, 'red': 5}
b = bytearray()
for n in ['body', 'white', 'blue', 'navy', 'red', 'screen']:
    b += struct.pack('<BH', INK[n], len(out[n]))
    for r in out[n]:
        b += struct.pack('<H', len(r))
        for x, y in r:
            b += struct.pack('<HH', round(x * 32), round(y * 32))
open(OUT, 'wb').write(b)
for n, p in out.items():
    print(n, len(p), 'rings', sum(len(r) for r in p), 'pts')
print(len(b), 'bytes')
