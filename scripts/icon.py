#!/usr/bin/env python3
"""Draws the rustCast icon as an .icns file. Standard library only.

The mark is original: a teal tile with an upright bar and an orange quarter
disc, an abstract "r". `menu_bar_image` in crates/app/src/style.rs draws the
same shape for the menu bar.

The file is written directly, because `iconutil` fails in restricted shells.

Usage: icon.py <output.icns>
"""

import math
import struct
import sys
import zlib

TOP, BOTTOM = (0x11, 0xA8, 0x9A), (0x0B, 0x7C, 0x72)
BAR, DISC = (0xF0, 0xFD, 0xFA), (0xFB, 0x92, 0x3C)


def rounded_box(x, y, cx, cy, half_w, half_h, radius):
    """Signed distance to a rounded rectangle; negative inside."""
    dx, dy = abs(x - cx) - half_w + radius, abs(y - cy) - half_h + radius
    return math.hypot(max(dx, 0), max(dy, 0)) + min(max(dx, dy), 0) - radius


def quarter_disc(x, y, left, top, radius):
    """Signed distance (close to the edge) to a disc quarter below and right of a corner."""
    return max(math.hypot(x - left, y - top) - radius, left - x, top - y)


def render(size):
    """RGBA rows. Coordinates run from 0 to 1; coverage smooths the edges."""

    def coverage(distance):
        return min(max(0.5 - distance * size, 0.0), 1.0)

    rows = bytearray()
    for row in range(size):
        rows.append(0)  # PNG filter: none
        y = (row + 0.5) / size
        tile = [a + (b - a) * y for a, b in zip(TOP, BOTTOM)]
        for column in range(size):
            x = (column + 0.5) / size
            alpha = coverage(rounded_box(x, y, 0.5, 0.5, 0.4, 0.4, 0.18))
            pixel = tile
            if alpha > 0:
                for ink, distance in (
                    (BAR, rounded_box(x, y, 0.36, 0.5, 0.055, 0.21, 0.014)),
                    (DISC, quarter_disc(x, y, 0.45, 0.29, 0.22)),
                ):
                    c = coverage(distance)
                    if c > 0:
                        pixel = [p + (i - p) * c for p, i in zip(pixel, ink)]
            rows += bytes([round(v) for v in pixel] + [round(alpha * 255)])
    return bytes(rows)


def png(size):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"".join([
        b"\x89PNG\r\n\x1a\n",
        chunk(b"IHDR", header),
        chunk(b"sRGB", b"\0"),
        chunk(b"IDAT", zlib.compress(render(size), 9)),
        chunk(b"IEND", b""),
    ])


# PNG entries of an .icns file: type code and pixel size ("@2x" ones last).
ENTRIES = [
    (b"icp4", 16), (b"icp5", 32), (b"ic07", 128), (b"ic08", 256), (b"ic09", 512),
    (b"ic11", 32), (b"ic12", 64), (b"ic13", 256), (b"ic14", 512), (b"ic10", 1024),
]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    images = {size: png(size) for size in {size for _, size in ENTRIES}}
    body = b"".join(
        kind + struct.pack(">I", len(images[size]) + 8) + images[size] for kind, size in ENTRIES
    )
    with open(sys.argv[1], "wb") as file:
        file.write(b"icns" + struct.pack(">I", len(body) + 8) + body)


if __name__ == "__main__":
    main()
