#!/usr/bin/env python3
"""
Original realistic military-equipment HUD icon generator.

Every icon is a hand-authored vector illustration (multi-tone shaded silhouette
in side / plan view) of the real-world equipment class it represents: tanks,
IFVs, SPGs, MLRS trucks, UAVs, technicals, infantry weapons and base
facilities. Rendered as 128x128 PNG via resvg_py so Bevy UI can load them.

No external artwork, photos or game assets are sampled or traced.
"""
from __future__ import annotations

import io
from pathlib import Path

import resvg_py
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SVG_DIR = ROOT / "assets" / "icons" / "svg"
PNG_DIR = ROOT / "assets" / "icons"
SVG_DIR.mkdir(parents=True, exist_ok=True)
PNG_DIR.mkdir(parents=True, exist_ok=True)

OUT = "#06090c"

PAL = {
    "ip": dict(main="#5d83ad", dark="#35526f", deeper="#21364a", light="#9dc4e8", hi="#dcefff",
               accent="#4fc3ff", metal="#3c464f", metal_d="#232a31", metal_l="#8593a0",
               bg1="#0a1118", bg2="#142230"),
    "as": dict(main="#d9882b", dark="#9a5a1b", deeper="#5f3610", light="#ffc27a", hi="#ffe7c7",
               accent="#ff9d3c", metal="#3d3a35", metal_d="#23211e", metal_l="#8f8779",
               bg1="#140d06", bg2="#2a1a0b"),
    "px": dict(main="#c7a04a", dark="#8a6c2f", deeper="#54401c", light="#ecd28a", hi="#fff2cc",
               accent="#e8c547", metal="#4a4335", metal_d="#2a251c", metal_l="#9a8f72",
               bg1="#141006", bg2="#2b220d"),
}

# ---------------------------------------------------------------------------
# SVG primitives
# ---------------------------------------------------------------------------
def poly(pts, fill, stroke=OUT, sw=1.4, op=1.0):
    s = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
    st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round"' if stroke else ""
    return f'<polygon points="{s}" fill="{fill}"{st} fill-opacity="{op}"/>'


def rect(x, y, w, h, fill, rx=1.4, stroke=OUT, sw=1.3, op=1.0):
    st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    return f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{rx}" fill="{fill}"{st} fill-opacity="{op}"/>'


def circ(cx, cy, r, fill, stroke=OUT, sw=1.2, op=1.0):
    st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    return f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r:.1f}" fill="{fill}"{st} fill-opacity="{op}"/>'


def ell(cx, cy, rx, ry, fill, stroke=OUT, sw=1.2, op=1.0):
    st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    return f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="{rx:.1f}" ry="{ry:.1f}" fill="{fill}"{st} fill-opacity="{op}"/>'


def line(x1, y1, x2, y2, stroke, sw=1.4, op=1.0, dash=None, cap="round"):
    da = f' stroke-dasharray="{dash}"' if dash else ""
    return (f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{stroke}" '
            f'stroke-width="{sw}" stroke-opacity="{op}" stroke-linecap="{cap}"{da}/>')


def path(d, fill="none", stroke=OUT, sw=1.4, op=1.0, dash=None):
    st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"' if stroke else ""
    if dash:
        st += f' stroke-dasharray="{dash}"'
    return f'<path d="{d}" fill="{fill}"{st} fill-opacity="{op}"/>'


def shadow(cx=64, cy=107, rx=46, ry=6, op=0.45):
    return ell(cx, cy, rx, ry, "#000000", None, 0, op)


def glow_dot(cx, cy, r, color):
    return (circ(cx, cy, r * 2.6, color, None, 0, 0.22) + circ(cx, cy, r * 1.5, color, None, 0, 0.45) +
            circ(cx, cy, r, "#ffffff", None, 0, 0.95))


# ---------------------------------------------------------------------------
# Shared vehicle / hardware builders
# ---------------------------------------------------------------------------
def tank_track(P, x0, x1, y_top=74, y_bot=99, wheels=7, r=7.4, skirt_h=15):
    s = []
    w = x1 - x0
    h = y_bot - y_top
    s.append(rect(x0, y_top, w, h, "#15181c", rx=h / 2, stroke=OUT, sw=2.0))
    s.append(rect(x0 + 4.5, y_top + 5.5, w - 9, h - 11, "#0b0d10", rx=(h - 11) / 2, stroke=None, sw=0))
    cy = y_bot - r - 1.8
    step = (w - 2 * r - 8) / max(1, wheels - 1)
    for i in range(wheels):
        cx = x0 + r + 4 + step * i
        s.append(circ(cx, cy, r, "#242a30", OUT, 1.2))
        s.append(circ(cx, cy, r * 0.56, P["metal_l"], OUT, 0.9))
        s.append(circ(cx, cy, r * 0.22, P["metal_d"], OUT, 0.7))
    s.append(circ(x0 + 7.5, y_top + 8, 6.4, "#242a30", OUT, 1.2))
    s.append(circ(x0 + 7.5, y_top + 8, 2.8, P["metal_l"], OUT, 0.8))
    s.append(circ(x1 - 7.5, y_top + 8, 6.4, "#242a30", OUT, 1.2))
    s.append(circ(x1 - 7.5, y_top + 8, 2.8, P["metal_l"], OUT, 0.8))
    n = int(w / 5)
    for i in range(1, n):
        x = x0 + i * (w / n)
        s.append(line(x, y_bot - 2.6, x, y_bot, "#3a4048", 0.9))
    if skirt_h > 0:
        s.append(poly([(x0 + 2, y_top - skirt_h + 1), (x1 - 2, y_top - skirt_h + 1), (x1 - 1, y_top + 6), (x0 + 1, y_top + 6)], "url(#body)", OUT, 1.5))
        s.append(poly([(x0 + 3, y_top - 2), (x1 - 3, y_top - 2), (x1 - 2, y_top + 5), (x0 + 2, y_top + 5)], P["deeper"], None, 0, 0.45))
        for i in range(1, 5):
            x = x0 + i * (w / 5)
            s.append(line(x, y_top - skirt_h + 3, x, y_top + 4, P["deeper"], 0.9, 0.8))
        s.append(line(x0 + 4, y_top - skirt_h + 3.5, x1 - 4, y_top - skirt_h + 3.5, P["light"], 0.9, 0.65))
    return "".join(s)


def truck_wheels(P, axles, cy=94, r=9.0):
    s = []
    for x in axles:
        s.append(circ(x, cy, r, "#15181c", OUT, 1.6))
        s.append(circ(x, cy, r * 0.58, P["metal"], OUT, 1.0))
        s.append(circ(x, cy, r * 0.26, P["metal_l"], OUT, 0.8))
        s.append(circ(x, cy, r * 0.10, P["metal_d"], OUT, 0.6))
    return "".join(s)


def truck_chassis(P, x0=14, x1=112, y=84, h=7):
    return (rect(x0, y, x1 - x0, h, P["metal_d"], 1.2, OUT, 1.3) +
            rect(x0 + 2, y + 1, x1 - x0 - 4, 1.8, P["metal"], 0.6, None, 0))


def truck_cab(P, x=80, y=52, w=30, h=30, win=True):
    """Cab-over or conventional cab drawn facing right."""
    s = []
    s.append(poly([(x, y + 6), (x + 6, y), (x + w - 6, y), (x + w, y + 8), (x + w, y + h), (x, y + h)], "url(#body)", OUT, 1.6))
    s.append(poly([(x + 2, y + 7), (x + 7, y + 2), (x + w - 7, y + 2), (x + w - 2, y + 8)], P["light"], None, 0, 0.55))
    if win:
        s.append(poly([(x + w - 14, y + 7), (x + w - 5, y + 7), (x + w - 1, y + 13), (x + w - 14, y + 13)], "#9fd8f2", OUT, 1.0, 0.95))
        s.append(line(x + w - 12, y + 9, x + w - 8, y + 11, "#ffffff", 1.0, 0.7))
    # grille + bumper + headlight
    s.append(rect(x + w - 5, y + 16, 4, 9, P["metal_d"], 0.8, OUT, 0.9))
    s.append(rect(x + w - 3, y + h - 5, 4, 5, P["metal_d"], 1.0, OUT, 1.0))
    s.append(rect(x + w - 6, y + 14, 3, 2.6, "#ffd36b", 0.8, OUT, 0.7))
    # door line + handle
    s.append(line(x + 8, y + 6, x + 8, y + h - 2, P["deeper"], 1.0, 0.8))
    s.append(rect(x + 11, y + 14, 4, 1.6, P["metal_d"], 0.5, None, 0))
    return "".join(s)


def box_launcher(P, x, y, w, h, tubes=(3, 2), tilt=None):
    """Rocket / missile launcher pod with visible tube mouths on the right face."""
    inner = [rect(x, y, w, h, "url(#body)", 2.2, OUT, 1.6)]
    inner.append(rect(x + 2, y + 2, w - 4, 2.2, P["light"], 1, None, 0, 0.55))
    inner.append(rect(x + 2, y + h - 4, w - 4, 2.2, P["deeper"], 1, None, 0, 0.5))
    _cols, rows = tubes
    # tube mouths stacked on the right (front) face
    rad = min(3.2, (h - 8) / rows * 0.36)
    for r in range(rows):
        cy = y + 4 + (r + 0.5) * ((h - 8) / rows)
        inner.append(circ(x + w - 2.4, cy, rad, "#0a0c0f", OUT, 0.9))
        inner.append(circ(x + w - 3.2, cy - 0.5, rad * 0.42, P["accent"], None, 0, 0.85))
    if tilt is not None:
        return f'<g transform="rotate({tilt} {x} {y + h})">{"".join(inner)}</g>'
    return "".join(inner)


def soldier(P, x, y, facing=1, pose="stand", scale=1.0):
    """Detailed infantry silhouette: helmet, torso, plate carrier, arms, legs."""
    c_main, c_dark, c_light = P["main"], P["dark"], P["light"]
    g = []
    # legs (trousers dark)
    if pose == "kneel":
        g.append(poly([(x - 5, y + 14), (x + 2, y + 14), (x + 3, y + 24), (x - 3, y + 24)], c_dark, OUT, 1.2))
        g.append(poly([(x + 2, y + 18), (x + 12, y + 20), (x + 12, y + 25), (x + 1, y + 24)], c_dark, OUT, 1.2))
        g.append(rect(x + 9, y + 23, 8, 3, "#15181c", 1, OUT, 1.0))
        g.append(rect(x - 5, y + 23, 7, 3, "#15181c", 1, OUT, 1.0))
    else:
        g.append(poly([(x - 4, y + 13), (x + 1, y + 13), (x + 1, y + 25), (x - 5, y + 25)], c_dark, OUT, 1.2))
        g.append(poly([(x + 1, y + 13), (x + 6, y + 13), (x + 6, y + 25), (x + 1, y + 25)], c_main, OUT, 1.2))
        g.append(rect(x - 6, y + 24, 7, 3.2, "#15181c", 1, OUT, 1.0))
        g.append(rect(x + 1, y + 24, 7, 3.2, "#15181c", 1, OUT, 1.0))
    # torso with plate carrier
    g.append(poly([(x - 6, y + 1), (x + 6, y + 1), (x + 7, y + 14), (x - 6, y + 14)], c_main, OUT, 1.4))
    g.append(rect(x - 4, y + 3, 8, 8, P["deeper"], 1.2, OUT, 0.9))
    g.append(line(x - 3, y + 6, x + 3, y + 6, c_light, 0.9, 0.7))
    g.append(rect(x - 5, y + 11, 4, 3, c_dark, 0.8, OUT, 0.8))
    # head + helmet
    g.append(circ(x + 0.5, y - 3.5, 4.2, "#c9a37a", OUT, 1.1))
    g.append(path(f"M {x-4.4} {y-4.5} A 5 5 0 0 1 {x+5.4} {y-4.5} L {x+5.4} {y-3} L {x-4.4} {y-3} Z", c_dark, OUT, 1.0))
    g.append(rect(x - 4.6, y - 5.5, 9.4, 1.6, c_light, 0.6, None, 0, 0.5))
    out = "".join(g)
    if scale != 1.0:
        return f'<g transform="translate({x} {y}) scale({facing*scale} {scale}) translate({-x} {-y})">{out}</g>'
    if facing == -1:
        return f'<g transform="translate({2*x} 0) scale(-1 1)">{out}</g>'
    return out


def quadcopter(P, cx, cy, arm=26, rotor=11, accent_glow=True):
    s = []
    # frame arms X
    for dx, dy in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        x2, y2 = cx + dx * arm * 0.72, cy + dy * arm * 0.55
        s.append(line(cx, cy, x2, y2, P["metal_d"], 3.4))
        s.append(line(cx, cy, x2, y2, P["metal_l"], 1.2, 0.55))
    for dx, dy in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        x2, y2 = cx + dx * arm * 0.72, cy + dy * arm * 0.55
        # motor
        s.append(circ(x2, y2, 4.2, P["metal_d"], OUT, 1.2))
        s.append(circ(x2, y2, 2.0, P["metal_l"], OUT, 0.7))
        # propeller disc + blades
        s.append(ell(x2, y2, rotor, rotor * 0.42, P["accent"], None, 0, 0.16))
        s.append(ell(x2, y2, rotor, rotor * 0.42, "none", P["accent"], 1.0, 0.55))
        s.append(line(x2 - rotor * 0.85, y2 - 1.4, x2 + rotor * 0.85, y2 + 1.4, P["metal_l"], 1.8, 0.9))
        s.append(line(x2 - rotor * 0.7, y2 + 2.6, x2 + rotor * 0.7, y2 - 2.6, P["metal"], 1.2, 0.7))
    # center body
    s.append(poly([(cx - 9, cy - 5), (cx + 9, cy - 5), (cx + 11, cy + 4), (cx + 5, cy + 9), (cx - 5, cy + 9), (cx - 11, cy + 4)], "url(#body)", OUT, 1.5))
    s.append(rect(cx - 6, cy - 3, 12, 3, P["light"], 0.8, None, 0, 0.55))
    # camera gimbal
    s.append(circ(cx, cy + 7, 4.2, "#111417", OUT, 1.1))
    s.append(circ(cx, cy + 7, 2.1, "#7fe3ff" if accent_glow else P["metal_l"], OUT, 0.8))
    s.append(circ(cx - 0.6, cy + 6.4, 0.7, "#ffffff", None, 0, 0.9))
    # battery / warhead underneath
    s.append(rect(cx - 5, cy + 11, 10, 5, P["deeper"], 1.2, OUT, 1.0))
    return "".join(s)


def fixed_wing_uav(P, cx=64, cy=66, span=48, length=42, missiles=False, prop=True, tail="v"):
    """Top-down MALE strike/recon UAV planform."""
    s = []
    wing_y = cy - 4
    # wings with taper and sweep
    s.append(poly([(cx - span, wing_y + 4), (cx - span * 0.82, wing_y - 2), (cx - 6, wing_y - 6), (cx + 6, wing_y - 6), (cx + span * 0.82, wing_y - 2), (cx + span, wing_y + 4), (cx + span * 0.78, wing_y + 8), (cx + 6, wing_y + 4), (cx - 6, wing_y + 4), (cx - span * 0.78, wing_y + 8)], "url(#body)", OUT, 1.6))
    s.append(poly([(cx - span * 0.9, wing_y + 2.5), (cx - 8, wing_y - 3.5), (cx + 8, wing_y - 3.5), (cx + span * 0.9, wing_y + 2.5)], P["light"], None, 0, 0.4))
    # wing panel lines
    for dx in (-span * 0.65, -span * 0.38, span * 0.38, span * 0.65):
        s.append(line(cx + dx, wing_y - 2, cx + dx, wing_y + 5, P["deeper"], 0.9, 0.7))
    # fuselage
    s.append(path(f"M {cx} {cy - length * 0.62} C {cx + 7} {cy - length * 0.45} {cx + 7} {cy + length * 0.30} {cx + 5} {cy + length * 0.48} L {cx - 5} {cy + length * 0.48} C {cx - 7} {cy + length * 0.30} {cx - 7} {cy - length * 0.45} {cx} {cy - length * 0.62} Z", "url(#body)", OUT, 1.6))
    s.append(path(f"M {cx - 1.6} {cy - length * 0.50} L {cx + 1.6} {cy - length * 0.50} L {cx + 2.4} {cy + length * 0.20} L {cx - 2.4} {cy + length * 0.20} Z", P["light"], None, 0, 0.45))
    # cockpit / sensor nose
    s.append(ell(cx, cy - length * 0.34, 3.4, 5.0, "#14222e", OUT, 1.0))
    s.append(ell(cx, cy - length * 0.34, 1.8, 3.0, "#7fe3ff", None, 0, 0.8))
    # satcom bulge
    s.append(ell(cx, cy + 2, 4.6, 8.0, P["dark"], OUT, 1.0))
    s.append(line(cx, cy - 4, cx, cy + 9, P["deeper"], 0.9, 0.6))
    # tail
    if tail == "v":
        s.append(poly([(cx, cy + length * 0.40), (cx - 17, cy + length * 0.58), (cx - 15, cy + length * 0.64), (cx, cy + length * 0.52), (cx + 15, cy + length * 0.64), (cx + 17, cy + length * 0.58)], "url(#body)", OUT, 1.5))
    else:
        s.append(poly([(cx - 20, cy + length * 0.50), (cx + 20, cy + length * 0.50), (cx + 18, cy + length * 0.58), (cx - 18, cy + length * 0.58)], "url(#body)", OUT, 1.5))
    if prop:
        s.append(circ(cx, cy + length * 0.56, 2.6, P["metal_d"], OUT, 1.0))
        s.append(ell(cx, cy + length * 0.56, 11, 2.2, P["accent"], None, 0, 0.25))
    if missiles:
        for dx in (-span * 0.42, -span * 0.26, span * 0.26, span * 0.42):
            s.append(rect(cx + dx - 1.6, wing_y + 4, 3.2, 15, P["metal_l"], 1.4, OUT, 0.9))
            s.append(poly([(cx + dx - 1.6, wing_y + 19), (cx + dx + 1.6, wing_y + 19), (cx + dx, wing_y + 23)], "#d6dde3", OUT, 0.8))
            s.append(poly([(cx + dx - 2.4, wing_y + 6), (cx + dx - 1.6, wing_y + 6), (cx + dx - 1.6, wing_y + 10)], P["metal_d"], OUT, 0.6))
    # lights
    s.append(glow_dot(cx - span * 0.93, wing_y + 5, 1.4, "#ff5d4d"))
    s.append(glow_dot(cx + span * 0.93, wing_y + 5, 1.4, "#4dff8a"))
    return "".join(s)


def tracked_apc(P, x0=14, x1=110, wheels=6, r=8.0, hull_top=58, hull_bot=76):
    s = [shadow(64, 106, 46, 6)]
    s.append(tank_track(P, x0, x1, y_top=74, y_bot=99, wheels=wheels, r=r, skirt_h=13))
    s.append(poly([(x0 - 3, hull_top), (x1 - 26, hull_top), (x1 + 8, hull_top + 12), (x1 + 2, hull_bot + 2), (x0 - 3, hull_bot + 2)], "url(#body)", OUT, 1.6))
    s.append(poly([(x1 - 28, hull_top + 1), (x1 + 7, hull_top + 12), (x1 + 3, hull_top + 17), (x1 - 30, hull_top + 7)], P["light"], None, 0, 0.5))
    s.append(poly([(x0 - 1, hull_bot - 6), (x1 + 1, hull_bot - 6), (x1, hull_bot + 2), (x0 - 1, hull_bot + 2)], P["deeper"], None, 0, 0.5))
    return "".join(s)


