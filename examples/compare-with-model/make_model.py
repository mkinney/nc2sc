#!/usr/bin/env python3
"""Writes first-part.stl, the model that first-part.nc should cut (mm).

Our own code. The sizes are those in the README of CamCraft's catalogue case 2d/first-part: a
100 x 60 x 10 plate, a 60 x 30 island up to Z15, and four 6 mm holes at X+-38 Y+-23. CamCraft's
own mesh has square holes of 6.4 mm (an envelope for its checks); this one has round holes.

Usage: python3 make_model.py [first-part.stl]
"""

import math
import struct
import sys

XS = [-50, -42, -34, -30, 30, 34, 42, 50]
YS = [-30, -27, -19, -15, 15, 19, 27, 30]
HOLES = [(x, y) for x in (-38, 38) for y in (-23, 23)]
R = 3.0
N = 128  # sides of a hole; a multiple of 8, so that the corners of its square get a point
tris = []


def quad(a, b, c, d):
    tris.extend([(a, b, c), (a, c, d)])


def face(z, up, skip_island):
    """The plate's top or bottom at z, with the holes."""
    for x0, x1 in zip(XS, XS[1:]):
        for y0, y1 in zip(YS, YS[1:]):
            mid = ((x0 + x1) / 2, (y0 + y1) / 2)
            if skip_island and abs(mid[0]) < 30 and abs(mid[1]) < 15:
                continue
            if mid in HOLES:
                ring(mid, z, up)
                continue
            p = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
            quad(*(p if up else p[::-1]))


def ring(c, z, up):
    """The 8 x 8 square around a hole, less the hole."""
    for (a0, b0), (a1, b1) in edges(c):
        p = [(*a0, z), (*b0, z), (*b1, z), (*a1, z)]
        quad(*(p if up else p[::-1]))


def edges(c):
    pts = []
    for k in range(N + 1):
        t = 2 * math.pi * k / N
        s, co = math.sin(t), math.cos(t)
        m = 4 / max(abs(s), abs(co))
        pts.append(((c[0] + R * co, c[1] + R * s), (c[0] + m * co, c[1] + m * s)))
    return zip(pts, pts[1:])


def walls(x, y, z0, z1):
    p = [(-x, -y), (x, -y), (x, y), (-x, y)]
    for a, b in zip(p, p[1:] + p[:1]):
        quad((*a, z0), (*b, z0), (*b, z1), (*a, z1))


face(0, False, False)
face(10, True, True)
walls(50, 30, 0, 10)
walls(30, 15, 10, 15)
quad((-30, -15, 15), (30, -15, 15), (30, 15, 15), (-30, 15, 15))
for hole in HOLES:
    for (a0, _), (a1, _) in edges(hole):
        quad((*a1, 0), (*a0, 0), (*a0, 10), (*a1, 10))

with open(sys.argv[1] if len(sys.argv) > 1 else "first-part.stl", "wb") as f:
    f.write(b"nc2sc demo model, mm".ljust(80, b" "))
    f.write(struct.pack("<I", len(tris)))
    for t in tris:
        f.write(struct.pack("<12fH", 0, 0, 0, *(float(v) for p in t for v in p), 0))
