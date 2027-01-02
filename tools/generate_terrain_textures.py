#!/usr/bin/env python3
"""
100% original procedural terrain material textures.

Generates seven 256x256 PNG detail tiles (grass / dirt / road / bridge / water /
ridge / urban) into assets/textures/terrain/ using only the Python standard
library (deterministic hash noise + palettes, no external images sampled).
The game multiplies these detail tiles with its vertex-painted terrain, so
each tile is kept near-neutral with a subtle terrain hue and tiling-safe noise.

Usage:
    python3 tools/generate_terrain_textures.py          # regenerate PNGs
    python3 tools/generate_terrain_textures.py --check  # verify committed PNGs match
"""
from __future__ import annotations

import math
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "assets" / "textures" / "terrain"
SIZE = 256

# Base luminance multiplier and subtle hue (RGB offsets applied to noise value).
TERRAINS: list[tuple[str, int, tuple[int, int, int], str]] = [
    ("grass", 232, (0, 8, -6), "blades"),
    ("dirt", 226, (8, 2, -8), "pebbles"),
    ("road", 222, (0, 0, 2), "asphalt"),
    ("bridge", 228, (2, 2, 0), "planks"),
    ("water", 228, (-8, 0, 10), "ripples"),
    ("ridge", 214, (4, 2, -4), "strata"),
    ("urban", 216, (0, 0, 4), "rubble"),
]


def _hash(x: int, y: int, seed: int) -> float:
    h = (x * 374761393 + y * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFF) / 65535.0


def _smooth(t: float) -> float:
    return t * t * (3.0 - 2.0 * t)


def _vnoise(x: float, y: float, period: int, seed: int) -> float:
    xi, yi = math.floor(x), math.floor(y)
    xf, yf = x - xi, y - yi
    x0, x1 = xi % period, (xi + 1) % period
    y0, y1 = yi % period, (yi + 1) % period
    u, v = _smooth(xf), _smooth(yf)
    a = _hash(x0, y0, seed)
    b = _hash(x1, y0, seed)
    c = _hash(x0, y1, seed)
    d = _hash(x1, y1, seed)
    return (a * (1 - u) + b * u) * (1 - v) + (c * (1 - u) + d * u) * v


def _fbm(x: float, y: float, base_period: int, octaves: int, seed: int) -> float:
    total = 0.0
    amp = 0.5
    norm = 0.0
    for o in range(octaves):
        period = base_period * (1 << o)
        total += _vnoise(x * period, y * period, period, seed + o * 17) * amp
        norm += amp
        amp *= 0.5
    return total / norm


def _sample(style: str, u: float, v: float) -> float:
    """Returns luminance multiplier in roughly [0.55, 1.05] for unit coords u,v in [0,1)."""
    if style == "blades":
        n = _fbm(u, v, 8, 4, 11)
        blade = _vnoise(u * 32.0, v * 8.0, 32, 23)
        streak = max(0.0, blade - 0.62) * 2.2
        return 0.80 + 0.24 * n - 0.18 * streak
    if style == "pebbles":
        n = _fbm(u, v, 6, 4, 31)
        peb = _vnoise(u * 24.0, v * 24.0, 24, 37)
        stone = max(0.0, peb - 0.72) * 3.0
        return 0.82 + 0.22 * n - 0.30 * stone
    if style == "asphalt":
        grain = _hash(int(u * SIZE), int(v * SIZE), 41)
        n = _fbm(u, v, 10, 3, 43)
        crack = _vnoise(u * 12.0, v * 12.0, 12, 47)
        seam = max(0.0, 0.08 - abs(crack - 0.5)) * 6.0
        return 0.80 + 0.12 * n + 0.10 * grain - 0.35 * seam
    if style == "planks":
        n = _fbm(u, v, 8, 3, 53)
        plank = _vnoise(u * 8.0, v * 8.0, 8, 59)
        seam_v = 1.0 if (int(v * 16) % 4 == 0 and abs((v * 16) % 1.0) < 0.12) else 0.0
        seam_u = 1.0 if (int(u * 8 + math.floor(v * 4) * 0.5) % 4 == 0) else 0.0
        return 0.82 + 0.16 * n + 0.08 * plank - 0.30 * max(seam_v, seam_u * 0.7)
    if style == "ripples":
        wave = 0.5 + 0.5 * math.sin((u * 3.0 + v * 2.0) * math.tau * 4.0)
        n = _fbm(u, v, 6, 3, 61)
        ripple = _vnoise(u * 10.0 + wave * 0.6, v * 10.0, 10, 67)
        return 0.80 + 0.14 * n + 0.12 * wave * ripple
    if style == "strata":
        n = _fbm(u, v, 5, 4, 71)
        band = 0.5 + 0.5 * math.sin((v * 6.0 + n * 1.6 + u * 1.2) * math.tau)
        crack = _vnoise(u * 14.0, v * 14.0, 14, 73)
        line = max(0.0, 0.06 - abs(crack - 0.5)) * 5.0
        return 0.72 + 0.22 * n + 0.10 * band - 0.30 * line
    # rubble / urban
    n = _fbm(u, v, 9, 4, 83)
    block = _vnoise(u * 16.0, v * 16.0, 16, 89)
    edge = max(0.0, 0.10 - abs(block - 0.5)) * 3.5
    spec = 0.10 * _hash(int(u * SIZE), int(v * SIZE), 97)
    return 0.72 + 0.20 * n + 0.12 * (block > 0.6) - 0.24 * edge + spec


TARGET_MEAN = 236.0


def render(name: str, base: int, hue: tuple[int, int, int], style: str) -> bytes:
    field: list[list[float]] = []
    total = 0.0
    for y in range(SIZE):
        v = (y + 0.5) / SIZE
        row_m = []
        for x in range(SIZE):
            u = (x + 0.5) / SIZE
            m = _sample(style, u, v)
            row_m.append(m)
            total += m
        field.append(row_m)
    # Normalize brightness so every tile multiplies the vertex-painted terrain
    # near the legacy detail-map luminance (~236/255) instead of darkening it.
    mean = total / (SIZE * SIZE)
    scale = TARGET_MEAN / (base * mean)
    rows = []
    for y in range(SIZE):
        row = bytearray([0])
        for x in range(SIZE):
            val = base * field[y][x] * scale
            r = max(0, min(255, round(val + hue[0])))
            g = max(0, min(255, round(val + hue[1])))
            b = max(0, min(255, round(val + hue[2])))
            row.extend((r, g, b))
        rows.append(bytes(row))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(b"".join(rows), 9))
    png += chunk(b"IEND", b"")
    return png


def main() -> int:
    check = "--check" in sys.argv[1:]
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    mismatches = 0
    for name, base, hue, style in TERRAINS:
        data = render(name, base, hue, style)
        path = OUT_DIR / f"{name}.png"
        if check:
            if not path.is_file() or path.read_bytes() != data:
                print(f"MISMATCH: {path.relative_to(ROOT)} is out of date; run tools/generate_terrain_textures.py")
                mismatches += 1
        else:
            path.write_bytes(data)
    if check:
        if mismatches:
            print(f"Terrain texture check failed: {mismatches} file(s) differ.", file=sys.stderr)
            return 1
        print(f"Terrain texture check passed: {len(TERRAINS)} tiles match generator output.")
        return 0
    print(f"Generated {len(TERRAINS)} terrain textures ({SIZE}x{SIZE}) into assets/textures/terrain/.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
