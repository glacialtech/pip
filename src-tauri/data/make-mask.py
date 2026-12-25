"""Rasterize the bundled public-domain Natural Earth coast rings for map fitting.

Run after make-coast.cjs. The output is a 512 by 512 parity mask, one bit per
Web Mercator pixel, with land set and water clear.
"""

from pathlib import Path

WORLD = 1 << 17
SIDE = 512


class Bits:
    def __init__(self, data: bytes):
        self.data = data
        self.at = 0

    def take(self, count: int) -> int:
        value = 0
        for bit in range(count):
            value |= ((self.data[self.at >> 3] >> (self.at & 7)) & 1) << bit
            self.at += 1
        return value

    def rice(self, k: int) -> int:
        high = 0
        while self.take(1):
            high += 1
        value = (high << k) | self.take(k)
        return -(value + 1) // 2 if value & 1 else value // 2


def rings(data: bytes):
    bits = Bits(data)
    for _ in range(bits.take(16)):
        count = bits.take(16)
        x, y = bits.take(17), bits.take(17)
        points = [(x * SIDE / WORLD, y * SIDE / WORLD)]
        for offset in range(1, count, 32):
            k = bits.take(4)
            for _ in range(min(32, count - offset)):
                x += bits.rice(k)
                y += bits.rice(k)
                points.append((x * SIDE / WORLD, y * SIDE / WORLD))
        yield points


def main():
    folder = Path(__file__).parent
    rows = bytearray(SIDE * SIDE)
    for points in rings((folder / "coast.bin").read_bytes()):
        for y in range(max(0, int(min(p[1] for p in points))), min(SIDE, int(max(p[1] for p in points)) + 1)):
            scan = y + 0.5
            cuts = []
            for a, b in zip(points, points[1:] + points[:1]):
                if (a[1] <= scan < b[1]) or (b[1] <= scan < a[1]):
                    cuts.append(a[0] + (scan - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
            cuts.sort()
            for left, right in zip(cuts[::2], cuts[1::2]):
                for x in range(max(0, int(left)), min(SIDE, int(right) + 1)):
                    if left <= x + 0.5 < right:
                        rows[y * SIDE + x] ^= 1
    packed = bytearray((len(rows) + 7) // 8)
    for i, value in enumerate(rows):
        packed[i >> 3] |= value << (i & 7)
    (folder / "worldmask.bin").write_bytes(packed)
    print(f"Wrote {len(packed)} bytes")


if __name__ == "__main__":
    main()
