#!/usr/bin/env python3
"""Generate the original, fine-grained hero texture used by the static site."""
import math
from pathlib import Path
import random
import struct
import zlib

WIDTH, HEIGHT = 1440, 760
ROOT = Path(__file__).resolve().parents[1]


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def feature_print():
    rects = []
    for y in range(45):
        for x in range(150):
            u = x / 150
            wave = 25 + 9 * math.sin(u * math.tau * 2 - 1) + 4 * math.sin(u * math.tau * 3)
            density = max(0, min(1, .55 + (y - wave) / 24))
            threshold = ((x * 13 + y * 7 + (x * y) % 11) % 16) / 16
            if y > 6 and density > threshold:
                rects.append(f'<rect x="{x*4}" y="{y*4}" width="2.6" height="2.6"/>')
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 180" preserveAspectRatio="none">'
           '<g fill="#c6e879">' + ''.join(rects) + '</g></svg>\n')
    (ROOT / "docs/feature-print.svg").write_text(svg)


def main():
    feature_print()
    randomizer = random.Random(27)
    rows = bytearray()
    for y in range(HEIGHT):
        rows.append(0)
        v = y / HEIGHT
        for x in range(WIDTH):
            u = x / WIDTH
            copper = math.exp(-((u - .83 + .10 * math.sin(v * 5)) / .26) ** 2) * (.65 + .35 * math.cos(v * 4))
            lower = math.exp(-((u - .20) / .40) ** 2 - ((v - .94) / .24) ** 2)
            olive = math.exp(-((u - .47) / .21) ** 2 - ((v - .52) / .48) ** 2)
            grain = randomizer.random()
            fleck = randomizer.random()
            intensity = (grain - .5) * (16 + 34 * (copper + lower))
            if fleck > .94:
                intensity += 18 * (copper + lower + olive)
            rgb = (
                19 + 120 * copper + 90 * lower + 12 * olive + intensity,
                24 + 30 * copper + 28 * lower + 16 * olive + intensity * .62,
                19 + 3 * copper + 2 * lower + 3 * olive + intensity * .35,
            )
            rows.extend(max(0, min(255, round(channel))) for channel in rgb)
    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)
    image = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    (ROOT / "docs/hero-grain.png").write_bytes(image)


if __name__ == "__main__":
    main()
