#!/usr/bin/env python3
"""
Original procedural top-down RTS art generator for Iron Frontier (现代战争 RTS).

Every sprite, terrain texture, icon and app icon in assets/ is drawn from scratch
with Pillow + numpy: no third-party game art, no Red Alert assets or trademarks.
Run: python3 tools/generate_art.py   (requires pillow, numpy)
"""

from __future__ import annotations

import math
import os
import random
from typing import Iterable, Sequence

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ASSETS = os.path.join(ROOT, "assets")
UNIT_DIR = os.path.join(ASSETS, "units")
BLD_DIR = os.path.join(ASSETS, "buildings")
TERRAIN_DIR = os.path.join(ASSETS, "terrain")
FX_DIR = os.path.join(ASSETS, "fx")
ICON_DIR = os.path.join(ASSETS, "ui", "icons")
BRAND_DIR = os.path.join(ASSETS, "brand")

for d in (UNIT_DIR, BLD_DIR, TERRAIN_DIR, FX_DIR, ICON_DIR, BRAND_DIR):
    os.makedirs(d, exist_ok=True)

# Faction palettes (metallic armor tones + accent color)
FACTIONS = {
    "blue": {
        "armor": (78, 98, 118),
        "armor_light": (128, 152, 176),
        "armor_dark": (42, 54, 68),
        "accent": (56, 208, 255),
        "accent2": (28, 120, 190),
        "trim": (190, 230, 255),
    },
    "red": {
        "armor": (112, 82, 72),
        "armor_light": (162, 118, 98),
        "armor_dark": (62, 42, 38),
        "accent": (255, 96, 64),
        "accent2": (190, 46, 32),
        "trim": (255, 198, 150),
    },
}
NEUTRAL_STEEL = (96, 102, 110)
DARK_TRACK = (28, 30, 34)
RUBBER = (20, 22, 25)
HULL_STEEL = (124, 130, 138)
GOLD = (245, 190, 66)


# ---------------------------------------------------------------------------
# Drawing primitives
# ---------------------------------------------------------------------------

def canvas(size: int, scale: int = 2):
    """Create supersampled transparent canvas + draw object."""
    s = size * scale
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im), scale


def finish(im: Image.Image, size: int, scale: int = 2, name: str | None = None, out_dir: str = UNIT_DIR) -> Image.Image:
    out = im.resize((size, size), Image.Resampling.LANCZOS)
    if name:
        out.save(os.path.join(out_dir, name), optimize=True)
    return out


def lerp(a, b, t):
    if isinstance(a, (tuple, list)):
        return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(len(a)))
    return a + (b - a) * t


def shade(c, f: float, alpha: int | None = None):
    r, g, b = (max(0, min(255, int(round(v * f)))) for v in c[:3])
    return (r, g, b, 255 if alpha is None else alpha)


def poly(draw: ImageDraw.ImageDraw, pts: Sequence[tuple[float, float]], fill, outline=None, width: int = 1, s: float = 2):
    p = [(x * s, y * s) for x, y in pts]
    draw.polygon(p, fill=fill)
    if outline:
        draw.line(p + [p[0]], fill=outline, width=max(1, int(width * s)), joint="curve")


def rect(draw: ImageDraw.ImageDraw, box, fill, outline=None, width: int = 1, s: float = 2, radius: float = 0):
    x0, y0, x1, y1 = [v * s for v in box]
    if radius > 0:
        draw.rounded_rectangle([x0, y0, x1, y1], radius=radius * s, fill=fill, outline=outline, width=max(1, int(width * s)))
    else:
        draw.rectangle([x0, y0, x1, y1], fill=fill, outline=outline, width=max(1, int(width * s)))


def circle(draw: ImageDraw.ImageDraw, cx, cy, r, fill, outline=None, width: int = 1, s: float = 2):
    draw.ellipse([(cx - r) * s, (cy - r) * s, (cx + r) * s, (cy + r) * s], fill=fill, outline=outline, width=max(1, int(width * s)))


def line(draw: ImageDraw.ImageDraw, pts, fill, width: float = 1, s: float = 2):
    draw.line([(x * s, y * s) for x, y in pts], fill=fill, width=max(1, int(width * s)))


def chamfer(cx: float, cy: float, w: float, h: float, c: float) -> list[tuple[float, float]]:
    hw, hh = w / 2, h / 2
    return [
        (cx - hw + c, cy - hh),
        (cx + hw - c, cy - hh),
        (cx + hw, cy - hh + c),
        (cx + hw, cy + hh - c),
        (cx + hw - c, cy + hh),
        (cx - hw + c, cy + hh),
        (cx - hw, cy + hh - c),
        (cx - hw, cy - hh + c),
    ]


def tapered_hull(cx: float, top_y: float, bot_y: float, top_w: float, bot_w: float, nose_c: float = 6) -> list[tuple[float, float]]:
    return [
        (cx - top_w / 2 + nose_c, top_y),
        (cx + top_w / 2 - nose_c, top_y),
        (cx + top_w / 2, top_y + nose_c),
        (cx + bot_w / 2, bot_y - nose_c),
        (cx + bot_w / 2 - nose_c, bot_y),
        (cx - bot_w / 2 + nose_c, bot_y),
        (cx - bot_w / 2, bot_y - nose_c),
        (cx - top_w / 2, top_y + nose_c),
    ]


def vertical_gradient(size_px: int, top_rgb, bot_rgb, mask: Image.Image) -> Image.Image:
    """Fill an RGBA image through a mask with a vertical gradient."""
    w, h = mask.size
    arr = np.zeros((h, w, 4), dtype=np.uint8)
    t = np.linspace(0, 1, h)[:, None]
    for ch in range(3):
        arr[:, :, ch] = (top_rgb[ch] * (1 - t) + bot_rgb[ch] * t).astype(np.uint8)
    arr[:, :, 3] = np.array(mask.split()[3])
    return Image.fromarray(arr, "RGBA")


def poly_gradient(im: Image.Image, pts: Sequence[tuple[float, float]], top_rgb, bot_rgb, outline=None, s: int = 2):
    mask = Image.new("RGBA", im.size, (0, 0, 0, 0))
    md = ImageDraw.Draw(mask)
    md.polygon([(x * s, y * s) for x, y in pts], fill=(255, 255, 255, 255))
    grad = vertical_gradient(0, top_rgb, bot_rgb, mask)
    im.alpha_composite(grad)
    if outline:
        d = ImageDraw.Draw(im)
        p = [(x * s, y * s) for x, y in pts]
        d.line(p + [p[0]], fill=outline, width=max(1, s), joint="curve")


def add_shadow(im: Image.Image, draw_fn, offset=(4, 7), blur=6, alpha=115, s=2):
    sh = Image.new("RGBA", im.size, (0, 0, 0, 0))
    sd = ImageDraw.Draw(sh)
    draw_fn(sd)
    sh = sh.filter(ImageFilter.GaussianBlur(blur * s))
    # tint to black with computed alpha
    arr = np.array(sh)
    arr[:, :, 0] = 0
    arr[:, :, 1] = 0
    arr[:, :, 2] = 0
    arr[:, :, 3] = (arr[:, :, 3].astype(np.float32) * (alpha / 255.0)).astype(np.uint8)
    shifted = Image.new("RGBA", im.size, (0, 0, 0, 0))
    shifted.alpha_composite(Image.fromarray(arr), (int(offset[0] * s), int(offset[1] * s)))
    im.alpha_composite(shifted)


def add_glow(im: Image.Image, cx, cy, r, color, blur=5, alpha=170, s=2):
    g = Image.new("RGBA", im.size, (0, 0, 0, 0))
    gd = ImageDraw.Draw(g)
    gd.ellipse([(cx - r) * s, (cy - r) * s, (cx + r) * s, (cy + r) * s], fill=(*color, alpha))
    g = g.filter(ImageFilter.GaussianBlur(blur * s))
    im.alpha_composite(g)


def tracks(d: ImageDraw.ImageDraw, cx: float, y0: float, y1: float, half_span: float, track_w: float, s: float = 2, color= DARK_TRACK):
    for sign in (-1, 1):
        tx0 = cx + sign * half_span - track_w / 2
        tx1 = tx0 + track_w
        rect(d, (tx0, y0, tx1, y1), (*color, 255), outline=(12, 13, 16, 255), width=1.2, s=s, radius=2.5)
        # tread notches
        steps = int((y1 - y0) / 4.5)
        for i in range(steps + 1):
            yy = y0 + 2 + i * ((y1 - y0 - 4) / max(1, steps))
            line(d, [(tx0 + 1.5, yy), (tx1 - 1.5, yy)], (58, 62, 70, 255), width=1.1, s=s)
        # road wheels
        wheels = 5
        for i in range(wheels):
            wy = y0 + 5 + i * ((y1 - y0 - 10) / (wheels - 1))
            circle(d, (tx0 + tx1) / 2, wy, track_w * 0.26, (44, 48, 54, 255), outline=(78, 84, 92, 255), width=0.8, s=s)


def faction_emblem(d: ImageDraw.ImageDraw, cx, cy, r, pal, s=2):
    if pal is FACTIONS["blue"]:
        pts = [(cx, cy - r), (cx + r * 0.9, cy - r * 0.35), (cx + r * 0.65, cy + r * 0.75), (cx, cy + r), (cx - r * 0.65, cy + r * 0.75), (cx - r * 0.9, cy - r * 0.35)]
        poly(d, pts, (*pal["accent"], 255), s=s)
        poly(d, [(cx, cy - r * 0.45), (cx + r * 0.4, cy), (cx, cy + r * 0.55), (cx - r * 0.4, cy)], (*pal["armor_dark"], 255), s=s)
    else:
        pts = [(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)]
        poly(d, pts, (*pal["accent"], 255), s=s)
        line(d, [(cx - r * 0.55, cy), (cx + r * 0.55, cy)], (*pal["armor_dark"], 255), width=max(1, r * 0.28), s=s)


def hazard_stripes(d: ImageDraw.ImageDraw, x0, y0, x1, y1, s=2, step=6):
    rect(d, (x0, y0, x1, y1), (32, 30, 24, 255), s=s)
    x = x0 - (y1 - y0)
    while x < x1:
        poly(d, [(x, y1), (x + step * 0.5, y1), (x + step * 0.5 + (y1 - y0), y0), (x + (y1 - y0), y0)], (220, 178, 46, 255), s=s)
        x += step


# ---------------------------------------------------------------------------
# Units (all drawn pointing NORTH / UP)
# ---------------------------------------------------------------------------

def draw_treads_truck(d, cx, y0, y1, width, axles, s=2):
    span = width * 0.44
    positions = np.linspace(y0 + (y1 - y0) * 0.12, y1 - (y1 - y0) * 0.12, axles)
    for wy in positions:
        for sign in (-1, 1):
            wx = cx + sign * span
            rect(d, (wx - width * 0.075, wy - width * 0.085, wx + width * 0.075, wy + width * 0.085), (*RUBBER, 255), outline=(8, 9, 11, 255), s=s, radius=1.5)
            rect(d, (wx - width * 0.035, wy - width * 0.04, wx + width * 0.035, wy + width * 0.04), (74, 80, 88, 255), s=s)


