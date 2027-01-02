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


# ---- ProxyForce desert-yellow spray-paint icon recipes ----
SAND = "#e8c547"
SAND_HI = "#fff4c2"
SAND_DK = "#6b4f12"
SAND_INK = "#2b2210"


def _seed(tag: str) -> int:
    h = 2166136261
    for ch in tag:
        h = ((h ^ ord(ch)) * 16777619) & 0xFFFFFFFF
    return h or 1


class _Jitter:
    def __init__(self, tag: str):
        self.s = _seed(tag)

    def nxt(self, amp: float) -> float:
        self.s = (1103515245 * self.s + 12345) & 0x7FFFFFFF
        return ((self.s / 0x7FFFFFFF) * 2.0 - 1.0) * amp

    def pt(self, x: float, y: float, amp: float = 2.0) -> tuple[float, float]:
        return (round(x + self.nxt(amp), 1), round(y + self.nxt(amp), 1))


def rpoly(tag: str, pts, fill: str, stroke: str, sw: float = 3.5, amp: float = 2.0, overspray: bool = True) -> str:
    j = _Jitter(tag)
    p1 = [j.pt(x, y, amp) for x, y in pts]
    s = poly(p1, fill, stroke, sw)
    if overspray:
        p2 = [j.pt(x, y, amp * 1.9) for x, y in pts]
        s += f'<polygon points="{" ".join(f"{x},{y}" for x, y in p2)}" fill="none" stroke="{stroke}" stroke-width="{sw * 0.55:.1f}" stroke-opacity="0.35"/>'
    return s


def rline(tag: str, x1, y1, x2, y2, col: str, sw: float = 4.0, amp: float = 1.6) -> str:
    j = _Jitter(tag)
    a = j.pt(x1, y1, amp)
    b = j.pt(x2, y2, amp)
    s = line(a[0], a[1], b[0], b[1], col, sw)
    c = j.pt(x1, y1, amp * 2.2)
    d = j.pt(x2, y2, amp * 2.2)
    s += f'<line x1="{c[0]}" y1="{c[1]}" x2="{d[0]}" y2="{d[1]}" stroke="{col}" stroke-width="{max(1.0, sw * 0.5):.1f}" stroke-opacity="0.3"/>'
    return s


def rcirc(tag: str, cx, cy, r, fill: str, stroke: str, sw: float = 3.0) -> str:
    j = _Jitter(tag)
    dx, dy = j.nxt(1.6), j.nxt(1.6)
    s = circ(round(cx + dx, 1), round(cy + dy, 1), round(r + j.nxt(1.0), 1), fill, stroke, sw)
    s += f'<circle cx="{round(cx - dx, 1)}" cy="{round(cy - dy, 1)}" r="{round(r + 1.5, 1)}" fill="none" stroke="{stroke}" stroke-width="{sw * 0.5:.1f}" stroke-opacity="0.3"/>'
    return s


