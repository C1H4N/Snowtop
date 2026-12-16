"""Builds assets/snowtop.ico (and assets/snowtop.png for the README): the same snowflake as
the tray icon (src/icon.rs), drawn at every size Windows asks for. Standard library only.

    python tools/make_icon.py
"""

import math
import os
import struct
import zlib

SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
SUPERSAMPLE = 4


def seg_dist(px, py, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    len2 = dx * dx + dy * dy
    t = 0.0 if len2 <= 0 else max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / len2))
    cx, cy = ax + dx * t, ay + dy * t
    return math.hypot(px - cx, py - cy)


# segments of the snowflake in the 32 px design space (centre 0,0), as in src/icon.rs
SEGS = []
for k in range(6):
    a = k * math.pi / 3 - math.pi / 2
    dx, dy = math.cos(a), math.sin(a)
    SEGS.append((0.0, 0.0, dx * 13, dy * 13))
    bx, by = dx * 8, dy * 8
    for s in (-1, 1):
        b = a + s * math.pi / 4
        SEGS.append((bx, by, bx + math.cos(b) * 4.5, by + math.sin(b) * 4.5))

CORE, EDGE = 1.3, 2.7


def sample(fx, fy):
    """Premultiplied-free RGBA of one point in design space."""
    d = min(seg_dist(fx, fy, *s) for s in SEGS)
    if d < CORE:
        return (236, 245, 255, 255)
    if d < EDGE:
        return (60, 100, 150, (EDGE - d) / (EDGE - CORE) * 255)
    return (0, 0, 0, 0)


def render(n):
    rows = []
    scale = 32.0 / n
    ss = SUPERSAMPLE if n > 16 else 2
    for y in range(n):
        row = bytearray([0])  # PNG filter: none
        for x in range(n):
            r = g = b = a = 0.0
            for sy in range(ss):
                for sx in range(ss):
                    fx = (x + (sx + 0.5) / ss) * scale - 16.0
                    fy = (y + (sy + 0.5) / ss) * scale - 16.0
                    cr, cg, cb, ca = sample(fx, fy)
                    r += cr * ca
                    g += cg * ca
                    b += cb * ca
                    a += ca
            k = ss * ss
            if a > 0:
                row += bytes((round(r / a), round(g / a), round(b / a), round(a / k)))
            else:
                row += bytes((0, 0, 0, 0))
        rows.append(bytes(row))
    return b"".join(rows)


def png(n, raw):
    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def main():
    images = [png(n, render(n)) for n in SIZES]
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for n, data in zip(SIZES, images):
        dim = 0 if n >= 256 else n
        out += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out += b"".join(images)
    path = os.path.join(os.path.dirname(__file__), "..", "assets", "snowtop.ico")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(out)
    print(f"wrote {os.path.normpath(path)} ({len(out)} bytes)")
    with open(os.path.join(os.path.dirname(path), "snowtop.png"), "wb") as f:
        f.write(images[-1])


if __name__ == "__main__":
    main()