def unit_mcv(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in tapered_hull(cx, 18, 110, 44, 58)], fill=(0, 0, 0, 255)), s=s)
    draw_treads_truck(d, cx, 24, 106, 62, 5, s=s)
    hull = tapered_hull(cx, 18, 110, 46, 60, nose_c=10)
    poly_gradient(im, hull, pal["armor_light"], pal["armor_dark"], outline=shade(pal["armor_dark"], 0.6), s=s)
    d = ImageDraw.Draw(im)
    # Cargo / deployable modules on back
    for i, yy in enumerate((58, 74, 90)):
        rect(d, (cx - 21, yy - 6, cx + 21, yy + 6), shade(pal["armor"], 1.12 if i % 2 == 0 else 0.95), outline=shade(pal["armor_dark"], 0.7), s=s, radius=2)
        line(d, [(cx - 17, yy), (cx + 17, yy)], shade(pal["armor_dark"], 0.8), width=1, s=s)
    # Crane boom folded along center
    rect(d, (cx - 5, 28, cx + 5, 62), (138, 122, 74, 255), outline=(60, 50, 26, 255), s=s, radius=2)
    for yy in range(32, 60, 7):
        line(d, [(cx - 5, yy), (cx + 5, yy + 4)], (78, 66, 38, 255), width=1, s=s)
    # Cab + windscreen
    poly(d, [(cx - 18, 20), (cx + 18, 20), (cx + 21, 32), (cx - 21, 32)], (*pal["armor_light"], 255), s=s)
    poly(d, [(cx - 14, 23), (cx + 14, 23), (cx + 16, 29), (cx - 16, 29)], (26, 48, 64, 255), s=s)
    line(d, [(cx - 12, 25), (cx + 8, 25)], (110, 210, 255, 255), width=1.2, s=s)
    faction_emblem(d, cx, 46, 6.5, pal, s=s)
    # Deploy struts at corners
    for sx in (-1, 1):
        for yy in (32, 96):
            rect(d, (cx + sx * 29 - 3, yy - 5, cx + sx * 29 + 3, yy + 5), (52, 56, 62, 255), s=s, radius=1)
    add_glow(im, cx, 18, 5, pal["accent"], s=s)
    return finish(im, n, S, f"{key}.png")


def unit_mbt(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    hull = tapered_hull(cx, 28, 104, 40, 56, nose_c=12)
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in hull], fill=(0, 0, 0, 255)), s=s)
    tracks(d, cx, 26, 108, 26, 11, s=s)
    poly_gradient(im, hull, pal["armor_light"], pal["armor_dark"], outline=shade(pal["armor_dark"], 0.6), s=s)
    d = ImageDraw.Draw(im)
    # Glacis ERA blocks
    for i in range(5):
        bx = cx - 18 + i * 8.5
        poly(d, [(bx - 3.5, 31), (bx + 3.5, 31), (bx + 4, 40), (bx - 4, 40)], shade(pal["armor"], 1.2), outline=shade(pal["armor_dark"], 0.7), s=s)
    # Hull panel seams
    line(d, [(cx - 20, 48), (cx + 20, 48)], shade(pal["armor_dark"], 0.75), width=1.2, s=s)
    line(d, [(cx - 19, 86), (cx + 19, 86)], shade(pal["armor_dark"], 0.75), width=1.2, s=s)
    # Engine deck grilles at rear
    for yy in (90, 94, 98):
        line(d, [(cx - 16, yy), (cx + 16, yy)], shade(pal["armor_dark"], 0.65), width=1.4, s=s)
    faction_emblem(d, cx, 63, 7, pal, s=s)
    # Side skirts highlight
    for sx in (-1, 1):
        line(d, [(cx + sx * 21, 42), (cx + sx * 27, 98)], pal["accent"], width=1.3, s=s)
    return finish(im, n, S, f"{key}.png")


def turret_mbt(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx, cy = 64, 64
    # Long 125mm smoothbore barrel with fume extractor & muzzle brake
    rect(d, (cx - 2.6, 6, cx + 2.6, 62), (104, 112, 122, 255), outline=(42, 46, 52, 255), s=s)
    rect(d, (cx - 3.8, 30, cx + 3.8, 39), (132, 140, 150, 255), outline=(48, 52, 58, 255), s=s, radius=1)
    rect(d, (cx - 4, 4, cx + 4, 10), (70, 76, 84, 255), s=s)
    # Turret shadow on hull
    sh = Image.new("RGBA", im.size, (0, 0, 0, 0))
    sd = ImageDraw.Draw(sh)
    sd.polygon([(x * s, y * s) for x, y in chamfer(cx, cy + 3, 38, 34, 9)], fill=(0, 0, 0, 140))
    sh = sh.filter(ImageFilter.GaussianBlur(3 * s))
    im.alpha_composite(sh)
    d = ImageDraw.Draw(im)
    # Angular turret body
    t_pts = [(cx - 12, cy - 20), (cx + 12, cy - 20), (cx + 22, cy - 6), (cx + 19, cy + 16), (cx - 19, cy + 16), (cx - 22, cy - 6)]
    poly_gradient(im, t_pts, pal["armor_light"], pal["armor"], outline=shade(pal["armor_dark"], 0.7), s=s)
    d = ImageDraw.Draw(im)
    # ERA turret blocks
    for sign in (-1, 1):
        for yy in (-12, -4, 4):
            bx = cx + sign * 17
            poly(d, [(bx - 3.5, cy + yy - 3), (bx + 3.5, cy + yy - 3), (bx + 3.5, cy + yy + 3), (bx - 3.5, cy + yy + 3)], shade(pal["armor"], 1.25), outline=shade(pal["armor_dark"], 0.65), s=s)
    # APS radar panels on rear turret corners
    for sign in (-1, 1):
        rect(d, (cx + sign * 21 - 2.5, cy + 10, cx + sign * 21 + 2.5, cy + 18), (*pal["accent"], 255), s=s)
    # Commander hatch + optic
    circle(d, cx - 6, cy + 5, 5, shade(pal["armor_dark"], 1.2), outline=(180, 190, 200, 255), s=s)
    rect(d, (cx + 5, cy - 14, cx + 12, cy - 8), (24, 36, 44, 255), s=s, radius=1)
    circle(d, cx + 8.5, cy - 11, 1.8, (*pal["accent"], 255), s=s)
    # Smoke grenade launchers
    for sign in (-1, 1):
        for k in range(3):
            line(d, [(cx + sign * 22, cy - 2 + k * 4), (cx + sign * 27, cy - 6 + k * 4)], (62, 66, 72, 255), width=2.2, s=s)
    return finish(im, n, S, f"{key}.png")


def unit_mbt_full(pal, key):
    hull = unit_mbt(pal, f"{key}_tmp_hull")
    turret = turret_mbt(pal, f"{key}_tmp_tur")
    out = hull.copy()
    out.alpha_composite(turret)
    out.save(os.path.join(UNIT_DIR, f"{key}.png"), optimize=True)
    return out


def unit_laser_aa(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    hull = tapered_hull(cx, 26, 104, 42, 54, nose_c=10)
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in hull], fill=(0, 0, 0, 255)), s=s)
    draw_treads_truck(d, cx, 28, 102, 60, 4, s=s)
    poly_gradient(im, hull, pal["armor_light"], pal["armor_dark"], outline=shade(pal["armor_dark"], 0.6), s=s)
    d = ImageDraw.Draw(im)
    # Rear missile pods (4 canisters)
    for sx in (-1, 1):
        for k in range(2):
            bx = cx + sx * (13 + k * 8)
            rect(d, (bx - 3.4, 70, bx + 3.4, 100), (74, 80, 86, 255), outline=(32, 34, 38, 255), s=s, radius=1)
            circle(d, bx, 72, 2.6, (34, 36, 40, 255), s=s)
    # Turret with twin laser projectors
    circle(d, cx, 54, 18, shade(pal["armor_dark"], 1.25), outline=(30, 34, 40, 255), s=s)
    circle(d, cx, 53, 14, (*pal["armor"], 255), outline=shade(pal["armor_light"], 1.05), s=s)
    for sx in (-1, 1):
        rect(d, (cx + sx * 9 - 3.5, 14, cx + sx * 9 + 3.5, 56), (96, 106, 118, 255), outline=(36, 40, 46, 255), s=s, radius=1.5)
        circle(d, cx + sx * 9, 16, 3.6, (*pal["accent"], 255), s=s)
    # Search radar dish
    circle(d, cx, 58, 6.5, (40, 48, 56, 255), outline=(*pal["accent"], 255), s=s)
    add_glow(im, cx, 53, 9, pal["accent"], s=s)
    faction_emblem(d, cx, 45, 4.5, pal, s=s)
    return finish(im, n, S, f"{key}.png")


def unit_rocket_arty(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    hull = tapered_hull(cx, 18, 110, 46, 58, nose_c=10)
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in hull], fill=(0, 0, 0, 255)), s=s)
    draw_treads_truck(d, cx, 20, 108, 62, 4, s=s)
    poly_gradient(im, hull, pal["armor_light"], pal["armor_dark"], outline=shade(pal["armor_dark"], 0.6), s=s)
    d = ImageDraw.Draw(im)
    # Cab
    rect(d, (cx - 22, 20, cx + 22, 36), shade(pal["armor_light"], 1.05), outline=shade(pal["armor_dark"], 0.7), s=s, radius=3)
    rect(d, (cx - 17, 23, cx + 17, 31), (24, 42, 56, 255), s=s, radius=1)
    # Big rectangular launch box (MLRS style)
    rect(d, (cx - 25, 40, cx + 25, 100), (70, 76, 82, 255), outline=(28, 30, 34, 255), width=1.6, s=s, radius=3)
    # 2x4 launch tube caps on top face
    for col in range(4):
        for row in range(2):
            tx = cx - 18.5 + col * 12.3
            ty = 52 + row * 26
            circle(d, tx, ty, 5.2, (42, 46, 52, 255), outline=(118, 126, 136, 255), width=1.2, s=s)
            circle(d, tx, ty, 2.0, (*pal["accent"], 200), s=s)
    for yy in (46, 58, 84, 96):
        line(d, [(cx - 25, yy), (cx + 25, yy)], (38, 42, 46, 255), width=1.4, s=s)
    faction_emblem(d, cx, 112 - 2, 0.1, pal, s=s)  # noop keep emblem on cab
    faction_emblem(d, cx + 19, 32, 3.2, pal, s=s)
    return finish(im, n, S, f"{key}.png")


