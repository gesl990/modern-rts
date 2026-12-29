#!/usr/bin/env python3
"""
Render original high-detail tactical theater maps from the exact Rust generate_map()
grid exported to tools/terrain_grids.json (run the ignored test export_terrain_for_art
after changing map generation).

Coordinate convention: world +Y points up on screen, so image row 0 (top of PNG)
corresponds to world y = MAP_H. Cell (x, y) center sits at world (x+0.5, y+0.5).

Usage: /path/to/python tools/generate_terrain.py
Requires: numpy, Pillow
"""

import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
MW, MH = 72, 40
PPC = 48  # pixels per cell -> 3456 x 1920


def smooth_noise(h: int, w: int, cell_px: float, seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    gh = int(np.ceil(h / cell_px)) + 3
    gw = int(np.ceil(w / cell_px)) + 3
    g = rng.random((gh, gw), dtype=np.float32)
    ys = (np.arange(h, dtype=np.float32) / cell_px) + 0.5
    xs = (np.arange(w, dtype=np.float32) / cell_px) + 0.5
    y0 = np.floor(ys).astype(np.int32)
    x0 = np.floor(xs).astype(np.int32)
    ty = (ys - y0)[:, None]
    tx = (xs - x0)[None, :]
    ty = ty * ty * (3 - 2 * ty)
    tx = tx * tx * (3 - 2 * tx)
    a = g[y0[:, None], x0[None, :]]
    b = g[y0[:, None], x0[None, :] + 1]
    c = g[y0[:, None] + 1, x0[None, :]]
    d = g[y0[:, None] + 1, x0[None, :] + 1]
    return (a * (1 - tx) + b * tx) * (1 - ty) + (c * (1 - tx) + d * tx) * ty


def bilinear_field(field: np.ndarray, gx: np.ndarray, gy: np.ndarray) -> np.ndarray:
    # gx, gy are fractional cell indices relative to cell centers
    x0 = np.floor(gx).astype(np.int32)
    y0 = np.floor(gy).astype(np.int32)
    tx = gx - x0
    ty = gy - y0
    x0c = np.clip(x0, 0, MW - 1)
    x1c = np.clip(x0 + 1, 0, MW - 1)
    y0c = np.clip(y0, 0, MH - 1)
    y1c = np.clip(y0 + 1, 0, MH - 1)
    a = field[y0c, x0c]
    b = field[y0c, x1c]
    c = field[y1c, x0c]
    d = field[y1c, x1c]
    return (a * (1 - tx) + b * tx) * (1 - ty) + (c * (1 - tx) + d * tx) * ty


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def render_map(idx: int, data: dict):
    H, W = MH * PPC, MW * PPC
    grid = np.array(data["grid"], dtype=np.uint8).reshape(MH, MW)
    ore = np.array(data["ore"], dtype=np.uint32).reshape(MH, MW)

    water_m = (grid == 4).astype(np.float32)
    rock_m = (grid == 3).astype(np.float32)
    forest_m = (grid == 2).astype(np.float32)
    high_m = (grid == 1).astype(np.float32)

    py = np.arange(H, dtype=np.float32)[:, None] + 0.5
    px = np.arange(W, dtype=np.float32)[None, :] + 0.5
    # World coordinate mapping: world_y = MH - py/PPC, world_x = px/PPC
    gx = np.broadcast_to((px / PPC) - 0.5, (H, W))
    gy = np.broadcast_to((MH - py / PPC) - 0.5, (H, W))

    n_fine = smooth_noise(H, W, 7.0, idx * 101 + 1)
    n_mid = smooth_noise(H, W, 38.0, idx * 101 + 2)
    n_big = smooth_noise(H, W, 160.0, idx * 101 + 3)
    grain = np.random.default_rng(idx * 99 + 7).random((H, W), dtype=np.float32)

    # Ground base: layered olive / dry grass / earth mottling
    rgb = np.zeros((H, W, 3), dtype=np.float32)
    ground_a = np.array([78, 98, 60], dtype=np.float32)
    ground_b = np.array([108, 118, 76], dtype=np.float32)
    dry = smoothstep(0.52, 0.82, n_big) * 0.65 + smoothstep(0.6, 0.9, n_mid) * 0.25
    for c in range(3):
        rgb[:, :, c] = ground_a[c] * (1 - dry) + ground_b[c] * dry
    detail = (n_mid - 0.5) * 22.0 + (n_fine - 0.5) * 14.0 + (grain - 0.5) * 9.0
    rgb += detail[:, :, None]
    # Subtle dirt tracks / erosion lines
    track = np.exp(-((n_mid - 0.5) ** 2) / 0.0007) * 0.35
    rgb = rgb * (1 - track[:, :, None]) + np.array([92, 80, 58]) * track[:, :, None]

    # Highlands: raised khaki stone terraces
    hi = smoothstep(0.3, 0.7, bilinear_field(high_m, gx, gy))
    contour = np.abs(np.mod(bilinear_field(high_m, gx, gy) * 5.0, 1.0) - 0.5)
    rim = np.exp(-(contour ** 2) / 0.004) * 10.0
    hi_col = np.stack([
        118 + (n_fine - 0.5) * 18 + rim,
        112 + (n_fine - 0.5) * 16 + rim,
        82 + (n_fine - 0.5) * 12 + rim,
    ], axis=-1)
    rgb = rgb * (1 - hi[:, :, None]) + hi_col * hi[:, :, None]

    # Forest floor moss
    fm = smoothstep(0.35, 0.65, bilinear_field(forest_m, gx, gy))
    rgb = rgb * (1 - fm[:, :, None] * 0.6) + np.array([42, 72, 38]) * (fm[:, :, None] * 0.6)

    # Water with deep center, turquoise shallows and foam crest
    wm_field = bilinear_field(water_m, gx, gy)
    wm = smoothstep(0.44, 0.54, wm_field)
    depth_t = smoothstep(0.5, 0.95, wm_field)
    shallow = np.array([26, 86, 108], dtype=np.float32)
    deep = np.array([12, 44, 78], dtype=np.float32)
    wave = np.sin(py * 0.14 + np.sin(px * 0.035) * 3.0 + n_mid * 6.0) * 0.5 + 0.5
    water_col = shallow[None, None, :] * (1 - depth_t[:, :, None]) + deep[None, None, :] * depth_t[:, :, None]
    water_col += (wave * 9.0 * (0.3 + 0.7 * n_mid))[:, :, None]
    # Shoreline darkening and foam
    shore_foam = np.exp(-((wm_field - 0.48) ** 2) / 0.0008) * (0.45 + 0.55 * n_fine)
    water_col += shore_foam[:, :, None] * np.array([150, 205, 220])
    # Beach sand strip right outside water
    sand = np.exp(-((wm_field - 0.36) ** 2) / 0.003) * 0.55
    rgb = rgb * (1 - sand[:, :, None]) + np.array([135, 126, 88]) * sand[:, :, None]
    rgb = rgb * (1 - wm[:, :, None]) + water_col * wm[:, :, None]

    # Rock cliffs with 3D drop shadow (light from top-left)
    rm_field = bilinear_field(rock_m, gx, gy)
    rm = smoothstep(0.42, 0.58, rm_field)
    shift_y, shift_x = 11, 11
    rm_shift = np.roll(np.roll(rm, shift_y, axis=0), shift_x, axis=1)
    shadow = np.clip(rm_shift - rm, 0, 1) * 0.55
    rgb *= (1 - shadow[:, :, None])
    rock_tex = 84 + (n_fine - 0.5) * 42 + (n_mid - 0.5) * 35 + (grain - 0.5) * 18
    # Light-facing highlight on NW slopes
    rm_up = np.roll(np.roll(rm_field, 6, axis=0), -6, axis=1)
    slope_hi = np.clip(rm_field - rm_up, 0, 1) * 55
    rock_col = np.stack([rock_tex * 0.95 + slope_hi, rock_tex * 0.96 + slope_hi, rock_tex * 1.02 + slope_hi], axis=-1)
    rgb = rgb * (1 - rm[:, :, None]) + rock_col * rm[:, :, None]

    img = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8), "RGB").convert("RGBA")
    draw = ImageDraw.Draw(img, "RGBA")

    # Bridges: exact Open rows crossing narrow N-S river (non-water on row, water 4 cells above & below)
    row_xs = []
    for by in range(MH):
        xs = []
        for bx in range(1, MW - 1):
            yu = min(MH - 1, by + 4)
            yd = max(0, by - 4)
            if grid[by, bx] != 4 and grid[yu, bx] == 4 and grid[yd, bx] == 4:
                xs.append(bx)
        if len(xs) >= 3:
            row_xs.append((by, min(xs), max(xs)))
    groups = []
    for by, x0, x1 in row_xs:
        if groups and by == groups[-1][1] + 1 and abs(x0 - groups[-1][3]) <= 2:
            groups[-1][1] = by
            groups[-1][2] = max(groups[-1][2], x1)
            groups[-1][3] = min(groups[-1][3], x0)
        else:
            groups.append([by, by, x1, x0])
    for y0, y1, wx1, wx0 in groups:
        if y1 - y0 < 1:
            continue
        px0, px1 = wx0 * PPC - 10, (wx1 + 1) * PPC + 10
        py_top, py_bot = (MH - (y1 + 1)) * PPC, (MH - y0) * PPC
        draw.rectangle([px0 + 6, py_top + 8, px1 + 6, py_bot + 8], fill=(6, 14, 24, 120))
        draw.rectangle([px0, py_top, px1, py_bot], fill=(120, 124, 128, 255))
        draw.rectangle([px0, py_top + 7, px1, py_bot - 7], fill=(102, 108, 114, 255))
        draw.rectangle([px0, py_top, px1, py_top + 6], fill=(178, 184, 190, 255))
        draw.rectangle([px0, py_bot - 6, px1, py_bot], fill=(165, 171, 178, 255))
        mid_y = (py_top + py_bot) / 2.0
        for lx in range(int(px0) + 12, int(px1) - 20, 34):
            draw.rectangle([lx, mid_y - 2, lx + 18, mid_y + 2], fill=(220, 204, 120, 235))
        for jx in range(int(px0) + PPC // 2, int(px1), PPC):
            draw.line([(jx, py_top), (jx, py_bot)], fill=(88, 94, 100, 120), width=2)

    # Spawn concrete pads (neutral geometry, faction color comes from units)
    for sx, sy in data["spawns"]:
        cx = (sx + 0.5) * PPC
        cy = (MH - (sy + 0.5)) * PPC
        r = int(PPC * 2.6)
        draw.ellipse([cx - r, cy - r, cx + r, cy + r], outline=(150, 162, 168, 90), width=4)
        draw.line([cx - r // 2, cy, cx + r // 2, cy], fill=(170, 180, 190, 85), width=3)
        draw.line([cx, cy - r // 2, cx, cy + r // 2], fill=(170, 180, 190, 85), width=3)

    # Trees: individual layered 2.5D canopies placed on forest cells
    rng = np.random.default_rng(500 + idx)
    trees = []
    for fy in range(MH):
        for fx in range(MW):
            if grid[fy, fx] != 2:
                continue
            for _ in range(3):
                tx = (fx + 0.15 + rng.random() * 0.7) * PPC
                ty_world = fy + 0.15 + rng.random() * 0.7
                ty_px = (MH - ty_world) * PPC
                trees.append((ty_px, tx, rng.uniform(0.75, 1.25)))
    trees.sort(key=lambda t: t[0])
    for ty_px, tx, sc in trees:
        r = 13.5 * sc
        # ground shadow
        draw.ellipse([tx - r + 6, ty_px - r * 0.75 + 8, tx + r + 6, ty_px + r * 0.75 + 8], fill=(10, 18, 10, 85))
        # layered canopy rings
        draw.ellipse([tx - r, ty_px - r * 0.85, tx + r, ty_px + r * 0.85], fill=(24, 56, 30, 255))
        draw.ellipse([tx - r * 0.82, ty_px - r * 0.78, tx + r * 0.82, ty_px + r * 0.72], fill=(38, 84, 40, 255))
        draw.ellipse([tx - r * 0.55, ty_px - r * 0.62, tx + r * 0.55, ty_px + r * 0.35], fill=(62, 114, 50, 255))
        draw.ellipse([tx - r * 0.42, ty_px - r * 0.58, tx + r * 0.08, ty_px - r * 0.15], fill=(98, 146, 66, 220))

    mini_base = img.convert("RGB").copy()

    # Subtle tactical grid (1 cell faint, 6 cells slightly clearer)
    for x in range(0, MW + 1):
        px_i = x * PPC
        a = 9 if x % 6 else 20
        draw.line([(px_i, 0), (px_i, H)], fill=(10, 18, 26, a), width=1)
    for y in range(0, MH + 1):
        py_i = y * PPC
        a = 9 if y % 6 else 20
        draw.line([(0, py_i), (W, py_i)], fill=(10, 18, 26, a), width=1)

    out_dir = ROOT / "assets" / "terrain"
    out_dir.mkdir(parents=True, exist_ok=True)
    img.convert("RGB").save(out_dir / f"map_{idx}.png", optimize=True)
    mini = mini_base.resize((720, 400), Image.Resampling.LANCZOS)
    mini.save(out_dir / f"minimap_{idx}.png", optimize=True)
    print(f"map_{idx}.png and minimap_{idx}.png generated from exact Rust grid")


def main():
    data = json.loads((ROOT / "tools" / "terrain_grids.json").read_text())
    for idx in range(4):
        render_map(idx, data[idx])


if __name__ == "__main__":
    main()
