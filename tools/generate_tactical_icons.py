#!/usr/bin/env python3
"""
100% original tactical HUD icon generator.

Generates vector SVG icons (tactical stencil geometry: crosshair brackets,
segmented arcs, angular silhouettes) and rasterizes each SVG to a crisp PNG
via svglib + reportlab so Bevy UI can load the PNG directly.

No external game artwork is read or referenced.
"""
from __future__ import annotations

import math
from pathlib import Path
from xml.sax.saxutils import escape

import io
import resvg_py
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SVG_DIR = ROOT / "assets" / "icons" / "svg"
PNG_DIR = ROOT / "assets" / "icons"
SVG_DIR.mkdir(parents=True, exist_ok=True)
PNG_DIR.mkdir(parents=True, exist_ok=True)

BLUE = "#3bb5ff"
ORANGE = "#ff8538"
CYAN = "#5ff2e2"
AMBER = "#ffc857"
INK = "#0b1420"
INK2 = "#13253a"


def wrap_svg(inner: str, accent: str, bg1: str = INK, bg2: str = INK2) -> str:
    grid = []
    for p in (32, 64, 96):
        grid.append(f'<line x1="{p}" y1="10" x2="{p}" y2="118" stroke="#ffffff" stroke-opacity="0.05" stroke-width="1"/>')
        grid.append(f'<line x1="10" y1="{p}" x2="118" y2="{p}" stroke="#ffffff" stroke-opacity="0.05" stroke-width="1"/>')
    # tactical corner brackets
    c = 16
    brackets = f"""
    <path d="M6 26 L6 6 L26 6" fill="none" stroke="{accent}" stroke-width="3" stroke-linecap="square"/>
    <path d="M102 6 L122 6 L122 26" fill="none" stroke="{accent}" stroke-width="3" stroke-linecap="square"/>
    <path d="M6 102 L6 122 L26 122" fill="none" stroke="{accent}" stroke-width="3" stroke-linecap="square"/>
    <path d="M102 122 L122 122 L122 102" fill="none" stroke="{accent}" stroke-width="3" stroke-linecap="square"/>
    """
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{bg2}"/>
      <stop offset="100%" stop-color="{bg1}"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="{accent}" stop-opacity="0.22"/>
      <stop offset="100%" stop-color="{accent}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect x="2" y="2" width="124" height="124" rx="16" fill="url(#bg)" stroke="{accent}" stroke-opacity="0.45" stroke-width="2"/>
  {''.join(grid)}
  <circle cx="64" cy="64" r="50" fill="url(#glow)"/>
  <circle cx="64" cy="64" r="46" fill="none" stroke="{accent}" stroke-opacity="0.22" stroke-width="2" stroke-dasharray="18 8 4 8"/>
  {brackets}
  <g stroke-linejoin="round" stroke-linecap="round">{inner}</g>
  <rect x="38" y="115" width="52" height="4" rx="2" fill="{accent}" fill-opacity="0.85"/>
</svg>'''


def box(x, y, w, h, fill, stroke, sw=3, rx=3, op=1.0):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}" fill-opacity="{op}" stroke="{stroke}" stroke-width="{sw}"/>'


def poly(pts, fill, stroke, sw=3):
    s = " ".join(f"{x},{y}" for x, y in pts)
    return f'<polygon points="{s}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>'


def line(x1, y1, x2, y2, col, sw=4, dash=None):
    da = f' stroke-dasharray="{dash}"' if dash else ""
    return f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{col}" stroke-width="{sw}"{da}/>'


def circ(cx, cy, r, fill, stroke, sw=3):
    return f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>'


# ---- Unit icon drawing recipes (original geometric abstractions) ----
def unit_body(kind: str, col: str) -> str:
    dk = "#182d42" if col == BLUE else "#331c12"
    s = []
    if "mbt" in kind:  # main battle tank with APS panels
        s += [poly([(20, 52), (108, 52), (112, 86), (16, 86)], dk, col, 4)]
        for wx in range(26, 104, 15):
            s.append(circ(wx, 84, 7, "#0c1724", col, 2))
        s.append(poly([(32, 40), (86, 36), (96, 56), (30, 58)], col, "#e8f7ff", 2))
        s.append(poly([(82, 43), (116, 38), (117, 44), (84, 50)], "#d9f2ff", col, 2))
        for px, py in [(30, 42), (90, 42), (30, 58), (90, 58)]:
            s.append(box(px - 3, py - 3, 8, 8, col, "#ffffff", 1.5, 1))
    elif "ifv" in kind or "ugv" in kind:
        s += [poly([(22, 48), (96, 44), (106, 74), (20, 76)], dk, col, 4),
              box(44, 32, 32, 20, col, "#e8f7ff", 2),
              line(72, 38, 108, 30, "#ffffff", 4),
              circ(34, 80, 9, "#0c1724", col, 3), circ(60, 80, 9, "#0c1724", col, 3), circ(88, 80, 9, "#0c1724", col, 3)]
    elif "how" in kind:
        s += [poly([(20, 60), (100, 56), (106, 82), (18, 84)], dk, col, 4),
              circ(38, 84, 10, "#0c1724", col, 3), circ(80, 84, 10, "#0c1724", col, 3),
              line(40, 58, 108, 20, col, 9), line(40, 58, 108, 20, "#eaf9ff", 3)]
    elif "mlrs" in kind or "rocket" in kind:
        s += [box(22, 62, 80, 20, dk, col, 3), circ(36, 86, 9, "#0c1724", col, 3), circ(86, 86, 9, "#0c1724", col, 3)]
        s.append(f'<g transform="rotate(-24 66 50)">')
        for i in range(3):
            s.append(box(40, 32 + i * 11, 52, 8, col, "#ffffff", 1.5, 2))
            s.append(circ(91, 36 + i * 11, 3, INK, "#ffffff", 1))
        s.append("</g>")
    elif "laser" in kind:
        s += [box(26, 62, 76, 22, dk, col, 3), box(42, 38, 44, 28, col, "#ffffff", 2),
              circ(88, 52, 13, col, "#ffffff", 3), circ(88, 52, 6, "#ffffff", col, 1),
              line(100, 52, 120, 46, CYAN, 4), line(100, 52, 120, 58, CYAN, 2)]
    elif "ciws" in kind:
        s += [poly([(30, 80), (38, 56), (90, 56), (98, 80)], dk, col, 4),
              circ(64, 46, 20, col, "#ffffff", 3),
              line(76, 42, 110, 26, "#ffffff", 4), line(78, 50, 112, 40, col, 4), line(74, 34, 106, 14, col, 3)]
    elif "lmr" in kind:
        s += [box(22, 66, 80, 18, dk, col, 3)]
        for i, dx in enumerate((34, 56, 78)):
            s.append(poly([(dx, 62), (dx + 24, 20), (dx + 34, 22), (dx + 12, 64)], col, "#ffffff", 2))
    elif "ew" in kind or "jam" in kind:
        s += [box(26, 58, 76, 26, dk, col, 3), line(64, 58, 64, 22, col, 5),
              box(40, 24, 12, 32, col, "#ffffff", 2, 2), box(76, 24, 12, 32, col, "#ffffff", 2, 2)]
        for r in (22, 34):
            s.append(f'<path d="M {64-r} {18-r*0.35:.0f} A {r} {r} 0 0 1 {64+r} {18-r*0.35:.0f}" fill="none" stroke="{col}" stroke-width="3" stroke-opacity="0.8"/>')
    elif "recon" in kind:
        s += [poly([(10, 70), (56, 50), (112, 52), (116, 60), (62, 64), (34, 84)], col, "#ffffff", 2),
              poly([(70, 56), (82, 34), (92, 36), (88, 56)], col, "#ffffff", 2), circ(56, 66, 7, CYAN, "#ffffff", 2)]
    elif "fpv" in kind:
        for dx, dy in ((36, 40), (92, 40), (36, 88), (92, 88)):
            s.append(circ(dx, dy, 18, "none", col, 3))
            s.append(line(dx - 13, dy, dx + 13, dy, "#ffffff", 3))
        s += [line(38, 42, 90, 86, col, 6), line(90, 42, 38, 86, col, 6), box(52, 52, 24, 24, col, "#ffffff", 2, 4),
              poly([(58, 78), (70, 78), (64, 98)], AMBER, col, 2)]
    elif "bomber" in kind:
        s += [poly([(16, 60), (60, 40), (112, 46), (112, 56), (64, 62), (24, 76)], col, "#ffffff", 2),
              line(38, 76, 34, 92, AMBER, 5), line(78, 66, 76, 84, AMBER, 5)]
    elif "mech" in kind:
        s += [box(42, 22, 44, 34, col, "#ffffff", 2, 6), box(54, 36, 20, 8, INK, CYAN, 2),
              line(44, 30, 20, 26, col, 8), line(84, 30, 108, 26, col, 8),
              poly([(48, 56), (62, 56), (56, 92), (42, 98), (46, 80)], dk, col, 3),
              poly([(66, 56), (80, 56), (84, 80), (88, 98), (74, 92)], dk, col, 3)]
    elif "mcv" in kind:
        s += [poly([(18, 62), (84, 62), (108, 70), (108, 86), (18, 86)], dk, col, 4),
              box(26, 46, 28, 20, col, "#ffffff", 2), box(62, 36, 34, 30, col, "#ffffff", 2),
              line(78, 36, 78, 16, col, 4), circ(78, 16, 5, CYAN, col, 2),
              circ(34, 90, 9, "#0c1724", col, 3), circ(62, 90, 9, "#0c1724", col, 3), circ(92, 90, 9, "#0c1724", col, 3)]
    else:
        s.append(circ(64, 64, 30, col, "#ffffff", 3))
    return "".join(s)


# ---- Building icon drawing recipes ----
def bld_body(kind: str, col: str) -> str:
    dk = "#182d42" if col == BLUE else "#331c12"
    s = []
    if "hq" in kind or "hive" in kind:
        s += [poly([(20, 96), (20, 62), (40, 52), (88, 52), (108, 62), (108, 96)], dk, col, 4),
              box(46, 34, 36, 34, col, "#ffffff", 2, 4), line(64, 34, 64, 14, col, 4), circ(64, 14, 6, col, "#ffffff", 2)]
        for dx in (30, 52, 74):
            s.append(box(dx, 70, 12, 10, col, "none", 0, 1, 0.9))
    elif "power" in kind or "fusion" in kind:
        s += [poly([(26, 96), (32, 44), (54, 44), (60, 96)], col, "#ffffff", 2),
              poly([(66, 96), (72, 52), (94, 52), (100, 96)], col, "#ffffff", 2),
              poly([(56, 28), (46, 52), (60, 50), (52, 76), (74, 44), (60, 46)], AMBER, "#ffffff", 1.5)]
    elif "comp" in kind or "edge" in kind:
        s += [box(28, 28, 72, 68, dk, col, 4)]
        for row in range(4):
            y = 36 + row * 14
            s.append(line(36, y + 5, 90, y + 5, col, 3))
            s.append(circ(94, y + 5, 3, AMBER, AMBER, 1))
        s.append(poly([(64, 14), (68, 24), (60, 24)], CYAN, CYAN, 1))
    elif "fac" in kind or "armor" in kind or "arty" in kind or "uavfac" in kind or "airfac" in kind:
        s += [poly([(18, 96), (18, 46), (36, 34), (52, 46), (68, 34), (86, 46), (110, 46), (110, 96)], dk, col, 4),
              box(46, 64, 36, 32, INK, col, 3), line(46, 64, 82, 64, col, 3)]
        for dx in (24, 32, 94, 102):
            s.append(box(dx, 50, 4, 10, AMBER, AMBER, 1))
    elif "radar" in kind or "relay" in kind:
        s += [box(34, 80, 60, 16, dk, col, 3), line(64, 80, 64, 44, col, 6),
              f'<g transform="rotate(-22 64 36)">{poly([(28, 22), (100, 22), (100, 50), (28, 50)], col, "#ffffff", 3)}{line(64, 24, 64, 48, INK, 2)}</g>']
        for r in (30, 44):
            s.append(f'<path d="M {64+r} 20 A {r} {r} 0 0 1 {64+r*0.4:.0f} {20+r:.0f}" fill="none" stroke="{col}" stroke-width="3" stroke-opacity="0.7"/>')
    elif "laser" in kind:
        s += [box(28, 80, 72, 16, dk, col, 3), poly([(40, 80), (46, 54), (82, 54), (88, 80)], col, "#ffffff", 2),
              circ(68, 48, 14, col, "#ffffff", 3), line(78, 44, 116, 22, CYAN, 5)]
    elif "ciws" in kind:
        s += [box(28, 82, 72, 14, dk, col, 3), poly([(40, 82), (44, 64), (84, 64), (88, 82)], dk, col, 3),
              circ(64, 48, 19, col, "#ffffff", 3), line(74, 44, 110, 28, "#ffffff", 4)]
    else:  # ew / jam
        s += [box(28, 78, 72, 18, dk, col, 3), line(64, 78, 64, 18, col, 5), line(42, 78, 46, 34, col, 4), line(86, 78, 82, 34, col, 4)]
        s.append(circ(64, 18, 7, CYAN, "#ffffff", 2))
        for r in (20, 32, 44):
            s.append(f'<path d="M {64-r} {18-r*0.3:.0f} A {r} {r} 0 0 1 {64+r} {18-r*0.3:.0f}" fill="none" stroke="{col}" stroke-width="3"/>')
    return "".join(s)


def build_all():
    icons: list[tuple[str, str]] = []
    u_b = [("u_mcv_b", "mcv"), ("u_recon_b", "recon"), ("u_ifv_b", "ifv"), ("u_mbt_b", "mbt"), ("u_how_b", "how"),
           ("u_mlrs_b", "mlrs"), ("u_laser_b", "laser"), ("u_ciws_b", "ciws"), ("u_lmr_b", "lmr"), ("u_ew_b", "ew")]
    u_s = [("u_mcv_s", "mcv"), ("u_recon_s", "recon"), ("u_ugv_s", "ugv"), ("u_fpv_s", "fpv"), ("u_lmr_s", "lmr"),
           ("u_bomber_s", "bomber"), ("u_ciws_s", "ciws"), ("u_jam_s", "ew"), ("u_rocket_s", "rocket"), ("u_mech_s", "mech")]
    for key, shape in u_b:
        icons.append((key, wrap_svg(unit_body(shape, BLUE), BLUE)))
    for key, shape in u_s:
        icons.append((key, wrap_svg(unit_body(shape, ORANGE), ORANGE)))

    b_b = [("b_hq_b", "hq"), ("b_power_b", "power"), ("b_comp_b", "comp"), ("b_armor_b", "armor"), ("b_arty_b", "arty"),
           ("b_radar_b", "radar"), ("b_laser_b", "laser"), ("b_ciws_b", "ciws"), ("b_ew_b", "ew")]
    b_s = [("b_hive_s", "hive"), ("b_fusion_s", "fusion"), ("b_edge_s", "edge"), ("b_uavfac_s", "uavfac"), ("b_airfac_s", "airfac"),
           ("b_relay_s", "relay"), ("b_laser_s", "laser"), ("b_ciws_s", "ciws"), ("b_jam_s", "jam")]
    for key, shape in b_b:
        icons.append((key, wrap_svg(bld_body(shape, BLUE), BLUE)))
    for key, shape in b_s:
        icons.append((key, wrap_svg(bld_body(shape, ORANGE), ORANGE)))

    # Support powers & faction emblems
    emp_svg = (circ(64, 64, 36, "none", CYAN, 4) + circ(64, 64, 22, "none", BLUE, 3) +
               poly([(70, 20), (48, 64), (66, 62), (56, 108), (84, 56), (64, 58)], AMBER, "#ffffff", 2))
    icons.append(("p_emp", wrap_svg(emp_svg, CYAN)))
    recon_svg = (circ(64, 64, 34, "none", CYAN, 3) + circ(64, 64, 16, "none", CYAN, 3) +
                 line(64, 14, 64, 114, CYAN, 3, "8 6") + line(14, 64, 114, 64, CYAN, 3, "8 6") +
                 circ(64, 64, 8, AMBER, "#ffffff", 2))
    icons.append(("p_recon", wrap_svg(recon_svg, CYAN)))

    em_b = (poly([(64, 18), (102, 36), (102, 78), (64, 108), (26, 78), (26, 36)], "#162f49", BLUE, 4) +
            poly([(44, 72), (58, 40), (86, 46), (74, 54), (86, 62), (54, 80)], BLUE, "#ffffff", 2))
    icons.append(("f_0", wrap_svg(em_b, BLUE)))
    em_s = (poly([(64, 20), (106, 96), (22, 96)], "#331b11", ORANGE, 4) +
            circ(64, 62, 16, "none", ORANGE, 4) + circ(64, 62, 5, AMBER, AMBER, 2))
    icons.append(("f_1", wrap_svg(em_s, ORANGE)))

    logo_svg = (poly([(22, 84), (64, 20), (106, 84), (90, 84), (64, 44), (38, 84)], "none", CYAN, 6) +
                circ(64, 72, 10, BLUE, "#ffffff", 2))
    icons.append(("logo", wrap_svg(logo_svg, CYAN)))
    icons.append(("app_icon", wrap_svg(logo_svg + circ(64, 64, 52, "none", BLUE, 3), CYAN, "#07111d", "#102c46")))

    for key, svg in icons:
        (SVG_DIR / f"{key}.svg").write_text(svg, encoding="utf-8")
        png_bytes = resvg_py.svg_to_bytes(svg_string=svg, width=256, height=256)
        pil = Image.open(io.BytesIO(png_bytes)).convert("RGBA").resize((128, 128), Image.LANCZOS)
        pil.save(PNG_DIR / f"{key}.png")
    print(f"Generated {len(icons)} tactical SVG icons and PNGs.")


if __name__ == "__main__":
    build_all()