def unit_ew_vehicle(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    hull = tapered_hull(cx, 20, 110, 44, 58, nose_c=10)
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in hull], fill=(0, 0, 0, 255)), s=s)
    draw_treads_truck(d, cx, 24, 108, 62, 4, s=s)
    poly_gradient(im, hull, pal["armor_light"], pal["armor_dark"], outline=shade(pal["armor_dark"], 0.6), s=s)
    d = ImageDraw.Draw(im)
    rect(d, (cx - 20, 22, cx + 20, 34), shade(pal["armor_light"], 1.08), s=s, radius=2)
    rect(d, (cx - 16, 24, cx + 16, 31), (24, 42, 56, 255), s=s)
    # Large phased-array jammer panel (tilted rectangle with grid)
    poly(d, [(cx - 28, 42), (cx + 28, 42), (cx + 24, 84), (cx - 24, 84)], (34, 40, 52, 255), outline=(*pal["accent"], 220), width=1.6, s=s)
    for gx in np.linspace(cx - 20, cx + 20, 7):
        line(d, [(gx, 45), (gx * 0.92 + cx * 0.08, 81)], (70, 110, 140, 255), width=0.8, s=s)
    for gy in np.linspace(48, 78, 5):
        line(d, [(cx - 25, gy), (cx + 25, gy)], (70, 110, 140, 255), width=0.8, s=s)
    add_glow(im, cx, 63, 18, pal["accent"], blur=10, alpha=80, s=s)
    # Whip antennas + generator
    line(d, [(cx - 22, 86), (cx - 28, 112)], (20, 22, 26, 255), width=1.4, s=s)
    line(d, [(cx + 22, 86), (cx + 28, 112)], (20, 22, 26, 255), width=1.4, s=s)
    circle(d, cx - 28, 112, 2.2, (*pal["accent"], 255), s=s)
    circle(d, cx + 28, 112, 2.2, (*pal["accent"], 255), s=s)
    rect(d, (cx - 12, 90, cx + 12, 104), shade(pal["armor"], 0.85), outline=shade(pal["armor_dark"], 0.7), s=s, radius=2)
    faction_emblem(d, cx, 97, 4.5, pal, s=s)
    return finish(im, n, S, f"{key}.png")


def unit_miner(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    hull = tapered_hull(cx, 24, 108, 44, 58, nose_c=8)
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in hull], fill=(0, 0, 0, 255)), s=s)
    tracks(d, cx, 30, 106, 25, 11, s=s)
    poly_gradient(im, hull, (152, 132, 84), (86, 72, 44), outline=(48, 40, 24, 255), s=s)
    d = ImageDraw.Draw(im)
    # Front scoop / dozer blade
    poly(d, [(cx - 31, 14), (cx + 31, 14), (cx + 26, 30), (cx - 26, 30)], (98, 104, 110, 255), outline=(40, 44, 48, 255), width=1.5, s=s)
    hazard_stripes(d, cx - 25, 17, cx + 25, 22, s=s, step=8)
    # Open hopper with glowing ore crystals inside
    rect(d, (cx - 21, 34, cx + 21, 92), (42, 36, 26, 255), outline=(190, 156, 74, 255), width=1.8, s=s, radius=3)
    rnd = random.Random(42)
    for _ in range(26):
        ox = cx + rnd.uniform(-16, 16)
        oy = rnd.uniform(38, 88)
        r = rnd.uniform(2.2, 4.5)
        poly(d, [(ox, oy - r), (ox + r, oy), (ox, oy + r), (ox - r, oy)], (*GOLD, 255), s=s)
    add_glow(im, cx, 62, 22, (255, 180, 50), blur=9, alpha=70, s=s)
    # Rear engine
    rect(d, (cx - 20, 94, cx + 20, 105), (72, 64, 48, 255), s=s, radius=2)
    for sx in (-1, 1):
        circle(d, cx + sx * 16, 98, 3, (255, 120, 40, 255), s=s)
    return finish(im, n, S, f"{key}.png")


def unit_stealth_uav(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx, cy = 64, 64
    wing = [(cx, 14), (cx + 11, 30), (cx + 56, 56), (cx + 50, 78), (cx + 16, 72), (cx + 10, 88), (cx - 10, 88), (cx - 16, 72), (cx - 50, 78), (cx - 56, 56), (cx - 11, 30)]
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in wing], fill=(0, 0, 0, 255)), offset=(6, 10), blur=8, s=s)
    poly_gradient(im, wing, (86, 94, 108), (44, 50, 60), outline=(24, 28, 34, 255), s=s)
    d = ImageDraw.Draw(im)
    # Faceted leading edge highlights
    line(d, [(cx, 14), (cx - 11, 30), (cx - 56, 56)], (130, 140, 158, 255), width=1.4, s=s)
    line(d, [(cx, 14), (cx + 11, 30), (cx + 56, 56)], (110, 120, 136, 255), width=1.4, s=s)
    # Facet seam lines
    for sx in (-1, 1):
        line(d, [(cx + sx * 10, 32), (cx + sx * 44, 66)], (52, 58, 68, 255), width=1, s=s)
        # Internal weapon bay outline
        poly(d, [(cx + sx * 14, 44), (cx + sx * 26, 50), (cx + sx * 23, 64), (cx + sx * 12, 60)], None, outline=(34, 38, 46, 255), s=s)
    # Dorsal intake
    poly(d, [(cx - 6, 34), (cx + 6, 34), (cx + 9, 44), (cx - 9, 44)], (22, 26, 32, 255), s=s)
    # Sensor window & faction stripe
    rect(d, (cx - 8, 64, cx + 8, 69), (*pal["accent"], 230), s=s, radius=2)
    circle(d, cx, 77, 3.2, (90, 200, 255, 255), s=s)
    faction_emblem(d, cx, 54, 5, pal, s=s)
    return finish(im, n, S, f"{key}.png")


def unit_recon_uav(pal, key):
    S, n = 2, 128
    im, d, s = canvas(n, S)
    cx = 64
    body = [(cx - 4, 14), (cx + 4, 14), (cx + 6, 30), (cx + 5, 96), (cx + 2, 108), (cx - 2, 108), (cx - 5, 96), (cx - 6, 30)]
    wing = [(cx - 4, 44), (cx + 4, 44), (cx + 58, 54), (cx + 58, 59), (cx + 4, 54), (cx - 4, 54), (cx - 58, 59), (cx - 58, 54)]
    tail = [(cx - 2, 94), (cx + 2, 94), (cx + 20, 103), (cx + 19, 107), (cx - 19, 107), (cx - 20, 103)]
    add_shadow(im, lambda sd: (sd.polygon([(x * s, y * s) for x, y in body], fill=(0, 0, 0, 255)), sd.polygon([(x * s, y * s) for x, y in wing], fill=(0, 0, 0, 255))), offset=(5, 9), blur=7, s=s)
    d = ImageDraw.Draw(im)
    poly_gradient(im, wing, (192, 204, 218), (118, 130, 146), outline=(64, 72, 84, 255), s=s)
    d = ImageDraw.Draw(im)
    poly(d, tail, (150, 162, 178, 255), outline=(64, 72, 84, 255), s=s)
    poly_gradient(im, body, (210, 220, 232), (128, 140, 156), outline=(64, 72, 84, 255), s=s)
    d = ImageDraw.Draw(im)
    # SATCOM nose dome
    circle(d, cx, 26, 6.5, (224, 232, 240, 255), outline=(110, 122, 138, 255), s=s)
    rect(d, (cx - 4, 56, cx + 4, 62), (*pal["accent"], 255), s=s, radius=1)
    return finish(im, n, S, f"{key}.png")


def unit_swarm_drone(pal, key):
    S, n = 2, 96
    im, d, s = canvas(n, S)
    cx, cy = 48, 48
    # 4 rotor blur discs
    for sx in (-1, 1):
        for sy in (-1, 1):
            rx, ry = cx + sx * 23, cy + sy * 23
            circle(d, rx, ry, 17, (200, 220, 240, 38), outline=(*pal["accent"], 90), s=s)
            for ang in (0.5, 1.57, 2.6):
                dx = math.cos(ang + sx * sy) * 15
                dy = math.sin(ang + sx * sy) * 15
                line(d, [(rx - dx, ry - dy), (rx + dx, ry + dy)], (60, 68, 80, 150), width=2, s=s)
            line(d, [(cx + sx * 6, cy + sy * 6), (rx, ry)], (46, 52, 62, 255), width=4, s=s)
            circle(d, rx, ry, 3.5, (40, 46, 54, 255), s=s)
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in [(cx, cy - 18), (cx + 11, cy + 10), (cx - 11, cy + 10)]], fill=(0, 0, 0, 255)), offset=(4, 7), blur=5, s=s)
    d = ImageDraw.Draw(im)
    poly(d, [(cx, cy - 18), (cx + 11, cy + 11), (cx - 11, cy + 11)], (*pal["armor_light"], 255), outline=shade(pal["armor_dark"], 0.7), s=s)
    poly(d, [(cx, cy - 13), (cx + 5, cy + 4), (cx - 5, cy + 4)], (*pal["accent"], 255), s=s)
    circle(d, cx, cy - 10, 2.5, (255, 60, 40, 255), s=s)
    return finish(im, n, S, f"{key}.png")


def unit_loitering(pal, key):
    S, n = 2, 96
    im, d, s = canvas(n, S)
    cx, cy = 48, 48
    wings = [(cx - 38, cy - 8), (cx - 36, cy - 12), (cx - 3, cy - 4), (cx + 3, cy - 4), (cx + 36, cy - 12), (cx + 38, cy - 8), (cx + 4, cy + 6), (cx - 4, cy + 6)]
    tail = [(cx - 18, cy + 26), (cx - 16, cy + 22), (cx - 2, cy + 24), (cx + 2, cy + 24), (cx + 16, cy + 22), (cx + 18, cy + 26), (cx + 2, cy + 31), (cx - 2, cy + 31)]
    body = [(cx - 3, 10), (cx + 3, 10), (cx + 5, 20), (cx + 4, 78), (cx - 4, 78), (cx - 5, 20)]
    add_shadow(im, lambda sd: sd.polygon([(x * s, y * s) for x, y in body], fill=(0, 0, 0, 255)), offset=(4, 8), blur=6, s=s)
    d = ImageDraw.Draw(im)
    poly(d, tail, (128, 136, 146, 255), outline=(44, 48, 54, 255), s=s)
    poly(d, wings, (168, 176, 188, 255), outline=(54, 58, 64, 255), s=s)
    poly_gradient(im, body, (198, 206, 218), (108, 116, 128), outline=(44, 48, 54, 255), s=s)
    d = ImageDraw.Draw(im)
    # Warhead nose band + seeker
    circle(d, cx, 13, 3, (32, 38, 46, 255), s=s)
    rect(d, (cx - 4.6, 22, cx + 4.6, 26), (*pal["accent"], 255), s=s)
    # Propeller at rear
    line(d, [(cx - 13, 79), (cx + 13, 79)], (40, 44, 50, 180), width=2, s=s)
    circle(d, cx, 79, 2.2, (80, 86, 96, 255), s=s)
    return finish(im, n, S, f"{key}.png")