def spray_unit_body(kind: str) -> str:
    col, hi, dk, dk2 = SAND, SAND_HI, SAND_INK, SAND_DK
    s: list[str] = []
    if kind == "px_mcv":  # command technical with radio mast and flag
        s += [rpoly("mcv-body", [(16, 64), (86, 62), (110, 72), (110, 88), (16, 88)], dk, col, 4),
              rpoly("mcv-cab", [(24, 46), (50, 46), (52, 64), (22, 64)], col, hi, 2),
              rpoly("mcv-radio", [(56, 40), (94, 40), (96, 62), (56, 62)], dk2, col, 2.5),
              rline("mcv-mast", 80, 40, 80, 14, col, 3.5),
              rcirc("mcv-tip", 80, 14, 5, SAND_HI, col, 2),
              rpoly("mcv-flag", [(86, 16), (104, 22), (86, 30)], col, hi, 1.5),
              rcirc("mcv-w1", 32, 90, 9, "#0c0a06", col, 3),
              rcirc("mcv-w2", 58, 90, 9, "#0c0a06", col, 3),
              rcirc("mcv-w3", 94, 90, 9, "#0c0a06", col, 3)]
    elif kind == "px_gun":  # armed technical with pintle MG
        s += [rpoly("gun-body", [(18, 64), (78, 60), (110, 70), (110, 86), (18, 86)], dk, col, 4),
              rpoly("gun-cab", [(26, 44), (54, 44), (56, 64), (24, 64)], col, hi, 2),
              rpoly("gun-mount", [(60, 50), (84, 48), (88, 58), (60, 60)], dk2, col, 2),
              rline("gun-barrel", 84, 52, 118, 32, hi, 4),
              rline("gun-shield", 78, 44, 78, 60, col, 4),
              rcirc("gun-w1", 34, 88, 9, "#0c0a06", col, 3),
              rcirc("gun-w2", 64, 88, 9, "#0c0a06", col, 3),
              rcirc("gun-w3", 96, 88, 9, "#0c0a06", col, 3)]
    elif kind == "px_rocket":  # rocket technical with angled pods
        s += [rpoly("rk-body", [(18, 68), (84, 64), (110, 74), (110, 88), (18, 88)], dk, col, 4),
              rpoly("rk-cab", [(26, 50), (52, 50), (54, 68), (24, 68)], col, hi, 2),
              '<g transform="rotate(-22 72 44)">',
              rpoly("rk-tube1", [(38, 30), (98, 30), (102, 40), (38, 40)], dk2, col, 2.5),
              rpoly("rk-tube2", [(38, 44), (98, 44), (102, 54), (38, 54)], dk2, col, 2.5),
              rcirc("rk-nose1", 104, 35, 4, hi, col, 1.5),
              rcirc("rk-nose2", 104, 49, 4, hi, col, 1.5),
              '</g>',
              rcirc("rk-w1", 34, 90, 9, "#0c0a06", col, 3),
              rcirc("rk-w2", 64, 90, 9, "#0c0a06", col, 3),
              rcirc("rk-w3", 96, 90, 9, "#0c0a06", col, 3)]
    elif kind == "px_moto":  # motorbike scout
        s += [rcirc("mt-w1", 34, 84, 15, "none", col, 4),
              rcirc("mt-w2", 94, 84, 15, "none", col, 4),
              rline("mt-spoke1", 34, 70, 34, 98, col, 2.5),
              rline("mt-spoke2", 94, 70, 94, 98, col, 2.5),
              rline("mt-frame", 34, 84, 62, 60, hi, 4),
              rline("mt-frame2", 62, 60, 94, 84, hi, 4),
              rline("mt-bar", 62, 60, 86, 46, col, 4),
              rpoly("mt-rider", [(58, 44), (78, 42), (82, 64), (64, 66)], dk2, col, 2.5),
              rcirc("mt-head", 70, 30, 10, col, hi, 2)]
    elif kind == "px_suicide":  # delta-wing one-way attack drone with warhead
        s += [rpoly("sd-wing", [(14, 78), (64, 36), (114, 78), (64, 62)], dk2, col, 3.5),
              rline("sd-spar", 64, 38, 64, 96, col, 3),
              rpoly("sd-tail", [(54, 88), (74, 88), (78, 102), (50, 102)], dk, col, 2.5),
              rcirc("sd-warhead", 64, 62, 11, col, hi, 2),
              rline("sd-fuse", 64, 73, 64, 84, hi, 2.5)]
    elif kind == "px_fpv":  # quad FPV team with antenna and goggles
        for tag, dx, dy in (("a", 36, 42), ("b", 92, 42), ("c", 36, 86), ("d", 92, 86)):
            s.append(rcirc(f"fpv-rot-{tag}", dx, dy, 17, "none", col, 3.5))
            s.append(rline(f"fpv-prop-{tag}", dx - 12, dy, dx + 12, dy, hi, 2.5))
        s += [rline("fpv-arm1", 38, 44, 90, 84, col, 5),
              rline("fpv-arm2", 90, 44, 38, 84, col, 5),
              rpoly("fpv-bat", [(52, 52), (76, 52), (76, 76), (52, 76)], dk2, hi, 2),
              rline("fpv-ant", 76, 52, 96, 30, col, 2.5),
              rcirc("fpv-tip", 96, 30, 4, SAND_HI, col, 1.5)]
    elif kind == "px_rpg":  # RPG squad, launcher over shoulder
        s += [rcirc("rpg-head", 38, 34, 10, col, hi, 2),
              rpoly("rpg-torso", [(30, 46), (50, 44), (54, 76), (32, 80)], dk2, col, 3),
              rline("rpg-leg1", 38, 78, 28, 104, col, 5),
              rline("rpg-leg2", 46, 78, 56, 104, col, 5),
              rpoly("rpg-tube", [(32, 56), (102, 28), (108, 38), (38, 66)], dk, col, 3),
              rpoly("rpg-warhead", [(102, 28), (120, 22), (110, 42)], col, hi, 2),
              rline("rpg-grip", 66, 46, 62, 62, hi, 3)]
    elif kind == "px_sniper":  # prone sniper team with scoped rifle
        s += [rpoly("sn-body", [(14, 78), (66, 66), (88, 70), (88, 84), (14, 88)], dk2, col, 3),
              rcirc("sn-head", 34, 64, 9, col, hi, 2),
              rline("sn-rifle", 40, 68, 114, 50, hi, 4),
              rpoly("sn-scope", [(64, 54), (84, 48), (86, 54), (66, 60)], col, hi, 1.5),
              rline("sn-bipod1", 100, 54, 94, 72, col, 2.5),
              rline("sn-bipod2", 100, 54, 108, 72, col, 2.5),
              rline("sn-cross", 108, 42, 120, 42, col, 2),
              rline("sn-cross2", 114, 36, 114, 48, col, 2)]
    elif kind == "px_manpads":  # MANPADS team, launcher angled up
        s += [rcirc("mp-head", 36, 40, 9, col, hi, 2),
              rpoly("mp-torso", [(28, 50), (48, 48), (52, 80), (30, 82)], dk2, col, 3),
              rline("mp-leg1", 36, 80, 26, 104, col, 5),
              rline("mp-leg2", 44, 80, 54, 104, col, 5),
              rpoly("mp-tube", [(34, 48), (98, 18), (104, 28), (40, 60)], dk, col, 3),
              rpoly("mp-missile", [(98, 18), (118, 8), (106, 32)], col, hi, 2)]
    elif kind == "px_tunnel":  # tunnel entrance mound (shared by raiders and tunnel building)
        s += [rpoly("tn-mound", [(10, 98), (22, 62), (44, 40), (84, 40), (106, 62), (118, 98)], dk2, col, 4),
              rpoly("tn-arch", [(44, 98), (44, 72), (54, 58), (64, 52), (74, 58), (84, 72), (84, 98)], dk, col, 3),
              rline("tn-rail1", 52, 98, 56, 66, hi, 2.5),
              rline("tn-rail2", 76, 98, 72, 66, hi, 2.5),
              rline("tn-rung1", 53, 88, 75, 88, col, 2),
              rline("tn-rung2", 54, 78, 74, 78, col, 2),
              rpoly("tn-bag1", [(14, 92), (38, 90), (40, 102), (14, 102)], dk, col, 2),
              rpoly("tn-bag2", [(88, 90), (112, 92), (114, 102), (88, 102)], dk, col, 2),
              rline("tn-flagpole", 64, 40, 64, 16, col, 3),
              rpoly("tn-flag", [(66, 16), (88, 22), (66, 30)], col, hi, 1.5)]
    elif kind == "px_scud":  # improvised ballistic missile truck
        s += [rpoly("sc-body", [(14, 74), (84, 70), (110, 80), (110, 90), (14, 90)], dk, col, 4),
              rpoly("sc-cab", [(22, 56), (48, 56), (50, 74), (20, 74)], col, hi, 2),
              '<g transform="rotate(-30 68 44)">',
              rpoly("sc-missile", [(26, 30), (100, 30), (106, 38), (100, 46), (26, 46)], dk2, col, 3),
              rpoly("sc-nose", [(100, 30), (122, 38), (100, 46)], col, hi, 2),
              rline("sc-band", 62, 30, 62, 46, hi, 2.5),
              '</g>',
              rcirc("sc-w1", 30, 92, 9, "#0c0a06", col, 3),
              rcirc("sc-w2", 58, 92, 9, "#0c0a06", col, 3),
              rcirc("sc-w3", 94, 92, 9, "#0c0a06", col, 3)]
    return "".join(s)