# ---------------------------------------------------------------------------
# Icon registry
# ---------------------------------------------------------------------------
ICONS: dict[str, tuple[str, callable]] = {}


def icon(key: str, style: str):
    def deco(fn):
        ICONS[key] = (style, fn)
        return fn
    return deco


def wrap_svg(inner: str, P: dict, style: str) -> str:
    acc = P["accent"]
    grid = []
    for p in (32, 64, 96):
        grid.append(f'<line x1="{p}" y1="8" x2="{p}" y2="120" stroke="#ffffff" stroke-opacity="0.045" stroke-width="1"/>')
        grid.append(f'<line x1="8" y1="{p}" x2="120" y2="{p}" stroke="#ffffff" stroke-opacity="0.045" stroke-width="1"/>')
    brackets = f"""
    <path d="M5 22 L5 5 L22 5" fill="none" stroke="{acc}" stroke-width="2.6" stroke-linecap="square"/>
    <path d="M106 5 L123 5 L123 22" fill="none" stroke="{acc}" stroke-width="2.6" stroke-linecap="square"/>
    <path d="M5 106 L5 123 L22 123" fill="none" stroke="{acc}" stroke-width="2.6" stroke-linecap="square"/>
    <path d="M106 123 L123 123 L123 106" fill="none" stroke="{acc}" stroke-width="2.6" stroke-linecap="square"/>
    """
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{P['bg2']}"/>
      <stop offset="100%" stop-color="{P['bg1']}"/>
    </linearGradient>
    <linearGradient id="body" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{P['light']}"/>
      <stop offset="38%" stop-color="{P['main']}"/>
      <stop offset="100%" stop-color="{P['dark']}"/>
    </linearGradient>
    <linearGradient id="metal" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{P['metal_l']}"/>
      <stop offset="50%" stop-color="{P['metal']}"/>
      <stop offset="100%" stop-color="{P['metal_d']}"/>
    </linearGradient>
    <radialGradient id="glow" cx="50%" cy="46%" r="55%">
      <stop offset="0%" stop-color="{acc}" stop-opacity="0.20"/>
      <stop offset="100%" stop-color="{acc}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect x="2" y="2" width="124" height="124" rx="13" fill="url(#bg)" stroke="{acc}" stroke-opacity="0.55" stroke-width="2"/>
  {''.join(grid)}
  <circle cx="64" cy="60" r="56" fill="url(#glow)"/>
  <g stroke-linejoin="round" stroke-linecap="round">{inner}</g>
  {brackets}
  <rect x="40" y="118" width="48" height="3" rx="1.5" fill="{acc}" fill-opacity="0.85"/>
</svg>'''


# ---------------------------------------------------------------------------
# IronPact units (steel blue)
# ---------------------------------------------------------------------------
@icon("u_mbt_b", "ip")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(tank_track(P, 14, 110, y_top=74, y_bot=100, wheels=7, r=7.6, skirt_h=16))
    # hull with sloped glacis
    s.append(poly([(10, 62), (58, 58), (96, 58), (116, 67), (110, 78), (10, 78)], "url(#body)", OUT, 1.7))
    s.append(poly([(86, 58), (116, 67), (112, 72), (84, 64)], P["light"], OUT, 0, 0.55))
    s.append(poly([(10, 70), (116, 70), (114, 78), (10, 78)], P["deeper"], None, 0, 0.5))
    # engine deck grilles
    s.append(poly([(10, 62), (32, 60), (32, 70), (10, 74)], P["dark"], OUT, 1.2))
    for i in range(3):
        s.append(line(14, 64 + i * 3, 29, 63 + i * 3, P["deeper"], 1.0))
    # turret
    s.append(poly([(30, 46), (54, 32), (86, 32), (103, 44), (99, 58), (32, 58)], "url(#body)", OUT, 1.7))
    s.append(poly([(54, 33), (85, 33), (99, 43), (88, 44), (54, 39)], P["light"], None, 0, 0.6))
    s.append(poly([(32, 51), (99, 51), (97, 58), (32, 58)], P["deeper"], None, 0, 0.45))
    # turret front wedge armor
    s.append(poly([(86, 36), (104, 44), (100, 58), (86, 56)], P["main"], OUT, 1.2))
    s.append(line(90, 41, 99, 47, P["light"], 1.0, 0.8))
    # ERA blocks along turret side
    for i in range(4):
        s.append(rect(40 + i * 9, 47, 7, 6, P["dark"], 1, OUT, 0.9))
        s.append(line(41 + i * 9, 48.5, 46 + i * 9, 48.5, P["light"], 0.8, 0.5))
    # mantlet and 120mm gun
    s.append(rect(96, 41, 11, 13, P["dark"], 1.6, OUT, 1.2))
    s.append(rect(104, 44.5, 10, 5.5, "url(#metal)", 1, OUT, 1.2))
    s.append(rect(111, 43.2, 7, 8, P["metal_d"], 1.4, OUT, 1.0))
    s.append(rect(117, 42.8, 4.5, 9, P["metal_d"], 1, OUT, 1.0))
    s.append(line(105, 45.6, 111, 45.6, P["metal_l"], 0.9, 0.8))
    # commander cupola + roof MG
    s.append(circ(57, 29, 6, "url(#body)", OUT, 1.3))
    s.append(circ(57, 29, 2.6, P["light"], OUT, 0.8))
    s.append(line(63, 28, 80, 19, P["metal_d"], 2.2))
    s.append(line(80, 19, 86, 16.5, P["metal_l"], 1.4))
    s.append(rect(59, 22, 6, 3, P["metal_d"], 0.8, OUT, 0.8))
    # APS radar + smoke launchers
    s.append(rect(80, 34, 9, 4.2, P["accent"], 0.8, OUT, 0.8, 0.9))
    for i in range(3):
        s.append(poly([(88 + i * 4, 55), (91 + i * 4, 55), (93 + i * 4, 62), (90 + i * 4, 62)], P["metal_d"], OUT, 0.8))
    # antennas, headlight, stowage
    s.append(line(36, 45, 29, 20, P["metal_d"], 1.4))
    s.append(circ(29, 20, 1.6, P["accent"], None, 0, 0.9))
    s.append(rect(108, 68, 4.5, 3.2, "#ffd36b", 0.8, OUT, 0.8))
    s.append(rect(44, 59, 12, 5.5, P["dark"], 0.8, OUT, 0.9))
    s.append(line(46, 61.5, 54, 61.5, P["hi"], 1.2))
    return "".join(s)


@icon("u_ifv_b", "ip")
def _(P):
    s = [shadow(64, 107, 46, 6)]
    s.append(tank_track(P, 16, 108, y_top=76, y_bot=100, wheels=6, r=8.0, skirt_h=12))
    # hull
    s.append(poly([(12, 60), (48, 58), (96, 58), (118, 66), (112, 78), (12, 78)], "url(#body)", OUT, 1.7))
    s.append(poly([(88, 58), (118, 66), (114, 71), (86, 63)], P["light"], None, 0, 0.5))
    s.append(poly([(12, 71), (114, 71), (112, 78), (12, 78)], P["deeper"], None, 0, 0.5))
    # rear ramp outline
    s.append(rect(13, 62, 12, 12, P["dark"], 1, OUT, 1.0))
    s.append(line(15, 68, 23, 68, P["deeper"], 1.0))
    # driver hatch / vision blocks
    s.append(rect(80, 60, 12, 4, P["dark"], 1, OUT, 0.9))
    s.append(rect(82, 61, 3, 2, "#7fe3ff", 0.5, None, 0, 0.85))
    s.append(rect(87, 61, 3, 2, "#7fe3ff", 0.5, None, 0, 0.85))
    # small turret
    s.append(poly([(50, 44), (62, 37), (82, 37), (92, 44), (88, 56), (50, 56)], "url(#body)", OUT, 1.5))
    s.append(poly([(62, 38), (81, 38), (90, 43), (62, 43)], P["light"], None, 0, 0.55))
    # 25mm autocannon barrel
    s.append(rect(88, 45, 10, 6, P["dark"], 1.2, OUT, 1.1))
    s.append(rect(97, 46.5, 26, 3.2, "url(#metal)", 0.9, OUT, 1.1))
    s.append(rect(120, 45.8, 4, 4.6, P["metal_d"], 0.8, OUT, 0.9))
    # ATGM twin launcher on turret side
    s.append(poly([(68, 34), (88, 32), (90, 38), (70, 40)], P["dark"], OUT, 1.1))
    s.append(circ(89.5, 35, 2.2, P["metal_d"], OUT, 0.8))
    s.append(circ(70.5, 39, 1.6, P["metal_d"], OUT, 0.7))
    # optics box + smoke launchers + antenna
    s.append(rect(56, 40, 8, 5, "#14222e", 0.9, OUT, 0.9))
    s.append(circ(60, 42.5, 1.8, "#7fe3ff", None, 0, 0.9))
    for i in range(3):
        s.append(poly([(50 + i * 4, 52), (53 + i * 4, 52), (55 + i * 4, 58), (52 + i * 4, 58)], P["metal_d"], OUT, 0.8))
    s.append(line(64, 37, 58, 18, P["metal_d"], 1.3))
    s.append(rect(104, 68, 4, 3, "#ffd36b", 0.8, OUT, 0.8))
    return "".join(s)


@icon("u_how_b", "ip")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(tank_track(P, 12, 104, y_top=76, y_bot=100, wheels=6, r=7.6, skirt_h=12))
    # hull
    s.append(poly([(8, 60), (46, 57), (92, 57), (112, 64), (106, 78), (8, 78)], "url(#body)", OUT, 1.7))
    s.append(poly([(8, 71), (108, 71), (106, 78), (8, 78)], P["deeper"], None, 0, 0.5))
    # rear spade (recoil blade)
    s.append(poly([(4, 66), (12, 64), (14, 88), (6, 92)], P["metal_d"], OUT, 1.3))
    s.append(line(7, 68, 8, 88, P["metal_l"], 1.0, 0.6))
    # large turret at rear-mid
    s.append(poly([(26, 40), (40, 32), (74, 32), (86, 40), (86, 56), (28, 56)], "url(#body)", OUT, 1.7))
    s.append(poly([(40, 33), (73, 33), (83, 39), (40, 39)], P["light"], None, 0, 0.55))
    s.append(poly([(28, 49), (86, 49), (86, 56), (28, 56)], P["deeper"], None, 0, 0.45))
    # turret hatch + bustle rack
    s.append(rect(58, 27, 14, 6, P["dark"], 1.2, OUT, 1.0))
    s.append(line(60, 30, 70, 30, P["light"], 1.0, 0.6))
    for i in range(4):
        s.append(line(30 + i * 4, 40, 30 + i * 4, 54, P["deeper"], 0.9, 0.6))
    # 155mm long barrel angled up ~22deg with muzzle brake + recoil cylinders
    s.append(f'<g transform="rotate(-21 82 42)">'
             + rect(80, 38, 44, 6.5, "url(#metal)", 1.2, OUT, 1.3)
             + rect(98, 36.5, 12, 9.5, P["metal_d"], 1.6, OUT, 1.0)
             + rect(120, 36, 7, 10.5, P["metal_d"], 1.2, OUT, 1.0)
             + line(84, 40, 116, 40, P["metal_l"], 1.0, 0.8)
             + '</g>')
    s.append(poly([(74, 38), (86, 38), (86, 48), (74, 48)], P["dark"], OUT, 1.2))
    # recoil cylinders above barrel
    s.append(f'<g transform="rotate(-21 82 42)">' + rect(86, 31, 20, 3.4, P["metal_l"], 1.2, OUT, 0.9) + rect(88, 28.5, 16, 2.6, P["metal_d"], 1.0, OUT, 0.8) + '</g>')
    # roof MG + antenna + headlight
    s.append(line(46, 32, 40, 20, P["metal_d"], 2.0))
    s.append(line(40, 20, 34, 17, P["metal_l"], 1.2))
    s.append(line(36, 40, 30, 18, P["metal_d"], 1.3))
    s.append(circ(30, 18, 1.5, P["accent"], None, 0, 0.9))
    s.append(rect(100, 66, 4, 3, "#ffd36b", 0.8, OUT, 0.8))
    return "".join(s)


@icon("u_mlrs_b", "ip")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(truck_chassis(P, 12, 114, 84, 7))
    s.append(truck_wheels(P, [28, 48, 88, 106], cy=94, r=9.0))
    # rear stabilizer jack
    s.append(rect(14, 78, 5, 20, P["metal_d"], 1.2, OUT, 1.1))
    s.append(rect(10, 96, 13, 4, P["metal_d"], 1.2, OUT, 1.0))
    # cab (armored HIMARS style)
    s.append(truck_cab(P, 78, 50, 34, 34, win=True))
    s.append(poly([(82, 52), (92, 52), (92, 78), (82, 78)], P["dark"], None, 0, 0.35))
    # rear launcher bed
    s.append(rect(14, 72, 62, 12, "url(#body)", 1.8, OUT, 1.5))
    s.append(rect(16, 74, 58, 2.2, P["light"], 0.8, None, 0, 0.5))
    # launch pod resting on cradle, tilted up
    pod = (rect(14, 42, 58, 30, "url(#body)", 2.6, OUT, 1.7)
           + rect(16, 44, 54, 2.6, P["light"], 0.8, None, 0, 0.55)
           + rect(16, 67, 54, 2.4, P["deeper"], 0.8, None, 0, 0.5)
           + line(14, 57, 72, 57, P["deeper"], 1.0, 0.7))
    for r in range(3):
        cy = 48 + r * 8
        pod += circ(69.5, cy, 3.0, "#0a0c0f", OUT, 0.9)
        pod += circ(68.7, cy - 0.5, 1.2, P["accent"], None, 0, 0.85)
    s.append(f'<g transform="rotate(-14 20 72)">{pod}</g>')
    # cradle arm + hydraulic ram
    s.append(poly([(16, 70), (62, 56), (68, 66), (20, 78)], P["metal_d"], OUT, 1.3))
    s.append(line(32, 76, 46, 58, P["metal_l"], 2.6))
    s.append(line(32, 76, 46, 58, P["metal"], 1.2))
    # antenna + beacon
    s.append(line(104, 50, 108, 28, P["metal_d"], 1.4))
    s.append(glow_dot(108, 27, 1.5, P["accent"]))
    return "".join(s)


@icon("u_laser_b", "ip")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(truck_chassis(P, 10, 116, 84, 7))
    s.append(truck_wheels(P, [26, 46, 84, 104], cy=94, r=9.0))
    s.append(truck_cab(P, 82, 50, 32, 34, win=True))
    # generator/power module behind cab
    s.append(rect(62, 58, 20, 26, "url(#body)", 2, OUT, 1.5))
    s.append(rect(65, 62, 14, 4, P["dark"], 0.8, OUT, 0.8))
    for i in range(3):
        s.append(line(65, 70 + i * 4, 79, 70 + i * 4, P["deeper"], 1.0, 0.8))
    # turret base
    s.append(poly([(14, 58), (58, 54), (64, 62), (60, 76), (14, 76)], "url(#body)", OUT, 1.6))
    s.append(poly([(14, 69), (60, 69), (60, 76), (14, 76)], P["deeper"], None, 0, 0.5))
    # emitter housing angled up-right
    s.append(poly([(20, 44), (50, 30), (62, 38), (56, 54), (22, 58)], "url(#body)", OUT, 1.6))
    s.append(poly([(24, 43), (49, 32), (57, 37), (24, 49)], P["light"], None, 0, 0.5))
    # lens aperture
    s.append(circ(52, 40, 10, "#0b1620", OUT, 1.6))
    s.append(circ(52, 40, 7.2, P["accent"], OUT, 1.0, 0.55))
    s.append(circ(52, 40, 4.2, "#d9f7ff", OUT, 0.9, 0.95))
    s.append(circ(50.6, 38.4, 1.4, "#ffffff", None, 0, 1.0))
    # beam lines
    s.append(line(62, 37, 120, 16, P["accent"], 2.4, 0.75))
    s.append(line(62, 40, 122, 24, P["accent"], 1.4, 0.45))
    s.append(line(62, 43, 120, 32, P["accent"], 1.0, 0.28))
    # radar dome + cooling fins + antenna
    s.append(path("M 28 30 A 10 10 0 0 1 48 30 Z", P["dark"], OUT, 1.3))
    s.append(line(38, 20, 38, 14, P["metal_d"], 1.4))
    s.append(glow_dot(38, 13, 1.5, P["accent"]))
    for i in range(3):
        s.append(rect(28 + i * 8, 60, 5, 10, P["dark"], 1, OUT, 0.8))
    return "".join(s)


@icon("u_ciws_b", "ip")
def _(P):
    s = [shadow(64, 107, 46, 6)]
    s.append(truck_chassis(P, 14, 114, 84, 7))
    s.append(truck_wheels(P, [30, 52, 90, 106], cy=94, r=9.0))
    s.append(truck_cab(P, 82, 52, 32, 32, win=True))
    # flatbed with ammo locker
    s.append(rect(16, 66, 58, 18, "url(#body)", 2, OUT, 1.5))
    s.append(rect(18, 70, 20, 10, P["dark"], 1, OUT, 0.9))
    s.append(line(20, 74, 34, 74, P["deeper"], 1.0))
    # turret pedestal
    s.append(rect(34, 54, 30, 14, "url(#body)", 2, OUT, 1.5))
    s.append(rect(37, 56, 24, 3, P["light"], 0.8, None, 0, 0.5))
    # radar dome on top
    s.append(path("M 40 54 A 12 11 0 0 1 64 54 Z", P["dark"], OUT, 1.4))
    s.append(path("M 44 51 A 8 7 0 0 1 60 51", None, P["light"], 1.1, 0.55))
    s.append(line(52, 43, 52, 38, P["metal_d"], 1.4))
    # gatling gun mount angled up
    s.append(f'<g transform="rotate(-18 62 56)">'
             + rect(58, 50, 14, 12, P["dark"], 1.5, OUT, 1.2)
             + rect(70, 52, 22, 2.4, P["metal_l"], 0.8, OUT, 0.9)
             + rect(70, 55, 22, 2.4, P["metal"], 0.8, OUT, 0.9)
             + rect(70, 58, 22, 2.4, P["metal_d"], 0.8, OUT, 0.9)
             + rect(90, 50.5, 5, 11, P["metal_d"], 1, OUT, 1.0)
             + '</g>')
    # ammo drum + sensor
    s.append(circ(50, 50, 6, P["metal_d"], OUT, 1.2))
    s.append(circ(50, 50, 2.4, P["metal_l"], OUT, 0.8))
    s.append(rect(64, 40, 5, 5, "#14222e", 0.9, OUT, 0.9))
    s.append(circ(66.5, 42.5, 1.4, "#7fe3ff", None, 0, 0.9))
    s.append(line(36, 54, 30, 34, P["metal_d"], 1.3))
    s.append(glow_dot(30, 33, 1.4, P["accent"]))
    return "".join(s)


@icon("u_lmr_b", "ip")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(truck_chassis(P, 12, 112, 84, 7))
    s.append(truck_wheels(P, [28, 50, 88, 104], cy=94, r=9.0))
    s.append(truck_cab(P, 78, 52, 32, 32, win=True))
    # launcher rails tilted ~35 deg with 3 loitering munitions
    s.append(poly([(22, 66), (66, 48), (70, 58), (26, 78)], P["metal_d"], OUT, 1.3))
    s.append(f'<g transform="rotate(-32 44 58)">'
             + rect(14, 40, 52, 10, "url(#body)", 2, OUT, 1.5)
             + rect(16, 42, 48, 2.2, P["light"], 0.8, None, 0, 0.55)
             + rect(14, 52, 52, 9, "url(#body)", 2, OUT, 1.5)
             + rect(16, 54, 48, 2.0, P["light"], 0.8, None, 0, 0.55)
             + '</g>')
    # launched munition flying away
    s.append(f'<g transform="rotate(-38 92 34)">'
             + poly([(76, 32), (92, 28), (92, 40)], P["light"], OUT, 1.0)
             + poly([(92, 28), (102, 34), (92, 40)], P["main"], OUT, 1.0)
             + line(100, 34, 108, 34, P["metal_d"], 1.4)
             + '</g>')
    s.append(path("M 80 46 Q 90 44 98 40", None, P["accent"], 1.2, 0.55))
    s.append(path("M 76 52 Q 90 50 100 46", None, P["accent"], 1.0, 0.35))
    # hydraulic + antenna
    s.append(line(34, 74, 46, 58, P["metal_l"], 2.4))
    s.append(line(104, 52, 107, 30, P["metal_d"], 1.3))
    s.append(glow_dot(107, 29, 1.4, P["accent"]))
    return "".join(s)


@icon("u_ew_b", "ip")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(truck_chassis(P, 12, 112, 84, 7))
    s.append(truck_wheels(P, [28, 48, 86, 104], cy=94, r=9.0))
    s.append(truck_cab(P, 80, 52, 32, 32, win=True))
    # shelter box body with electronic panels
    s.append(rect(14, 46, 66, 38, "url(#body)", 2.5, OUT, 1.6))
    s.append(rect(16, 48, 62, 3, P["light"], 0.8, None, 0, 0.5))
    s.append(rect(18, 56, 58, 24, P["deeper"], 1.5, OUT, 1.0, 0.6))
    # rack units with LEDs
    for i in range(3):
        s.append(rect(21, 59 + i * 7, 24, 5, P["dark"], 0.8, OUT, 0.8))
        s.append(circ(23.5, 61.5 + i * 7, 1.1, P["accent"], None, 0, 0.9))
        s.append(circ(27, 61.5 + i * 7, 1.1, "#ff8f4d", None, 0, 0.9))
        s.append(line(31, 61.5 + i * 7, 42, 61.5 + i * 7, P["metal_l"], 0.8, 0.7))
    # directional jammer antenna panel on roof (tilted)
    s.append(rect(48, 38, 26, 12, P["main"], 1.5, OUT, 1.3))
    s.append(rect(50, 40, 22, 8, P["dark"], 1, OUT, 0.8))
    for i in range(3):
        s.append(line(52 + i * 6, 40.5, 52 + i * 6, 47.5, P["accent"], 1.2, 0.85))
    # dish antenna + whip antennas
    s.append(path("M 24 42 A 8 8 0 0 1 40 42 L 36 42 A 4 4 0 0 0 28 42 Z", P["metal_l"], OUT, 1.1))
    s.append(line(32, 42, 32, 34, P["metal_d"], 1.4))
    s.append(line(24, 46, 20, 26, P["metal_d"], 1.2))
    s.append(line(66, 46, 70, 26, P["metal_d"], 1.2))
    # jamming wave arcs from panel
    for r in (8, 14):
        s.append(path(f"M {80 + r} {36 - r * 0.6} A {r} {r} 0 0 1 {80 + r * 0.7:.1f} {36 + r * 0.7:.1f}", None, P["accent"], 1.3, 0.7))
    return "".join(s)


@icon("u_recon_b", "ip")
def _(P):
    s = [shadow(64, 104, 38, 5, 0.35)]
    s.append(fixed_wing_uav(P, cx=64, cy=66, span=46, length=40, missiles=False, prop=True, tail="v"))
    return "".join(s)


@icon("u_mcv_b", "ip")
def _(P):
    s = [shadow(64, 107, 50, 6)]
    s.append(truck_chassis(P, 10, 116, 84, 7))
    s.append(truck_wheels(P, [26, 46, 82, 102], cy=94, r=9.0))
    s.append(truck_cab(P, 84, 52, 30, 32, win=True))
    # big command shelter with crane and dishes
    s.append(rect(12, 42, 70, 42, "url(#body)", 2.5, OUT, 1.7))
    s.append(rect(14, 44, 66, 3, P["light"], 0.8, None, 0, 0.55))
    s.append(poly([(12, 70), (82, 70), (82, 84), (12, 84)], P["deeper"], None, 0, 0.45))
    # shelter windows / vents / hatch
    s.append(rect(20, 54, 16, 10, "#14222e", 1.2, OUT, 1.0))
    s.append(rect(22, 56, 5, 6, "#7fe3ff", 0.6, None, 0, 0.75))
    s.append(rect(29, 56, 5, 6, "#7fe3ff", 0.6, None, 0, 0.55))
    s.append(rect(44, 54, 30, 10, P["dark"], 1.2, OUT, 1.0))
    for i in range(3):
        s.append(line(47, 57 + i * 3, 71, 57 + i * 3, P["deeper"], 1.0, 0.8))
    s.append(rect(22, 70, 14, 10, P["dark"], 1, OUT, 0.9))
    s.append(line(24, 75, 34, 75, P["metal_l"], 0.9, 0.6))
    # satellite dish on shelter roof
    s.append(f'<g transform="rotate(-24 40 36)">'
             + path("M 30 30 Q 40 42 50 30 Z", P["metal_l"], OUT, 1.2)
             + line(40, 36, 44, 28, P["metal_d"], 1.3)
             + '</g>')
    s.append(rect(36, 38, 8, 6, P["dark"], 1, OUT, 0.9))
    # radar dome + antenna cluster + crane boom
    s.append(path("M 56 42 A 8 7 0 0 1 72 42 Z", P["main"], OUT, 1.2))
    s.append(line(64, 36, 64, 26, P["metal_d"], 1.3))
    s.append(line(76, 42, 80, 18, P["metal_d"], 1.4))
    s.append(circ(80, 17, 1.6, P["accent"], None, 0, 0.9))
    s.append(line(18, 42, 14, 20, P["metal_d"], 1.4))
    s.append(glow_dot(14, 19, 1.4, P["accent"]))
    # flag on cab
    s.append(line(110, 52, 110, 30, P["metal_d"], 1.6))
    s.append(poly([(111, 31), (124, 35), (111, 41)], P["accent"], OUT, 0.9))
    return "".join(s)


# ---------------------------------------------------------------------------
# AutoSwarm units (amber)
# ---------------------------------------------------------------------------
@icon("u_mcv_s", "as")
def _(P):
    s = [shadow(64, 107, 50, 6)]
    s.append(truck_chassis(P, 10, 116, 84, 7))
    s.append(truck_wheels(P, [26, 46, 82, 102], cy=94, r=9.0))
    s.append(truck_cab(P, 84, 52, 30, 32, win=True))
    # hive core: hexagonal layered module on carrier
    s.append(poly([(14, 74), (22, 46), (44, 34), (64, 34), (80, 46), (84, 74)], "url(#body)", OUT, 1.7))
    s.append(poly([(22, 46), (44, 34), (64, 34), (72, 42), (40, 50), (18, 60)], P["light"], None, 0, 0.45))
    # honeycomb cells with glow
    cells = [(30, 54), (42, 50), (54, 50), (66, 54), (30, 66), (42, 62), (54, 62), (66, 66), (48, 56)]
    for i, (cx, cy) in enumerate(cells[:6]):
        s.append(poly([(cx, cy - 5), (cx + 4.6, cy - 2.4), (cx + 4.6, cy + 2.4), (cx, cy + 5), (cx - 4.6, cy + 2.4), (cx - 4.6, cy - 2.4)], P["deeper"], OUT, 1.0))
        s.append(poly([(cx, cy - 2.6), (cx + 2.4, cy - 1.2), (cx + 2.4, cy + 1.2), (cx, cy + 2.6), (cx - 2.4, cy + 1.2), (cx - 2.4, cy - 1.2)], P["accent"], None, 0, 0.75))
    # antenna spire + side drones on pads
    s.append(line(48, 34, 48, 14, P["metal_d"], 1.6))
    s.append(glow_dot(48, 13, 1.6, P["accent"]))
    s.append(line(68, 36, 72, 20, P["metal_d"], 1.3))
    s.append(circ(72, 19, 1.5, P["accent"], None, 0, 0.9))
    # small drone hovering above
    s.append(line(94, 34, 100, 22, P["metal_d"], 1.6))
    s.append(line(94, 34, 88, 22, P["metal_d"], 1.6))
    s.append(ell(91, 22, 7, 2, P["accent"], None, 0, 0.3))
    s.append(ell(103, 22, 7, 2, P["accent"], None, 0, 0.3))
    s.append(rect(88, 29, 12, 6, P["main"], 1.5, OUT, 1.1))
    s.append(circ(94, 32, 2, "#7fe3ff", None, 0, 0.85))
    return "".join(s)


@icon("u_recon_s", "as")
def _(P):
    s = [shadow(64, 106, 38, 5, 0.35)]
    # relay mast + dish mounted on quad UAV
    s.append(quadcopter(P, 64, 70, arm=34, rotor=13))
    s.append(line(64, 60, 64, 30, P["metal_d"], 2.2))
    s.append(path("M 52 34 A 12 12 0 0 1 76 34 L 70 34 A 6 6 0 0 0 58 34 Z", P["metal_l"], OUT, 1.2))
    s.append(line(64, 34, 64, 44, P["metal_d"], 1.4))
    # signal arcs
    for r in (10, 16):
        s.append(path(f"M {64 - r} 24 A {r} {r} 0 0 1 {64 + r} 24", None, P["accent"], 1.4, 0.75))
    s.append(glow_dot(64, 22, 1.6, P["accent"]))
    return "".join(s)


@icon("u_ugv_s", "as")
def _(P):
    s = [shadow(64, 107, 42, 6)]
    s.append(tank_track(P, 20, 106, y_top=78, y_bot=100, wheels=5, r=7.4, skirt_h=10))
    # compact angular hull
    s.append(poly([(16, 66), (44, 62), (94, 62), (112, 70), (106, 80), (16, 80)], "url(#body)", OUT, 1.7))
    s.append(poly([(86, 62), (112, 70), (108, 74), (84, 67)], P["light"], None, 0, 0.5))
    s.append(poly([(16, 74), (108, 74), (106, 80), (16, 80)], P["deeper"], None, 0, 0.5))
    # sensor mast at front
    s.append(line(98, 62, 102, 46, P["metal_d"], 2.0))
    s.append(rect(96, 42, 12, 6, P["dark"], 1.2, OUT, 1.0))
    s.append(circ(102, 45, 1.8, "#7fe3ff", None, 0, 0.9))
    # remote turret
    s.append(poly([(48, 50), (60, 42), (82, 42), (92, 50), (88, 62), (48, 62)], "url(#body)", OUT, 1.5))
    s.append(poly([(60, 43), (81, 43), (90, 49), (60, 49)], P["light"], None, 0, 0.5))
    s.append(rect(88, 50, 8, 6, P["dark"], 1.2, OUT, 1.0))
    s.append(rect(96, 51.5, 20, 3.2, "url(#metal)", 0.9, OUT, 1.0))
    s.append(rect(113, 50.8, 4, 4.6, P["metal_d"], 0.8, OUT, 0.9))
    # ATGM box on side
    s.append(rect(52, 44, 18, 8, P["dark"], 1.2, OUT, 1.0))
    s.append(circ(69, 48, 2.6, "#0a0c0f", OUT, 0.8))
    # lights + antenna
    s.append(glow_dot(22, 62, 1.4, P["accent"]))
    s.append(line(56, 42, 52, 26, P["metal_d"], 1.2))
    return "".join(s)


@icon("u_fpv_s", "as")
def _(P):
    s = [shadow(64, 107, 34, 5, 0.3)]
    # larger, more detailed FPV quad with warhead
    s.append(quadcopter(P, 64, 64, arm=40, rotor=15))
    # warhead strapped below center
    s.append(poly([(56, 78), (72, 78), (74, 86), (68, 94), (60, 94), (54, 86)], P["metal_d"], OUT, 1.3))
    s.append(rect(58, 80, 12, 2.4, P["light"], 0.8, None, 0, 0.6))
    s.append(poly([(60, 94), (68, 94), (64, 100)], P["main"], OUT, 1.0))
    # antenna
    s.append(line(74, 68, 96, 84, P["metal_d"], 1.4))
    s.append(glow_dot(97, 85, 1.5, P["accent"]))
    # signal arcs
    for r in (7, 12):
        s.append(path(f"M {100 + r * 0.3:.1f} {88 - r:.1f} A {r} {r} 0 0 1 {100 + r:.1f} {88 + r * 0.4:.1f}", None, P["accent"], 1.2, 0.6))
    return "".join(s)


@icon("u_lmr_s", "as")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(truck_chassis(P, 12, 112, 84, 7))
    s.append(truck_wheels(P, [28, 50, 88, 104], cy=94, r=9.0))
    s.append(truck_cab(P, 78, 52, 32, 32, win=True))
    # twin-tier launcher rack with 6 tubes
    s.append(poly([(20, 68), (66, 52), (70, 60), (24, 78)], P["metal_d"], OUT, 1.3))
    tubes = ""
    for i in range(3):
        y = 38 + i * 10
        tubes += rect(12, y, 56, 9, "url(#body)", 2, OUT, 1.4)
        tubes += rect(14, y + 1.2, 52, 2.2, P["light"], 0.8, None, 0, 0.5)
        tubes += circ(66.5, y + 4.5, 2.3, "#0a0c0f", OUT, 0.8)
        tubes += circ(66.0, y + 4.0, 0.9, P["accent"], None, 0, 0.8)
    s.append(f'<g transform="rotate(-26 44 56)">' + tubes + '</g>')
    # hydraulic + antenna + launched drone
    s.append(line(32, 76, 44, 60, P["metal_l"], 2.4))
    s.append(line(104, 52, 107, 30, P["metal_d"], 1.3))
    s.append(glow_dot(107, 29, 1.4, P["accent"]))
    s.append(poly([(86, 28), (100, 24), (100, 34)], P["light"], OUT, 0.9))
    s.append(path("M 78 42 Q 88 40 96 36", None, P["accent"], 1.1, 0.5))
    return "".join(s)


@icon("u_bomber_s", "as")
def _(P):
    s = [shadow(64, 105, 40, 5, 0.35)]
    s.append(fixed_wing_uav(P, cx=64, cy=64, span=46, length=42, missiles=True, prop=True, tail="inv"))
    return "".join(s)


@icon("u_ciws_s", "as")
def _(P):
    s = [shadow(64, 107, 46, 6)]
    s.append(truck_chassis(P, 14, 114, 84, 7))
    s.append(truck_wheels(P, [30, 52, 90, 106], cy=94, r=9.0))
    s.append(truck_cab(P, 82, 52, 32, 32, win=True))
    s.append(rect(16, 66, 58, 18, "url(#body)", 2, OUT, 1.5))
    # turret with twin gun + missile pods
    s.append(poly([(30, 52), (40, 44), (68, 44), (78, 52), (74, 64), (30, 64)], "url(#body)", OUT, 1.6))
    s.append(poly([(40, 45), (67, 45), (76, 51), (40, 51)], P["light"], None, 0, 0.5))
    # multi-barrel gun elevated
    s.append(f'<g transform="rotate(-24 72 52)">'
             + rect(72, 47, 30, 2.4, P["metal_l"], 0.8, OUT, 0.9)
             + rect(72, 50.5, 30, 2.4, P["metal"], 0.8, OUT, 0.9)
             + rect(72, 54, 30, 2.4, P["metal_d"], 0.8, OUT, 0.9)
             + rect(100, 45.5, 5, 13, P["metal_d"], 1, OUT, 1.0)
             + '</g>')
    # missile pod boxes on both sides
    s.append(rect(24, 42, 14, 12, P["dark"], 1.4, OUT, 1.1))
    for i in range(2):
        s.append(circ(28 + i * 6, 45, 2.2, "#0a0c0f", OUT, 0.8))
        s.append(circ(28 + i * 6, 51, 2.2, "#0a0c0f", OUT, 0.8))
    s.append(rect(62, 38, 12, 7, P["dark"], 1.2, OUT, 1.0))
    s.append(circ(68, 41.5, 2.2, "#7fe3ff", None, 0, 0.85))
    s.append(line(38, 44, 32, 26, P["metal_d"], 1.3))
    s.append(glow_dot(32, 25, 1.4, P["accent"]))
    return "".join(s)


@icon("u_jam_s", "as")
def _(P):
    s = [shadow(64, 105, 38, 5, 0.3)]
    # fixed-wing EW UAV planform with emitter array
    s.append(fixed_wing_uav(P, cx=64, cy=68, span=44, length=36, missiles=False, prop=True, tail="v"))
    # emitter pods on wings
    for dx in (-26, 26):
        s.append(rect(64 + dx - 5, 58, 10, 12, P["dark"], 2, OUT, 1.1))
        s.append(line(64 + dx, 60, 64 + dx, 68, P["accent"], 1.4, 0.9))
        for r in (8, 14):
            s.append(path(f"M {64 + dx + (r if dx > 0 else -r)} {64 - r * 0.5:.1f} A {r} {r} 0 0 1 {64 + dx + (r if dx > 0 else -r)} {64 + r * 0.5:.1f}", None, P["accent"], 1.3, 0.65))
    # nose emitter
    s.append(glow_dot(64, 42, 2.0, P["accent"]))
    return "".join(s)


@icon("u_rocket_s", "as")
def _(P):
    s = [shadow(64, 107, 48, 6)]
    s.append(truck_chassis(P, 12, 112, 84, 7))
    s.append(truck_wheels(P, [28, 50, 88, 104], cy=94, r=9.0))
    s.append(truck_cab(P, 78, 52, 32, 32, win=True))
    # two large rocket pods tilted up on cradle
    s.append(poly([(22, 66), (66, 48), (70, 58), (26, 78)], P["metal_d"], OUT, 1.3))
    s.append(f'<g transform="rotate(-22 46 52)">'
             + rect(14, 32, 52, 15, "url(#body)", 5, OUT, 1.5)
             + rect(16, 34, 48, 3, P["light"], 0.8, None, 0, 0.55)
             + rect(14, 49, 52, 15, "url(#body)", 5, OUT, 1.5)
             + rect(16, 51, 48, 3, P["light"], 0.8, None, 0, 0.55))
    for i in range(4):
        s.append(circ(66, 38.5 + i * 4, 1.5, "#0a0c0f", None, 0, 0.9))
        s.append(circ(66, 54 + i * 4, 1.5, "#0a0c0f", None, 0, 0.9))
    s.append('</g>')
    # rocket exhaust flame
    s.append(poly([(12, 58), (2, 62), (12, 66)], P["accent"], None, 0, 0.8))
    s.append(line(34, 74, 46, 58, P["metal_l"], 2.4))
    s.append(line(104, 52, 107, 30, P["metal_d"], 1.3))
    s.append(glow_dot(107, 29, 1.4, P["accent"]))
    return "".join(s)


@icon("u_mech_s", "as")
def _(P):
    s = [shadow(64, 107, 40, 6)]
    # reverse-joint legs
    s.append(poly([(50, 62), (62, 62), (58, 78), (44, 92), (36, 92), (46, 78)], "url(#body)", OUT, 1.6))
    s.append(poly([(66, 62), (78, 62), (82, 76), (92, 90), (84, 92), (70, 78)], "url(#body)", OUT, 1.6))
    # knee armor
    s.append(poly([(40, 86), (52, 82), (56, 90), (44, 96)], P["dark"], OUT, 1.2))
    s.append(poly([(78, 80), (90, 84), (94, 92), (82, 94)], P["dark"], OUT, 1.2))
    # feet
    s.append(poly([(24, 96), (46, 96), (48, 102), (22, 102)], P["metal_d"], OUT, 1.4))
    s.append(poly([(78, 96), (102, 96), (106, 102), (76, 102)], P["metal_d"], OUT, 1.4))
    # hip / pelvis
    s.append(poly([(48, 56), (80, 56), (84, 66), (44, 66)], P["dark"], OUT, 1.5))
    # torso armor
    s.append(poly([(42, 30), (58, 22), (82, 24), (90, 38), (84, 58), (46, 58)], "url(#body)", OUT, 1.7))
    s.append(poly([(58, 23), (81, 25), (88, 37), (60, 36)], P["light"], None, 0, 0.5))
    s.append(poly([(46, 48), (84, 48), (82, 58), (46, 58)], P["deeper"], None, 0, 0.45))
    # cockpit / head sensor
    s.append(poly([(54, 14), (72, 14), (76, 24), (50, 24)], "url(#body)", OUT, 1.4))
    s.append(rect(54, 17, 16, 4, "#14222e", 1, OUT, 0.9))
    s.append(rect(56, 18, 12, 2.2, "#ffb347", 0.5, None, 0, 0.9))
    # shoulder missile pod (left) + arm cannon (right)
    s.append(rect(28, 22, 20, 14, P["dark"], 2, OUT, 1.4))
    for i in range(2):
        for j in range(2):
            s.append(circ(33 + i * 8, 26 + j * 6, 2.2, "#0a0c0f", OUT, 0.8))
    s.append(rect(80, 34, 14, 10, P["dark"], 1.5, OUT, 1.2))
    s.append(f'<g transform="rotate(-8 94 40)">'
             + rect(92, 36, 26, 5, "url(#metal)", 1.2, OUT, 1.2)
             + rect(114, 34.5, 5, 8, P["metal_d"], 1, OUT, 1.0)
             + '</g>')
    # back thruster glow
    s.append(glow_dot(44, 40, 1.6, P["accent"]))
    s.append(line(74, 14, 78, 4, P["metal_d"], 1.2))
    return "".join(s)


def build_all():
    for key, (style, fn) in sorted(ICONS.items()):
        P = PAL[style]
        svg = wrap_svg(fn(P), P, style)
        (SVG_DIR / f"{key}.svg").write_text(svg, encoding="utf-8")
        png_bytes = resvg_py.svg_to_bytes(svg_string=svg, width=384, height=384)
        pil = Image.open(io.BytesIO(png_bytes)).convert("RGBA").resize((128, 128), Image.LANCZOS)
        pil.save(PNG_DIR / f"{key}.png")
    print(f"Generated {len(ICONS)} tactical SVG icons and PNGs.")



# ---------------------------------------------------------------------------
# ProxyForce units (desert tan)
# ---------------------------------------------------------------------------
def pickup(P, bed_svg="", roof_svg=""):
    s = [shadow(64, 107, 46, 6)]
    s.append(rect(12, 58, 46, 28, P["deeper"], 1.5, OUT, 1.4))
    s.append(bed_svg)
    s.append(roof_svg)
    s.append(rect(12, 82, 104, 6, P["metal_d"], 1.2, OUT, 1.2))
    s.append(poly([(12, 66), (56, 66), (56, 44), (62, 40), (86, 40), (92, 48), (98, 54), (112, 58), (116, 68), (114, 84), (12, 84)], "url(#body)", OUT, 1.8))
    s.append(line(14, 68, 54, 68, P["light"], 1.2, 0.6))
    for i in range(3):
        s.append(line(22 + i * 12, 72, 22 + i * 12, 82, P["deeper"], 1.0, 0.7))
    s.append(poly([(60, 44), (72, 44), (72, 58), (58, 58)], "#9fd8f2", OUT, 1.0, 0.95))
    s.append(poly([(75, 44), (85, 44), (90, 52), (75, 54)], "#9fd8f2", OUT, 1.0, 0.9))
    s.append(line(61, 46, 70, 46, "#ffffff", 1.0, 0.7))
    s.append(line(74, 42, 74, 82, P["deeper"], 1.0, 0.85))
    s.append(rect(77, 60, 5, 2, P["metal_d"], 0.6, None, 0))
    s.append(rect(89, 46, 3, 5, P["metal_d"], 0.8, OUT, 0.7))
    s.append(line(98, 62, 112, 65, P["light"], 1.0, 0.5))
    s.append(rect(112, 64, 4, 12, P["metal_d"], 1, OUT, 1.0))
    s.append(rect(112, 78, 5, 5, P["metal_d"], 1.2, OUT, 1.0))
    s.append(rect(110, 62, 4, 3, "#ffd36b", 0.8, OUT, 0.7))
    for wx in (34, 94):
        s.append(circ(wx, 92, 14, P["deeper"], None, 0, 0.9))
        s.append(circ(wx, 92, 11.5, "#15181c", OUT, 1.6))
        s.append(circ(wx, 92, 6.6, P["metal"], OUT, 1.0))
        s.append(circ(wx, 92, 2.8, P["metal_l"], OUT, 0.8))
    return "".join(s)


@icon("px_mcv", "px")
def _(P):
    bed = (rect(16, 40, 34, 28, "url(#body)", 1.8, OUT, 1.4)
           + rect(18, 42, 30, 2.4, P["light"], 0.8, None, 0, 0.55)
           + rect(20, 48, 26, 8, "#14222e", 1.2, OUT, 1.0)
           + rect(22, 50, 6, 4, "#7fe3ff", 0.5, None, 0, 0.8)
           + rect(30, 50, 6, 4, "#7fe3ff", 0.5, None, 0, 0.55)
           + rect(20, 58, 26, 6, P["dark"], 1.0, OUT, 0.9)
           + line(23, 61, 43, 61, P["metal_l"], 0.9, 0.7))
    roof = (line(20, 40, 14, 12, P["metal_d"], 1.5)
            + line(44, 40, 48, 14, P["metal_d"], 1.5)
            + glow_dot(14, 11, 1.5, P["accent"])
            + circ(48, 13, 1.5, P["accent"], None, 0, 0.9)
            + line(80, 40, 80, 18, P["metal_d"], 1.8)
            + poly([(81, 19), (100, 25), (81, 33)], P["accent"], OUT, 0.9)
            + path("M 64 40 A 6 5 0 0 1 76 40 Z", P["dark"], OUT, 1.0))
    return pickup(P, bed, roof)


@icon("px_gun", "px")
def _(P):
    bed = (poly([(14, 66), (16, 34), (21, 34), (21, 66)], P["metal_d"], OUT, 1.2)
           + poly([(48, 66), (50, 34), (55, 34), (55, 66)], P["metal_d"], OUT, 1.2)
           + rect(16, 32, 39, 4.4, P["metal_d"], 1.6, OUT, 1.2)
           + line(20, 40, 24, 32, P["metal_d"], 2.0)
           + line(48, 40, 44, 32, P["metal_d"], 2.0)
           # ammo box + belt
           + rect(20, 48, 15, 13, P["dark"], 1.3, OUT, 1.0)
           + circ(25, 53, 2.2, P["metal_l"], OUT, 0.7)
           + circ(31, 53, 2.2, P["metal_l"], OUT, 0.7)
           + rect(20, 57, 15, 2.2, P["metal_l"], 0.6, None, 0, 0.7)
           + path("M 34 50 Q 40 46 44 42", None, P["metal_l"], 2.4, 0.9)
           # pintle mount
           + line(40, 44, 42, 60, P["metal_d"], 3.4)
           + circ(40, 43, 3.4, P["metal"], OUT, 1.0)
           # heavy MG barrel + receiver
           + rect(34, 36, 18, 8, P["metal_d"], 1.6, OUT, 1.3)
           + rect(50, 37.6, 36, 3.6, "url(#metal)", 1.0, OUT, 1.1)
           + rect(84, 35.6, 8, 7.6, P["metal_d"], 1.2, OUT, 1.1)
           + line(52, 38.6, 80, 38.6, P["metal_l"], 0.9, 0.8)
           # gun shield
           + poly([(52, 30), (64, 28), (66, 56), (54, 58)], P["dark"], OUT, 1.4)
           + rect(56, 35, 6, 3.4, "#0a0c0f", 0.6, OUT, 0.7)
           + line(54, 32, 62, 31, P["light"], 1.0, 0.6))
    return pickup(P, bed)


@icon("px_rocket", "px")
def _(P):
    tubes = ""
    for i in range(3):
        y = 34 + i * 9
        tubes += rect(14, y, 42, 8, "url(#body)", 1.8, OUT, 1.3)
        tubes += rect(16, y + 1.1, 38, 2.0, P["light"], 0.7, None, 0, 0.55)
        tubes += circ(55.5, y + 4, 2.0, "#0a0c0f", OUT, 0.8)
        tubes += circ(55.0, y + 3.6, 0.8, P["accent"], None, 0, 0.85)
    bed = (poly([(16, 64), (40, 52), (52, 62), (22, 72)], P["metal_d"], OUT, 1.2)
           + f'<g transform="rotate(-20 34 52)">{tubes}</g>'
           + line(22, 70, 36, 54, P["metal_l"], 2.2))
    return pickup(P, bed)


@icon("px_moto", "px")
def _(P):
    s = [shadow(64, 107, 42, 6)]
    # wheels with spokes
    for wx in (32, 96):
        s.append(circ(wx, 86, 16, "#15181c", OUT, 1.8))
        s.append(circ(wx, 86, 10.5, "none", P["metal_l"], 1.6))
        s.append(circ(wx, 86, 3.6, P["metal"], OUT, 1.0))
        for ang in range(0, 180, 45):
            dx = 10.5 * __import__("math").cos(__import__("math").radians(ang))
            dy = 10.5 * __import__("math").sin(__import__("math").radians(ang))
            s.append(line(wx - dx, 86 - dy, wx + dx, 86 + dy, P["metal_l"], 0.9, 0.75))
    # frame, engine, exhaust
    s.append(line(32, 86, 56, 64, P["metal_d"], 3.2))
    s.append(line(56, 64, 78, 62, P["metal_d"], 3.2))
    s.append(line(78, 62, 96, 86, P["metal_d"], 3.2))
    s.append(line(96, 86, 84, 50, P["metal_l"], 3.0))
    s.append(line(84, 50, 94, 42, P["metal_d"], 3.0))
    s.append(poly([(56, 64), (76, 62), (78, 76), (58, 78)], P["metal"], OUT, 1.3))
    for i in range(3):
        s.append(line(60, 67 + i * 3.4, 75, 66 + i * 3.4, P["metal_d"], 1.0, 0.8))
    s.append(path("M 62 80 L 88 84 L 96 82", None, P["metal_l"], 3.2))
    s.append(path("M 62 80 L 88 84 L 96 82", None, P["metal_d"], 1.2, 0.6))
    # tank + seat
    s.append(poly([(58, 52), (76, 48), (84, 56), (80, 64), (60, 62)], "url(#body)", OUT, 1.5))
    s.append(line(62, 54, 76, 51, P["light"], 1.2, 0.6))
    s.append(poly([(48, 56), (64, 56), (64, 64), (48, 66)], P["deeper"], OUT, 1.3))
    # rider
    s.append(circ(72, 28, 8.5, P["dark"], OUT, 1.5))
    s.append(path("M 66 24 A 8.5 8.5 0 0 1 79 23 L 77 28 L 67 29 Z", P["main"], OUT, 1.1))
    s.append(rect(70, 26, 8, 3, "#14222e", 0.8, OUT, 0.7))
    s.append(poly([(56, 40), (74, 34), (82, 52), (64, 58)], "url(#body)", OUT, 1.6))
    s.append(rect(60, 42, 12, 8, P["deeper"], 1.2, OUT, 0.9))
    s.append(line(74, 38, 92, 44, P["main"], 5.0))
    s.append(line(74, 38, 92, 44, OUT, 1.2, 0.5))
    s.append(poly([(62, 56), (72, 56), (64, 72), (56, 76)], P["dark"], OUT, 1.3))
    s.append(rect(50, 74, 10, 5, P["metal_d"], 1.2, OUT, 1.0))
    s.append(line(40, 52, 48, 56, P["metal_d"], 2.4))
    return "".join(s)


@icon("px_suicide", "px")
def _(P):
    s = [shadow(64, 105, 36, 5, 0.3)]
    # delta wing planform pointing up
    s.append(poly([(64, 16), (114, 88), (64, 70), (14, 88)], "url(#body)", OUT, 1.8))
    s.append(poly([(64, 20), (100, 78), (64, 64), (28, 78)], P["light"], None, 0, 0.35))
    # center fuselage
    s.append(poly([(58, 20), (70, 20), (72, 92), (56, 92)], P["dark"], OUT, 1.4))
    # warhead nose
    s.append(poly([(58, 24), (64, 10), (70, 24)], P["main"], OUT, 1.4))
    s.append(rect(59, 22, 10, 8, P["deeper"], 1.2, OUT, 1.0))
    s.append(line(64, 12, 64, 30, P["hi"], 1.2, 0.8))
    # rear prop + fins
    s.append(poly([(50, 88), (58, 84), (58, 96), (48, 98)], P["dark"], OUT, 1.2))
    s.append(poly([(78, 88), (70, 84), (70, 96), (80, 98)], P["dark"], OUT, 1.2))
    s.append(circ(64, 94, 3.2, P["metal_d"], OUT, 1.1))
    s.append(ell(64, 94, 12, 2.4, P["accent"], None, 0, 0.3))
    # wing markings + antenna
    s.append(line(28, 82, 44, 76, P["deeper"], 1.2, 0.8))
    s.append(line(100, 82, 84, 76, P["deeper"], 1.2, 0.8))
    s.append(glow_dot(64, 34, 1.4, P["accent"]))
    return "".join(s)


@icon("px_fpv", "px")
def _(P):
    s = [shadow(64, 107, 34, 5, 0.3)]
    s.append(quadcopter(P, 64, 62, arm=40, rotor=15))
    s.append(poly([(56, 76), (72, 76), (74, 84), (68, 92), (60, 92), (54, 84)], P["metal_d"], OUT, 1.3))
    s.append(poly([(60, 92), (68, 92), (64, 98)], P["main"], OUT, 1.0))
    s.append(line(74, 66, 96, 82, P["metal_d"], 1.4))
    s.append(glow_dot(97, 83, 1.5, P["accent"]))
    for r in (7, 12):
        s.append(path(f"M {100 + r * 0.3:.1f} {86 - r:.1f} A {r} {r} 0 0 1 {100 + r:.1f} {86 + r * 0.4:.1f}", None, P["accent"], 1.2, 0.6))
    return "".join(s)


@icon("px_rpg", "px")
def _(P):
    s = [shadow(58, 105, 40, 6)]
    fig = soldier(P, 0, 0, pose="stand")
    s.append(f'<g transform="translate(36 46) scale(2.15)">{fig}</g>')
    # RPG-7 launcher over shoulder
    s.append(poly([(24, 44), (104, 22), (108, 32), (28, 56)], P["dark"], OUT, 1.6))
    s.append(poly([(28, 46), (102, 25), (104, 30), (30, 51)], P["main"], OUT, 0, 0.8))
    s.append(poly([(14, 40), (26, 44), (28, 56), (16, 62)], P["metal_d"], OUT, 1.3))
    s.append(poly([(104, 22), (122, 16), (110, 40)], "url(#body)", OUT, 1.5))
    s.append(line(108, 21, 116, 18, P["hi"], 1.2, 0.8))
    s.append(rect(76, 34, 9, 8, P["metal_d"], 1.2, OUT, 1.0))
    # hands gripping
    s.append(circ(52, 48, 4.4, P["dark"], OUT, 1.1))
    s.append(circ(78, 40, 4.2, P["dark"], OUT, 1.1))
    s.append(line(46, 48, 56, 50, P["main"], 4.5))
    s.append(line(68, 40, 78, 40, P["main"], 4.5))
    return "".join(s)


@icon("px_sniper", "px")
def _(P):
    s = [shadow(60, 104, 44, 6)]
    # sandbag rest
    s.append(path("M 52 88 Q 54 80 66 80 Q 78 80 80 88 L 80 98 Q 64 102 52 98 Z", P["dark"], OUT, 1.5))
    s.append(path("M 56 90 Q 64 86 76 90", None, P["deeper"], 1.0, 0.8))
    # prone legs + boots
    s.append(poly([(10, 86), (48, 80), (52, 92), (14, 96)], P["dark"], OUT, 1.5))
    s.append(rect(6, 86, 10, 9, P["metal_d"], 1.5, OUT, 1.2))
    s.append(rect(12, 84, 10, 10, P["deeper"], 1.5, OUT, 1.1))
    # torso + pack
    s.append(poly([(46, 76), (74, 74), (80, 88), (50, 92)], "url(#body)", OUT, 1.6))
    s.append(rect(50, 76, 14, 10, P["deeper"], 1.4, OUT, 1.0))
    # head + cap
    s.append(circ(78, 74, 7.2, "#c9a37a", OUT, 1.2))
    s.append(path("M 71 71 A 7.5 7.5 0 0 1 85 70 L 86 74 L 71 74 Z", P["dark"], OUT, 1.1))
    # scoped rifle
    s.append(line(76, 80, 120, 72, P["metal_d"], 3.4))
    s.append(line(76, 80, 120, 72, P["metal_l"], 1.2, 0.6))
    s.append(rect(116, 69, 6, 5, P["metal_d"], 1.0, OUT, 0.9))
    s.append(poly([(60, 78), (78, 76), (80, 86), (62, 88)], P["dark"], OUT, 1.3))
    s.append(rect(82, 70, 16, 5, P["metal_d"], 1.2, OUT, 1.0))
    s.append(circ(98, 72.5, 2.2, "#7fe3ff", OUT, 0.8))
    s.append(line(104, 78, 98, 96, P["metal_d"], 1.6))
    s.append(line(104, 78, 110, 96, P["metal_d"], 1.6))
    # ghillie strips
    for i in range(4):
        s.append(line(20 + i * 8, 84 + (i % 2) * 2, 24 + i * 8, 92, P["main"], 1.6, 0.8))
    return "".join(s)


@icon("px_manpads", "px")
def _(P):
    s = [shadow(58, 105, 40, 6)]
    fig = soldier(P, 0, 0, pose="stand")
    s.append(f'<g transform="translate(38 46) scale(2.1)">{fig}</g>')
    # shoulder-fired missile tube angled up-right
    s.append(f'<g transform="rotate(-32 46 44)">'
             + rect(30, 38, 64, 11, P["dark"], 2.2, OUT, 1.6)
             + rect(32, 40, 60, 2.6, P["main"], 0.8, None, 0, 0.85)
             + rect(94, 35, 8, 17, P["metal_d"], 1.4, OUT, 1.2)
             + poly([(102, 39), (118, 43.5), (102, 48)], "url(#body)", OUT, 1.4)
             + rect(24, 34, 7, 19, P["metal_d"], 1.4, OUT, 1.2)
             + rect(62, 31, 12, 7, P["metal_d"], 1.2, OUT, 1.0)
             + line(68, 31, 68, 38, P["accent"], 1.2, 0.85)
             + '</g>')
    s.append(circ(54, 52, 4.4, P["dark"], OUT, 1.1))
    s.append(circ(72, 40, 4.2, P["dark"], OUT, 1.1))
    return "".join(s)


@icon("px_tunnel", "px")
def _(P):
    s = [shadow(64, 106, 48, 6)]
    # rocky mound
    s.append(poly([(8, 100), (16, 68), (34, 44), (60, 32), (84, 38), (104, 58), (120, 100)], "url(#body)", OUT, 1.8))
    s.append(poly([(16, 68), (34, 44), (60, 32), (76, 36), (40, 56), (22, 78)], P["light"], None, 0, 0.4))
    s.append(poly([(84, 38), (104, 58), (120, 100), (96, 100), (88, 64)], P["deeper"], None, 0, 0.5))
    # rock strata
    s.append(path("M 24 76 L 36 64 M 86 56 L 102 76 M 70 44 L 82 56", None, P["deeper"], 1.1, 0.6))
    # dark tunnel opening
    s.append(path("M 42 100 L 42 72 Q 42 54 64 50 Q 86 54 86 72 L 86 100 Z", "#080a0c", OUT, 1.8))
    s.append(path("M 46 100 L 46 74 Q 46 60 64 56 L 64 100 Z", "#1a1408", None, 0, 0.7))
    # timber frame
    s.append(rect(40, 52, 5, 48, P["metal_d"], 1.2, OUT, 1.3))
    s.append(rect(83, 52, 5, 48, P["metal_d"], 1.2, OUT, 1.3))
    s.append(rect(38, 48, 52, 6, P["metal_d"], 1.2, OUT, 1.3))
    s.append(line(40, 54, 88, 54, P["metal_l"], 1.0, 0.6))
    # rails
    s.append(line(52, 100, 56, 68, P["metal_l"], 2.0, 0.9))
    s.append(line(76, 100, 72, 68, P["metal_l"], 2.0, 0.9))
    for i in range(3):
        s.append(line(53 + i, 94 - i * 8, 75 - i, 94 - i * 8, P["metal_d"], 1.6))
    # sandbags
    for i, (bx, by) in enumerate([(10, 90), (24, 94), (88, 94), (102, 90), (16, 100), (96, 100)]):
        s.append(path(f"M {bx} {by} Q {bx + 3} {by - 7} {bx + 10} {by - 7} Q {bx + 17} {by - 7} {bx + 18} {by} L {bx + 18} {by + 8} L {bx} {by + 8} Z", P["dark"] if i % 2 else P["main"], OUT, 1.2))
        s.append(line(bx + 3, by + 2, bx + 15, by + 2, P["deeper"], 0.9, 0.7))
    # crate + flag
    s.append(rect(90, 74, 16, 14, P["dark"], 1.4, OUT, 1.3))
    s.append(line(92, 78, 104, 78, P["deeper"], 1.0))
    s.append(line(92, 83, 104, 83, P["deeper"], 1.0))
    s.append(line(64, 32, 64, 10, P["metal_d"], 1.8))
    s.append(poly([(65, 11), (86, 16), (65, 24)], P["accent"], OUT, 1.0))
    # lantern glow inside tunnel
    s.append(glow_dot(64, 62, 2.2, "#ffb347"))
    return "".join(s)


@icon("px_scud", "px")
def _(P):
    s = [shadow(64, 107, 50, 6)]
    s.append(truck_chassis(P, 8, 118, 84, 7))
    s.append(truck_wheels(P, [22, 42, 86, 106], cy=94, r=8.6))
    s.append(truck_cab(P, 84, 52, 30, 32, win=True))
    # erector base on rear chassis
    s.append(poly([(10, 70), (58, 62), (64, 72), (14, 82)], P["metal_d"], OUT, 1.3))
    # support jack at rear
    s.append(rect(10, 78, 5, 18, P["metal_d"], 1.1, OUT, 1.1))
    s.append(rect(6, 94, 13, 4, P["metal_d"], 1.1, OUT, 1.0))
    # big ballistic missile raised
    missile = (
        rect(18, 34, 76, 15, "url(#body)", 5, OUT, 1.7)
        + rect(20, 36, 72, 3, P["light"], 0.8, None, 0, 0.55)
        + poly([(92, 34), (112, 41.5), (92, 49)], "url(#body)", OUT, 1.6)
        + line(96, 37, 106, 41, P["hi"], 1.2, 0.8)
        + rect(36, 32, 6, 19, P["dark"], 1.2, OUT, 1.1)
        + rect(70, 32, 5, 19, P["dark"], 1.2, OUT, 1.1)
        + poly([(16, 34), (8, 28), (24, 34)], P["dark"], OUT, 1.2)
        + poly([(16, 49), (8, 55), (24, 49)], P["dark"], OUT, 1.2)
        + line(40, 41.5, 68, 41.5, P["deeper"], 1.0, 0.6)
    )
    s.append(f'<g transform="rotate(-30 22 68)">{missile}</g>')
    # hydraulic erector arm
    s.append(line(28, 76, 44, 54, P["metal_l"], 2.8))
    s.append(line(28, 76, 44, 54, P["metal"], 1.2))
    s.append(line(106, 52, 109, 30, P["metal_d"], 1.3))
    s.append(glow_dot(109, 29, 1.4, P["accent"]))
    return "".join(s)


# ---------------------------------------------------------------------------
# Building helpers
# ---------------------------------------------------------------------------
def ground_pad(P, x=10, y=96, w=108, h=10):
    return (ell(x + w / 2, y + h * 0.55, w * 0.52, h * 0.75, "#000000", None, 0, 0.4) +
            rect(x, y, w, h, P["deeper"], 2.5, OUT, 1.4) +
            rect(x + 2, y + 1.5, w - 4, 2.0, P["metal_l"], 0.8, None, 0, 0.35))


def lattice_mast(P, cx, y0, y1, half=9, segs=4):
    s = [line(cx - half, y0, cx - half * 0.45, y1, P["metal_d"], 2.2),
         line(cx + half, y0, cx + half * 0.45, y1, P["metal_d"], 2.2)]
    for i in range(segs + 1):
        t = i / segs
        y = y0 + (y1 - y0) * t
        hw = half + (half * 0.45 - half) * t
        s.append(line(cx - hw, y, cx + hw, y, P["metal_d"], 1.6))
        if i < segs:
            y2 = y0 + (y1 - y0) * ((i + 1) / segs)
            hw2 = half + (half * 0.45 - half) * ((i + 1) / segs)
            s.append(line(cx - hw, y, cx + hw2, y2, P["metal"], 1.3, 0.9))
            s.append(line(cx + hw, y, cx - hw2, y2, P["metal"], 1.3, 0.9))
    return "".join(s)


def dish(P, cx, cy, r, ang=-25, color=None):
    color = color or P["metal_l"]
    return (f'<g transform="rotate({ang} {cx} {cy})">'
            + path(f"M {cx - r} {cy - r * 0.2} Q {cx} {cy + r * 1.15} {cx + r} {cy - r * 0.2} Z", color, OUT, 1.3)
            + path(f"M {cx - r * 0.55} {cy - r * 0.05} Q {cx} {cy + r * 0.55} {cx + r * 0.55} {cy - r * 0.05}", None, P["deeper"], 0.9, 0.6)
            + line(cx, cy + r * 0.4, cx + r * 0.25, cy - r * 0.7, P["metal_d"], 1.4)
            + circ(cx + r * 0.25, cy - r * 0.72, 1.5, P["accent"], None, 0, 0.9)
            + '</g>')


def steam(cx, cy, scale=1.0):
    return (path(f"M {cx - 6 * scale} {cy} Q {cx - 10 * scale} {cy - 7 * scale} {cx - 2 * scale} {cy - 9 * scale} Q {cx + 4 * scale} {cy - 16 * scale} {cx + 10 * scale} {cy - 10 * scale} Q {cx + 14 * scale} {cy - 6 * scale} {cx + 8 * scale} {cy} Z", "#dbe7f0", None, 0, 0.22)
            + path(f"M {cx - 1 * scale} {cy - 3 * scale} Q {cx + 3 * scale} {cy - 10 * scale} {cx + 8 * scale} {cy - 6 * scale}", None, "#ffffff", 1.4 * scale, 0.3))


def sandbag_wall(P, x, y, n, bh=7, bw=13):
    s = ""
    for i in range(n):
        row = i % 2
        bx = x + i * (bw - 1)
        by = y + row * (bh - 2)
        s += path(f"M {bx} {by} Q {bx + 2} {by - bh + 1} {bx + bw * 0.45:.1f} {by - bh + 1} Q {bx + bw - 2} {by - bh + 1} {bx + bw} {by} L {bx + bw} {by + bh} L {bx} {by + bh} Z",
                  P["dark"] if i % 2 == 0 else P["main"], OUT, 1.1)
        s += line(bx + 2.5, by + 1.5, bx + bw - 2.5, by + 1.5, P["deeper"], 0.8, 0.7)
    return s


def window_row(x, y, n, w, h, gap, col="#7fe3ff", op=0.75):
    s = ""
    for i in range(n):
        s += rect(x + i * (w + gap), y, w, h, "#14222e", 0.8, OUT, 0.8)
        s += rect(x + i * (w + gap) + 1, y + 1, w - 2, h - 2, col, 0.5, None, 0, op)
    return s


# ---------------------------------------------------------------------------
# IronPact buildings (steel blue)
# ---------------------------------------------------------------------------
@icon("b_hq_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # main command block
    s.append(rect(18, 62, 74, 34, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(16, 62), (64, 50), (112, 62)], P["dark"], OUT, 1.6))
    s.append(poly([(16, 62), (64, 50), (64, 56), (20, 66)], P["light"], None, 0, 0.4))
    # upper tier
    s.append(rect(36, 42, 56, 22, "url(#body)", 2, OUT, 1.7))
    s.append(rect(38, 44, 52, 2.4, P["light"], 0.8, None, 0, 0.5))
    s.append(poly([(34, 42), (64, 32), (94, 42)], P["dark"], OUT, 1.5))
    # windows
    s.append(window_row(24, 70, 5, 9, 7, 5))
    s.append(window_row(42, 48, 4, 9, 6, 6))
    # entrance + steps + door
    s.append(rect(52, 76, 14, 20, P["deeper"], 1.4, OUT, 1.3))
    s.append(rect(54, 78, 10, 18, "#0f1a24", 1, OUT, 1.0))
    s.append(rect(57, 86, 4, 2, P["accent"], 0.5, None, 0, 0.9))
    s.append(line(52, 96, 66, 96, P["metal_l"], 1.6))
    # roof antenna mast + radar + dishes + flag
    s.append(line(64, 32, 64, 12, P["metal_d"], 2.4))
    s.append(line(56, 20, 72, 20, P["metal_d"], 1.8))
    s.append(glow_dot(64, 11, 1.7, P["accent"]))
    s.append(dish(P, 84, 30, 8, ang=-28))
    s.append(path("M 42 34 A 8 7 0 0 1 58 34 Z", P["main"], OUT, 1.2))
    s.append(line(50, 27, 50, 24, P["metal_d"], 1.3))
    s.append(line(92, 42, 92, 18, P["metal_d"], 1.8))
    s.append(poly([(93, 19), (112, 24), (93, 32)], P["accent"], OUT, 0.9))
    # sandbags + light
    s.append(sandbag_wall(P, 16, 90, 4))
    s.append(sandbag_wall(P, 78, 90, 4))
    s.append(glow_dot(26, 68, 1.4, "#ffd36b"))
    return "".join(s)


@icon("b_power_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # turbine hall
    s.append(rect(12, 64, 60, 32, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(10, 64), (42, 52), (74, 64)], P["dark"], OUT, 1.6))
    s.append(poly([(12, 64), (42, 54), (72, 64)], P["light"], None, 0, 0.35))
    s.append(window_row(18, 72, 4, 8, 8, 4))
    s.append(rect(20, 84, 12, 12, P["deeper"], 1.2, OUT, 1.1))
    # lightning bolt emblem on hall
    s.append(poly([(52, 68), (44, 82), (52, 81), (47, 93), (61, 77), (52, 78)], P["accent"], OUT, 1.1))
    # cooling towers
    for cx in (82, 104):
        s.append(path(f"M {cx - 12} 96 L {cx - 8} 62 L {cx - 9} 56 L {cx + 9} 56 L {cx + 8} 62 L {cx + 12} 96 Z", "url(#body)", OUT, 1.7))
        s.append(ell(cx, 56, 9, 2.6, P["dark"], OUT, 1.2))
        s.append(path(f"M {cx - 10} 84 L {cx - 8} 64", None, P["light"], 1.2, 0.45))
        s.append(steam(cx, 52, 0.9))
    # exhaust stack + pipes
    s.append(rect(70, 44, 6, 20, P["dark"], 1.2, OUT, 1.2))
    s.append(line(73, 44, 73, 34, P["metal_l"], 1.6, 0.5))
    s.append(path("M 66 86 L 74 86", None, P["metal_l"], 2.4))
    return "".join(s)


@icon("b_comp_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # data center hall
    s.append(rect(14, 58, 98, 38, "url(#body)", 2.2, OUT, 1.8))
    s.append(poly([(12, 58), (64, 46), (114, 58)], P["dark"], OUT, 1.6))
    s.append(poly([(14, 58), (64, 48), (112, 58)], P["light"], None, 0, 0.35))
    # raised floor vents
    for i in range(6):
        s.append(rect(20 + i * 15, 88, 10, 3, P["deeper"], 0.8, OUT, 0.7))
    # server glass strip with racks
    s.append(rect(20, 64, 86, 18, "#0d1720", 1.5, OUT, 1.3))
    for i in range(8):
        rx = 23 + i * 10.2
        s.append(rect(rx, 66, 8, 14, P["dark"], 0.8, OUT, 0.8))
        for j in range(3):
            s.append(rect(rx + 1.2, 68 + j * 4, 5.6, 1.8, P["accent"], 0.4, None, 0, 0.85 if (i + j) % 3 else 0.45))
            s.append(circ(rx + 1.8, 69 + j * 4 + 0.9, 0.7, "#ffb347", None, 0, 0.8))
    # roof AC units + dish + antennas
    for i in range(3):
        s.append(rect(24 + i * 20, 42, 14, 9, P["dark"], 1.4, OUT, 1.1))
        s.append(ell(31 + i * 20, 46.5, 5, 3.2, P["deeper"], OUT, 0.9))
        s.append(line(28 + i * 20, 46.5, 34 + i * 20, 46.5, P["metal_l"], 0.9, 0.7))
    s.append(dish(P, 94, 38, 8, ang=-30))
    s.append(line(16, 52, 12, 24, P["metal_d"], 1.6))
    s.append(glow_dot(12, 23, 1.5, P["accent"]))
    s.append(line(104, 46, 108, 22, P["metal_d"], 1.5))
    s.append(circ(108, 21, 1.5, P["accent"], None, 0, 0.9))
    return "".join(s)


@icon("b_armor_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # factory hall with sawtooth roof
    s.append(rect(10, 56, 86, 40, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(8, 56), (28, 42), (48, 56), (68, 42), (88, 56), (96, 56), (96, 60), (8, 60)], P["dark"], OUT, 1.6))
    s.append(poly([(10, 56), (28, 44), (46, 56)], P["light"], None, 0, 0.35))
    s.append(poly([(50, 56), (68, 44), (86, 56)], P["light"], None, 0, 0.3))
    # open bay door with tank inside
    s.append(rect(46, 66, 44, 30, "#0b1016", 1.5, OUT, 1.4))
    s.append(rect(50, 76, 36, 10, P["dark"], 1.2, OUT, 1.0))
    s.append(rect(58, 70, 18, 8, P["main"], 1.2, OUT, 1.0))
    s.append(line(76, 74, 92, 72, P["metal_l"], 2.6))
    for wx in (56, 66, 76):
        s.append(circ(wx, 87, 3.4, "#15181c", OUT, 0.9))
    # gantry crane above door
    s.append(line(40, 58, 100, 58, P["metal_l"], 2.2))
    s.append(line(94, 58, 94, 68, P["metal_d"], 1.4))
    s.append(path("M 90 68 L 98 68 L 94 74 Z", P["metal_d"], OUT, 1.0))
    # side windows + chimney + crates
    s.append(window_row(16, 68, 2, 9, 8, 4))
    s.append(rect(16, 86, 22, 10, P["dark"], 1.2, OUT, 1.1))
    s.append(line(18, 90, 36, 90, P["deeper"], 0.9))
    s.append(rect(84, 36, 7, 22, P["dark"], 1.2, OUT, 1.3))
    s.append(steam(87, 34, 0.7))
    s.append(rect(100, 82, 14, 14, P["dark"], 1.4, OUT, 1.2))
    s.append(line(102, 86, 112, 86, P["deeper"], 0.9))
    s.append(line(102, 91, 112, 91, P["deeper"], 0.9))
    return "".join(s)


@icon("b_arty_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # open hardened shelter (arched hangar)
    s.append(path("M 12 96 L 12 62 Q 12 42 44 38 L 96 38 Q 104 40 104 50 L 104 96 Z", "url(#body)", OUT, 1.8))
    s.append(path("M 16 62 Q 16 46 44 42 L 94 42", None, P["light"], 1.4, 0.45))
    # dark open bay
    s.append(rect(22, 62, 76, 34, "#0b1016", 1.6, OUT, 1.4))
    # SPG silhouette inside (mini howitzer)
    s.append(rect(28, 78, 62, 8, P["dark"], 1.2, OUT, 1.0))
    for wx in (36, 46, 56, 66, 76):
        s.append(circ(wx, 88, 3.2, "#1b1f24", OUT, 0.8))
    s.append(poly([(44, 68), (54, 62), (72, 62), (80, 68), (80, 78), (44, 78)], P["main"], OUT, 1.1))
    s.append(f'<g transform="rotate(-24 78 66)">' + rect(76, 63.4, 34, 5.4, "url(#metal)", 1.1, OUT, 1.1) + rect(100, 62.4, 7, 7.4, P["metal_d"], 1.0, OUT, 0.9) + '</g>')
    # roof crane rails + hoist
    s.append(line(20, 46, 96, 46, P["metal_d"], 1.6))
    s.append(rect(56, 46, 10, 6, P["dark"], 1.0, OUT, 0.9))
    # ammo shells stacked at right
    for i in range(3):
        s.append(rect(102, 84 - i * 0, 4, 12, P["metal_l"], 1.4, OUT, 0.9))
    for i in range(2):
        s.append(poly([(108 + i * 4.5, 86), (111 + i * 4.5, 76), (114 + i * 4.5, 86)], P["accent"], OUT, 0.8))
    # sandbags left
    s.append(sandbag_wall(P, 10, 92, 2))
    return "".join(s)


@icon("b_radar_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # control shelter
    s.append(rect(14, 74, 40, 22, "url(#body)", 2, OUT, 1.7))
    s.append(poly([(12, 74), (34, 64), (56, 74)], P["dark"], OUT, 1.5))
    s.append(window_row(18, 80, 2, 9, 7, 4))
    s.append(rect(38, 82, 10, 14, P["deeper"], 1.1, OUT, 1.0))
    # radar pedestal + support tower
    s.append(rect(66, 62, 12, 34, P["dark"], 1.5, OUT, 1.4))
    s.append(line(70, 62, 70, 96, P["metal_l"], 1.0, 0.6))
    s.append(line(56, 78, 66, 70, P["metal_d"], 2.4))
    # large tilted phased array panel
    s.append(f'<g transform="rotate(-18 74 44)">'
             + rect(58, 22, 34, 40, P["dark"], 2.4, OUT, 1.8)
             + rect(61, 25, 28, 34, P["main"], 1.6, OUT, 1.2)
             + rect(64, 28, 22, 28, P["deeper"], 1.0, OUT, 1.0, 0.8)
             + '</g>')
    # array elements grid on panel
    for r in range(4):
        for c in range(4):
            s.append(circ(67 + c * 5.4, 31 + r * 6.4, 1.5, P["accent"], None, 0, 0.75))
    s.append(line(78, 14, 78, 8, P["metal_d"], 1.6))
    s.append(glow_dot(78, 7.5, 1.5, "#ff5d4d"))
    # cable + warning stripe
    s.append(path("M 56 88 Q 60 92 64 92", None, P["metal_d"], 1.8))
    return "".join(s)


@icon("b_laser_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # hardened emplacement base
    s.append(poly([(16, 96), (22, 74), (102, 74), (112, 96)], "url(#body)", OUT, 1.8))
    s.append(poly([(24, 78), (100, 78), (104, 84), (20, 84)], P["light"], None, 0, 0.35))
    # turret housing
    s.append(poly([(34, 72), (40, 50), (86, 44), (98, 56), (96, 72)], "url(#body)", OUT, 1.8))
    s.append(poly([(42, 50), (84, 46), (92, 52), (44, 56)], P["light"], None, 0, 0.45))
    # big emitter lens
    s.append(circ(88, 54, 13, "#0b1620", OUT, 1.8))
    s.append(circ(88, 54, 9.4, P["accent"], OUT, 1.1, 0.55))
    s.append(circ(88, 54, 5.4, "#d9f7ff", OUT, 1.0, 0.95))
    s.append(circ(86, 52, 1.8, "#ffffff", None, 0, 1.0))
    # beam
    s.append(line(100, 50, 122, 30, P["accent"], 2.6, 0.75))
    s.append(line(101, 55, 122, 40, P["accent"], 1.4, 0.45))
    # cooling fins + power cables + dome
    for i in range(3):
        s.append(rect(40 + i * 8, 62, 5, 10, P["dark"], 1, OUT, 0.9))
    s.append(path("M 32 80 Q 24 86 20 94", None, P["metal_d"], 2.2))
    s.append(path("M 30 78 Q 18 84 14 94", None, P["metal_l"], 1.4))
    s.append(path("M 52 46 A 9 8 0 0 1 70 46 Z", P["dark"], OUT, 1.2))
    s.append(line(61, 38, 61, 32, P["metal_d"], 1.4))
    s.append(sandbag_wall(P, 14, 92, 2))
    s.append(sandbag_wall(P, 98, 92, 2))
    return "".join(s)


@icon("b_ciws_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # concrete pit
    s.append(poly([(18, 96), (24, 80), (102, 80), (110, 96)], "url(#body)", OUT, 1.7))
    # turret base
    s.append(rect(40, 64, 44, 18, "url(#body)", 2.2, OUT, 1.6))
    s.append(rect(43, 66, 38, 3, P["light"], 0.8, None, 0, 0.5))
    # radar dome
    s.append(path("M 46 64 A 16 14 0 0 1 78 64 Z", P["dark"], OUT, 1.5))
    s.append(path("M 51 60 A 11 9 0 0 1 73 60", None, P["light"], 1.2, 0.55))
    # gatling gun
    s.append(f'<g transform="rotate(-20 82 70)">'
             + rect(78, 64, 14, 12, P["dark"], 1.5, OUT, 1.2)
             + rect(90, 65.5, 26, 2.4, P["metal_l"], 0.8, OUT, 0.9)
             + rect(90, 68.5, 26, 2.4, P["metal"], 0.8, OUT, 0.9)
             + rect(90, 71.5, 26, 2.4, P["metal_d"], 0.8, OUT, 0.9)
             + rect(114, 64, 5, 11, P["metal_d"], 1, OUT, 1.0)
             + '</g>')
    # ammo drum + optics
    s.append(circ(40, 74, 8, P["metal_d"], OUT, 1.3))
    s.append(circ(40, 74, 3.2, P["metal_l"], OUT, 0.8))
    s.append(rect(62, 56, 7, 6, "#14222e", 0.9, OUT, 0.9))
    s.append(circ(65.5, 59, 1.8, "#7fe3ff", None, 0, 0.9))
    s.append(sandbag_wall(P, 12, 92, 3))
    s.append(sandbag_wall(P, 96, 92, 2))
    return "".join(s)


@icon("b_ew_b", "ip")
def _(P):
    s = [ground_pad(P)]
    # station building
    s.append(rect(12, 66, 62, 30, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(10, 66), (43, 54), (76, 66)], P["dark"], OUT, 1.6))
    s.append(poly([(12, 66), (43, 56), (74, 66)], P["light"], None, 0, 0.35))
    s.append(window_row(18, 74, 3, 10, 8, 5))
    s.append(rect(20, 86, 14, 10, P["deeper"], 1.2, OUT, 1.0))
    # equipment rack outside
    s.append(rect(60, 82, 12, 14, P["dark"], 1.2, OUT, 1.1))
    s.append(circ(63, 86, 1.2, P["accent"], None, 0, 0.9))
    s.append(circ(67, 86, 1.2, "#ff8f4d", None, 0, 0.9))
    # lattice mast with dishes + whip antennas
    s.append(lattice_mast(P, 94, 96, 30, half=10, segs=4))
    s.append(dish(P, 94, 34, 11, ang=-20))
    s.append(dish(P, 104, 56, 7, ang=25))
    s.append(line(86, 40, 78, 26, P["metal_d"], 1.3))
    s.append(glow_dot(94, 18, 1.7, P["accent"]))
    s.append(line(94, 30, 94, 14, P["metal_d"], 1.8))
    # jamming wave arcs
    for r in (9, 15):
        s.append(path(f"M {104 + r} {42 - r * 0.7:.1f} A {r} {r} 0 0 1 {104 + r * 0.7:.1f} {42 + r:.1f}", None, P["accent"], 1.4, 0.75))
    return "".join(s)


@icon("b_solar", "ip")
def _(P):
    s = [ground_pad(P)]
    # three rows of tilted solar panels
    for row in range(3):
        y = 54 + row * 14
        x0 = 14 + row * 3
        for i in range(3):
            px = x0 + i * 28
            s.append(poly([(px, y + 8), (px + 20, y), (px + 24, y + 6), (px + 4, y + 14)], "url(#body)", OUT, 1.4))
            s.append(poly([(px + 1.5, y + 8), (px + 19.5, y + 1), (px + 22, y + 4), (px + 4, y + 11)], P["accent"], None, 0, 0.35))
            s.append(line(px + 10, y + 4.5, px + 14, y + 11, P["deeper"], 0.8, 0.7))
            s.append(line(px + 8, y + 13, px + 8, y + 20, P["metal_d"], 1.8))
            s.append(line(px + 19, y + 8, px + 19, y + 17, P["metal_d"], 1.8))
    # inverter shed
    s.append(rect(100, 66, 16, 22, "url(#body)", 1.6, OUT, 1.5))
    s.append(rect(102, 70, 12, 5, "#14222e", 1, OUT, 0.8))
    s.append(rect(104, 72, 8, 1.8, P["accent"], 0.4, None, 0, 0.85))
    s.append(line(108, 66, 108, 56, P["metal_d"], 1.4))
    s.append(glow_dot(108, 55, 1.4, "#ffd36b"))
    return "".join(s)


@icon("b_nuclear", "ip")
def _(P):
    s = [ground_pad(P)]
    # containment building with dome
    s.append(rect(12, 66, 46, 30, "url(#body)", 2, OUT, 1.8))
    s.append(path("M 12 66 Q 35 36 58 66 Z", "url(#body)", OUT, 1.8))
    s.append(path("M 18 62 Q 35 42 52 62", None, P["light"], 1.4, 0.45))
    s.append(window_row(18, 74, 3, 9, 8, 5))
    s.append(rect(30, 84, 12, 12, P["deeper"], 1.2, OUT, 1.0))
    # radiation trefoil sign
    s.append(circ(35, 66, 6.5, P["accent"], OUT, 1.0, 0.9))
    s.append(circ(35, 66, 1.8, P["deeper"], None, 0))
    # cooling tower
    s.append(path("M 78 96 L 83 60 L 81 52 L 101 52 L 99 60 L 104 96 Z", "url(#body)", OUT, 1.7))
    s.append(ell(91, 52, 10, 2.8, P["dark"], OUT, 1.2))
    s.append(path("M 86 86 L 89 62", None, P["light"], 1.2, 0.45))
    s.append(steam(91, 48, 1.1))
    # pipes + stack
    s.append(path("M 58 82 Q 68 82 78 86", None, P["metal_l"], 2.6))
    s.append(path("M 58 82 Q 68 82 78 86", None, P["metal_d"], 1.0, 0.6))
    s.append(rect(64, 46, 5, 22, P["dark"], 1.0, OUT, 1.1))
    s.append(steam(66, 44, 0.6))
    return "".join(s)


@icon("b_ore", "ip")
def _(P):
    s = [ground_pad(P)]
    # crusher / refinery hall
    s.append(rect(10, 60, 54, 36, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(8, 60), (36, 48), (66, 60)], P["dark"], OUT, 1.6))
    s.append(poly([(10, 60), (36, 50), (64, 60)], P["light"], None, 0, 0.35))
    s.append(window_row(16, 68, 3, 9, 8, 5))
    s.append(rect(20, 82, 16, 14, P["deeper"], 1.2, OUT, 1.1))
    # conveyor belt rising to silo
    s.append(poly([(56, 82), (88, 46), (92, 50), (60, 86)], P["metal_d"], OUT, 1.3))
    for i in range(5):
        t = i / 4
        s.append(circ(60 + 28 * t, 80 - 30 * t, 2.2, P["accent"], OUT, 0.8))
    s.append(line(66, 84, 66, 96, P["metal_d"], 2.0))
    s.append(line(84, 62, 84, 96, P["metal_d"], 2.0))
    # silos
    for cx in (94, 110):
        s.append(rect(cx - 8, 56, 16, 40, "url(#body)", 2.5, OUT, 1.6))
        s.append(path(f"M {cx - 8} 56 Q {cx} 44 {cx + 8} 56 Z", P["dark"], OUT, 1.4))
        s.append(ell(cx, 56, 8, 2.2, P["light"], None, 0, 0.35))
        for j in range(3):
            s.append(line(cx - 8, 66 + j * 9, cx + 8, 66 + j * 9, P["deeper"], 0.9, 0.7))
    # smokestack + ore pile
    s.append(rect(44, 34, 6, 22, P["dark"], 1.0, OUT, 1.2))
    s.append(steam(47, 32, 0.7))
    s.append(poly([(80, 96), (88, 84), (100, 96)], P["dark"], OUT, 1.3))
    for i in range(3):
        s.append(circ(86 + i * 4, 92 - (i % 2) * 2, 1.8, P["accent"], OUT, 0.7))
    return "".join(s)


# ---------------------------------------------------------------------------
# AutoSwarm buildings (amber)
# ---------------------------------------------------------------------------
def hexagon(cx, cy, r, fill, stroke=OUT, sw=1.3, op=1.0):
    import math
    pts = [(cx + r * math.cos(math.radians(60 * i - 30)), cy + r * math.sin(math.radians(60 * i - 30))) for i in range(6)]
    return poly(pts, fill, stroke, sw, op)


@icon("b_hive_s", "as")
def _(P):
    s = [ground_pad(P)]
    # layered hexagonal hive body
    s.append(poly([(18, 96), (24, 62), (44, 40), (64, 30), (84, 40), (104, 62), (110, 96)], "url(#body)", OUT, 1.9))
    s.append(poly([(24, 62), (44, 40), (64, 30), (72, 42), (48, 58), (30, 80)], P["light"], None, 0, 0.4))
    s.append(poly([(84, 40), (104, 62), (110, 96), (92, 96), (86, 62)], P["deeper"], None, 0, 0.5))
    # glowing honeycomb cells
    for cx, cy in [(40, 68), (56, 60), (72, 68), (48, 82), (64, 78), (80, 82)]:
        s.append(hexagon(cx, cy, 7.6, P["deeper"], OUT, 1.1))
        s.append(hexagon(cx, cy, 4.6, P["accent"], None, 0, 0.85))
        s.append(circ(cx - 1.2, cy - 1.2, 1.2, "#ffffff", None, 0, 0.7))
    # entrance ramp with glow
    s.append(path("M 52 96 L 56 86 L 72 86 L 76 96 Z", "#0b0d10", OUT, 1.4))
    s.append(glow_dot(64, 90, 2.2, P["accent"]))
    # antenna spire + side pads with drones
    s.append(line(64, 30, 64, 12, P["metal_d"], 2.2))
    s.append(glow_dot(64, 11, 1.7, P["accent"]))
    s.append(line(46, 40, 38, 24, P["metal_d"], 1.4))
    s.append(line(82, 40, 90, 24, P["metal_d"], 1.4))
    for dx, dy in [(22, 34), (102, 34)]:
        s.append(ell(dx, dy, 8, 2.2, P["accent"], None, 0, 0.25))
        s.append(line(dx - 7, dy, dx - 2, dy, P["metal_d"], 1.6))
        s.append(line(dx + 7, dy, dx + 2, dy, P["metal_d"], 1.6))
        s.append(rect(dx - 3.4, dy - 1.2, 6.8, 4.4, P["main"], 1.2, OUT, 1.0))
        s.append(circ(dx, dy + 2, 1.2, "#7fe3ff", None, 0, 0.9))
    return "".join(s)


@icon("b_fusion_s", "as")
def _(P):
    s = [ground_pad(P)]
    # reactor cradle
    s.append(poly([(20, 96), (28, 78), (100, 78), (108, 96)], "url(#body)", OUT, 1.7))
    # left/right containment caps
    s.append(poly([(22, 44), (34, 36), (42, 40), (42, 76), (34, 80), (22, 72)], "url(#body)", OUT, 1.7))
    s.append(poly([(86, 40), (94, 36), (106, 44), (106, 72), (94, 80), (86, 76)], "url(#body)", OUT, 1.7))
    # glowing plasma core cylinder
    s.append(rect(42, 42, 44, 34, "#1a0f06", 2, OUT, 1.6))
    s.append(rect(46, 46, 36, 26, P["accent"], 2, OUT, 1.0, 0.45))
    s.append(rect(50, 50, 28, 18, "#ffe7c7", 2, None, 0, 0.75))
    # containment rings
    for cx in (54, 64, 74):
        s.append(ell(cx, 59, 3.4, 17, "none", P["dark"], 2.0))
        s.append(ell(cx, 59, 3.4, 17, "none", P["light"], 0.9, 0.5))
    # coils / pipes + energy arcs
    for i in range(3):
        s.append(rect(46 + i * 14, 76, 8, 6, P["dark"], 1.0, OUT, 0.9))
    s.append(path("M 30 36 Q 40 22 54 28", None, P["accent"], 1.6, 0.75))
    s.append(path("M 98 36 Q 88 22 74 28", None, P["accent"], 1.6, 0.75))
    s.append(glow_dot(64, 30, 1.8, P["accent"]))
    s.append(line(64, 42, 64, 24, P["metal_d"], 1.8))
    return "".join(s)


@icon("b_edge_s", "as")
def _(P):
    s = [ground_pad(P)]
    # stacked edge-compute container modules
    s.append(rect(14, 66, 76, 30, "url(#body)", 2, OUT, 1.8))
    s.append(rect(22, 44, 64, 22, "url(#body)", 2, OUT, 1.8))
    s.append(rect(16, 68, 72, 2.4, P["light"], 0.8, None, 0, 0.45))
    s.append(rect(24, 46, 60, 2.2, P["light"], 0.8, None, 0, 0.45))
    # container ribs + amber LED strips + ports
    for i in range(5):
        s.append(line(24 + i * 14, 70, 24 + i * 14, 94, P["deeper"], 1.1, 0.8))
        s.append(line(30 + i * 11, 48, 30 + i * 11, 64, P["deeper"], 1.0, 0.8))
    for i in range(6):
        s.append(rect(20 + i * 11, 80, 7, 2.6, P["accent"], 0.6, None, 0, 0.85))
        s.append(circ(21.6 + i * 11, 86, 0.9, "#ffb347", None, 0, 0.9))
    s.append(rect(24, 54, 10, 6, "#14222e", 0.8, OUT, 0.8))
    s.append(rect(26, 56, 6, 2.2, P["accent"], 0.4, None, 0, 0.85))
    # roof antenna array + cooling fan unit
    s.append(lattice_mast(P, 98, 96, 42, half=7, segs=3))
    s.append(dish(P, 98, 38, 8, ang=-24))
    s.append(glow_dot(98, 24, 1.6, P["accent"]))
    s.append(rect(76, 70, 16, 16, P["dark"], 1.5, OUT, 1.2))
    s.append(circ(84, 78, 5.4, P["deeper"], OUT, 1.0))
    s.append(line(80, 78, 88, 78, P["metal_l"], 1.2))
    s.append(line(84, 74, 84, 82, P["metal_l"], 1.2))
    s.append(line(88, 44, 92, 26, P["metal_d"], 1.4))
    return "".join(s)


@icon("b_uavfac_s", "as")
def _(P):
    s = [ground_pad(P)]
    # hangar with angular roof
    s.append(rect(10, 56, 84, 40, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(8, 56), (30, 40), (52, 56), (74, 40), (96, 56), (96, 60), (8, 60)], P["dark"], OUT, 1.6))
    s.append(poly([(10, 56), (30, 42), (50, 56)], P["light"], None, 0, 0.35))
    # open assembly bay with half-built UGV + conveyor
    s.append(rect(18, 66, 66, 30, "#0b1016", 1.5, OUT, 1.4))
    s.append(rect(24, 84, 52, 6, P["metal_d"], 1.2, OUT, 1.0))
    for i in range(5):
        s.append(circ(30 + i * 10, 87, 2.0, P["metal_l"], OUT, 0.7))
    # UGV chassis under assembly
    s.append(rect(32, 74, 34, 10, P["main"], 1.4, OUT, 1.1))
    s.append(rect(40, 68, 16, 7, P["dark"], 1.2, OUT, 1.0))
    s.append(line(56, 72, 70, 70, P["metal_l"], 2.2))
    for wx in (38, 48, 58):
        s.append(circ(wx, 86, 3.2, "#15181c", OUT, 0.8))
    # robotic arm
    s.append(path("M 86 96 L 86 76 L 76 68", None, P["metal_d"], 3.2))
    s.append(path("M 86 96 L 86 76 L 76 68", None, P["metal_l"], 1.2, 0.6))
    s.append(circ(86, 76, 3.2, P["metal"], OUT, 1.0))
    s.append(path("M 76 68 L 68 74", None, P["metal_d"], 2.4))
    s.append(circ(68, 74, 2.4, P["accent"], OUT, 0.8))
    # amber warning strips + antenna
    for i in range(4):
        s.append(rect(14 + i * 6, 50, 4, 4, P["accent"], 0.6, None, 0, 0.85))
    s.append(line(94, 56, 94, 34, P["metal_d"], 1.6))
    s.append(glow_dot(94, 33, 1.5, P["accent"]))
    return "".join(s)


@icon("b_airfac_s", "as")
def _(P):
    s = [ground_pad(P)]
    # vertical hive tower with drone launch bays
    s.append(poly([(34, 96), (38, 40), (64, 24), (90, 40), (94, 96)], "url(#body)", OUT, 1.9))
    s.append(poly([(38, 40), (64, 24), (72, 32), (46, 48), (40, 70)], P["light"], None, 0, 0.4))
    s.append(poly([(90, 40), (94, 96), (80, 96), (78, 52)], P["deeper"], None, 0, 0.5))
    # launch bays with glowing interiors
    for i, y in enumerate((50, 64, 78)):
        s.append(path(f"M 50 {y} L 66 {y - 3} L 74 {y + 3} L 74 {y + 11} L 50 {y + 11} Z", "#0b0d10", OUT, 1.2))
        s.append(rect(53, y + 2.5, 18, 4.6, P["accent"], 1.2, None, 0, 0.75))
        s.append(circ(62, y + 4.8, 1.6, "#ffffff", None, 0, 0.8))
    # side landing pad with drone
    s.append(poly([(8, 96), (14, 86), (34, 86), (38, 96)], P["dark"], OUT, 1.4))
    s.append(circ(24, 91, 3.2, "none", P["accent"], 1.2, 0.8))
    s.append(line(24, 86, 24, 96, P["accent"], 0.9, 0.6))
    # launched drones
    for dx, dy, sc in [(100, 42, 1.0), (108, 60, 0.8)]:
        s.append(ell(dx, dy, 8 * sc, 2.0 * sc, P["accent"], None, 0, 0.3))
        s.append(line(dx - 7 * sc, dy, dx - 2 * sc, dy, P["metal_d"], 1.5))
        s.append(line(dx + 7 * sc, dy, dx + 2 * sc, dy, P["metal_d"], 1.5))
        s.append(rect(dx - 3.4 * sc, dy - 1.2, 6.8 * sc, 4.2, P["main"], 1.2, OUT, 0.9))
    s.append(line(64, 24, 64, 10, P["metal_d"], 1.8))
    s.append(glow_dot(64, 9, 1.6, P["accent"]))
    return "".join(s)


@icon("b_relay_s", "as")
def _(P):
    s = [ground_pad(P)]
    # base shelter
    s.append(rect(14, 78, 28, 18, "url(#body)", 2, OUT, 1.6))
    s.append(window_row(18, 82, 2, 7, 6, 4))
    # tall lattice relay tower
    s.append(lattice_mast(P, 66, 96, 22, half=13, segs=5))
    # relay rings + dishes
    for y, r in [(34, 9), (56, 11)]:
        s.append(ell(66, y, r, 2.8, P["accent"], None, 0, 0.35))
        s.append(ell(66, y, r, 2.8, "none", P["accent"], 1.3, 0.85))
    s.append(dish(P, 88, 40, 9, ang=22))
    s.append(dish(P, 46, 62, 7, ang=-28))
    s.append(glow_dot(66, 16, 1.8, P["accent"]))
    # signal arcs
    for r in (10, 16):
        s.append(path(f"M {66 + r} 22 A {r} {r} 0 0 1 {66 + r * 0.6:.1f} {22 + r:.1f}", None, P["accent"], 1.4, 0.7))
        s.append(path(f"M {66 - r} 22 A {r} {r} 0 0 0 {66 - r * 0.6:.1f} {22 + r:.1f}", None, P["accent"], 1.4, 0.7))
    return "".join(s)


@icon("b_laser_s", "as")
def _(P):
    s = [ground_pad(P)]
    # hive pedestal
    s.append(poly([(20, 96), (28, 74), (100, 74), (108, 96)], "url(#body)", OUT, 1.8))
    for cx in (34, 64, 94):
        s.append(hexagon(cx, 88, 5.4, P["deeper"], OUT, 1.0))
    # turret body
    s.append(poly([(32, 74), (40, 52), (84, 46), (98, 58), (96, 74)], "url(#body)", OUT, 1.8))
    s.append(poly([(42, 52), (82, 48), (92, 54), (44, 58)], P["light"], None, 0, 0.45))
    # emitter lens
    s.append(circ(88, 56, 13, "#160d05", OUT, 1.8))
    s.append(circ(88, 56, 9.4, P["accent"], OUT, 1.1, 0.55))
    s.append(circ(88, 56, 5.4, "#ffe7c7", OUT, 1.0, 0.95))
    s.append(circ(86, 54, 1.8, "#ffffff", None, 0, 1.0))
    # beam
    s.append(line(100, 52, 122, 32, P["accent"], 2.6, 0.75))
    s.append(line(101, 57, 122, 42, P["accent"], 1.4, 0.45))
    s.append(path("M 52 48 A 8 7 0 0 1 68 48 Z", P["dark"], OUT, 1.2))
    s.append(line(60, 41, 60, 34, P["metal_d"], 1.4))
    s.append(glow_dot(60, 33, 1.4, P["accent"]))
    for i in range(3):
        s.append(rect(38 + i * 8, 62, 5, 10, P["dark"], 1, OUT, 0.9))
    return "".join(s)


@icon("b_ciws_s", "as")
def _(P):
    s = [ground_pad(P)]
    s.append(poly([(22, 96), (30, 80), (98, 80), (106, 96)], "url(#body)", OUT, 1.7))
    s.append(rect(40, 64, 44, 18, "url(#body)", 2.2, OUT, 1.6))
    s.append(rect(43, 66, 38, 3, P["light"], 0.8, None, 0, 0.5))
    # sensor head
    s.append(poly([(46, 64), (52, 54), (72, 54), (78, 64)], P["dark"], OUT, 1.4))
    s.append(rect(54, 57, 16, 4.4, "#14222e", 1, OUT, 0.8))
    s.append(rect(56, 58.2, 12, 2, P["accent"], 0.5, None, 0, 0.9))
    # gatling
    s.append(f'<g transform="rotate(-20 84 70)">'
             + rect(80, 64, 14, 12, P["dark"], 1.5, OUT, 1.2)
             + rect(92, 65.5, 26, 2.4, P["metal_l"], 0.8, OUT, 0.9)
             + rect(92, 68.5, 26, 2.4, P["metal"], 0.8, OUT, 0.9)
             + rect(92, 71.5, 26, 2.4, P["metal_d"], 0.8, OUT, 0.9)
             + rect(116, 64, 5, 11, P["metal_d"], 1, OUT, 1.0)
             + '</g>')
    s.append(circ(40, 74, 8, P["metal_d"], OUT, 1.3))
    s.append(circ(40, 74, 3.2, P["metal_l"], OUT, 0.8))
    for cx in (32, 64, 96):
        s.append(hexagon(cx, 90, 4.4, P["accent"], OUT, 0.9, 0.55))
    return "".join(s)


@icon("b_jam_s", "as")
def _(P):
    s = [ground_pad(P)]
    # base generator box + shelter
    s.append(rect(14, 74, 34, 22, "url(#body)", 2, OUT, 1.7))
    s.append(window_row(19, 80, 2, 9, 7, 5))
    # lattice mast with 3 large jammer panels
    s.append(lattice_mast(P, 72, 96, 26, half=12, segs=4))
    for cx, cy, w, h in [(54, 44, 18, 12), (82, 34, 18, 12), (68, 60, 20, 11)]:
        s.append(rect(cx, cy, w, h, P["main"], 1.6, OUT, 1.3))
        s.append(rect(cx + 2, cy + 2, w - 4, h - 4, P["dark"], 1.0, OUT, 0.8))
        for i in range(3):
            s.append(line(cx + 4 + i * (w - 8) / 2.0, cy + 2.5, cx + 4 + i * (w - 8) / 2.0, cy + h - 2.5, P["accent"], 1.3, 0.9))
    s.append(glow_dot(72, 18, 1.8, P["accent"]))
    # jamming waves
    for r in (10, 16):
        s.append(path(f"M {104 + r} {44 - r * 0.7:.1f} A {r} {r} 0 0 1 {104 + r * 0.7:.1f} {44 + r:.1f}", None, P["accent"], 1.4, 0.75))
        s.append(path(f"M {40 - r} {40 - r * 0.7:.1f} A {r} {r} 0 0 0 {40 - r * 0.7:.1f} {40 + r:.1f}", None, P["accent"], 1.4, 0.75))
    return "".join(s)


# ---------------------------------------------------------------------------
# ProxyForce buildings (desert tan)
# ---------------------------------------------------------------------------
@icon("px_cave", "px")
def _(P):
    s = [ground_pad(P, 8, 96, 112, 10)]
    # rocky hill
    s.append(poly([(8, 96), (16, 66), (34, 42), (60, 30), (86, 38), (106, 58), (120, 96)], "url(#body)", OUT, 1.9))
    s.append(poly([(16, 66), (34, 42), (60, 30), (74, 34), (40, 54), (22, 78)], P["light"], None, 0, 0.4))
    s.append(poly([(86, 38), (106, 58), (120, 96), (98, 96), (90, 62)], P["deeper"], None, 0, 0.5))
    # arched bunker entrance
    s.append(path("M 40 96 L 40 70 Q 40 52 64 48 Q 88 52 88 70 L 88 96 Z", "#0a0c0e", OUT, 1.8))
    s.append(path("M 44 96 L 44 72 Q 44 58 64 54 L 64 96 Z", "#1c160c", None, 0, 0.75))
    # firing slit + interior glow
    s.append(rect(50, 62, 28, 5, P["deeper"], 1, OUT, 1.2))
    s.append(rect(52, 63.4, 24, 2.2, P["accent"], 0.5, None, 0, 0.65))
    s.append(glow_dot(64, 74, 2.0, "#ffb347"))
    # camouflage net over top
    s.append(path("M 30 44 Q 50 32 64 32 Q 82 34 98 46", None, P["deeper"], 2.2, 0.8, dash="4 3"))
    s.append(path("M 36 50 Q 54 40 70 40", None, P["main"], 1.4, 0.7, dash="3 4"))
    # sandbags + crates
    s.append(sandbag_wall(P, 8, 90, 3))
    s.append(sandbag_wall(P, 88, 90, 3))
    s.append(rect(96, 76, 14, 12, P["dark"], 1.2, OUT, 1.2))
    s.append(line(98, 80, 108, 80, P["deeper"], 0.9))
    # antenna + flag
    s.append(line(60, 30, 60, 10, P["metal_d"], 1.8))
    s.append(poly([(61, 11), (82, 16), (61, 24)], P["accent"], OUT, 0.9))
    return "".join(s)


@icon("px_gen", "px")
def _(P):
    s = [ground_pad(P)]
    # skid-mounted diesel genset housing
    s.append(rect(10, 90, 76, 6, P["metal_d"], 1.4, OUT, 1.3))
    s.append(rect(14, 58, 68, 32, "url(#body)", 2.2, OUT, 1.8))
    s.append(rect(16, 60, 64, 2.6, P["light"], 0.8, None, 0, 0.5))
    s.append(poly([(14, 80), (82, 80), (82, 90), (14, 90)], P["deeper"], None, 0, 0.4))
    # louver vents
    for i in range(4):
        s.append(rect(20, 66 + i * 5, 24, 3, P["dark"], 0.8, OUT, 0.8))
    # control panel with gauges
    s.append(rect(50, 64, 26, 20, P["dark"], 1.4, OUT, 1.2))
    s.append(circ(57, 71, 3.2, "#14222e", OUT, 0.9))
    s.append(circ(57, 71, 1.4, P["accent"], None, 0, 0.9))
    s.append(circ(66, 71, 3.2, "#14222e", OUT, 0.9))
    s.append(circ(66, 71, 1.4, "#ff8f4d", None, 0, 0.9))
    s.append(rect(54, 77, 18, 2.4, P["metal_l"], 0.5, None, 0, 0.7))
    # exhaust stack + muffler
    s.append(rect(70, 40, 6, 20, P["metal_d"], 1.2, OUT, 1.2))
    s.append(rect(64, 38, 18, 6, P["metal"], 2.2, OUT, 1.2))
    s.append(steam(73, 36, 0.6))
    # fuel drums + cables
    for i in range(2):
        dx = 90 + i * 15
        s.append(rect(dx, 70, 13, 22, "url(#body)", 2.2, OUT, 1.4))
        s.append(ell(dx + 6.5, 70, 6.5, 2, P["light"], None, 0, 0.4))
        s.append(line(dx + 1, 78, dx + 12, 78, P["deeper"], 1.0, 0.8))
        s.append(line(dx + 1, 84, dx + 12, 84, P["deeper"], 1.0, 0.8))
    s.append(path("M 82 84 Q 88 90 90 86", None, P["metal_d"], 2.0))
    return "".join(s)


@icon("px_cache", "px")
def _(P):
    s = [ground_pad(P)]
    # stacked weapon crates
    s.append(rect(10, 70, 34, 24, "url(#body)", 1.8, OUT, 1.7))
    s.append(rect(12, 72, 30, 2.4, P["light"], 0.8, None, 0, 0.5))
    s.append(line(10, 80, 44, 80, P["deeper"], 1.1))
    s.append(rect(18, 84, 8, 4, P["metal_l"], 0.8, OUT, 0.8))
    s.append(rect(46, 78, 28, 18, "url(#body)", 1.8, OUT, 1.6))
    s.append(line(46, 86, 74, 86, P["deeper"], 1.1))
    s.append(rect(52, 82, 8, 3, P["metal_l"], 0.8, OUT, 0.7))
    # tarp-covered pile
    s.append(path("M 78 96 L 80 74 Q 90 62 104 66 Q 114 70 114 96 Z", P["dark"], OUT, 1.7))
    s.append(path("M 84 74 Q 92 68 100 70", None, P["main"], 1.4, 0.7))
    s.append(path("M 86 96 L 86 80 M 98 96 L 98 76", None, P["deeper"], 1.1, 0.8))
    # leaning RPG tubes + rifles
    s.append(line(30, 68, 46, 34, P["metal_d"], 4.2))
    s.append(line(30, 68, 46, 34, P["metal_l"], 1.4, 0.55))
    s.append(poly([(46, 34), (54, 28), (50, 40)], P["main"], OUT, 1.0))
    s.append(line(22, 68, 38, 38, P["metal_d"], 3.4))
    s.append(poly([(38, 38), (46, 33), (42, 44)], P["main"], OUT, 0.9))
    # rifle leaning on crate
    s.append(line(60, 78, 78, 46, P["metal_d"], 2.6))
    s.append(line(64, 72, 72, 58, P["metal_l"], 1.6))
    s.append(rect(57, 74, 8, 6, P["dark"], 1.0, OUT, 0.8))
    # ammo boxes
    for i in range(2):
        s.append(rect(16 + i * 12, 90, 11, 7, P["dark"], 1.0, OUT, 1.0))
    return "".join(s)


@icon("px_dshop", "px")
def _(P):
    s = [ground_pad(P)]
    # corrugated shed with open front
    s.append(rect(14, 58, 82, 38, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(10, 58), (30, 40), (96, 40), (104, 58)], P["dark"], OUT, 1.7))
    s.append(poly([(14, 56), (32, 42), (94, 42)], P["light"], None, 0, 0.35))
    for i in range(5):
        s.append(line(26 + i * 16, 43, 24 + i * 16, 56, P["deeper"], 1.0, 0.7))
    # open bay interior
    s.append(rect(22, 64, 64, 32, "#0b0c0a", 1.4, OUT, 1.4))
    # workbench with quad drone under assembly
    s.append(rect(26, 84, 56, 6, P["metal_d"], 1.2, OUT, 1.1))
    s.append(line(30, 90, 30, 96, P["metal_d"], 2.2))
    s.append(line(78, 90, 78, 96, P["metal_d"], 2.2))
    s.append(line(46, 76, 62, 76, P["metal_d"], 2.2))
    s.append(line(54, 70, 54, 82, P["metal_d"], 2.2))
    for dx, dy in [(44, 68), (64, 68), (44, 82), (64, 82)]:
        s.append(circ(dx, dy, 4.6, "none", P["metal_l"], 1.4))
        s.append(line(dx - 4, dy, dx + 4, dy, P["metal_l"], 1.0))
    s.append(rect(50, 72, 8, 8, P["main"], 1.4, OUT, 1.1))
    s.append(circ(54, 76, 2.0, "#7fe3ff", None, 0, 0.9))
    # shelves with parts at right
    for i in range(3):
        s.append(line(92, 66 + i * 9, 92, 70 + i * 9, P["metal_d"], 1.8))
        s.append(rect(86, 68 + i * 9, 14, 4, P["dark"], 0.8, OUT, 0.9))
    s.append(circ(96, 66, 1.4, P["accent"], None, 0, 0.85))
    # hanging lamp + antenna
    s.append(line(54, 64, 54, 68, P["metal_d"], 1.2))
    s.append(glow_dot(54, 69, 1.6, "#ffd36b"))
    s.append(line(100, 40, 104, 20, P["metal_d"], 1.5))
    s.append(glow_dot(104, 19, 1.4, P["accent"]))
    return "".join(s)


@icon("px_garage", "px")
def _(P):
    s = [ground_pad(P)]
    # corrugated garage building
    s.append(rect(10, 54, 90, 42, "url(#body)", 2, OUT, 1.8))
    s.append(poly([(6, 54), (28, 38), (96, 38), (104, 54)], P["dark"], OUT, 1.7))
    for i in range(6):
        s.append(line(20 + i * 14, 40, 18 + i * 14, 54, P["deeper"], 1.0, 0.7))
    # open roller door showing pickup inside
    s.append(rect(24, 64, 60, 32, "#0b0c0a", 1.4, OUT, 1.4))
    # pickup front inside bay
    s.append(poly([(34, 80), (66, 80), (74, 74), (80, 78), (80, 88), (34, 88)], P["main"], OUT, 1.3))
    s.append(poly([(46, 80), (58, 72), (70, 74), (66, 80)], P["dark"], OUT, 1.1))
    s.append(rect(60, 74, 12, 5, "#9fd8f2", 1, OUT, 0.8, 0.85))
    s.append(circ(42, 88, 5.4, "#15181c", OUT, 1.2))
    s.append(circ(42, 88, 2.2, P["metal_l"], OUT, 0.8))
    s.append(circ(70, 88, 5.4, "#15181c", OUT, 1.2))
    s.append(circ(70, 88, 2.2, P["metal_l"], OUT, 0.8))
    # rolled-up door slats
    for i in range(3):
        s.append(line(24, 64 + i * 3, 84, 64 + i * 3, P["metal_d"], 1.6, 0.9))
    # tire stack + tool board outside
    for i in range(3):
        s.append(ell(98, 92 - i * 5.2, 7.4, 3.2, "#15181c", OUT, 1.1))
        s.append(ell(98, 92 - i * 5.2, 3.2, 1.4, P["deeper"], None, 0))
    s.append(rect(86, 60, 16, 14, P["dark"], 1.2, OUT, 1.1))
    s.append(line(89, 64, 99, 64, P["metal_l"], 1.2, 0.8))
    s.append(line(89, 68, 97, 68, P["metal_l"], 1.2, 0.8))
    return "".join(s)


@icon("px_snest", "px")
def _(P):
    s = [ground_pad(P)]
    # sandbag hide (U-shaped wall)
    s.append(sandbag_wall(P, 14, 92, 5))
    s.append(sandbag_wall(P, 22, 82, 4))
    # camo netting overhead
    s.append(path("M 20 70 Q 42 50 66 56 Q 86 60 102 76", None, P["deeper"], 2.4, 0.85, dash="5 4"))
    s.append(path("M 28 76 Q 48 60 70 64", None, P["main"], 1.6, 0.7, dash="3 4"))
    s.append(line(34, 64, 34, 44, P["metal_d"], 1.8))
    s.append(line(88, 70, 88, 48, P["metal_d"], 1.8))
    s.append(line(34, 44, 88, 48, P["deeper"], 1.8, 0.85))
    # sniper rifle aimed right over the wall
    s.append(line(36, 74, 114, 58, P["metal_d"], 3.4))
    s.append(line(36, 74, 114, 58, P["metal_l"], 1.2, 0.6))
    s.append(rect(110, 55, 6, 5, P["metal_d"], 1.0, OUT, 0.9))
    s.append(rect(58, 62, 22, 6, P["metal_d"], 1.4, OUT, 1.1))
    s.append(circ(80, 65, 2.4, "#7fe3ff", OUT, 0.8))
    s.append(poly([(30, 72), (46, 70), (48, 80), (32, 84)], P["dark"], OUT, 1.3))
    s.append(line(90, 62, 84, 80, P["metal_d"], 1.6))
    s.append(line(90, 62, 96, 80, P["metal_d"], 1.6))
    # ammo box + range card
    s.append(rect(62, 88, 14, 8, P["dark"], 1.0, OUT, 1.0))
    s.append(rect(92, 78, 12, 14, P["dark"], 1.2, OUT, 1.1))
    s.append(line(95, 82, 101, 82, P["hi"], 1.0, 0.8))
    s.append(line(95, 86, 99, 86, P["hi"], 1.0, 0.8))
    return "".join(s)


@icon("px_ied", "px")
def _(P):
    s = [ground_pad(P)]
    # roadside dirt mound
    s.append(path("M 10 96 Q 26 74 64 72 Q 102 74 118 96 Z", P["dark"], OUT, 1.8))
    s.append(path("M 22 90 Q 38 78 64 78", None, P["main"], 1.4, 0.6))
    # buried charge with exposed casing
    s.append(rect(46, 66, 36, 22, "url(#body)", 2, OUT, 1.6))
    s.append(rect(48, 68, 32, 2.4, P["light"], 0.8, None, 0, 0.5))
    s.append(rect(52, 74, 24, 8, P["dark"], 1.2, OUT, 1.0))
    s.append(circ(58, 78, 1.4, P["accent"], None, 0, 0.9))
    s.append(rect(64, 76, 8, 2, "#ff5d4d", 0.6, None, 0, 0.9))
    # wires leading to detonator
    s.append(path("M 46 70 Q 32 58 26 64", None, P["metal_l"], 1.8))
    s.append(path("M 82 70 Q 96 58 102 64", None, "#ff5d4d", 1.8))
    s.append(path("M 82 78 Q 98 82 102 74", None, P["metal_l"], 1.6))
    # detonator phone / remote
    s.append(rect(96, 58, 14, 22, P["metal_d"], 1.8, OUT, 1.4))
    s.append(rect(99, 61, 8, 7, "#14222e", 0.8, OUT, 0.8))
    s.append(rect(100, 63, 6, 2, P["accent"], 0.4, None, 0, 0.85))
    for r in range(3):
        for c in range(2):
            s.append(circ(100.5 + c * 5, 72 + r * 2.6, 1.0, P["metal_l"], None, 0))
    # pressure plate + warning stake
    s.append(rect(16, 82, 18, 5, P["metal_d"], 1.2, OUT, 1.0))
    s.append(line(24, 86, 20, 66, P["metal_d"], 2.0))
    s.append(poly([(20, 62), (34, 66), (20, 72)], P["accent"], OUT, 0.9))
    # blast flash hint
    s.append(poly([(64, 50), (68, 60), (78, 54), (70, 64), (80, 68), (68, 68), (64, 72), (60, 68), (48, 68), (58, 64), (50, 54), (60, 60)], P["accent"], OUT, 0.9, 0.85))
    s.append(glow_dot(64, 62, 1.6, "#ffffff"))
    return "".join(s)


@icon("px_manpad", "px")
def _(P):
    s = [ground_pad(P)]
    # sandbagged pit
    s.append(sandbag_wall(P, 12, 92, 5))
    s.append(sandbag_wall(P, 28, 82, 3))
    # tripod launcher
    s.append(line(68, 94, 46, 68, P["metal_d"], 3.0))
    s.append(line(68, 94, 90, 68, P["metal_d"], 3.0))
    s.append(line(68, 94, 68, 64, P["metal_d"], 3.0))
    s.append(circ(68, 66, 4.4, P["metal"], OUT, 1.2))
    # launch tube angled up-right
    s.append(f'<g transform="rotate(-34 68 60)">'
             + rect(34, 54, 62, 12, P["dark"], 2.4, OUT, 1.6)
             + rect(36, 56, 58, 2.8, P["main"], 0.8, None, 0, 0.85)
             + rect(92, 51, 8, 18, P["metal_d"], 1.4, OUT, 1.2)
             + poly([(100, 55), (118, 60), (100, 65)], "url(#body)", OUT, 1.4)
             + line(104, 57.5, 112, 59.5, P["hi"], 1.2, 0.8)
             + rect(28, 50, 7, 20, P["metal_d"], 1.4, OUT, 1.2)
             + rect(58, 47, 12, 8, P["metal_d"], 1.2, OUT, 1.0)
             + line(64, 47, 64, 55, P["accent"], 1.2, 0.85)
             + '</g>')
    # ammo crate + spare missile
    s.append(rect(96, 82, 18, 12, P["dark"], 1.2, OUT, 1.2))
    s.append(line(98, 86, 112, 86, P["deeper"], 0.9))
    s.append(rect(14, 78, 26, 7, P["metal_d"], 2, OUT, 1.1))
    s.append(poly([(40, 78), (48, 81.5), (40, 85)], P["main"], OUT, 0.9))
    return "".join(s)


@icon("px_scan", "px")
def _(P):
    s = [ground_pad(P)]
    # small shelter / generator box
    s.append(rect(12, 74, 28, 22, "url(#body)", 2, OUT, 1.7))
    s.append(window_row(17, 80, 2, 7, 6, 4))
    s.append(line(26, 74, 26, 62, P["metal_d"], 1.4))
    s.append(glow_dot(26, 61, 1.4, "#ff5d4d"))
    # tripod mast
    s.append(line(78, 96, 62, 74, P["metal_d"], 2.8))
    s.append(line(78, 96, 94, 74, P["metal_d"], 2.8))
    s.append(line(78, 96, 78, 60, P["metal_d"], 3.2))
    # parabolic dish with ribs and feed horn
    s.append(f'<g transform="rotate(-20 78 46)">'
             + path("M 40 34 Q 78 76 116 34 Q 78 56 40 34 Z", "url(#body)", OUT, 1.7)
             + path("M 48 38 Q 78 61 108 38", None, P["light"], 1.2, 0.55)
             + path("M 60 46 L 78 40 M 96 46 L 78 40", None, P["deeper"], 1.1, 0.75)
             + line(78, 54, 78, 24, P["metal_d"], 2.0)
             + circ(78, 22, 2.8, P["accent"], OUT, 0.9)
             + '</g>')
    s.append(circ(78, 58, 4.8, P["metal"], OUT, 1.2))
    # cables to generator
    s.append(path("M 40 90 Q 56 94 68 90", None, P["metal_d"], 2.0))
    # radar wave arcs
    for r in (8, 14):
        s.append(path(f"M {94 + r * 0.6:.1f} {34 - r * 0.8:.1f} A {r} {r} 0 0 1 {100 + r * 0.2:.1f} {40 + r * 0.3:.1f}", None, P["accent"], 1.3, 0.7))
    return "".join(s)


# ---------------------------------------------------------------------------
# Support powers, faction emblems, branding
# ---------------------------------------------------------------------------
@icon("p_emp", "ip")
def _(P):
    s = []
    # pulse rings
    for r, op in ((46, 0.25), (36, 0.4), (26, 0.6)):
        s.append(circ(64, 62, r, "none", P["accent"], 1.6, op))
    # EMP warhead body angled
    s.append(f'<g transform="rotate(-28 64 64)">'
             + rect(30, 54, 56, 18, "url(#body)", 4, OUT, 1.8)
             + rect(32, 56, 52, 3.2, P["light"], 0.8, None, 0, 0.55)
             + poly([(86, 54), (108, 63), (86, 72)], "url(#body)", OUT, 1.6)
             + rect(52, 52, 6, 22, P["dark"], 1.2, OUT, 1.1)
             + rect(70, 52, 5, 22, P["dark"], 1.2, OUT, 1.1)
             + poly([(30, 54), (20, 46), (38, 54)], P["dark"], OUT, 1.2)
             + poly([(30, 72), (20, 80), (38, 72)], P["dark"], OUT, 1.2)
             + '</g>')
    # lightning arcs
    s.append(poly([(72, 14), (56, 38), (66, 37), (58, 58), (82, 30), (70, 31)], P["accent"], OUT, 1.2))
    s.append(poly([(26, 78), (14, 92), (22, 91), (14, 108), (34, 88), (25, 89)], P["accent"], OUT, 1.1))
    s.append(glow_dot(64, 62, 2.4, "#ffffff"))
    return "".join(s)


@icon("p_recon", "ip")
def _(P):
    s = []
    # radar scope screen
    s.append(circ(64, 64, 44, "#0a1620", OUT, 2.0))
    s.append(circ(64, 64, 44, "none", P["accent"], 1.6, 0.7))
    for r in (30, 16):
        s.append(circ(64, 64, r, "none", P["accent"], 1.0, 0.35))
    s.append(line(20, 64, 108, 64, P["accent"], 1.0, 0.35))
    s.append(line(64, 20, 64, 108, P["accent"], 1.0, 0.35))
    # sweep sector
    s.append(path("M 64 64 L 98 30 A 44 44 0 0 1 106 54 Z", P["accent"], None, 0, 0.22))
    s.append(line(64, 64, 98, 30, P["accent"], 2.2, 0.85))
    # contacts
    s.append(glow_dot(80, 46, 2.2, "#7fe3ff"))
    s.append(glow_dot(46, 78, 1.8, "#ffb347"))
    s.append(glow_dot(88, 74, 1.6, P["accent"]))
    # small UAV silhouette overlay
    s.append(poly([(54, 50), (64, 44), (74, 50), (66, 52), (66, 60), (62, 60), (62, 52)], P["light"], OUT, 1.0))
    return "".join(s)


@icon("f_0", "ip")
def _(P):
    s = []
    # shield
    s.append(poly([(64, 10), (106, 26), (102, 78), (64, 112), (26, 78), (22, 26)], "url(#body)", OUT, 2.0))
    s.append(poly([(64, 16), (100, 30), (96, 76), (64, 104)], P["light"], None, 0, 0.22))
    s.append(poly([(64, 16), (28, 30), (32, 76), (64, 104)], P["deeper"], None, 0, 0.35))
    s.append(poly([(64, 10), (106, 26), (102, 78), (64, 112), (26, 78), (22, 26)], "none", P["accent"], 1.8, 0.85))
    # tank silhouette inside
    s.append(rect(34, 64, 60, 12, P["dark"], 2, OUT, 1.4))
    s.append(poly([(40, 64), (46, 50), (66, 50), (74, 64)], P["main"], OUT, 1.3))
    s.append(line(74, 55, 102, 49, P["metal_l"], 3.2))
    s.append(line(74, 55, 102, 49, P["metal_d"], 1.0, 0.6))
    for wx in (40, 50, 60, 70, 80):
        s.append(circ(wx, 78, 4.2, "#15181c", OUT, 1.0))
    # star + chevron
    s.append(poly([(64, 22), (67.5, 30), (76, 30), (69, 35), (72, 43), (64, 38), (56, 43), (59, 35), (52, 30), (60.5, 30)], P["accent"], OUT, 0.9))
    s.append(path("M 36 90 L 64 98 L 92 90", None, P["accent"], 2.0, 0.8))
    return "".join(s)


@icon("f_1", "as")
def _(P):
    s = []
    # hex frame
    s.append(hexagon(64, 62, 48, "url(#body)", OUT, 2.0))
    s.append(hexagon(64, 62, 42, P["deeper"], P["accent"], 1.6, 0.9))
    s.append(hexagon(64, 62, 40, "none", P["light"], 1.0, 0.35))
    # circuit traces
    for d in ["M 64 28 L 64 42", "M 38 46 L 52 52", "M 90 46 L 76 52", "M 40 80 L 54 72", "M 88 80 L 74 72"]:
        s.append(path(d, None, P["accent"], 1.4, 0.7))
    # central swarm drone (large)
    s.append(line(64, 62, 44, 48, P["metal_d"], 2.6))
    s.append(line(64, 62, 84, 48, P["metal_d"], 2.6))
    s.append(line(64, 62, 44, 76, P["metal_d"], 2.6))
    s.append(line(64, 62, 84, 76, P["metal_d"], 2.6))
    for dx, dy in [(44, 48), (84, 48), (44, 76), (84, 76)]:
        s.append(ell(dx, dy, 9, 3, P["accent"], None, 0, 0.3))
        s.append(ell(dx, dy, 9, 3, "none", P["accent"], 1.1, 0.8))
        s.append(circ(dx, dy, 2.4, P["light"], OUT, 0.8))
    s.append(poly([(56, 56), (72, 56), (76, 64), (68, 72), (60, 72), (52, 64)], "url(#body)", OUT, 1.4))
    s.append(circ(64, 64, 3.4, "#7fe3ff", OUT, 0.9))
    # small trailing drones
    for dx, dy in [(48, 34), (82, 32)]:
        s.append(line(dx - 4, dy, dx + 4, dy, P["accent"], 1.6))
        s.append(line(dx, dy - 4, dx, dy + 4, P["accent"], 1.6))
        s.append(circ(dx, dy, 1.6, P["light"], None, 0))
    return "".join(s)


@icon("f_2", "px")
def _(P):
    s = []
    # rough shield
    s.append(poly([(64, 10), (104, 28), (100, 80), (64, 114), (28, 80), (24, 28)], "url(#body)", OUT, 2.0))
    s.append(poly([(64, 16), (98, 32), (94, 78), (64, 106)], P["light"], None, 0, 0.22))
    s.append(poly([(64, 16), (30, 32), (34, 78), (64, 106)], P["deeper"], None, 0, 0.35))
    s.append(poly([(64, 10), (104, 28), (100, 80), (64, 114), (28, 80), (24, 28)], "none", P["accent"], 1.8, 0.85))
    # crossed rifles
    for flip in (1, -1):
        x1, y1, x2, y2 = 34, 84, 94, 44
        if flip == -1:
            x1, x2 = 128 - x1, 128 - x2
        s.append(line(x1, y1, x2, y2, P["metal_d"], 4.4))
        s.append(line(x1, y1, x2, y2, P["metal_l"], 1.4, 0.55))
        # stock
        s.append(rect(min(x1, x1 + (8 if flip == 1 else -8)), 80, 10, 7, P["dark"], 1.2, OUT, 1.0))
        # magazine
        mx = (x1 + x2) / 2 + (6 if flip == 1 else -6)
        s.append(poly([(mx, (y1 + y2) / 2 - 2), (mx + 6, (y1 + y2) / 2 + 2), (mx + 2, (y1 + y2) / 2 + 12), (mx - 4, (y1 + y2) / 2 + 8)], P["metal_d"], OUT, 1.0))
    # star
    s.append(poly([(64, 36), (68, 48), (81, 48), (71, 56), (75, 69), (64, 61), (53, 69), (57, 56), (47, 48), (60, 48)], P["accent"], OUT, 1.1))
    s.append(path("M 36 94 L 64 102 L 92 94", None, P["accent"], 2.0, 0.8))
    return "".join(s)


@icon("logo", "ip")
def _(P):
    s = []
    # outer hex ring
    s.append(hexagon(64, 62, 50, "none", P["accent"], 2.2, 0.9))
    s.append(hexagon(64, 62, 42, P["deeper"], P["main"], 1.8, 0.9))
    # chevron mountain + tank
    s.append(poly([(64, 20), (100, 80), (84, 80), (64, 46), (44, 80), (28, 80)], P["main"], OUT, 1.8))
    s.append(poly([(64, 20), (100, 80), (92, 80), (64, 34)], P["light"], None, 0, 0.4))
    s.append(rect(40, 74, 48, 10, P["dark"], 1.8, OUT, 1.4))
    s.append(poly([(46, 74), (52, 62), (68, 62), (76, 74)], P["main"], OUT, 1.3))
    s.append(line(76, 66, 102, 60, P["metal_l"], 3.2))
    for wx in (46, 56, 66, 76):
        s.append(circ(wx, 84, 3.8, "#15181c", OUT, 1.0))
    s.append(glow_dot(64, 88, 1.6, P["accent"]))
    return "".join(s)


@icon("app_icon", "ip")
def _(P):
    s = [circ(64, 62, 54, P["deeper"], P["accent"], 2.2, 0.95)]
    s.append(hexagon(64, 62, 46, "none", P["accent"], 2.0, 0.7))
    s.append(poly([(64, 18), (102, 82), (86, 82), (64, 44), (42, 82), (26, 82)], "url(#body)", OUT, 2.0))
    s.append(rect(38, 76, 52, 11, P["dark"], 2, OUT, 1.6))
    s.append(poly([(44, 76), (51, 62), (69, 62), (78, 76)], P["main"], OUT, 1.4))
    s.append(line(78, 67, 106, 61, P["metal_l"], 3.4))
    for wx in (45, 56, 67, 78):
        s.append(circ(wx, 87, 4.2, "#15181c", OUT, 1.1))
    s.append(glow_dot(64, 34, 2.2, P["accent"]))
    return "".join(s)


def build_all():
    for key, (style, fn) in sorted(ICONS.items()):
        P = PAL[style]
        svg = wrap_svg(fn(P), P, style)
        (SVG_DIR / f"{key}.svg").write_text(svg, encoding="utf-8")
        png_bytes = resvg_py.svg_to_bytes(svg_string=svg, width=384, height=384)
        pil = Image.open(io.BytesIO(png_bytes)).convert("RGBA").resize((128, 128), Image.LANCZOS)
        pil.save(PNG_DIR / f"{key}.png")
    print(f"Generated {len(ICONS)} tactical SVG icons and PNGs.")


if __name__ == "__main__":
    build_all()