def unit_fpvt(pal, key):
    S, n = 2, 96
    im, d, s = canvas(n, S)
    cx = 48
    add_shadow(im, lambda sd: sd.rectangle([28 * s, 26 * s, 68 * s, 78 * s], fill=(0, 0, 0, 255)), blur=5, s=s)
    d = ImageDraw.Draw(im)
    # Equipment case
    rect(d, (34, 46, 62, 76), (58, 66, 50, 255), outline=(24, 28, 20, 255), width=1.4, s=s, radius=2)
    rect(d, (38, 50, 58, 64), (20, 32, 24, 255), s=s)
    for yy in (52, 56, 60):
        line(d, [(40, yy), (56, yy)], (*pal["accent"], 200), width=1, s=s)
    # Tripod antenna
    line(d, [(48, 48), (48, 20)], (150, 158, 168, 255), width=1.8, s=s)
    line(d, [(42, 44), (48, 30), (54, 44)], (120, 128, 138, 255), width=1.2, s=s)
    for yy in range(18, 32, 3):
        line(d, [(42, yy), (54, yy)], (200, 210, 220, 255), width=1, s=s)
    circle(d, 48, 16, 3, (*pal["accent"], 255), s=s)
    # Two crew figures flanking
    for fx in (26, 70):
        circle(d, fx, 38, 6, shade(pal["armor"], 1.1), outline=(24, 28, 32, 255), s=s)
        poly(d, [(fx - 7, 44), (fx + 7, 44), (fx + 5, 62), (fx - 5, 62)], (*pal["armor_dark"], 255), outline=(*pal["accent"], 200), s=s)
    return finish(im, n, S, f"{key}.png")


def unit_exo_squad(pal, key):
    S, n = 2, 96
    im, d, s = canvas(n, S)
    add_shadow(im, lambda sd: [sd.ellipse([(x - 8) * s, (y - 8) * s, (x + 8) * s, (y + 10) * s], fill=(0, 0, 0, 255)) for x, y in [(34, 30), (62, 30), (48, 60)]], blur=4, s=s)
    d = ImageDraw.Draw(im)
    for x, y in [(34, 30), (62, 30), (48, 60)]:
        # Legs
        line(d, [(x - 4, y + 6), (x - 6, y + 16)], (32, 36, 42, 255), width=3.4, s=s)
        line(d, [(x + 4, y + 6), (x + 6, y + 16)], (32, 36, 42, 255), width=3.4, s=s)
        # Exo torso + shoulder pads
        rect(d, (x - 8, y - 5, x + 8, y + 9), (*pal["armor"], 255), outline=(22, 26, 32, 255), s=s, radius=3)
        circle(d, x - 9, y - 2, 3.8, (*pal["armor_light"], 255), s=s)
        circle(d, x + 9, y - 2, 3.8, (*pal["armor_light"], 255), s=s)
        # Power pack
        rect(d, (x - 5, y + 1, x + 5, y + 9), (*pal["accent2"], 255), s=s, radius=1)
        # Helmet + glowing visor
        circle(d, x, y - 7, 5.5, (*pal["armor_light"], 255), outline=(24, 28, 34, 255), s=s)
        line(d, [(x - 3.5, y - 8), (x + 3.5, y - 8)], (*pal["accent"], 255), width=1.8, s=s)
        # Rifle barrel forward
        line(d, [(x + 6, y - 3), (x + 9, y - 15)], (26, 28, 32, 255), width=2.4, s=s)
    return finish(im, n, S, f"{key}.png")


def unit_robot_dog(pal, key):
    S, n = 2, 96
    im, d, s = canvas(n, S)
    cx, cy = 48, 48
    legs = [(-14, -16), (14, -16), (-14, 14), (14, 14)]
    add_shadow(im, lambda sd: sd.rounded_rectangle([34 * s, 28 * s, 62 * s, 68 * s], radius=5 * s, fill=(0, 0, 0, 255)), blur=4, s=s)
    d = ImageDraw.Draw(im)
    for sx, sy in legs:
        hip = (cx + sx * 0.65, cy + sy * 0.7)
        knee = (cx + sx * 1.15, cy + sy * 0.85)
        foot = (cx + sx * 1.05, cy + sy * 1.35)
        line(d, [hip, knee], (116, 124, 136, 255), width=4.2, s=s)
        line(d, [knee, foot], (64, 70, 80, 255), width=3.2, s=s)
        circle(d, *knee, 2.4, (*pal["accent"], 255), s=s)
        circle(d, *foot, 2.2, (26, 28, 32, 255), s=s)
    # Torso
    rect(d, (cx - 11, cy - 17, cx + 11, cy + 17), (*pal["armor"], 255), outline=(26, 30, 36, 255), width=1.4, s=s, radius=4)
    rect(d, (cx - 7, cy - 11, cx + 7, cy + 9), (*pal["armor_light"], 255), s=s, radius=2)
    # Back rifle mount
    line(d, [(cx + 6, cy + 4), (cx + 8, cy - 20)], (24, 26, 30, 255), width=3, s=s)
    # Head sensor
    rect(d, (cx - 7, cy - 23, cx + 7, cy - 13), shade(pal["armor_dark"], 1.2), outline=(20, 24, 28, 255), s=s, radius=2)
    circle(d, cx, cy - 19, 3, (*pal["accent"], 255), s=s)
    return finish(im, n, S, f"{key}.png")


def unit_humanoid(pal, key):
    S, n = 2, 96
    im, d, s = canvas(n, S)
    cx, cy = 48, 48
    add_shadow(im, lambda sd: sd.ellipse([30 * s, 24 * s, 66 * s, 72 * s], fill=(0, 0, 0, 255)), blur=5, s=s)
    d = ImageDraw.Draw(im)
    # Legs
    for sx in (-1, 1):
        lx = cx + sx * 7
        rect(d, (lx - 4, cy + 8, lx + 4, cy + 24), shade(pal["armor_dark"], 1.2), outline=(20, 22, 26, 255), s=s, radius=1.5)
    # Arms + shoulder missile pods
    for sx in (-1, 1):
        ax = cx + sx * 15
        rect(d, (ax - 5, cy - 11, ax + 5, cy + 8), (*pal["armor"], 255), outline=(24, 28, 34, 255), s=s, radius=2)
        rect(d, (ax - 6, cy - 17, ax + 6, cy - 6), shade(pal["armor_light"], 1.08), outline=(26, 30, 36, 255), s=s, radius=1.5)
    # Cannon barrel
    rect(d, (cx + 17, cy - 26, cx + 22, cy + 2), (40, 44, 50, 255), s=s)
    # Torso
    poly(d, chamfer(cx, cy, 22, 24, 4), (*pal["armor_light"], 255), outline=(26, 30, 36, 255), s=s)
    faction_emblem(d, cx, cy, 5, pal, s=s)
    # Head
    circle(d, cx, cy - 14, 6, (*pal["armor"], 255), outline=(20, 24, 30, 255), s=s)
    rect(d, (cx - 4.5, cy - 16, cx + 4.5, cy - 13), (*pal["accent"], 255), s=s, radius=1)
    return finish(im, n, S, f"{key}.png")


UNIT_BUILDERS = [
    ("mcv", unit_mcv),
    ("exo_squad", unit_exo_squad),
    ("fpv_team", unit_fpvt),
    ("composite_mbt", unit_mbt_full),
    ("sp_laser_aa", unit_laser_aa),
    ("box_rocket", unit_rocket_arty),
    ("stealth_uav", unit_stealth_uav),
    ("ew_vehicle", unit_ew_vehicle),
    ("recon_uav", unit_recon_uav),
    ("swarm_drone", unit_swarm_drone),
    ("loitering", unit_loitering),
    ("robot_dog", unit_robot_dog),
    ("humanoid", unit_humanoid),
    ("miner", unit_miner),
]


# ---------------------------------------------------------------------------
# Buildings (2.5D top-down with side extrusion and ground pad)
# ---------------------------------------------------------------------------

def bld_canvas(w_cells: int, h_cells: int, ppc: int = 88):
    W, H = w_cells * ppc, h_cells * ppc
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    return im, W, H, ppc


def ground_pad(im: Image.Image, w_cells: int, h_cells: int, ppc: int, pal):
    W, H = im.size
    d = ImageDraw.Draw(im)
    pad = 6
    d.rounded_rectangle([pad, pad, W - pad, H - pad], radius=14, fill=(52, 58, 66, 255), outline=(98, 108, 120, 255), width=3)
    # Concrete slabs seams
    for x in np.linspace(pad + 22, W - pad - 22, w_cells * 2):
        d.line([(x, pad + 4), (x, H - pad - 4)], fill=(28, 31, 36, 255), width=1)
    for y in np.linspace(pad + 22, H - pad - 22, h_cells * 2):
        d.line([(pad + 4, y), (W - pad - 4, y)], fill=(28, 31, 36, 255), width=1)
    # Corner faction lights
    for cx, cy in [(pad + 10, pad + 10), (W - pad - 10, pad + 10), (pad + 10, H - pad - 10), (W - pad - 10, H - pad - 10)]:
        d.ellipse([cx - 4, cy - 4, cx + 4, cy + 4], fill=(*pal["accent"], 255))


def extrude_roof(im: Image.Image, top_pts, height_px: float, top_col, side_col, outline=(22, 26, 32, 255)):
    """Draw 3D extruded polygon: side walls then lit roof."""
    d = ImageDraw.Draw(im)
    n = len(top_pts)
    # Side faces sorted bottom-ish
    for i in range(n):
        a = top_pts[i]
        b = top_pts[(i + 1) % n]
        face = [a, b, (b[0], b[1] + height_px), (a[0], a[1] + height_px)]
        # Faces pointing downward get side_col, others slightly darker
        if (b[0] - a[0]) * (b[1] - a[1]) != 0:
            pass
        d.polygon(face, fill=side_col, outline=outline)
    poly(d, top_pts, top_col, outline=outline, width=2.0, s=1)


def save_bld(im: Image.Image, name: str):
    im.save(os.path.join(BLD_DIR, f"{name}.png"), optimize=True)
    return im