def spray_bld_body(kind: str) -> str:
    col, hi, dk, dk2 = SAND, SAND_HI, SAND_INK, SAND_DK
    s: list[str] = []
    if kind == "px_cave":  # command bunker
        s += [rpoly("cv-mound", [(8, 98), (20, 62), (44, 42), (84, 42), (108, 62), (120, 98)], dk2, col, 4),
              rpoly("cv-arch", [(44, 98), (44, 74), (54, 60), (64, 54), (74, 60), (84, 74), (84, 98)], dk, col, 3),
              rline("cv-mast", 64, 42, 64, 16, col, 3.5),
              rcirc("cv-tip", 64, 16, 5, SAND_HI, col, 2),
              rpoly("cv-bag1", [(12, 90), (38, 88), (40, 102), (12, 102)], dk, col, 2),
              rpoly("cv-bag2", [(88, 88), (114, 90), (116, 102), (88, 102)], dk, col, 2),
              rpoly("cv-star", [(64, 66), (68, 76), (78, 76), (70, 82), (73, 92), (64, 86), (55, 92), (58, 82), (50, 76), (60, 76)], col, hi, 1.5)]
    elif kind == "px_gen":  # diesel generator with lightning bolt
        s += [rpoly("gn-box", [(22, 54), (104, 54), (104, 94), (22, 94)], dk2, col, 4),
              rline("gn-vent1", 32, 66, 62, 66, col, 3),
              rline("gn-vent2", 32, 74, 62, 74, col, 3),
              rline("gn-vent3", 32, 82, 62, 82, col, 3),
              rline("gn-pipe", 94, 54, 94, 28, col, 5),
              rline("gn-pipe2", 94, 28, 104, 22, hi, 3),
              rpoly("gn-bolt", [(82, 32), (66, 62), (80, 60), (70, 88), (96, 54), (82, 56)], SAND_HI, col, 2)]
    elif kind == "px_cache":  # weapon cache crates with rifle
        s += [rpoly("ca-crate1", [(18, 64), (62, 64), (62, 96), (18, 96)], dk2, col, 3.5),
              rline("ca-slat1", 18, 74, 62, 74, hi, 2),
              rline("ca-slat2", 18, 86, 62, 86, hi, 2),
              rpoly("ca-crate2", [(68, 72), (110, 72), (110, 96), (68, 96)], dk2, col, 3.5),
              rline("ca-slat3", 68, 84, 110, 84, hi, 2),
              rline("ca-rifle", 24, 56, 102, 46, hi, 4),
              rpoly("ca-scope", [(52, 42), (72, 38), (74, 44), (54, 48)], col, hi, 1.5),
              rcirc("ca-ammo1", 80, 64, 5, col, hi, 1.5),
              rcirc("ca-ammo2", 94, 62, 5, col, hi, 1.5)]
    elif kind == "px_dshop":  # suicide drone workshop shed
        s += [rpoly("ds-roof", [(14, 58), (64, 34), (114, 58)], dk, col, 4),
              rpoly("ds-wall", [(24, 58), (104, 58), (104, 96), (24, 96)], dk2, col, 3.5),
              rpoly("ds-door", [(44, 72), (84, 72), (84, 96), (44, 96)], dk, col, 2.5),
              rline("ds-arm1", 54, 40, 74, 52, col, 3),
              rline("ds-arm2", 74, 40, 54, 52, col, 3),
              rcirc("ds-rot1", 50, 36, 6, "none", col, 2),
              rcirc("ds-rot2", 78, 36, 6, "none", col, 2)]
    elif kind == "px_garage":  # pickup conversion garage
        s += [rpoly("gr-roof", [(12, 52), (40, 30), (88, 30), (116, 52)], dk, col, 4),
              rpoly("gr-wall", [(20, 52), (108, 52), (108, 96), (20, 96)], dk2, col, 3.5),
              rpoly("gr-door", [(36, 64), (92, 64), (92, 96), (36, 96)], dk, col, 2.5),
              rline("gr-roll1", 38, 72, 90, 72, col, 2.5),
              rline("gr-roll2", 38, 82, 90, 82, col, 2.5),
              rpoly("gr-truck", [(46, 84), (78, 84), (84, 92), (44, 92)], col, hi, 2),
              rcirc("gr-wheel", 62, 92, 4, dk, hi, 1.5)]
    elif kind == "px_snest":  # sniper nest sandbag wall with crosshair
        s += [rpoly("sn-bag1", [(14, 76), (48, 72), (52, 96), (14, 98)], dk2, col, 3),
              rpoly("sn-bag2", [(52, 70), (84, 72), (86, 96), (54, 96)], dk, col, 3),
              rpoly("sn-bag3", [(86, 76), (114, 80), (114, 98), (88, 96)], dk2, col, 3),
              rline("sn-rifle", 40, 62, 110, 34, hi, 4),
              rcirc("sn-reticle", 64, 44, 16, "none", col, 3),
              rline("sn-h", 44, 44, 84, 44, col, 2.5),
              rline("sn-v", 64, 24, 64, 64, col, 2.5)]
    elif kind == "px_ied":  # roadside IED field with blast mark
        s += [rpoly("ie-mound", [(12, 96), (26, 76), (64, 70), (102, 76), (116, 96)], dk2, col, 3.5),
              rpoly("ie-box", [(50, 58), (78, 58), (78, 80), (50, 80)], dk, col, 2.5),
              rline("ie-wire1", 50, 64, 26, 50, hi, 2.5),
              rline("ie-wire2", 78, 64, 102, 50, hi, 2.5),
              rpoly("ie-blast", [(64, 22), (70, 40), (88, 32), (76, 48), (94, 56), (72, 56), (64, 68), (56, 56), (34, 56), (52, 48), (40, 32), (58, 40)], SAND_HI, col, 2),
              rcirc("ie-core", 64, 46, 6, col, dk, 1.5)]
    elif kind == "px_manpad":  # MANPADS emplacement on tripod
        s += [rline("md-leg1", 64, 96, 34, 68, col, 4),
              rline("md-leg2", 64, 96, 94, 68, col, 4),
              rline("md-leg3", 64, 96, 64, 64, col, 4),
              rpoly("md-base", [(44, 96), (84, 96), (90, 104), (38, 104)], dk, col, 2.5),
              '<g transform="rotate(-38 64 54)">',
              rpoly("md-tube", [(26, 46), (100, 46), (106, 56), (26, 56)], dk2, col, 3),
              rpoly("md-nose", [(100, 46), (120, 51), (100, 56)], col, hi, 2),
              rline("md-band", 60, 46, 60, 56, hi, 2),
              '</g>',
              rcirc("md-sight", 52, 36, 7, "none", col, 2.5)]
    elif kind == "px_scan":  # improvised radar dish on pole
        s += [rpoly("ra-base", [(40, 92), (88, 92), (94, 102), (34, 102)], dk, col, 3),
              rline("ra-pole", 64, 92, 64, 52, col, 5),
              rpoly("ra-dish", [(26, 44), (64, 24), (102, 44), (64, 60)], dk2, col, 3.5),
              rline("ra-feed", 64, 30, 64, 50, hi, 2.5),
              rcirc("ra-tip", 64, 28, 4, SAND_HI, col, 1.5),
              rline("ra-wave1", 96, 24, 110, 16, col, 2.5),
              rline("ra-wave2", 102, 36, 118, 34, col, 2.5)]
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

    # ProxyForce desert-yellow spray-paint set (px_* keys)
    px_units = ["px_mcv", "px_gun", "px_rocket", "px_moto", "px_suicide", "px_fpv", "px_rpg", "px_sniper", "px_manpads", "px_tunnel", "px_scud"]
    px_blds = ["px_cave", "px_gen", "px_cache", "px_dshop", "px_garage", "px_snest", "px_ied", "px_manpad", "px_scan"]
    for key in px_units:
        icons.append((key, wrap_svg(spray_unit_body(key), SAND, "#1a1408", "#2e2410")))
    for key in px_blds:
        icons.append((key, wrap_svg(spray_bld_body(key), SAND, "#1a1408", "#2e2410")))

    em_p = (rpoly("em-p", [(64, 14), (104, 34), (100, 82), (64, 114), (28, 82), (24, 34)], "#3a2d14", SAND, 4, 2.4) +
            rline("em-p1", 38, 78, 92, 40, SAND_HI, 4) +
            rline("em-p2", 40, 44, 90, 82, SAND, 3.5) +
            rpoly("em-p-star", [(64, 42), (68, 56), (82, 56), (71, 65), (75, 80), (64, 71), (53, 80), (57, 65), (46, 56), (60, 56)], SAND, SAND_HI, 1.5))
    icons.append(("f_2", wrap_svg(em_p, SAND, "#1a1408", "#2e2410")))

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