def bld_command(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(3, 3, ppc)
    ground_pad(im, 3, 3, ppc, pal)
    d = ImageDraw.Draw(im)
    cx, cy = W / 2, H / 2 - 10
    # Outer bastion walls (octagon)
    oct1 = chamfer(cx, cy, 212, 200, 40)
    extrude_roof(im, oct1, 22, (72, 80, 92, 255), (42, 48, 56, 255))
    d = ImageDraw.Draw(im)
    # Inner courtyard
    oct2 = chamfer(cx, cy, 162, 150, 32)
    poly(d, oct2, (52, 60, 70, 255), outline=(*pal["accent2"], 180), width=2, s=1)
    # Main HQ block
    main = chamfer(cx, cy - 8, 106, 96, 22)
    extrude_roof(im, main, 20, (*pal["armor_light"], 255), shade(pal["armor_dark"], 1.05, 255))
    d = ImageDraw.Draw(im)
    faction_emblem(d, cx, cy - 8, 26, pal, s=1)
    # Command spire & radar dish
    circle(d, cx + 46, cy - 38, 22, (180, 190, 200, 255), outline=(50, 56, 64, 255), width=2, s=1)
    circle(d, cx + 46, cy - 40, 14, (222, 230, 238, 255), s=1)
    line(d, [(cx + 46, cy - 40), (cx + 58, cy - 56)], (*pal["accent"], 255), width=3, s=1)
    # Helipad corner
    circle(d, cx - 74, cy + 66, 26, (48, 54, 62, 255), outline=(220, 196, 84, 255), width=3, s=1)
    d.line([(cx - 84, cy + 54), (cx - 84, cy + 78)], fill=(230, 214, 110, 255), width=4)
    d.line([(cx - 64, cy + 54), (cx - 64, cy + 78)], fill=(230, 214, 110, 255), width=4)
    d.line([(cx - 84, cy + 66), (cx - 64, cy + 66)], fill=(230, 214, 110, 255), width=4)
    # Uplink dome
    circle(d, cx - 66, cy - 54, 24, (150, 168, 188, 255), outline=(52, 62, 74, 255), width=2, s=1)
    circle(d, cx - 70, cy - 58, 15, (204, 218, 232, 255), s=1)
    add_glow(im, cx, cy - 8, 40, pal["accent"], blur=14, alpha=45, s=1)
    return save_bld(im, key)


def bld_power(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(2, 2, ppc)
    ground_pad(im, 2, 2, ppc, pal)
    d = ImageDraw.Draw(im)
    # Turbine hall
    hall = [(34, 70), (W - 34, 70), (W - 34, H - 30), (34, H - 30)]
    extrude_roof(im, hall, 18, (78, 86, 96, 255), (46, 52, 60, 255))
    d = ImageDraw.Draw(im)
    # Two cooling towers
    for tx in (58, W - 58):
        circle(d, tx, 54, 33, (96, 104, 114, 255), outline=(34, 38, 44, 255), width=3, s=1)
        circle(d, tx, 51, 26, (156, 164, 174, 255), outline=(58, 64, 72, 255), width=2, s=1)
        circle(d, tx, 50, 17, (34, 38, 44, 255), s=1)
        circle(d, tx, 49, 10, (54, 60, 68, 255), s=1)
    # Glowing power core coils
    for xx in np.linspace(52, W - 52, 5):
        rect(d, (xx - 9, H - 78, xx + 9, H - 48), (*pal["accent"], 255), outline=(20, 40, 52, 255), s=1, radius=3)
        line(d, [(xx - 6, H - 70), (xx + 6, H - 70)], (240, 255, 255, 255), width=2, s=1)
    add_glow(im, W / 2, H - 62, 52, pal["accent"], blur=16, alpha=70, s=1)
    return save_bld(im, key)


def bld_refinery(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(3, 3, ppc)
    ground_pad(im, 3, 3, ppc, pal)
    d = ImageDraw.Draw(im)
    # Main smelter building
    extrude_roof(im, chamfer(W * 0.62, H * 0.46, 128, 124, 16), 20, (96, 88, 74, 255), (54, 48, 40, 255))
    d = ImageDraw.Draw(im)
    # Storage silos on left
    for sy in (64, 126, 188):
        circle(d, 66, sy, 27, (108, 114, 122, 255), outline=(38, 42, 48, 255), width=3, s=1)
        circle(d, 66, sy, 19, (146, 152, 160, 255), s=1)
        circle(d, 66, sy, 8, (*GOLD, 220), s=1)
    # Smelter furnace roof + glowing ore channel
    rect(d, (W * 0.62 - 44, H * 0.46 - 44, W * 0.62 + 44, H * 0.46 + 20), (64, 58, 50, 255), outline=(26, 24, 20, 255), s=1, radius=6)
    for yy in np.linspace(H * 0.46 - 34, H * 0.46 + 8, 4):
        rect(d, (W * 0.62 - 32, yy, W * 0.62 + 32, yy + 8), (255, 156, 48, 255), s=1, radius=3)
    # Ore unloading conveyor to ground
    poly(d, [(W - 74, H - 40), (W - 44, H - 40), (W * 0.62 + 24, H * 0.46 + 58), (W * 0.62 - 4, H * 0.46 + 58)], (46, 48, 52, 255), outline=(150, 120, 50, 255), s=1)
    # Molten slag pit
    circle(d, W * 0.66, H - 62, 34, (46, 38, 30, 255), outline=(140, 110, 60, 255), width=3, s=1)
    circle(d, W * 0.66, H - 62, 24, (255, 132, 36, 255), s=1)
    circle(d, W * 0.66, H - 62, 12, (255, 218, 110, 255), s=1)
    add_glow(im, W * 0.66, H - 62, 48, (255, 150, 40), blur=18, alpha=90, s=1)
    faction_emblem(d, W * 0.62, H * 0.46 + 38, 12, pal, s=1)
    return save_bld(im, key)


def bld_arms(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(3, 3, ppc)
    ground_pad(im, 3, 3, ppc, pal)
    d = ImageDraw.Draw(im)
    # Barracks block top
    extrude_roof(im, chamfer(W / 2, 64, W - 76, 56, 12), 14, (92, 104, 86, 255), (52, 60, 46, 255))
    d = ImageDraw.Draw(im)
    for xx in np.linspace(70, W - 70, 6):
        rect(d, (xx - 8, 56, xx + 8, 68), (30, 48, 56, 255), s=1, radius=2)
    # Main assembly hall with sawtooth skylights
    hall = chamfer(W / 2, H * 0.6, W - 66, H * 0.56, 18)
    extrude_roof(im, hall, 22, (86, 96, 106, 255), (48, 54, 62, 255))
    d = ImageDraw.Draw(im)
    for yy in np.linspace(124, H - 92, 5):
        poly(d, [(62, yy), (W - 62, yy), (W - 62, yy + 12), (62, yy + 16)], (166, 186, 200, 255), outline=(42, 48, 56, 255), s=1)
    # Large vehicle bay door at bottom
    rect(d, (W / 2 - 46, H - 62, W / 2 + 46, H - 20), (32, 38, 44, 255), outline=(*pal["accent"], 220), width=2, s=1)
    hazard_stripes(d, W / 2 - 46, H - 26, W / 2 + 46, H - 20, s=1, step=14)
    faction_emblem(d, W / 2, 64, 14, pal, s=1)
    return save_bld(im, key)


def bld_war(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(3, 3, ppc)
    ground_pad(im, 3, 3, ppc, pal)
    d = ImageDraw.Draw(im)
    hall = chamfer(W / 2, H / 2 - 8, W - 58, H - 78, 20)
    extrude_roof(im, hall, 26, (*pal["armor"], 255), shade(pal["armor_dark"], 1.05, 255))
    d = ImageDraw.Draw(im)
    # Heavy crane rails & bridge
    for xx in (62, W - 62):
        rect(d, (xx - 6, 48, xx + 6, H - 48), (190, 152, 54, 255), outline=(70, 52, 16, 255), s=1)
    rect(d, (56, H * 0.38, W - 56, H * 0.38 + 24), (186, 144, 48, 255), outline=(60, 44, 14, 255), width=2, s=1)
    for xx in np.linspace(70, W - 70, 10):
        line(d, [(xx, H * 0.38 + 2), (xx + 10, H * 0.38 + 22)], (90, 66, 20, 255), width=2, s=1)
    # Central foundry skylight with molten glow
    rect(d, (W / 2 - 58, H * 0.52, W / 2 + 58, H * 0.52 + 44), (42, 44, 48, 255), outline=(24, 26, 28, 255), s=1, radius=6)
    for xx in np.linspace(W / 2 - 44, W / 2 + 32, 4):
        rect(d, (xx, H * 0.52 + 8, xx + 24, H * 0.52 + 36), (255, 142, 46, 255), s=1, radius=3)
    add_glow(im, W / 2, H * 0.52 + 22, 70, (255, 140, 50), blur=20, alpha=60, s=1)
    # Exit ramp
    rect(d, (W / 2 - 62, H - 52, W / 2 + 62, H - 14), (40, 46, 52, 255), outline=(*pal["accent"], 220), width=2, s=1)
    hazard_stripes(d, W / 2 - 62, H - 22, W / 2 + 62, H - 14, s=1, step=16)
    faction_emblem(d, W / 2, 76, 16, pal, s=1)
    return save_bld(im, key)


def bld_drone(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(3, 3, ppc)
    ground_pad(im, 3, 3, ppc, pal)
    d = ImageDraw.Draw(im)
    # Curved hangar shell (nested rounded rects)
    for i in range(14, -1, -2):
        inset = 34 + i
        col = lerp((156, 170, 184), (86, 100, 116), i / 14.0)
        d.rounded_rectangle([inset, inset + 12, W - inset, H - 48 + i * 0.4], radius=36, fill=(*col, 255), outline=(48, 56, 66, 255), width=1)
    d = ImageDraw.Draw(im)
    # Hangar bay door (dark opening with drone wing inside)
    rect(d, (66, H - 84, W - 66, H - 30), (20, 26, 32, 255), outline=(*pal["accent"], 255), width=2, s=1)
    poly(d, [(W / 2 - 56, H - 44), (W / 2 + 56, H - 44), (W / 2 + 12, H - 58), (W / 2 - 12, H - 58)], (*pal["armor_light"], 255), s=1)
    # Rooftop helipad / VTOL pads
    for px, py in [(76, 84), (W - 76, 84), (W / 2, 132)]:
        circle(d, px, py, 26, (58, 68, 78, 255), outline=(*pal["accent"], 220), width=2, s=1)
        circle(d, px, py, 17, None, outline=(210, 230, 240, 180), width=2, s=1)
        d.ellipse([px - 2, py - 2, px + 2, py + 2], fill=(*pal["accent"], 255))
    return save_bld(im, key)


def bld_compute(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(2, 2, ppc)
    ground_pad(im, 2, 2, ppc, pal)
    d = ImageDraw.Draw(im)
    extrude_roof(im, chamfer(W / 2, H / 2, W - 56, H - 62, 14), 20, (58, 68, 88, 255), (34, 40, 54, 255))
    d = ImageDraw.Draw(im)
    # Server rack LED strips on roof
    for xx in np.linspace(50, W - 50, 6):
        rect(d, (xx - 8, 52, xx + 8, H - 70), (28, 36, 48, 255), outline=(16, 22, 30, 255), s=1, radius=2)
        for yy in np.linspace(60, H - 80, 6):
            line(d, [(xx - 5, yy), (xx + 5, yy)], (*pal["accent"], 255), width=2.4, s=1)
    add_glow(im, W / 2, H / 2 - 10, 66, pal["accent"], blur=20, alpha=70, s=1)
    # Two satellite uplink dishes at front
    for dx in (52, W - 52):
        circle(d, dx, H - 44, 24, (160, 172, 188, 255), outline=(48, 56, 68, 255), width=2, s=1)
        circle(d, dx, H - 44, 14, (214, 224, 234, 255), s=1)
        circle(d, dx, H - 44, 4, (*pal["accent"], 255), s=1)
    return save_bld(im, key)


def bld_robot(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(3, 3, ppc)
    ground_pad(im, 3, 3, ppc, pal)
    d = ImageDraw.Draw(im)
    hex_pts = [(W / 2 + math.cos(math.radians(a)) * 104, H / 2 - 8 + math.sin(math.radians(a)) * 96) for a in range(0, 360, 60)]
    extrude_roof(im, hex_pts, 20, (132, 140, 154, 255), (68, 74, 86, 255))
    d = ImageDraw.Draw(im)
    circle(d, W / 2, H / 2 - 8, 56, (48, 56, 68, 255), outline=(*pal["accent"], 230), width=3, s=1)
    circle(d, W / 2, H / 2 - 8, 38, None, outline=(160, 190, 210, 160), width=2, s=1)
    faction_emblem(d, W / 2, H / 2 - 8, 22, pal, s=1)
    # Robotic arm bays around perimeter
    for ang in range(0, 360, 60):
        bx = W / 2 + math.cos(math.radians(ang)) * 78
        by = H / 2 - 8 + math.sin(math.radians(ang)) * 72
        circle(d, bx, by, 11, (*pal["accent2"], 255), outline=(20, 26, 34, 255), width=2, s=1)
        ex = W / 2 + math.cos(math.radians(ang + 18)) * 62
        ey = H / 2 - 8 + math.sin(math.radians(ang + 18)) * 58
        line(d, [(bx, by), (ex, ey)], (210, 220, 232, 255), width=5, s=1)
    return save_bld(im, key)


def bld_radar(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(2, 2, ppc)
    ground_pad(im, 2, 2, ppc, pal)
    d = ImageDraw.Draw(im)
    # Base bunker
    extrude_roof(im, chamfer(W / 2, H - 52, W - 64, 52, 12), 14, (*pal["armor"], 255), shade(pal["armor_dark"], 1.0, 255))
    d = ImageDraw.Draw(im)
    # Large phased-array radar panel (tilted perspective parallelogram)
    panel = [(42, 46), (W - 42, 46), (W - 28, 108), (28, 108)]
    d.polygon([(x, y + 8) for x, y in panel], fill=(28, 34, 42, 255))
    poly(d, panel, (38, 50, 62, 255), outline=(*pal["accent"], 255), width=2.4, s=1)
    for gx in np.linspace(50, W - 50, 12):
        t = (gx - 42) / (W - 84)
        xb = 36 + t * (W - 72)
        line(d, [(gx, 50), (xb, 103)], (76, 140, 168, 255), width=1.4, s=1)
    for gy in np.linspace(54, 100, 6):
        line(d, [(38 - (gy - 108) * 0.18, gy), (W - 38 + (gy - 108) * 0.18, gy)], (76, 140, 168, 255), width=1.2, s=1)
    add_glow(im, W / 2, 76, 60, pal["accent"], blur=20, alpha=55, s=1)
    # Auxiliary comms dish
    circle(d, W - 48, H - 48, 20, (178, 190, 204, 255), outline=(48, 56, 64, 255), width=2, s=1)
    circle(d, W - 48, H - 48, 10, (220, 230, 240, 255), s=1)
    circle(d, 48, H - 48, 8, (*pal["accent"], 255), s=1)
    return save_bld(im, key)


def bld_aa(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(2, 2, ppc)
    ground_pad(im, 2, 2, ppc, pal)
    d = ImageDraw.Draw(im)
    # Octagonal concrete emplacement
    circle(d, W / 2, H / 2 - 4, 68, (86, 90, 98, 255), outline=(34, 36, 42, 255), width=4, s=1)
    circle(d, W / 2, H / 2 - 4, 54, (*pal["armor"], 255), outline=shade(pal["armor_dark"], 0.8), width=3, s=1)
    cx, cy = W / 2, H / 2 - 4
    # 4 vertical SAM canisters around center
    for sx in (-1, 1):
        for sy in (-1, 1):
            bx, by = cx + sx * 26, cy + sy * 22 + 6
            rect(d, (bx - 9, by - 13, bx + 9, by + 13), (74, 80, 88, 255), outline=(24, 28, 32, 255), width=2, s=1, radius=2)
            circle(d, bx, by - 10, 5, (*pal["accent2"], 255), s=1)
    # Central tracking radar + twin CIWS barrels
    circle(d, cx, cy, 20, shade(pal["armor_light"], 1.1), outline=(24, 28, 34, 255), width=2, s=1)
    for sx in (-1, 1):
        rect(d, (cx + sx * 9 - 3, cy - 58, cx + sx * 9 + 3, cy - 12), (110, 118, 128, 255), outline=(30, 34, 40, 255), s=1)
    circle(d, cx, cy, 9, (30, 40, 52, 255), outline=(*pal["accent"], 255), width=2, s=1)
    # Ammo crates
    rect(d, (24, H - 32, 58, H - 16), (112, 98, 56, 255), s=1)
    rect(d, (W - 58, H - 32, W - 24, H - 16), (112, 98, 56, 255), s=1)
    return save_bld(im, key)


def bld_ew(pal, key):
    ppc = 92
    im, W, H, _ = bld_canvas(2, 2, ppc)
    ground_pad(im, 2, 2, ppc, pal)
    d = ImageDraw.Draw(im)
    # Equipment shelter
    extrude_roof(im, chamfer(W * 0.42, H * 0.64, 74, 68, 10), 16, (*pal["armor"], 255), shade(pal["armor_dark"], 1.0, 255))
    d = ImageDraw.Draw(im)
    # Geodesic radome sphere
    circle(d, W - 52, 64, 32, (196, 206, 222, 255), outline=(64, 72, 90, 255), width=2, s=1)
    for ang in range(0, 360, 30):
        x2 = W - 52 + math.cos(math.radians(ang)) * 31
        y2 = 64 + math.sin(math.radians(ang)) * 31
        line(d, [(W - 52, 64), (x2, y2)], (142, 154, 176, 160), width=1, s=1)
    circle(d, W - 62, 54, 13, (234, 240, 248, 220), s=1)
    # Tall comms/EW masts
    for mx, my in [(48, 52), (78, 42)]:
        circle(d, mx, my, 6, (48, 52, 60, 255), s=1)
        line(d, [(mx, my), (mx - 4, 12)], (190, 198, 210, 255), width=2.4, s=1)
        for yy in (16, 22, 28):
            line(d, [(mx - 14, yy), (mx + 6, yy)], (*pal["accent"], 230), width=2, s=1)
    # Signal wave arcs
    for r in (42, 56, 70):
        d.arc([(W - 52 - r, 64 - r), (W - 52 + r, 64 + r)], start=300, end=40, fill=(*pal["accent"], 120), width=2)
    add_glow(im, W - 52, 64, 44, pal["accent"], blur=18, alpha=60, s=1)
    return save_bld(im, key)


BLD_BUILDERS = [
    ("command_center", bld_command),
    ("power_plant", bld_power),
    ("ore_refinery", bld_refinery),
    ("arms_factory", bld_arms),
    ("war_factory", bld_war),
    ("drone_works", bld_drone),
    ("compute_center", bld_compute),
    ("robotics_lab", bld_robot),
    ("radar_station", bld_radar),
    ("air_defense", bld_aa),
    ("ew_station", bld_ew),
]


# ---------------------------------------------------------------------------
# Terrain (full-map pre-rendered 48 px per cell, 3456x1920) + ore crystals
# ---------------------------------------------------------------------------

TERRAIN_CODES = {"open": 0, "high": 1, "forest": 2, "rock": 3, "water": 4}


def export_map_grids() -> list[tuple[np.ndarray, np.ndarray]]:
    """Parse terrain grids by running the exact Rust map algorithm in Python.

    To avoid duplicating generator logic, grids are exported by a tiny Rust test
    or helper if available; here we implement the same generate_map() rules so
    the PNG matches the simulation terrain cell-for-cell.
    """
    MW, MH = 72, 40
    grids = []
    for index in range(4):
        t = np.zeros((MH, MW), dtype=np.uint8)  # 0 open
        spawns = [(10, 20), (62, 20)]

        def set_cell(x, y, kind):
            if 0 <= x < MW and 0 <= y < MH:
                t[y, x] = kind

        def fill_circle(cx, cy, r, kind, overwrite):
            for dy in range(-r, r + 1):
                for dx in range(-r, r + 1):
                    if dx * dx + dy * dy > r * r:
                        continue
                    x, y = cx + dx, cy + dy
                    if 0 <= x < MW and 0 <= y < MH:
                        if overwrite or t[y, x] == 0:
                            t[y, x] = kind

        def hash2(x, y):
            h = (x * 374761393 + y * 668265263) & 0xFFFFFFFF
            h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
            return (h ^ (h >> 16)) & 0xFFFFFFFF

        ore_fields = []
        if index == 0:
            for y in range(MH):
                bridge = 8 <= y <= 11 or 28 <= y <= 31
                for x in range(33, 38):
                    set_cell(x, y, 0 if bridge else 4)
            fill_circle(21, 10, 4, 1, False)
            fill_circle(51, 30, 4, 1, False)
            fill_circle(18, 31, 4, 2, False)
            fill_circle(54, 9, 4, 2, False)
            fill_circle(36, 20, 2, 1, False)
            ore_fields = [(16, 20, 2), (56, 20, 2), (26, 5, 2), (46, 35, 2), (12, 33, 2), (60, 7, 2)]
        elif index == 1:
            for y in range(MH):
                bridge = 8 <= y <= 10 or 29 <= y <= 31
                center = 36 + ((y // 5) % 3) - 1
                for dx in (-1, 0, 1):
                    set_cell(center + dx, y, 0 if bridge else 4)
            fill_circle(22, 12, 5, 2, False)
            fill_circle(50, 28, 5, 2, False)
            fill_circle(18, 30, 4, 1, False)
            fill_circle(54, 10, 4, 1, False)
            fill_circle(36, 20, 3, 1, False)
            fill_circle(26, 20, 3, 1, False)
            fill_circle(46, 20, 3, 1, False)
            ore_fields = [(16, 20, 2), (56, 20, 2), (24, 34, 2), (48, 6, 2), (12, 8, 2), (60, 32, 2)]
        elif index == 2:
            for y in range(MH):
                gl = 5 <= y <= 9 or 17 <= y <= 21 or 30 <= y <= 34
                gr = 7 <= y <= 11 or 19 <= y <= 23 or 28 <= y <= 32
                if not gl:
                    for x in range(22, 25):
                        set_cell(x, y, 3)
                if not gr:
                    for x in range(47, 50):
                        set_cell(x, y, 3)
            fill_circle(36, 20, 5, 1, False)
            fill_circle(15, 10, 4, 1, False)
            fill_circle(57, 30, 4, 1, False)
            fill_circle(16, 30, 4, 2, False)
            fill_circle(56, 10, 4, 2, False)
            ore_fields = [(15, 20, 2), (57, 20, 2), (33, 12, 2), (39, 28, 2), (11, 32, 2), (61, 8, 2)]
        else:
            t[:] = 4
            islands = [(10, 20, 8), (22, 16, 7), (34, 22, 7), (46, 16, 7), (58, 22, 7), (62, 20, 8)]
            for cx, cy, r in islands:
                fill_circle(cx, cy, r, 0, True)
            for cx, cy, r in islands:
                fill_circle(cx, cy, max(1, r - 3), 2, False)
            fill_circle(34, 22, 3, 1, False)
            fill_circle(46, 16, 3, 1, False)
            ore_fields = [(15, 19, 2), (27, 19, 2), (39, 20, 2), (51, 17, 2), (58, 21, 2), (22, 12, 1), (46, 11, 1)]

        for sx, sy in spawns:
            fill_circle(sx, sy, 7, 0, True)

        keep = [(sx, sy, 7) for sx, sy in spawns] + [(cx, cy, r + 2) for cx, cy, r in ore_fields]
        for y in range(MH):
            for x in range(MW):
                if t[y, x] != 0 or hash2(x, y) % 71 != 0:
                    continue
                blocked = any((x - cx) ** 2 + (y - cy) ** 2 <= r * r for cx, cy, r in keep)
                if not blocked:
                    t[y, x] = 3
        for sx, sy in spawns:
            fill_circle(sx, sy, 5, 0, True)

        ore = np.zeros((MH, MW), dtype=np.uint32)
        for cx, cy, r in ore_fields:
            for dy in range(-r, r + 1):
                for dx in range(-r, r + 1):
                    if dx * dx + dy * dy > r * r:
                        continue
                    x, y = cx + dx, cy + dy
                    if not (0 <= x < MW and 0 <= y < MH):
                        continue
                    if any((sx - x) ** 2 + (sy - y) ** 2 <= 16 for sx, sy in spawns):
                        continue
                    if t[y, x] not in (0, 1):
                        continue
                    ore[y, x] = 600 + hash2(x, y) % 300
        grids.append((t, ore))
    return grids


def value_noise(w, h, cell_size, seed):
    rnd = np.random.default_rng(seed)
    gw, gh = w // cell_size + 3, h // cell_size + 3
    coarse = rnd.random((gh, gw)).astype(np.float32)
    im = Image.fromarray((coarse * 255).astype(np.uint8), mode="L").resize((w + cell_size * 2, h + cell_size * 2), Image.Resampling.BICUBIC)
    return np.asarray(im, dtype=np.float32)[cell_size:cell_size + h, cell_size:cell_size + w] / 255.0


def render_terrain_maps():
    ppc = 48
    MW, MH = 72, 40
    W, H = MW * ppc, MH * ppc
    grids = export_map_grids()

    # Ore crystal cluster overlay (4 variations) saved for Rust sprite overlay
    for variant in range(4):
        S = 3
        im, d, s = canvas(96, S)
        rnd = random.Random(100 + variant)
        add_shadow(im, lambda sd: sd.ellipse([20 * s, 24 * s, 76 * s, 74 * s], fill=(0, 0, 0, 255)), offset=(3, 5), blur=6, s=s)
        d = ImageDraw.Draw(im)
        for _ in range(9):
            ox = 48 + rnd.uniform(-22, 22)
            oy = 48 + rnd.uniform(-22, 22)
            r = rnd.uniform(8, 16)
            poly(d, [(ox, oy - r * 1.25), (ox + r * 0.85, oy - r * 0.2), (ox + r * 0.55, oy + r * 0.8), (ox - r * 0.65, oy + r * 0.7), (ox - r * 0.85, oy - r * 0.15)], (198, 132, 34, 255), outline=(84, 52, 12, 255), s=s)
            poly(d, [(ox, oy - r * 1.25), (ox + r * 0.85, oy - r * 0.2), (ox, oy + r * 0.1)], (255, 214, 92, 255), s=s)
            line(d, [(ox - r * 0.3, oy - r * 0.6), (ox, oy - r * 1.05)], (255, 246, 196, 255), width=1.6, s=s)
        add_glow(im, 48, 48, 34, (255, 190, 60), blur=14, alpha=60, s=s)
        finish(im, 96, S, f"ore_{variant}.png", FX_DIR)

    for idx, (t, ore) in enumerate(grids):
        # Smoothly upscale class masks so biome boundaries blend organically
        cls_img = Image.fromarray((t * 40).astype(np.uint8), mode="L")
        # Blocky base then blurred boundary blending
        px_base = cls_img.resize((W, H), Image.Resampling.NEAREST)
        px_soft = px_base.filter(ImageFilter.GaussianBlur(18))

        n1 = value_noise(W, H, 90, 11 + idx)
        n2 = value_noise(W, H, 22, 31 + idx)
        grain = np.random.default_rng(77 + idx).normal(0, 4.5, (H, W)).astype(np.float32)

        # Biome base palettes (RGB)
        pal_open = np.array([64, 74, 58], dtype=np.float32)      # olive scrubland
        pal_high = np.array([92, 102, 74], dtype=np.float32)     # highland plateau
        pal_forest = np.array([34, 62, 40], dtype=np.float32)    # forest floor
        pal_rock = np.array([86, 90, 96], dtype=np.float32)      # rocky ridge
        pal_water = np.array([20, 58, 88], dtype=np.float32)     # water base

        arr = np.zeros((H, W, 3), dtype=np.float32)
        for kind_val, color in [(0, pal_open), (40, pal_high), (80, pal_forest), (120, pal_rock), (160, pal_water)]:
            wgt = np.clip(1.0 - np.abs(np.asarray(px_soft, dtype=np.float32) - kind_val) / 38.0, 0, 1)[:, :, None]
            arr += wgt * color

        # Terrain texture modulation
        mod = (n1 - 0.5) * 34 + (n2 - 0.5) * 20 + grain
        arr += mod[:, :, None] * np.array([1.0, 1.0, 0.85], dtype=np.float32)

        # Water depth shading + wave caustics
        water_mask = (np.asarray(px_base) == 160).astype(np.float32)
        dist_from_water = np.zeros_like(water_mask)
        # Approximate depth via blurred water mask (deeper interior = higher blur value)
        w_blur = np.asarray(px_base.filter(ImageFilter.GaussianBlur(26)), dtype=np.float32) / 160.0
        w_blur = np.clip(w_blur, 0, 1)
        wave = np.sin(np.arange(W)[None, :] * 0.07 + n1 * 14.0) * np.cos(np.arange(H)[:, None] * 0.06 + n2 * 10.0)
        water_rgb = np.array([12, 42, 72], dtype=np.float32) * (1 - w_blur[:, :, None]) + np.array([24, 82, 118], dtype=np.float32) * w_blur[:, :, None]
        water_rgb += (wave * 5.0)[:, :, None] * np.array([0.4, 0.8, 1.0])
        arr = arr * (1 - water_mask[:, :, None]) + water_rgb * water_mask[:, :, None]

        # Shoreline foam
        shore = np.clip(water_mask - np.asarray(px_base.filter(ImageFilter.GaussianBlur(7)), dtype=np.float32) / 160.0, 0, 1)
        foam = (np.asarray(px_base.filter(ImageFilter.MaxFilter(5)), dtype=np.float32) > 150) & (water_mask < 0.5)
        foam_soft = np.asarray(Image.fromarray((foam * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.6)), dtype=np.float32) / 255.0
        foam_alpha = foam_soft * (0.45 + 0.35 * np.sin(np.arange(W)[None, :] * 0.11 + n2 * 20)) * 0.7
        arr = arr * (1 - foam_alpha[:, :, None]) + np.array([168, 214, 232], dtype=np.float32) * foam_alpha[:, :, None]

        img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode="RGB").convert("RGBA")
        d = ImageDraw.Draw(img, "RGBA")

        # High-ground rock rim & contour lines (smooth organic plateau contour)
        high_mask = (np.asarray(px_base) == 40).astype(np.uint8) * 255
        hm = Image.fromarray(high_mask, mode="L").filter(ImageFilter.GaussianBlur(10))
        hm_arr = np.asarray(hm, dtype=np.int16)
        hm_dil = np.asarray(hm.filter(ImageFilter.MaxFilter(13)), dtype=np.int16)
        hm_ero = np.asarray(hm.filter(ImageFilter.MinFilter(13)), dtype=np.int16)
        band = ((hm_dil > 118) & (hm_arr < 118)) | ((hm_ero < 136) & (hm_arr >= 118))
        inner_band = ((hm_ero < 150) & (hm_arr >= 150))
        overlay = np.zeros((H, W, 4), dtype=np.uint8)
        overlay[band] = (28, 32, 28, 150)
        overlay[inner_band] = (38, 44, 36, 85)
        img.alpha_composite(Image.fromarray(overlay, "RGBA"))
        d = ImageDraw.Draw(img, "RGBA")

        # Forest canopy: draw trees on forest cells (seeded per cell for organic placement)
        rnd = random.Random(900 + idx)
        for cy in range(MH):
            for cx in range(MW):
                if t[cy, cx] != 2:
                    continue
                for _ in range(3):
                    tx = cx * ppc + rnd.randint(6, ppc - 6)
                    ty = cy * ppc + rnd.randint(6, ppc - 6)
                    r = rnd.randint(10, 16)
                    # Tree shadow
                    d.ellipse([tx - r + 4, ty - r + 6, tx + r + 4, ty + r + 6], fill=(10, 22, 12, 110))
                    # Canopy layers
                    g = rnd.randint(-8, 10)
                    d.ellipse([tx - r, ty - r, tx + r, ty + r], fill=(24 + g, 54 + g, 30 + g, 255))
                    d.ellipse([tx - r * 0.78, ty - r * 0.85, tx + r * 0.55, ty + r * 0.4], fill=(38 + g, 78 + g, 42 + g, 255))
                    d.ellipse([tx - r * 0.45, ty - r * 0.6, tx + r * 0.15, ty + r * 0.05], fill=(62 + g, 108 + g, 58 + g, 220))

        # Rock outcrops on rock cells
        for cy in range(MH):
            for cx in range(MW):
                if t[cy, cx] != 3:
                    continue
                for _ in range(2):
                    rx = cx * ppc + rnd.randint(8, ppc - 8)
                    ry = cy * ppc + rnd.randint(8, ppc - 8)
                    rr = rnd.randint(11, 20)
                    pts = []
                    for a in range(0, 360, 60):
                        rad = rr * rnd.uniform(0.75, 1.2)
                        pts.append((rx + math.cos(math.radians(a)) * rad, ry + math.sin(math.radians(a)) * rad * 0.85))
                    d.polygon([(x + 4, y + 6) for x, y in pts], fill=(18, 20, 24, 150))
                    d.polygon(pts, fill=(96, 102, 110, 255), outline=(44, 48, 54, 255))
                    d.polygon([(x * 0.85 + rx * 0.15 - 2, y * 0.85 + ry * 0.15 - 2) for x, y in pts], fill=(128, 136, 146, 210))

        # Bridges over water strips: open cells with water left & right (or above/below)
        for cy in range(MH):
            for cx in range(MW):
                if t[cy, cx] != 0:
                    continue
                left_w = cx > 0 and t[cy, cx - 1] == 4
                right_w = cx < MW - 1 and t[cy, cx + 1] == 4
                # Bridge segments spanning water (horizontal road crossing vertical river)
                near_left_water = any(t[cy, max(0, cx - k)] == 4 for k in range(1, 4))
                near_right_water = any(t[cy, min(MW - 1, cx + k)] == 4 for k in range(1, 4))
                if near_left_water and near_right_water:
                    # Check row is part of a bridge (has water above and below along span)
                    above_w = any(t[max(0, cy - 2), cx] == 4 or t[max(0, cy - 1), cx] == 4 for _ in [0])
                    below_w = t[min(MH - 1, cy + 1), cx] == 4 or t[min(MH - 1, cy + 2), cx] == 4
                    x0, y0 = cx * ppc, cy * ppc
                    d.rectangle([x0, y0, x0 + ppc, y0 + ppc], fill=(96, 98, 104, 255))
                    d.line([(x0, y0 + 3), (x0 + ppc, y0 + 3)], fill=(180, 184, 190, 255), width=3)
                    d.line([(x0, y0 + ppc - 3), (x0 + ppc, y0 + ppc - 3)], fill=(180, 184, 190, 255), width=3)
                    d.line([(x0 + 4, y0 + ppc // 2), (x0 + ppc - 4, y0 + ppc // 2)], fill=(210, 184, 76, 200), width=2)

        # Subtle tactical grid lines
        for x in range(0, W + 1, ppc):
            d.line([(x, 0), (x, H)], fill=(12, 20, 26, 42), width=1)
        for y in range(0, H + 1, ppc):
            d.line([(0, y), (W, y)], fill=(12, 20, 26, 42), width=1)

        # Map border frame
        d.rectangle([1, 1, W - 2, H - 2], outline=(76, 180, 220, 140), width=3)
        img.convert("RGB").save(os.path.join(TERRAIN_DIR, f"map_{idx}.png"), optimize=True)
        # Downscaled minimap terrain background
        mm = img.convert("RGB").resize((MAP_MM_W := 360, 200), Image.Resampling.LANCZOS)
        mm.save(os.path.join(TERRAIN_DIR, f"minimap_{idx}.png"), optimize=True)


# ---------------------------------------------------------------------------
# Explosion sprite frames + App icon + UI icons
# ---------------------------------------------------------------------------

def render_fx():
    # 6 explosion fireball frames
    for f in range(6):
        S, n = 2, 160
        im, d, s = canvas(n, S)
        cx = cy = n / 2
        t = f / 5.0
        rnd = random.Random(300 + f)
        # Smoke outer cloud
        smoke_alpha = int(220 * (1 - t * 0.85))
        for _ in range(22):
            ang = rnd.uniform(0, math.tau)
            dist = rnd.uniform(10, 26 + 40 * t)
            ox, oy = cx + math.cos(ang) * dist, cy + math.sin(ang) * dist
            r = (18 + 16 * t) * rnd.uniform(0.7, 1.2)
            shade_c = int(lerp(70, 38, t)[0] if isinstance(lerp(70, 38, t), tuple) else lerp(70, 38, t))
            circle(d, ox, oy, r, (shade_c, shade_c - 2, shade_c - 4, smoke_alpha), s=s)
        # Fire core
        if t < 0.88:
            fire_r = (12 + 38 * math.sin(min(1.0, t * 2.2) * math.pi * 0.85)) * (1 - t * 0.4)
            add_glow(im, cx, cy, fire_r * 1.4, (255, 120, 30), blur=12, alpha=200, s=s)
            d = ImageDraw.Draw(im)
            for _ in range(14):
                ang = rnd.uniform(0, math.tau)
                dist = rnd.uniform(0, fire_r * 0.7)
                ox, oy = cx + math.cos(ang) * dist, cy + math.sin(ang) * dist
                r = rnd.uniform(8, 18) * (1 - t * 0.4)
                circle(d, ox, oy, r, (255, 120 + int(80 * (1 - t)), 30, int(245 * (1 - t * 0.7))), s=s)
            circle(d, cx, cy, max(2.0, fire_r * 0.42), (255, 240, 180, int(250 * (1 - t))), s=s)
        # Shockwave ring
        ring_r = 14 + 58 * t
        if t < 0.9:
            circle(d, cx, cy, ring_r, None, outline=(255, 210, 140, int(180 * (1 - t))), width=3, s=s)
        finish(im, n, S, f"explosion_{f}.png", FX_DIR)


def make_app_icon():
    S, n = 2, 1024
    im = Image.new("RGBA", (n * S, n * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # Rounded app tile with radar gradient
    rect(d, (32, 32, n - 32, n - 32), (14, 24, 38, 255), s=S, radius=200)
    # Radar rings & sweep
    cx = cy = n / 2
    for r in (160, 280, 390):
        circle(d, cx, cy, r, None, outline=(56, 190, 240, 95), width=5, s=S)
    line(d, [(cx - 430, cy), (cx + 430, cy)], (56, 190, 240, 70), width=4, s=S)
    line(d, [(cx, cy - 430), (cx, cy + 430)], (56, 190, 240, 70), width=4, s=S)
    # Sweep wedge (polygon fan)
    sweep = [(cx, cy)] + [(cx + math.cos(math.radians(a)) * 410, cy + math.sin(math.radians(a)) * 410) for a in range(-90, -25, 4)]
    poly(d, sweep, (56, 208, 255, 42), s=S)

    # Original faction shield emblem (combined shield + chevrons, no flags)
    shield = [(cx, cy - 270), (cx + 235, cy - 160), (cx + 190, cy + 120), (cx, cy + 285), (cx - 190, cy + 120), (cx - 235, cy - 160)]
    poly(d, shield, (20, 52, 78, 255), outline=(84, 224, 255, 255), width=18, s=S)
    inner = [(cx, cy - 215), (cx + 182, cy - 125), (cx + 148, cy + 92), (cx, cy + 222), (cx - 148, cy + 92), (cx - 182, cy - 125)]
    poly(d, inner, (26, 78, 112, 255), outline=(32, 130, 180, 255), width=6, s=S)
    # Strike drone silhouette inside shield
    uav = [(cx, cy - 150), (cx + 36, cy - 75), (cx + 165, cy + 10), (cx + 148, cy + 52), (cx + 38, cy + 26), (cx + 24, cy + 92), (cx - 24, cy + 92), (cx - 38, cy + 26), (cx - 148, cy + 52), (cx - 165, cy + 10), (cx - 36, cy - 75)]
    poly(d, uav, (236, 246, 255, 255), outline=(56, 208, 255, 255), width=4, s=S)
    # Orange strike chevrons below
    for off in (118, 152):
        line(d, [(cx - 52, cy + off - 18), (cx, cy + off + 10), (cx + 52, cy + off - 18)], (255, 166, 62, 255), width=12, s=S)
    out = im.resize((1024, 1024), Image.Resampling.LANCZOS)
    out.save(os.path.join(BRAND_DIR, "app_icon.png"), optimize=True)
    out.save(os.path.join(BRAND_DIR, "app_icon.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    # Menu banner logo (wide transparent PNG)
    return out


def make_menu_logo():
    W, H = 960, 200
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    icon = Image.open(os.path.join(BRAND_DIR, "app_icon.png")).resize((168, 168), Image.Resampling.LANCZOS)
    im.alpha_composite(icon, (8, 16))
    d = ImageDraw.Draw(im)
    # Draw geometric emblem bars next to icon; text is rendered by Bevy UI using bundled font.
    for i, (ww, col) in enumerate([(620, (56, 208, 255, 90)), (480, (255, 166, 62, 90)), (560, (56, 208, 255, 50))]):
        y = 170 + i * 8
        d.rounded_rectangle([196, y, 196 + ww, y + 3], radius=2, fill=col)
    im.save(os.path.join(BRAND_DIR, "menu_emblem.png"), optimize=True)


def make_ui_icons():
    for key, _ in UNIT_BUILDERS:
        for fac in ("blue", "red"):
            src = Image.open(os.path.join(UNIT_DIR, f"{key}_{fac}.png" if key != "miner" else f"miner_{fac}.png")).convert("RGBA")
            badge = Image.new("RGBA", (128, 128), (0, 0, 0, 0))
            bd = ImageDraw.Draw(badge)
            accent = (56, 208, 255, 255) if fac == "blue" else (255, 104, 72, 255)
            bd.rounded_rectangle([4, 4, 124, 124], radius=18, fill=(20, 32, 46, 255), outline=accent, width=4)
            bd.polygon([(4, 96), (124, 64), (124, 124), (4, 124)], fill=(30, 52, 72, 255))
            spr = src.resize((106, 106), Image.Resampling.LANCZOS)
            badge.alpha_composite(spr, (11, 8))
            badge.save(os.path.join(ICON_DIR, f"{key}_{fac}.png"), optimize=True)
    for key, _ in BLD_BUILDERS:
        for fac in ("blue", "red"):
            src = Image.open(os.path.join(BLD_DIR, f"{key}_{fac}.png")).convert("RGBA")
            badge = Image.new("RGBA", (128, 128), (0, 0, 0, 0))
            bd = ImageDraw.Draw(badge)
            accent = (56, 208, 255, 255) if fac == "blue" else (255, 104, 72, 255)
            bd.rounded_rectangle([4, 4, 124, 124], radius=18, fill=(20, 32, 46, 255), outline=accent, width=4)
            spr = src.resize((110, 110), Image.Resampling.LANCZOS)
            badge.alpha_composite(spr, (9, 9))
            badge.save(os.path.join(ICON_DIR, f"bld_{key}_{fac}.png"), optimize=True)


def main():
    print("Generating unit sprites...")
    for key, fn in UNIT_BUILDERS:
        for fac, pal in FACTIONS.items():
            out_key = f"{key}_{fac}"
            if key == "composite_mbt":
                unit_mbt(pal, f"{out_key}_hull")
                turret_mbt(pal, f"{out_key}_turret")
                unit_mbt_full(pal, out_key)
                # remove tmp files from combined helper
                for tmp in (f"{out_key}_tmp_hull.png", f"{out_key}_tmp_tur.png"):
                    p = os.path.join(UNIT_DIR, tmp)
                    if os.path.exists(p):
                        os.remove(p)
            else:
                fn(pal, out_key)
    print("Generating building sprites...")
    for key, fn in BLD_BUILDERS:
        for fac, pal in FACTIONS.items():
            fn(pal, f"{key}_{fac}")
    print("Rendering terrain maps and ore...")
    render_terrain_maps()
    print("Rendering FX...")
    render_fx()
    print("Rendering app icon, brand and UI icons...")
    make_app_icon()
    make_menu_logo()
    make_ui_icons()
    print("All art generated under", ASSETS)


if __name__ == "__main__":
    main()


def render_missile_sprite():
    S, n = 2, 64
    im, d, s = canvas(n, S)
    cx = n / 2
    body = [(cx - 3, 12), (cx + 3, 12), (cx + 4.5, 20), (cx + 4.5, 48), (cx - 4.5, 48), (cx - 4.5, 20)]
    poly(d, body, (226, 232, 240, 255), outline=(50, 56, 64, 255), s=s)
    poly(d, [(cx - 4, 30), (cx - 12, 40), (cx - 12, 44), (cx - 4, 41)], (180, 188, 198, 255), s=s)
    poly(d, [(cx + 4, 30), (cx + 12, 40), (cx + 12, 44), (cx + 4, 41)], (180, 188, 198, 255), s=s)
    rect(d, (cx - 4.5, 22, cx + 4.5, 25), (235, 92, 52, 255), s=s)
    add_glow(im, cx, 53, 7, (255, 150, 40), blur=5, alpha=230, s=s)
    d = ImageDraw.Draw(im)
    poly(d, [(cx - 3, 48), (cx + 3, 48), (cx, 61)], (255, 214, 110, 255), s=s)
    finish(im, n, S, "missile_projectile.png", FX_DIR)


render_missile_sprite()
