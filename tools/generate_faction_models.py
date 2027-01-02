#!/usr/bin/env python3
"""
Original detailed low-poly military equipment GLB models (ProxyForce set).

Builds recognisable real-world equipment shapes — technical pickups, motorbike
scout, FPV/delta drones, infantry weapons teams, Scud TEL, bunkers, workshops,
sheds — from geometric primitives with realistic faction materials and exports
glTF 2.0 binary (.glb) into assets/models/units/ and assets/models/buildings/
keyed by the unit/building icon key so the runtime GltfModelRegistry binds them
automatically (falling back to procedural models when absent).

Forward is -Z (Bevy convention), up is +Y, ground at y = 0, units are roughly
1.3-2.6 world units long (one map cell = 1.0 unit).

Requires only the Python standard library (reuses the GLB writer in
tools/generate_models_glb.py).
"""
from __future__ import annotations

import importlib.util
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
_spec = importlib.util.spec_from_file_location("glb_base", ROOT / "tools" / "generate_models_glb.py")
glb_base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(glb_base)
Builder = glb_base.Builder

UNITS_DIR = ROOT / "assets" / "models" / "units"
BUILDINGS_DIR = ROOT / "assets" / "models" / "buildings"
UNITS_DIR.mkdir(parents=True, exist_ok=True)
BUILDINGS_DIR.mkdir(parents=True, exist_ok=True)

# Linear-space PBR colours (glTF baseColorFactor is linear).
TAN = [0.44, 0.31, 0.12, 1.0]
TAN_DK = [0.21, 0.14, 0.05, 1.0]
OLIVE = [0.14, 0.15, 0.06, 1.0]
OLIVE_DK = [0.07, 0.075, 0.03, 1.0]
GUNMETAL = [0.055, 0.06, 0.065, 1.0]
STEEL = [0.16, 0.17, 0.18, 1.0]
RUBBER = [0.018, 0.018, 0.02, 1.0]
GLASS = [0.05, 0.11, 0.15, 1.0]
AMBER = [0.95, 0.42, 0.08, 1.0]
SAND = [0.55, 0.44, 0.24, 1.0]
CONCRETE = [0.20, 0.19, 0.16, 1.0]
CONCRETE_DK = [0.10, 0.095, 0.08, 1.0]
WOOD = [0.17, 0.11, 0.05, 1.0]
RUST = [0.23, 0.10, 0.05, 1.0]
LAMP = [1.0, 0.72, 0.25, 1.0]

PX_MATS = [
    {"name": "tan_paint", "color": TAN, "metal": 0.25, "rough": 0.65},
    {"name": "tan_dark", "color": TAN_DK, "metal": 0.30, "rough": 0.60},
    {"name": "olive_paint", "color": OLIVE, "metal": 0.25, "rough": 0.68},
    {"name": "olive_dark", "color": OLIVE_DK, "metal": 0.30, "rough": 0.62},
    {"name": "gunmetal", "color": GUNMETAL, "metal": 0.70, "rough": 0.38},
    {"name": "steel", "color": STEEL, "metal": 0.65, "rough": 0.42},
    {"name": "rubber", "color": RUBBER, "metal": 0.05, "rough": 0.92},
    {"name": "glass", "color": GLASS, "metal": 0.30, "rough": 0.18},
    {"name": "accent", "color": AMBER, "emissive": AMBER, "metal": 0.20, "rough": 0.30},
    {"name": "sand", "color": SAND, "metal": 0.10, "rough": 0.85},
    {"name": "concrete", "color": CONCRETE, "metal": 0.05, "rough": 0.90},
    {"name": "concrete_dark", "color": CONCRETE_DK, "metal": 0.05, "rough": 0.92},
    {"name": "wood", "color": WOOD, "metal": 0.05, "rough": 0.88},
    {"name": "rust", "color": RUST, "metal": 0.25, "rough": 0.80},
    {"name": "lamp", "color": LAMP, "emissive": LAMP, "metal": 0.10, "rough": 0.30},
]
TAN_M, TAN_DK_M, OLIVE_M, OLIVE_DK_M, GUN_M, STEEL_M, RUBBER_M, GLASS_M, ACCENT_M, SAND_M, CONC_M, CONC_DK_M, WOOD_M, RUST_M, LAMP_M = range(15)
# IronPact palette indices (olive drab hulls, slate/charcoal detail parts).
IP_OLIVE, IP_OLIVE_DK, IP_SLATE, IP_CHAR = 0, 1, 2, 3


IP_MATS = [
    {"name": "olive_paint", "color": [0.165, 0.205, 0.07, 1.0], "metal": 0.25, "rough": 0.66},
    {"name": "olive_dark", "color": [0.08, 0.10, 0.035, 1.0], "metal": 0.30, "rough": 0.62},
    {"name": "slate_paint", "color": [0.10, 0.12, 0.14, 1.0], "metal": 0.30, "rough": 0.58},
    {"name": "charcoal", "color": [0.03, 0.035, 0.04, 1.0], "metal": 0.35, "rough": 0.60},
    {"name": "gunmetal", "color": GUNMETAL, "metal": 0.70, "rough": 0.38},
    {"name": "steel", "color": STEEL, "metal": 0.65, "rough": 0.42},
    {"name": "rubber", "color": RUBBER, "metal": 0.05, "rough": 0.92},
    {"name": "glass", "color": [0.04, 0.09, 0.13, 1.0], "metal": 0.30, "rough": 0.18},
    {"name": "accent", "color": [0.08, 0.55, 1.0, 1.0], "emissive": [0.08, 0.55, 1.0], "metal": 0.20, "rough": 0.30},
    {"name": "sand", "color": [0.36, 0.32, 0.18, 1.0], "metal": 0.10, "rough": 0.85},
    {"name": "concrete", "color": [0.25, 0.26, 0.27, 1.0], "metal": 0.05, "rough": 0.90},
    {"name": "concrete_dark", "color": [0.115, 0.12, 0.125, 1.0], "metal": 0.05, "rough": 0.92},
    {"name": "wood", "color": WOOD, "metal": 0.05, "rough": 0.88},
    {"name": "rust", "color": RUST, "metal": 0.25, "rough": 0.80},
    {"name": "lamp", "color": LAMP, "emissive": LAMP, "metal": 0.10, "rough": 0.30},
]

AS_MATS = [
    {"name": "graphite", "color": [0.095, 0.09, 0.085, 1.0], "metal": 0.35, "rough": 0.55},
    {"name": "graphite_dark", "color": [0.048, 0.045, 0.042, 1.0], "metal": 0.40, "rough": 0.55},
    {"name": "amber_paint", "color": [0.62, 0.26, 0.05, 1.0], "metal": 0.30, "rough": 0.50},
    {"name": "charcoal", "color": [0.022, 0.022, 0.024, 1.0], "metal": 0.45, "rough": 0.50},
    {"name": "gunmetal", "color": GUNMETAL, "metal": 0.70, "rough": 0.38},
    {"name": "steel", "color": STEEL, "metal": 0.65, "rough": 0.42},
    {"name": "rubber", "color": RUBBER, "metal": 0.05, "rough": 0.92},
    {"name": "glass", "color": [0.05, 0.11, 0.15, 1.0], "metal": 0.30, "rough": 0.18},
    {"name": "accent", "color": [1.0, 0.42, 0.06, 1.0], "emissive": [1.0, 0.42, 0.06], "metal": 0.20, "rough": 0.30},
    {"name": "sand", "color": [0.18, 0.15, 0.10, 1.0], "metal": 0.10, "rough": 0.85},
    {"name": "concrete", "color": [0.17, 0.165, 0.16, 1.0], "metal": 0.10, "rough": 0.88},
    {"name": "concrete_dark", "color": [0.062, 0.06, 0.057, 1.0], "metal": 0.10, "rough": 0.90},
    {"name": "wood", "color": WOOD, "metal": 0.05, "rough": 0.88},
    {"name": "rust", "color": [0.20, 0.09, 0.04, 1.0], "metal": 0.30, "rough": 0.78},
    {"name": "lamp", "color": LAMP, "emissive": LAMP, "metal": 0.10, "rough": 0.30},
]

PALETTES = {"px": PX_MATS, "ip": IP_MATS, "as": AS_MATS}


def new(name, pal="px"):
    return Builder(name, PALETTES[pal])


def wheels(b, xs, zs, r=0.20, w=0.14, y=None):
    y = y if y is not None else r
    for x in xs:
        for z in zs:
            b.cyl((x, y, z), r, r, w, rot=(0, 0, math.pi / 2), seg=12, mat=RUBBER_M)
            b.cyl((x, y, z), r * 0.55, r * 0.55, w + 0.02, rot=(0, 0, math.pi / 2), seg=10, mat=GUN_M)
            b.cyl((x, y, z), r * 0.22, r * 0.22, w + 0.04, rot=(0, 0, math.pi / 2), seg=8, mat=STEEL_M)


def pickup_base(b, z_shift=0.0, cab=True):
    """Pickup truck: forward = -Z. Total length ~1.95, width ~0.88, roof ~0.95."""
    # ladder frame + lower body
    b.box((0, 0.30, 0.0), (0.80, 0.14, 1.92), mat=GUN_M)
    b.box((0, 0.46, 0.0), (0.86, 0.22, 1.86), mat=TAN_M)
    # hood (front)
    b.box((0, 0.62, -0.66), (0.78, 0.10, 0.52), mat=TAN_M)
    b.box((0, 0.665, -0.70), (0.70, 0.02, 0.42), mat=TAN_DK_M)
    # grille + bumper + headlights
    b.box((0, 0.46, -0.95), (0.74, 0.14, 0.05), mat=GUN_M)
    b.box((0, 0.34, -0.99), (0.86, 0.09, 0.08), mat=STEEL_M)
    for x in (-0.30, 0.30):
        b.box((x, 0.60, -0.935), (0.13, 0.08, 0.03), mat=ACCENT_M)
    # cab
    b.box((0, 0.74, -0.22), (0.80, 0.36, 0.64), mat=TAN_M)
    b.box((0, 0.925, -0.22), (0.72, 0.03, 0.56), mat=TAN_DK_M)
    # windshield (slanted) + side windows
    b.box((0, 0.80, -0.545), (0.72, 0.26, 0.035), rot=(0.32, 0, 0), mat=GLASS_M)
    for x in (-0.405, 0.405):
        b.box((x, 0.80, -0.24), (0.025, 0.20, 0.44), mat=GLASS_M)
        b.box((x * 1.12, 0.78, -0.50), (0.10, 0.05, 0.03), mat=GUN_M)  # mirror
    # doors seam / handles
    for x in (-0.435, 0.435):
        b.box((x, 0.58, -0.22), (0.012, 0.02, 0.44), mat=TAN_DK_M)
    # bed walls (rear) + tailgate
    b.box((0, 0.62, 0.56), (0.86, 0.10, 0.74), mat=TAN_DK_M)  # bed floor rim shadow
    for x in (-0.41, 0.41):
        b.box((x, 0.64, 0.56), (0.06, 0.20, 0.76), mat=TAN_M)
    b.box((0, 0.64, 0.93), (0.86, 0.20, 0.05), mat=TAN_M)
    b.box((0, 0.74, 0.93), (0.80, 0.03, 0.055), mat=TAN_DK_M)
    # wheel arches + wheels
    wheels(b, (-0.46, 0.46), (-0.60, 0.62), r=0.21, w=0.15)
    for x in (-0.44, 0.44):
        for z in (-0.60, 0.62):
            b.box((x, 0.46, z), (0.06, 0.10, 0.50), mat=TAN_DK_M)
    return b


def pickup(b, name):
    return pickup_base(b)


def soldier(b, x, z, facing=0.0, yaw=0.0, height=0.55, kit=TAN_M, crouch=False):
    """Low-poly infantry figure ~height tall, feet at y=0."""
    s = height / 0.55
    hip = 0.24 * s
    # legs
    for dx in (-0.055 * s, 0.055 * s):
        if crouch:
            b.box((x + dx, hip * 0.55, z), (0.07 * s, hip * 0.9, 0.10 * s), rot=(-0.5, 0, 0), mat=OLIVE_M)
            b.box((x + dx, 0.03 * s, z - 0.10 * s), (0.08 * s, 0.06 * s, 0.16 * s), mat=GUN_M)
        else:
            b.box((x + dx, hip * 0.55, z), (0.07 * s, hip * 1.1, 0.09 * s), mat=OLIVE_M)
            b.box((x + dx, 0.035 * s, z - 0.01), (0.085 * s, 0.07 * s, 0.15 * s), mat=GUN_M)
    # torso + plate carrier
    b.box((x, hip + 0.15 * s, z), (0.24 * s, 0.30 * s, 0.15 * s), mat=kit)
    b.box((x, hip + 0.16 * s, z - 0.01), (0.26 * s, 0.20 * s, 0.19 * s), mat=OLIVE_DK_M)
    # arms
    for dx in (-0.15 * s, 0.15 * s):
        b.box((x + dx, hip + 0.16 * s, z - 0.02), (0.06 * s, 0.24 * s, 0.07 * s), mat=kit)
    # head + helmet
    b.box((x, hip + 0.36 * s, z), (0.11 * s, 0.12 * s, 0.11 * s), mat=SAND_M)
    b.box((x, hip + 0.43 * s, z), (0.15 * s, 0.07 * s, 0.16 * s), mat=OLIVE_DK_M)
    return s


# ---------------------------------------------------------------------------
# ProxyForce units
# ---------------------------------------------------------------------------
def build_px_mcv():
    b = new("px_mcv_command_truck")
    pickup_base(b)
    # bed radio shelter + antenna + flag
    b.box((0, 0.80, 0.56), (0.66, 0.42, 0.62), mat=TAN_DK_M)
    b.box((0, 1.01, 0.56), (0.60, 0.03, 0.56), mat=TAN_M)
    b.box((0.0, 0.86, 0.245), (0.42, 0.18, 0.02), mat=GLASS_M)
    b.box((0.0, 0.86, 0.245), (0.34, 0.03, 0.025), mat=ACCENT_M)
    for x, h in ((-0.26, 1.35), (0.24, 1.22)):
        b.cyl((x, h, 0.78), 0.012, 0.008, 0.9, mat=GUN_M, seg=6)
    b.cyl((0.26, 1.30, -0.22), 0.012, 0.008, 0.8, mat=GUN_M, seg=6)
    b.box((0.30, 1.58, -0.22), (0.20, 0.12, 0.015), mat=ACCENT_M)
    return b


def build_px_gun():
    b = new("px_gun_truck")
    pickup_base(b)
    # roll bar
    for x in (-0.38, 0.38):
        b.cyl((x, 0.94, 0.10), 0.025, 0.025, 0.46, mat=GUN_M, seg=8)
    b.cyl((0, 1.17, 0.10), 0.025, 0.025, 0.80, rot=(0, 0, math.pi / 2), mat=GUN_M, seg=8)
    # pintle mount + heavy machine gun (forward -Z, slight elevation)
    b.cyl((0, 0.80, 0.10), 0.06, 0.05, 0.28, mat=GUN_M, seg=8)
    b.box((0, 0.98, 0.10), (0.12, 0.10, 0.42), mat=GUN_M)
    b.cyl((0, 1.00, -0.50), 0.028, 0.022, 0.90, rot=(-math.pi / 2 + 0.10, 0, 0), mat=STEEL_M, seg=8)
    b.box((0, 1.01, -0.94), (0.07, 0.07, 0.14), mat=GUN_M)
    # ammo box + belt
    b.box((-0.20, 0.94, 0.16), (0.20, 0.18, 0.26), mat=OLIVE_M)
    b.box((-0.06, 0.99, 0.10), (0.14, 0.04, 0.08), mat=ACCENT_M)
    # gun shield
    b.box((0, 1.02, -0.12), (0.62, 0.34, 0.035), rot=(-0.12, 0, 0), mat=TAN_DK_M)
    b.box((0.14, 1.04, -0.135), (0.16, 0.08, 0.04), mat=GLASS_M)
    return b


def build_px_rocket():
    b = new("px_rocket_truck")
    pickup_base(b)
    # rocket rack frame on bed
    b.box((0, 0.86, 0.55), (0.74, 0.06, 0.60), rot=(-0.55, 0, 0), mat=GUN_M)
    for x in (-0.22, 0.0, 0.22):
        # tube pointing forward-up
        b.cyl((x, 1.02, 0.38), 0.085, 0.085, 1.05, rot=(-math.pi / 2 + 0.62, 0, 0), mat=TAN_DK_M, seg=10)
        b.cyl((x, 1.02, 0.38), 0.092, 0.092, 0.10, rot=(-math.pi / 2 + 0.62, 0, 0), mat=GUN_M, seg=10)
    b.box((0, 0.84, 0.86), (0.70, 0.10, 0.10), mat=GUN_M)
    b.box((0, 0.70, 0.92), (0.50, 0.10, 0.06), mat=TAN_DK_M)
    return b


def build_px_moto():
    b = new("px_motorbike_scout")
    for z in (-0.52, 0.52):
        b.cyl((0, 0.26, z), 0.26, 0.26, 0.08, rot=(0, 0, math.pi / 2), seg=14, mat=RUBBER_M)
        b.cyl((0, 0.26, z), 0.14, 0.14, 0.09, rot=(0, 0, math.pi / 2), seg=10, mat=STEEL_M)
        b.cyl((0, 0.26, z), 0.05, 0.05, 0.10, rot=(0, 0, math.pi / 2), seg=8, mat=GUN_M)
    # frame, engine, tank, seat, fork, handlebars, exhaust
    b.box((0, 0.42, 0.02), (0.10, 0.10, 0.80), mat=GUN_M)
    b.box((0, 0.36, 0.04), (0.22, 0.20, 0.34), mat=GUN_M)
    b.box((0, 0.56, -0.18), (0.24, 0.18, 0.44), mat=TAN_M)
    b.box((0, 0.60, 0.22), (0.22, 0.07, 0.46), mat=TAN_DK_M)
    b.cyl((0, 0.50, -0.52), 0.028, 0.028, 0.50, rot=(0.35, 0, 0), mat=STEEL_M, seg=8)
    b.cyl((0, 0.78, -0.42), 0.022, 0.022, 0.50, rot=(0, 0, math.pi / 2), mat=GUN_M, seg=8)
    b.cyl((0.13, 0.24, 0.30), 0.035, 0.03, 0.70, rot=(-math.pi / 2 + 0.08, 0, 0), mat=STEEL_M, seg=8)
    # rider
    b.box((0, 0.80, 0.10), (0.30, 0.34, 0.22), mat=OLIVE_M)
    b.box((0, 1.02, 0.06), (0.16, 0.17, 0.18), mat=OLIVE_DK_M)
    b.box((0, 1.00, 0.02), (0.15, 0.10, 0.05), mat=GLASS_M)
    for x in (-0.17, 0.17):
        b.box((x, 0.86, -0.14), (0.07, 0.26, 0.08), rot=(0.9, 0, 0), mat=OLIVE_M)
        b.box((x * 0.85, 0.62, 0.16), (0.08, 0.30, 0.10), rot=(-0.7, 0, 0), mat=OLIVE_M)
    return b


def build_px_suicide():
    b = new("px_suicide_drone")
    y = 0.0
    # delta wing (two swept thin slabs) + fuselage + warhead + prop + fins
    for x in (-0.26, 0.26):
        b.box((x, y, 0.10), (0.52, 0.035, 0.62), rot=(0, 0.55 if x > 0 else -0.55, 0), mat=TAN_M)
    b.box((0, y, 0.02), (0.12, 0.10, 0.90), mat=TAN_DK_M)
    b.cyl((0, y, -0.52), 0.075, 0.02, 0.28, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=10)
    b.box((0, y, 0.50), (0.36, 0.025, 0.18), mat=TAN_DK_M)
    b.box((0, y + 0.06, 0.56), (0.05, 0.14, 0.12), mat=TAN_DK_M)
    b.cyl((0, y, 0.58), 0.09, 0.09, 0.02, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=12)
    b.box((0, y + 0.055, -0.10), (0.05, 0.03, 0.14), mat=ACCENT_M)
    return b


def build_px_fpv():
    b = new("px_fpv_quad")
    y = 0.0
    # center body + battery + camera + warhead
    b.box((0, y, 0), (0.20, 0.10, 0.30), mat=TAN_DK_M)
    b.box((0, y + 0.08, 0.04), (0.16, 0.07, 0.22), mat=OLIVE_M)
    b.cyl((0, y - 0.08, -0.12), 0.06, 0.06, 0.10, mat=GUN_M, seg=10)
    b.cyl((0, y - 0.08, -0.175), 0.035, 0.035, 0.02, mat=GLASS_M, seg=8)
    b.cyl((0, y - 0.20, 0.04), 0.06, 0.05, 0.24, mat=TAN_M, seg=10)
    b.cyl((0, y - 0.32, 0.04), 0.05, 0.015, 0.08, mat=GUN_M, seg=10)
    for sx in (-1, 1):
        for sz in (-1, 1):
            ax, az = sx * 0.30, sz * 0.26
            ang = math.atan2(az, ax)
            b.box((ax / 2, y, az / 2), (0.62, 0.035, 0.05), rot=(0, -ang, 0), mat=GUN_M)
            b.cyl((ax, y + 0.03, az), 0.05, 0.05, 0.12, mat=GUN_M, seg=8)
            b.cyl((ax, y + 0.10, az), 0.20, 0.20, 0.012, mat=RUBBER_M, seg=12)
            b.box((ax, y + 0.115, az), (0.36, 0.008, 0.03), rot=(0, ang, 0), mat=STEEL_M)
    b.cyl((0.08, y + 0.14, 0.20), 0.008, 0.008, 0.30, rot=(0.4, 0, 0), mat=GUN_M, seg=6)
    return b


def build_px_rpg():
    b = new("px_rpg_squad")
    soldier(b, -0.16, 0.05, height=0.56)
    soldier(b, 0.18, 0.22, height=0.54, crouch=True)
    # RPG-7: rear tube + conical warhead over shoulder
    b.cyl((-0.16, 0.46, -0.22), 0.045, 0.045, 1.15, rot=(-math.pi / 2 + 0.16, 0, 0), mat=GUN_M, seg=10)
    b.cyl((-0.16, 0.46 + 0.09, -0.90), 0.10, 0.03, 0.24, rot=(-math.pi / 2 + 0.16, 0, 0), mat=OLIVE_M, seg=10)
    b.box((-0.16, 0.42, -0.20), (0.06, 0.16, 0.10), mat=WOOD_M)
    # spare rockets crate
    b.box((0.30, 0.09, 0.48), (0.42, 0.18, 0.24), mat=OLIVE_M)
    return b


def build_px_sniper():
    b = new("px_sniper_team")
    # prone shooter + spotter + scoped rifle + sandbag rest
    b.box((-0.10, 0.12, 0.20), (0.30, 0.16, 0.62), mat=OLIVE_M)
    b.box((-0.10, 0.16, -0.24), (0.24, 0.18, 0.30), mat=TAN_M)
    b.box((-0.10, 0.22, -0.46), (0.15, 0.14, 0.16), mat=OLIVE_DK_M)
    b.box((-0.10, 0.06, 0.58), (0.34, 0.12, 0.16), mat=GUN_M)
    b.cyl((-0.10, 0.26, -0.75), 0.022, 0.018, 0.95, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=8)
    b.box((-0.10, 0.31, -0.62), (0.06, 0.06, 0.24), mat=GUN_M)
    b.box((-0.10, 0.31, -0.74), (0.04, 0.04, 0.03), mat=GLASS_M)
    b.box((0.20, 0.10, 0.10), (0.26, 0.14, 0.54), mat=OLIVE_M)
    b.box((0.20, 0.17, -0.22), (0.13, 0.13, 0.15), mat=OLIVE_DK_M)
    b.box((0.22, 0.20, -0.36), (0.07, 0.07, 0.34), mat=GUN_M)
    b.box((-0.10, 0.08, -0.60), (0.44, 0.16, 0.22), mat=SAND_M)
    return b


def build_px_manpads():
    b = new("px_manpads_team")
    soldier(b, -0.18, 0.08, height=0.56)
    soldier(b, 0.20, 0.26, height=0.54)
    # shoulder launcher angled up-forward + missile nose
    ang = -math.pi / 2 + 0.95
    b.cyl((-0.18, 0.58, -0.18), 0.07, 0.07, 1.10, rot=(ang, 0, 0), mat=OLIVE_M, seg=10)
    b.cyl((-0.18, 0.58 + 0.44, -0.18 - 0.26), 0.09, 0.02, 0.22, rot=(ang, 0, 0), mat=GUN_M, seg=10)
    b.box((-0.18, 0.70, -0.22), (0.10, 0.10, 0.20), mat=GUN_M)
    b.box((0.28, 0.10, 0.44), (0.40, 0.18, 0.24), mat=OLIVE_M)
    return b


def build_px_tunnel_unit():
    b = new("px_tunnel_raiders")
    soldier(b, -0.16, 0.06, height=0.55)
    soldier(b, 0.16, 0.22, height=0.55)
    for x, z in ((-0.16, 0.02), (0.16, 0.18)):
        b.box((x, 0.40, z - 0.20), (0.05, 0.06, 0.62), mat=GUN_M)
        b.box((x, 0.40, z - 0.05), (0.07, 0.12, 0.10), rot=(0.3, 0, 0), mat=WOOD_M)
    return b


def build_px_scud():
    b = new("px_scud_launcher")
    # long 8x8 chassis
    b.box((0, 0.36, 0), (0.86, 0.20, 2.70), mat=GUN_M)
    b.box((0, 0.50, 0.15), (0.90, 0.14, 2.20), mat=TAN_M)
    wheels(b, (-0.48, 0.48), (-0.95, -0.52, 0.52, 0.95), r=0.22, w=0.15)
    # cab at front
    b.box((0, 0.78, -0.98), (0.82, 0.42, 0.58), mat=TAN_M)
    b.box((0, 0.80, -1.275), (0.72, 0.24, 0.035), rot=(0.18, 0, 0), mat=GLASS_M)
    for x in (-0.42, 0.42):
        b.box((x, 0.80, -1.00), (0.025, 0.18, 0.34), mat=GLASS_M)
    b.box((0, 0.52, -1.32), (0.86, 0.10, 0.08), mat=STEEL_M)
    for x in (-0.30, 0.30):
        b.box((x, 0.66, -1.285), (0.12, 0.07, 0.03), mat=ACCENT_M)
    # missile raised on erector
    ang = -math.pi / 2 + 0.50
    b.cyl((0, 1.30, 0.10), 0.17, 0.17, 2.10, rot=(ang, 0, 0), mat=OLIVE_M, seg=14)
    b.cyl((0, 1.30, 0.10), 0.175, 0.175, 0.14, rot=(ang, 0, 0), mat=TAN_DK_M, seg=14)
    b.cyl((0, 1.30, 0.10), 0.175, 0.175, 0.10, rot=(ang, 0, 0), mat=TAN_DK_M, seg=14)
    nose_y = 1.30 + math.sin(0.50) * 1.05
    nose_z = 0.10 - math.cos(0.50) * 1.05
    b.cyl((0, nose_y + 0.26, nose_z - 0.47), 0.17, 0.03, 0.62, rot=(ang, 0, 0), mat=TAN_M, seg=14)
    # fins
    for dx, dy in ((0.20, 0.0), (-0.20, 0.0), (0.0, 0.20)):
        b.box((dx, 0.86 + dy, 0.72), (0.05 if dx else 0.34, 0.34 if dy else 0.05, 0.30), mat=TAN_DK_M)
    # erector arm + jack
    b.box((0, 0.80, 0.28), (0.16, 0.50, 0.90), rot=(-0.55, 0, 0), mat=GUN_M)
    b.box((0, 0.44, 1.12), (0.26, 0.40, 0.18), mat=GUN_M)
    return b


# ---------------------------------------------------------------------------
# ProxyForce buildings
# ---------------------------------------------------------------------------
def build_px_cave():
    b = new("px_command_bunker")
    span = 2.4
    # earthen mound + concrete bunker block
    b.box((0, 0.22, 0.10), (span, 0.44, span * 0.92), mat=CONC_M)
    b.box((0, 0.60, 0.20), (span * 0.82, 0.40, span * 0.70), mat=CONCRETE_DK_M if False else TAN_DK_M)
    b.box((0, 0.84, 0.24), (span * 0.60, 0.22, span * 0.50), mat=TAN_M)
    # sloped earth berm on top/back
    b.box((0, 0.72, 0.62), (span * 0.96, 0.42, span * 0.42), rot=(0.35, 0, 0), mat=SAND_M)
    # dark entrance + firing slit + frame
    b.box((0, 0.44, -span * 0.455), (0.74, 0.62, 0.10), mat=GUN_M)
    b.box((0, 0.40, -span * 0.47), (0.56, 0.52, 0.08), mat=RUBBER_M)
    b.box((0, 0.78, -span * 0.47), (0.80, 0.10, 0.12), mat=TAN_M)
    b.box((0, 0.92, -span * 0.30), (1.10, 0.10, 0.10), mat=GUN_M)
    b.box((0, 0.92, -span * 0.345), (0.72, 0.04, 0.03), mat=ACCENT_M)
    # sandbag rows along the front
    for i in range(5):
        x = -0.96 + i * 0.48
        if abs(x) < 0.50:
            continue
        b.box((x, 0.14, -span * 0.46), (0.40, 0.24, 0.30), mat=SAND_M)
        b.box((x, 0.34, -span * 0.44), (0.34, 0.18, 0.26), mat=TAN_DK_M)
    # antenna mast + flag + dish
    b.cyl((0.72, 1.75, 0.30), 0.03, 0.02, 1.70, mat=GUN_M, seg=8)
    b.box((0.86, 2.42, 0.30), (0.36, 0.22, 0.03), mat=ACCENT_M)
    b.cyl((-0.70, 1.50, 0.40), 0.03, 0.02, 1.20, mat=GUN_M, seg=8)
    b.cyl((-0.70, 2.12, 0.40), 0.22, 0.06, 0.16, rot=(1.2, 0, 0), mat=STEEL_M, seg=12)
    return b


def build_px_gen():
    b = new("px_diesel_generator")
    # skid + genset housing + louvers + exhaust + panel + drums
    b.box((0, 0.08, 0), (1.55, 0.14, 1.10), mat=GUN_M)
    b.box((-0.10, 0.52, 0), (1.15, 0.74, 0.92), mat=TAN_M)
    b.box((-0.10, 0.90, 0), (1.05, 0.05, 0.84), mat=TAN_DK_M)
    for i in range(4):
        b.box((-0.42, 0.32 + i * 0.14, -0.475), (0.52, 0.06, 0.04), mat=GUN_M)
    b.box((0.28, 0.58, -0.475), (0.40, 0.42, 0.05), mat=OLIVE_M)
    b.box((0.22, 0.68, -0.505), (0.12, 0.12, 0.03), mat=ACCENT_M)
    b.box((0.36, 0.68, -0.505), (0.12, 0.12, 0.03), mat=GLASS_M)
    b.box((0.28, 0.50, -0.505), (0.28, 0.08, 0.03), mat=GUN_M)
    b.cyl((0.44, 1.20, 0.18), 0.075, 0.075, 0.62, mat=GUN_M, seg=10)
    b.box((0.44, 1.36, 0.18), (0.34, 0.16, 0.20), mat=STEEL_M)
    # fuel drums
    for i, (x, z) in enumerate(((0.62, -0.30), (0.62, 0.28))):
        b.cyl((x, 0.40, z), 0.26, 0.26, 0.68, mat=RUST_M, seg=12)
        b.cyl((x, 0.74, z), 0.26, 0.26, 0.03, mat=GUN_M, seg=12)
        b.cyl((x, 0.42, z), 0.27, 0.27, 0.03, mat=GUN_M, seg=12)
    return b


def build_px_cache():
    b = new("px_weapon_cache")
    # stacked crates + tarp pile + leaning tubes + ammo boxes
    b.box((-0.34, 0.26, 0.10), (0.78, 0.52, 0.70), mat=TAN_M)
    b.box((-0.34, 0.53, 0.10), (0.72, 0.04, 0.64), mat=TAN_DK_M)
    b.box((-0.34, 0.28, -0.255), (0.62, 0.06, 0.03), mat=GUN_M)
    b.box((0.36, 0.22, 0.22), (0.62, 0.44, 0.56), mat=OLIVE_M)
    b.box((0.36, 0.45, 0.22), (0.56, 0.04, 0.50), mat=OLIVE_DK_M)
    # tarp-covered pile
    b.box((0.38, 0.46, -0.36), (0.66, 0.52, 0.46), rot=(0.06, 0.1, 0.05), mat=SAND_M)
    b.box((0.38, 0.70, -0.36), (0.50, 0.10, 0.34), rot=(0.06, 0.1, 0.05), mat=TAN_DK_M)
    # leaning RPG tubes
    for i, x in enumerate((-0.10, 0.08)):
        b.cyl((x, 0.56, -0.46), 0.05, 0.05, 1.05, rot=(0.55, 0, 0.10 - i * 0.2), mat=GUN_M, seg=8)
        b.cyl((x, 1.04, -0.74), 0.09, 0.02, 0.20, rot=(0.55, 0, 0.10 - i * 0.2), mat=OLIVE_M, seg=8)
    # ammo boxes
    for i in range(3):
        b.box((-0.60 + i * 0.34, 0.10, -0.56), (0.28, 0.18, 0.20), mat=OLIVE_DK_M)
    return b


def build_px_dshop():
    b = new("px_drone_workshop")
    # shed shell: floor, walls, corrugated roof, open bay
    b.box((0, 0.06, 0), (1.62, 0.12, 1.40), mat=CONC_M)
    b.box((0, 0.56, 0.62), (1.56, 1.00, 0.12), mat=TAN_M)       # back wall
    b.box((-0.74, 0.56, 0.06), (0.12, 1.00, 1.20), mat=TAN_M)   # left wall
    b.box((0.74, 0.56, 0.06), (0.12, 1.00, 1.20), mat=TAN_M)    # right wall
    b.box((0, 1.10, 0.10), (1.76, 0.10, 1.56), rot=(0.14, 0, 0), mat=RUST_M)
    b.box((0, 1.17, 0.02), (1.60, 0.06, 1.30), rot=(0.14, 0, 0), mat=TAN_DK_M)
    # workbench with quad drone under assembly
    b.box((0, 0.38, 0.30), (1.10, 0.08, 0.50), mat=WOOD_M)
    for x in (-0.48, 0.48):
        b.box((x, 0.22, 0.30), (0.08, 0.32, 0.44), mat=GUN_M)
    # drone on bench
    b.box((0.05, 0.46, 0.26), (0.24, 0.06, 0.28), mat=OLIVE_M)
    for sx in (-1, 1):
        for sz in (-1, 1):
            b.box((0.05 + sx * 0.16, 0.46, 0.26 + sz * 0.16), (0.30, 0.03, 0.04), rot=(0, 0.78 * sx * sz, 0), mat=GUN_M)
            b.cyl((0.05 + sx * 0.26, 0.48, 0.26 + sz * 0.26), 0.10, 0.10, 0.015, mat=STEEL_M, seg=10)
    # shelves with parts on back wall + hanging lamp
    for i in range(3):
        b.box((-0.36, 0.50 + i * 0.28, 0.53), (0.64, 0.05, 0.20), mat=GUN_M)
        b.box((-0.50 + i * 0.10, 0.62 + i * 0.28, 0.53), (0.16, 0.16, 0.14), mat=OLIVE_DK_M)
    b.box((0.42, 0.90, 0.40), (0.20, 0.12, 0.20), mat=GUN_M)
    b.box((0.42, 0.83, 0.40), (0.08, 0.04, 0.08), mat=LAMP_M)
    b.cyl((0.42, 1.10, 0.40), 0.01, 0.01, 0.30, mat=GUN_M, seg=6)
    # antenna on roof
    b.cyl((0.62, 1.55, 0.46), 0.025, 0.015, 0.90, mat=GUN_M, seg=6)
    b.box((0.62, 2.02, 0.46), (0.12, 0.10, 0.10), mat=ACCENT_M)
    return b


def build_px_garage():
    b = new("px_pickup_garage")
    # shed with open front + pickup inside + tires + tool board
    b.box((0, 0.06, 0), (2.50, 0.12, 2.20), mat=CONC_M)
    b.box((0, 0.70, 0.95), (2.40, 1.28, 0.14), mat=TAN_M)      # back wall
    b.box((-1.14, 0.70, 0.02), (0.14, 1.28, 1.90), mat=TAN_M)  # left wall
    b.box((1.14, 0.70, 0.02), (0.14, 1.28, 1.90), mat=TAN_M)   # right wall
    b.box((0, 1.40, 0.05), (2.66, 0.12, 2.36), rot=(0.10, 0, 0), mat=RUST_M)
    for i in range(5):
        b.box((-1.0 + i * 0.5, 1.47, 0.05), (0.06, 0.05, 2.10), rot=(0.10, 0, 0), mat=TAN_DK_M)
    # rolled-up door slats
    b.box((0, 1.20, -0.92), (2.0, 0.16, 0.16), mat=GUN_M)
    # pickup inside the bay (simplified, facing out -Z)
    b.box((0, 0.40, 0.05), (0.86, 0.26, 1.80), mat=TAN_M)
    b.box((0, 0.66, -0.38), (0.78, 0.32, 0.62), mat=TAN_M)
    b.box((0, 0.68, -0.70), (0.70, 0.22, 0.04), rot=(0.3, 0, 0), mat=GLASS_M)
    b.box((0, 0.60, 0.62), (0.78, 0.22, 0.62), mat=TAN_DK_M)
    wheels(b, (-0.46, 0.46), (-0.52, 0.58), r=0.20, w=0.14)
    # tire stack + tool board outside
    for i in range(3):
        b.cyl((0.96, 0.14 + i * 0.14, -0.82), 0.24, 0.24, 0.13, mat=RUBBER_M, seg=12)
    b.box((-0.92, 0.74, -0.94), (0.44, 0.62, 0.06), mat=WOOD_M)
    b.box((-0.92, 0.86, -0.975), (0.30, 0.05, 0.03), mat=STEEL_M)
    b.box((-0.92, 0.68, -0.975), (0.34, 0.05, 0.03), mat=STEEL_M)
    return b


def build_px_snest():
    b = new("px_sniper_nest")
    # sandbag U-wall + camo net + scoped rifle + ammo box
    for row, y in enumerate((0.10, 0.28)):
        for i in range(4):
            x = -0.42 + i * 0.28
            if row == 1 and i in (1, 2):
                continue
            b.box((x, y, 0.28 - row * 0.02), (0.30, 0.18, 0.26), mat=SAND_M if (i + row) % 2 == 0 else TAN_DK_M)
    for x in (-0.50, 0.50):
        b.box((x, 0.12, 0.02), (0.18, 0.24, 0.62), mat=TAN_DK_M)
    # camo net on posts
    for x in (-0.46, 0.46):
        b.cyl((x, 0.58, 0.42), 0.022, 0.018, 0.66, mat=GUN_M, seg=6)
        b.cyl((x, 0.58, -0.10), 0.022, 0.018, 0.66, mat=GUN_M, seg=6)
    b.box((0, 0.90, 0.16), (1.10, 0.03, 0.70), rot=(0.08, 0, 0), mat=OLIVE_DK_M)
    b.box((0.06, 0.94, 0.16), (0.70, 0.02, 0.44), rot=(0.08, 0.2, 0), mat=OLIVE_M)
    # scoped rifle on the wall pointing forward
    b.cyl((0, 0.50, -0.22), 0.024, 0.018, 1.05, rot=(-math.pi / 2 + 0.04, 0, 0), mat=GUN_M, seg=8)
    b.box((0, 0.53, -0.10), (0.07, 0.14, 0.22), mat=WOOD_M)
    b.box((0, 0.58, -0.16), (0.05, 0.05, 0.26), mat=GUN_M)
    b.box((0, 0.58, -0.30), (0.04, 0.04, 0.03), mat=GLASS_M)
    for x in (-0.09, 0.09):
        b.cyl((x, 0.46, -0.34), 0.015, 0.012, 0.30, rot=(0.35, 0, 0), mat=GUN_M, seg=6)
    # ammo box
    b.box((0.30, 0.12, 0.05), (0.30, 0.20, 0.22), mat=OLIVE_M)
    return b


def build_px_ied():
    b = new("px_ied_field")
    # dirt mound + buried charge + wires + detonator + pressure plate + warning stake
    b.box((0, 0.10, 0.10), (1.50, 0.20, 1.30), mat=SAND_M)
    b.box((0.05, 0.22, 0.10), (0.86, 0.26, 0.72), mat=TAN_DK_M)
    b.box((0.05, 0.38, 0.10), (0.60, 0.10, 0.48), mat=TAN_M)
    b.box((0.05, 0.36, -0.20), (0.40, 0.10, 0.05), mat=ACCENT_M)
    # detonator phone on a stake + wires
    b.cyl((0.60, 0.34, -0.34), 0.02, 0.02, 0.60, mat=GUN_M, seg=6)
    b.box((0.60, 0.62, -0.34), (0.22, 0.32, 0.08), mat=OLIVE_M)
    b.box((0.60, 0.66, -0.385), (0.14, 0.12, 0.02), mat=GLASS_M)
    b.box((0.60, 0.54, -0.385), (0.12, 0.04, 0.02), mat=ACCENT_M)
    b.box((0.30, 0.18, -0.20), (0.52, 0.025, 0.025), rot=(0, 0.5, 0), mat=GUN_M)
    b.box((-0.20, 0.18, -0.24), (0.50, 0.025, 0.025), rot=(0, -0.4, 0), mat=GUN_M)
    # pressure plate + warning stake
    b.box((-0.44, 0.10, -0.36), (0.36, 0.06, 0.28), mat=GUN_M)
    b.box((-0.44, 0.12, -0.36), (0.26, 0.05, 0.20), mat=TAN_DK_M)
    b.cyl((-0.62, 0.36, -0.50), 0.022, 0.022, 0.60, mat=WOOD_M, seg=6)
    b.box((-0.62, 0.66, -0.50), (0.26, 0.22, 0.03), mat=ACCENT_M)
    # scattered rocks
    for x, z in ((-0.56, 0.44), (0.52, 0.52), (-0.10, 0.62)):
        b.box((x, 0.12, z), (0.22, 0.14, 0.20), rot=(0.2, 0.5, 0.1), mat=CONC_M)
    return b


def build_px_manpad():
    b = new("px_manpads_site")
    # sandbag ring + tripod launcher + missile + ammo crates
    for i in range(5):
        x = -0.60 + i * 0.30
        b.box((x, 0.12, 0.52), (0.34, 0.22, 0.28), mat=SAND_M if i % 2 else TAN_DK_M)
    for x in (-0.66, 0.66):
        for z in (0.10, -0.16):
            b.box((x, 0.12, z), (0.24, 0.22, 0.34), mat=TAN_DK_M)
    # tripod
    for dx, dz in ((-0.26, -0.20), (0.26, -0.20), (0.0, 0.26)):
        b.cyl((dx * 0.5, 0.30, dz * 0.5), 0.03, 0.025, 0.72, rot=(dz * 0.6, 0, -dx * 0.9), mat=GUN_M, seg=8)
    b.cyl((0, 0.62, 0), 0.07, 0.06, 0.18, mat=GUN_M, seg=10)
    # launcher tube angled up-forward
    ang = -math.pi / 2 + 0.85
    b.cyl((0, 0.92, -0.14), 0.085, 0.085, 1.30, rot=(ang, 0, 0), mat=OLIVE_M, seg=12)
    b.cyl((0, 0.92 + 0.46, -0.14 - 0.36), 0.11, 0.025, 0.26, rot=(ang, 0, 0), mat=GUN_M, seg=12)
    b.box((0, 1.10, -0.18), (0.12, 0.10, 0.26), mat=GUN_M)
    b.box((0.50, 0.14, -0.10), (0.50, 0.28, 0.36), mat=OLIVE_M)
    b.box((0.50, 0.30, -0.10), (0.44, 0.04, 0.30), mat=OLIVE_DK_M)
    b.cyl((-0.48, 0.12, -0.16), 0.06, 0.06, 0.60, rot=(-math.pi / 2, 0, 0), mat=OLIVE_M, seg=8)
    return b


def build_px_scan():
    b = new("px_improvised_radar")
    # generator/shelter box + tripod + pole + dish + cables + beacon
    b.box((-0.34, 0.24, 0.10), (0.52, 0.48, 0.46), mat=TAN_M)
    b.box((-0.34, 0.50, 0.10), (0.48, 0.04, 0.42), mat=TAN_DK_M)
    b.box((-0.34, 0.28, -0.135), (0.28, 0.18, 0.03), mat=GLASS_M)
    b.box((-0.34, 0.28, -0.155), (0.18, 0.04, 0.02), mat=ACCENT_M)
    b.cyl((-0.50, 0.70, 0.10), 0.015, 0.015, 0.40, mat=GUN_M, seg=6)
    b.box((-0.50, 0.92, 0.10), (0.08, 0.08, 0.08), mat=ACCENT_M)
    for dx, dz in ((-0.22, 0.18), (0.22, 0.18), (0.0, -0.22)):
        b.cyl((0.28 + dx * 0.5, 0.34, -0.02 + dz * 0.5), 0.028, 0.022, 0.78, rot=(dz * 0.7, 0, -dx * 1.0), mat=GUN_M, seg=8)
    b.cyl((0.28, 0.74, -0.02), 0.055, 0.045, 0.90, mat=GUN_M, seg=10)
    # dish (frustum) tilted up-forward + feed arm
    b.cyl((0.28, 1.32, -0.10), 0.04, 0.42, 0.14, rot=(-math.pi / 2 + 0.9, 0, 0), mat=STEEL_M, seg=16)
    b.cyl((0.28, 1.38, -0.20), 0.05, 0.05, 0.04, rot=(-math.pi / 2 + 0.9, 0, 0), mat=GUN_M, seg=10)
    b.cyl((0.28, 1.52, -0.32), 0.018, 0.018, 0.42, rot=(-math.pi / 2 + 0.9, 0, 0), mat=GUN_M, seg=6)
    b.cyl((0.28, 1.66, -0.42), 0.05, 0.04, 0.10, rot=(-math.pi / 2 + 0.9, 0, 0), mat=ACCENT_M, seg=8)
    # cables
    b.box((0.0, 0.12, 0.04), (0.62, 0.03, 0.03), mat=GUN_M)
    return b


def build_px_tunnel():
    b = new("px_tunnel_entrance")
    # earthen mound + timber-framed portal + rails + sandbags + flag
    b.box((0, 0.20, 0.16), (1.16, 0.40, 0.96), mat=SAND_M)
    b.box((0, 0.48, 0.26), (0.92, 0.34, 0.70), mat=TAN_DK_M)
    b.box((0, 0.64, 0.30), (0.60, 0.20, 0.48), mat=SAND_M)
    # portal posts + lintel + dark opening
    for x in (-0.34, 0.34):
        b.box((x, 0.32, -0.28), (0.12, 0.64, 0.16), mat=WOOD_M)
    b.box((0, 0.66, -0.28), (0.92, 0.12, 0.20), mat=WOOD_M)
    b.box((0, 0.30, -0.20), (0.58, 0.56, 0.10), mat=RUBBER_M)
    # rails
    for x in (-0.16, 0.16):
        b.box((x, 0.04, -0.44), (0.04, 0.04, 0.56), mat=STEEL_M)
    for i in range(3):
        b.box((0, 0.035, -0.62 + i * 0.16), (0.40, 0.03, 0.05), mat=WOOD_M)
    # sandbags
    for x, z in ((-0.52, -0.44), (0.52, -0.44), (-0.56, -0.20), (0.56, -0.20)):
        b.box((x, 0.10, z), (0.26, 0.20, 0.28), mat=TAN_DK_M)
    # flag + lantern
    b.cyl((0.28, 0.94, 0.12), 0.022, 0.018, 0.86, mat=GUN_M, seg=6)
    b.box((0.44, 1.30, 0.12), (0.28, 0.18, 0.03), mat=ACCENT_M)
    b.box((0.0, 0.50, -0.16), (0.08, 0.08, 0.08), mat=LAMP_M)
    return b


BUILDERS = {
    "units": {
        "px_mcv": build_px_mcv,
        "px_gun": build_px_gun,
        "px_rocket": build_px_rocket,
        "px_moto": build_px_moto,
        "px_suicide": build_px_suicide,
        "px_fpv": build_px_fpv,
        "px_rpg": build_px_rpg,
        "px_sniper": build_px_sniper,
        "px_manpads": build_px_manpads,
        "px_tunnel": build_px_tunnel_unit,
        "px_scud": build_px_scud,
    },
    "buildings": {
        "px_cave": build_px_cave,
        "px_gen": build_px_gen,
        "px_cache": build_px_cache,
        "px_dshop": build_px_dshop,
        "px_garage": build_px_garage,
        "px_snest": build_px_snest,
        "px_ied": build_px_ied,
        "px_manpad": build_px_manpad,
        "px_scan": build_px_scan,
        "px_tunnel": build_px_tunnel,
    },
}


def scale_builder(b, s):
    for verts, _norms, _idx in b.groups.values():
        for i, v in enumerate(verts):
            verts[i] = (v[0] * s, v[1] * s, v[2] * s)


def main():
    manifest = []
    for sub, builders in BUILDERS.items():
        out_dir = UNITS_DIR if sub == "units" else BUILDINGS_DIR
        for key, fn in builders.items():
            b = fn()
            if sub == "units":
                scale_builder(b, 0.86)
            info = b.write_glb(out_dir / f"{key}.glb")
            manifest.append({"key": key, "dir": sub, **info})
    print(f"Exported {len(manifest)} faction GLB models.")
    for m in manifest:
        print(f"  {m['dir']}/{m['key']}.glb  verts={m['vertices']} tris={m['triangles']}")



# ---------------------------------------------------------------------------
# Shared vehicle / aircraft helpers for IronPact & AutoSwarm
# ---------------------------------------------------------------------------
def truck_chassis(b, length=2.0, width=0.9, axles=(-0.7, 0.0, 0.7), wheel_r=0.20, hull_mat=0, hull_dk=1):
    b.box((0, 0.34, 0), (width * 0.82, 0.16, length), mat=GUN_M)
    b.box((0, 0.52, 0), (width * 0.94, 0.20, length * 0.94), mat=hull_mat)
    wheels(b, (-width * 0.5, width * 0.5), axles, r=wheel_r, w=0.15)
    for x in (-width * 0.44, width * 0.44):
        b.box((x, 0.40, 0), (0.05, 0.10, length * 0.9), mat=hull_dk)


def truck_cab(b, z, w=0.86, h=0.44, mat=0, accent_on=True):
    b.box((0, 0.52 + h / 2, z), (w, h, 0.62), mat=mat)
    b.box((0, 0.52 + h * 0.78, z - 0.325), (w * 0.86, h * 0.5, 0.035), rot=(0.20, 0, 0), mat=GLASS_M)
    for x in (-w / 2, w / 2):
        b.box((x, 0.52 + h * 0.74, z), (0.025, h * 0.42, 0.34), mat=GLASS_M)
    b.box((0, 0.56, z - 0.36), (w * 0.9, 0.10, 0.06), mat=STEEL_M)
    if accent_on:
        for x in (-w * 0.30, w * 0.30):
            b.box((x, 0.67, z - 0.365), (0.12, 0.07, 0.03), mat=ACCENT_M)


def tracked_gear(b, width=0.95, length=1.7, wheels_n=6, wheel_r=0.19, hull_y=0.30, hull_h=0.26,
                 hull_mat=OLIVE_M, up_mat=OLIVE_DK_M, skirt=True):
    for x in (-width / 2, width / 2):
        b.box((x, 0.20, 0), (0.20, 0.32, length), mat=RUBBER_M)
        for i in range(wheels_n):
            z = -length * 0.36 + i * (length * 0.72 / max(1, wheels_n - 1))
            b.cyl((x * 1.05, wheel_r, z), wheel_r, wheel_r, 0.22, rot=(0, 0, math.pi / 2), seg=10, mat=STEEL_M)
            b.cyl((x * 1.17, wheel_r, z), wheel_r * 0.5, wheel_r * 0.5, 0.06, rot=(0, 0, math.pi / 2), seg=8, mat=GUN_M)
        if skirt:
            b.box((x * 1.10, hull_y + 0.02, 0), (0.05, 0.18, length * 0.96), mat=up_mat)
    b.box((0, hull_y + hull_h / 2, 0), (width * 0.86, hull_h, length * 0.90), mat=hull_mat)
    b.box((0, hull_y + hull_h + 0.035, -length * 0.06), (width * 0.74, 0.07, length * 0.68), mat=up_mat)
    b.box((0, hull_y + hull_h * 0.52, -length * 0.455), (width * 0.84, hull_h * 0.78, length * 0.16), rot=(0.55, 0, 0), mat=up_mat)


def gun_barrel(b, y, z_start, length, r=0.045, elev=0.0, mat=STEEL_M, muzzle=True, evacuator=None):
    ang = -math.pi / 2 + elev
    cz = z_start - math.cos(elev) * length / 2
    cy = y + math.sin(elev) * length / 2
    b.cyl((0, cy, cz), r, r * 0.85, length, rot=(ang, 0, 0), seg=10, mat=mat)
    if evacuator:
        t = evacuator
        b.cyl((0, y + math.sin(elev) * length * t, z_start - math.cos(elev) * length * t), r * 1.75, r * 1.75, length * 0.14, rot=(ang, 0, 0), seg=10, mat=GUN_M)
    if muzzle:
        b.cyl((0, y + math.sin(elev) * length, z_start - math.cos(elev) * length), r * 1.5, r * 1.5, length * 0.10, rot=(ang, 0, 0), seg=10, mat=GUN_M)


def dish_3d(b, x, y, z, r=0.28, tilt=1.1, mat=STEEL_M, feed=ACCENT_M):
    b.cyl((x, y, z), 0.04, r, 0.12, rot=(tilt, 0, 0), seg=16, mat=mat)
    ang = -math.pi / 2 + (tilt - math.pi / 2)
    b.cyl((x, y + 0.10 * math.sin(tilt), z - 0.16 * math.cos(tilt) * 0), 0.025, 0.025, 0.34, rot=(tilt, 0, 0), mat=GUN_M, seg=6)
    b.cyl((x, y + 0.20 * math.sin(tilt) + 0.10, z - 0.20 * math.cos(tilt) - 0.04), 0.05, 0.04, 0.10, rot=(tilt, 0, 0), seg=8, mat=feed)


def fixed_wing(b, span=2.6, length=1.9, chord=0.42, pal_accent=True, missiles=0, prop=True, v_tail=True, mat=0, dk=1, hi=2):
    """Fixed-wing UAV centred at y=0, forward = -Z."""
    # fuselage
    b.box((0, 0, 0.05), (0.22, 0.18, length * 0.82), mat=mat)
    b.cyl((0, 0, -length * 0.41), 0.11, 0.03, 0.38, rot=(-math.pi / 2, 0, 0), seg=12, mat=mat)
    b.box((0, 0.02, 0.10), (0.28, 0.10, length * 0.36), mat=dk)
    # wings
    b.box((0, 0.04, -length * 0.10), (span, 0.05, chord), mat=mat)
    b.box((0, 0.065, -length * 0.10 + 0.04), (span * 0.9, 0.015, chord * 0.5), mat=hi)
    for x in (-span * 0.34, span * 0.34):
        b.box((x, 0.04, -length * 0.10), (0.035, 0.06, chord * 0.96), mat=dk)
    # tail
    if v_tail:
        for x in (-0.16, 0.16):
            b.box((x, 0.16, length * 0.42), (0.05, 0.30, 0.24), rot=(0.0, 0.0, 0.5 if x > 0 else -0.5), mat=mat)
    else:
        b.box((0, 0.06, length * 0.44), (span * 0.38, 0.04, 0.22), mat=mat)
        b.box((0, 0.16, length * 0.46), (0.05, 0.26, 0.20), mat=mat)
    # sensor ball + satcom
    b.cyl((0, -0.13, -length * 0.30), 0.085, 0.085, 0.09, rot=(0, 0, math.pi / 2), seg=10, mat=GUN_M)
    b.cyl((0, -0.13, -length * 0.30), 0.045, 0.045, 0.10, rot=(0, 0, math.pi / 2), seg=8, mat=GLASS_M)
    b.box((0, 0.12, 0.06), (0.24, 0.08, 0.46), mat=dk)
    if prop:
        b.cyl((0, 0, length * 0.50), 0.035, 0.02, 0.14, rot=(-math.pi / 2, 0, 0), seg=8, mat=GUN_M)
        b.cyl((0, 0, length * 0.58), 0.26, 0.26, 0.015, rot=(-math.pi / 2, 0, 0), seg=14, mat=STEEL_M)
    if missiles:
        for x in (-span * 0.26, -span * 0.14, span * 0.14, span * 0.26):
            b.cyl((x, -0.06, -length * 0.06), 0.035, 0.03, 0.46, rot=(-math.pi / 2, 0, 0), seg=8, mat=STEEL_M)
            b.cyl((x, -0.06, -length * 0.06 - 0.26), 0.03, 0.005, 0.10, rot=(-math.pi / 2, 0, 0), seg=8, mat=mat)
    # nav lights
    for x, m in ((-span * 0.49, 8), (span * 0.49, 8)):
        b.box((x, 0.05, -length * 0.10), (0.05, 0.05, 0.05), mat=m)
    return b


def quad_drone(b, arm=0.42, rotor=0.20, body_mat=1, accent=True, warhead=False, mast=0.0, dish=False):
    """Quadcopter centred at y=0, forward = -Z."""
    b.box((0, 0, 0), (0.20, 0.10, 0.30), mat=body_mat)
    b.box((0, 0.075, 0.02), (0.16, 0.06, 0.22), mat=GUN_M)
    b.cyl((0, -0.075, -0.13), 0.055, 0.055, 0.09, mat=GUN_M, seg=10)
    b.cyl((0, -0.075, -0.18), 0.032, 0.032, 0.02, mat=GLASS_M, seg=8)
    for sx in (-1, 1):
        for sz in (-1, 1):
            ax, az = sx * arm * 0.72, sz * arm * 0.60
            ang = math.atan2(az, ax)
            b.box((ax / 2, 0, az / 2), (arm * 1.5, 0.035, 0.05), rot=(0, -ang, 0), mat=GUN_M)
            b.cyl((ax, 0.03, az), 0.05, 0.05, 0.12, mat=GUN_M, seg=8)
            b.cyl((ax, 0.10, az), rotor, rotor, 0.012, mat=STEEL_M, seg=12)
            b.box((ax, 0.115, az), (rotor * 1.8, 0.008, 0.03), rot=(0, ang, 0), mat=GUN_M)
    if accent:
        b.box((0, 0.05, -0.08), (0.10, 0.03, 0.12), mat=ACCENT_M)
    if warhead:
        b.cyl((0, -0.19, 0.02), 0.06, 0.05, 0.22, mat=body_mat, seg=10)
        b.cyl((0, -0.31, 0.02), 0.05, 0.012, 0.08, mat=GUN_M, seg=10)
    if mast > 0:
        b.cyl((0, 0.08 + mast / 2, 0.08), 0.022, 0.015, mast, mat=GUN_M, seg=8)
        if dish:
            dish_3d(b, 0, 0.10 + mast, 0.08, r=0.20, tilt=1.15)
        else:
            b.box((0, 0.12 + mast, 0.08), (0.08, 0.08, 0.08), mat=ACCENT_M)
    return b


def hex_prism(b, cx, cy, cz, r, h, mat=0, rot_z=0.0):
    b.cyl((cx, cy, cz), r, r, h, rot=(0, 0, rot_z), seg=6, mat=mat)


# ---------------------------------------------------------------------------
# IronPact units (NATO-style olive green, blue accent)
# ---------------------------------------------------------------------------
def build_u_mbt_b():
    b = new("u_mbt_b", "ip")
    tracked_gear(b, width=1.00, length=1.72, wheels_n=6, wheel_r=0.20, hull_y=0.32, hull_h=0.26, hull_mat=IP_OLIVE, up_mat=IP_OLIVE_DK)
    # glacis add-on + rear deck
    b.box((0, 0.60, -0.66), (0.82, 0.10, 0.30), rot=(0.62, 0, 0), mat=IP_OLIVE_DK)
    b.box((0, 0.62, 0.58), (0.78, 0.08, 0.34), mat=IP_OLIVE_DK)
    # turret
    b.box((0, 0.78, -0.04), (0.78, 0.26, 0.86), mat=IP_OLIVE)
    b.box((0, 0.90, -0.10), (0.62, 0.08, 0.62), mat=OLIVE_DK_M)
    b.box((0, 0.80, -0.52), (0.68, 0.22, 0.22), rot=(0.25, 0, 0), mat=IP_OLIVE)
    for x in (-0.42, 0.42):
        for i in range(4):
            b.box((x, 0.78, -0.28 + i * 0.17), (0.07, 0.18, 0.14), mat=OLIVE_DK_M)
    # main gun with bore evacuator + muzzle
    gun_barrel(b, 0.80, -0.62, 1.25, r=0.05, elev=0.02, mat=GUN_M, evacuator=0.55)
    # cupola + roof MG + optics + smoke launchers + antennas
    b.cyl((-0.14, 0.96, 0.05), 0.13, 0.12, 0.10, mat=IP_OLIVE, seg=10)
    b.box((-0.14, 1.04, 0.05), (0.12, 0.06, 0.14), mat=GUN_M)
    b.cyl((-0.14, 1.08, -0.16), 0.02, 0.02, 0.46, rot=(-math.pi / 2 + 0.1, 0, 0), mat=GUN_M, seg=6)
    b.box((0.18, 0.96, -0.20), (0.16, 0.10, 0.18), mat=IP_OLIVE_DK)
    b.box((0.18, 0.98, -0.30), (0.10, 0.06, 0.03), mat=GLASS_M)
    for x in (-0.30, 0.30):
        b.box((x, 0.95, -0.42), (0.10, 0.06, 0.04), mat=ACCENT_M)
    for i in range(3):
        b.cyl((0.36, 0.90, -0.34 + i * 0.08), 0.035, 0.035, 0.16, rot=(-0.5, 0, 0.4), mat=GUN_M, seg=6)
    for x in (-0.28, 0.30):
        b.cyl((x, 1.10, 0.28), 0.012, 0.008, 0.70, mat=GUN_M, seg=6)
    return b


def build_u_ifv_b():
    b = new("u_ifv_b", "ip")
    tracked_gear(b, width=0.92, length=1.55, wheels_n=6, wheel_r=0.18, hull_y=0.30, hull_h=0.26, hull_mat=IP_OLIVE, up_mat=IP_OLIVE_DK)
    # rear ramp + side firing ports
    b.box((0, 0.52, 0.70), (0.62, 0.34, 0.06), rot=(0.12, 0, 0), mat=OLIVE_DK_M)
    for x in (-0.46, 0.46):
        b.box((x, 0.56, 0.10), (0.03, 0.08, 0.20), mat=GLASS_M)
    # small turret + 25mm autocannon + ATGM box
    b.box((0, 0.76, -0.10), (0.50, 0.22, 0.58), mat=IP_OLIVE)
    b.box((0, 0.86, -0.16), (0.36, 0.07, 0.42), mat=OLIVE_DK_M)
    gun_barrel(b, 0.78, -0.42, 0.92, r=0.032, elev=0.03, mat=GUN_M)
    b.box((0.34, 0.80, -0.06), (0.14, 0.14, 0.46), mat=OLIVE_DK_M)
    for z in (-0.22, 0.06):
        b.cyl((0.34, 0.80, z), 0.045, 0.045, 0.04, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=8)
    b.box((-0.16, 0.90, -0.22), (0.14, 0.08, 0.14), mat=OLIVE_DK_M)
    b.box((-0.16, 0.91, -0.295), (0.09, 0.05, 0.03), mat=ACCENT_M)
    for i in range(2):
        b.cyl((0.26, 0.90, -0.32 + i * 0.06), 0.03, 0.03, 0.14, rot=(-0.5, 0, 0.4), mat=GUN_M, seg=6)
    b.cyl((-0.20, 1.04, 0.10), 0.012, 0.008, 0.62, mat=GUN_M, seg=6)
    return b


def build_u_how_b():
    b = new("u_how_b", "ip")
    tracked_gear(b, width=1.00, length=1.86, wheels_n=6, wheel_r=0.20, hull_y=0.32, hull_h=0.28, hull_mat=IP_OLIVE, up_mat=IP_OLIVE_DK)
    # rear recoil spade
    b.box((0, 0.34, 0.96), (0.72, 0.44, 0.10), rot=(-0.35, 0, 0), mat=STEEL_M)
    # large turret at rear
    b.box((0, 0.82, 0.16), (0.88, 0.38, 1.00), mat=IP_OLIVE)
    b.box((0, 1.02, 0.16), (0.70, 0.08, 0.80), mat=OLIVE_DK_M)
    b.box((0, 0.86, -0.36), (0.76, 0.30, 0.24), rot=(0.2, 0, 0), mat=IP_OLIVE)
    # long 155mm barrel elevated + recoil cylinders + muzzle brake
    elev = 0.42
    gun_barrel(b, 0.88, -0.48, 1.55, r=0.06, elev=elev, mat=GUN_M, muzzle=True)
    for dy in (0.12, -0.02):
        b.cyl((0.0, 0.88 + dy + math.sin(elev) * 0.42, -0.48 - math.cos(elev) * 0.42), 0.045, 0.045, 0.75, rot=(-math.pi / 2 + elev, 0, 0), seg=8, mat=STEEL_M)
    b.box((0, 1.06, 0.28), (0.44, 0.12, 0.34), mat=OLIVE_DK_M)
    b.cyl((-0.22, 1.16, 0.02), 0.11, 0.10, 0.10, mat=IP_OLIVE, seg=10)
    b.cyl((-0.22, 1.22, 0.02), 0.02, 0.02, 0.42, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=6)
    b.cyl((0.30, 1.08, 0.30), 0.012, 0.008, 0.66, mat=GUN_M, seg=6)
    b.box((-0.36, 0.96, -0.24), (0.10, 0.08, 0.14), mat=GLASS_M)
    return b


def build_u_mlrs_b():
    b = new("u_mlrs_b", "ip")
    truck_chassis(b, length=2.35, width=0.94, axles=(-0.92, -0.48, 0.48, 0.92), wheel_r=0.21, hull_mat=IP_OLIVE, hull_dk=IP_OLIVE_DK)
    truck_cab(b, -0.84, w=0.90, h=0.46, mat=IP_OLIVE)
    # launcher cradle + pod tilted up
    b.box((0, 0.86, 0.42), (0.90, 0.14, 1.05), mat=GUN_M)
    pod = Builder("pod_tmp", [])
    # pod body (built directly on b)
    b.box((0, 1.16, 0.46), (0.86, 0.46, 1.20), rot=(0.20, 0, 0), mat=OLIVE_DK_M)
    b.box((0, 1.18, 0.46), (0.90, 0.06, 1.24), rot=(0.20, 0, 0), mat=IP_OLIVE)
    # 6 tube mouths on front face
    for ix in (-0.26, 0.0, 0.26):
        for iy in (-0.10, 0.10):
            b.cyl((ix, 1.16 + iy, 0.46 - 0.62), 0.07, 0.07, 0.06, rot=(-math.pi / 2 + 0.20, 0, 0), seg=10, mat=GUN_M)
            b.cyl((ix, 1.16 + iy, 0.46 - 0.65), 0.045, 0.045, 0.03, rot=(-math.pi / 2 + 0.20, 0, 0), seg=8, mat=ACCENT_M)
    # hydraulic arm + rear jacks + antenna
    b.box((0, 0.92, 0.18), (0.16, 0.42, 0.62), rot=(-0.35, 0, 0), mat=GUN_M)
    for x in (-0.40, 0.40):
        b.box((x, 0.40, 1.02), (0.12, 0.50, 0.12), mat=GUN_M)
        b.box((x, 0.16, 1.02), (0.22, 0.08, 0.26), mat=STEEL_M)
    b.cyl((0.34, 1.20, -0.84), 0.012, 0.008, 0.60, mat=GUN_M, seg=6)
    return b


def build_u_laser_b():
    b = new("u_laser_b", "ip")
    truck_chassis(b, length=2.30, width=0.94, axles=(-0.88, -0.44, 0.44, 0.88), wheel_r=0.21, hull_mat=IP_OLIVE, hull_dk=IP_OLIVE_DK)
    truck_cab(b, -0.82, w=0.90, h=0.46, mat=IP_OLIVE)
    # power module behind cab
    b.box((0, 0.88, -0.28), (0.86, 0.50, 0.52), mat=IP_OLIVE_DK)
    for i in range(3):
        b.box((-0.30 + i * 0.14, 0.90, -0.55), (0.08, 0.36, 0.04), mat=GUN_M)
    b.box((0.28, 0.96, -0.55), (0.18, 0.10, 0.03), mat=ACCENT_M)
    # turret base + emitter housing
    b.box((0, 0.80, 0.42), (0.86, 0.36, 0.78), mat=IP_OLIVE)
    b.box((0, 1.06, 0.38), (0.62, 0.28, 0.62), mat=OLIVE_DK_M)
    # large emitter lens facing forward-up
    b.cyl((0, 1.16, 0.06), 0.22, 0.20, 0.18, rot=(-math.pi / 2 + 0.28, 0, 0), seg=16, mat=GUN_M)
    b.cyl((0, 1.18, -0.045), 0.16, 0.16, 0.03, rot=(-math.pi / 2 + 0.28, 0, 0), seg=16, mat=ACCENT_M)
    b.cyl((0, 1.19, -0.062), 0.08, 0.08, 0.02, rot=(-math.pi / 2 + 0.28, 0, 0), seg=12, mat=GLASS_M)
    # radar dome + cooling fins + antenna
    b.cyl((-0.16, 1.26, 0.42), 0.16, 0.10, 0.14, mat=IP_OLIVE, seg=12)
    for i in range(4):
        b.box((0.30, 0.94, 0.20 + i * 0.12), (0.14, 0.24, 0.06), mat=GUN_M)
    b.cyl((-0.34, 1.42, 0.62), 0.012, 0.008, 0.60, mat=GUN_M, seg=6)
    return b


def build_u_ciws_b():
    b = new("u_ciws_b", "ip")
    truck_chassis(b, length=2.25, width=0.94, axles=(-0.86, -0.42, 0.46, 0.88), wheel_r=0.21, hull_mat=IP_OLIVE, hull_dk=IP_OLIVE_DK)
    truck_cab(b, -0.80, w=0.90, h=0.46, mat=IP_OLIVE)
    # flatbed ammo lockers
    b.box((0, 0.82, 0.42), (0.92, 0.40, 1.00), mat=IP_OLIVE)
    for i in range(3):
        b.box((0.42, 0.84, 0.10 + i * 0.26), (0.10, 0.28, 0.20), mat=OLIVE_DK_M)
    # turret pedestal + radar dome + gatling gun
    b.box((0, 1.10, 0.34), (0.62, 0.26, 0.62), mat=IP_OLIVE)
    b.cyl((0, 1.36, 0.44), 0.24, 0.16, 0.22, mat=OLIVE_DK_M, seg=14)
    b.cyl((0, 1.30, 0.20), 0.16, 0.16, 0.34, rot=(0, 0, math.pi / 2), seg=12, mat=GUN_M)
    elev = 0.32
    for dx in (-0.05, 0.0, 0.05):
        b.cyl((dx, 1.22 + math.sin(elev) * 0.55, 0.10 - math.cos(elev) * 0.55), 0.028, 0.028, 1.05, rot=(-math.pi / 2 + elev, 0, 0), seg=8, mat=STEEL_M)
    b.cyl((0, 1.22 + math.sin(elev) * 1.08, 0.10 - math.cos(elev) * 1.08), 0.085, 0.085, 0.08, rot=(-math.pi / 2 + elev, 0, 0), seg=12, mat=GUN_M)
    b.cyl((0.30, 1.36, 0.24), 0.12, 0.12, 0.18, rot=(0, 0, math.pi / 2), seg=12, mat=GUN_M)
    b.box((0.16, 1.34, 0.24), (0.14, 0.08, 0.14), mat=GLASS_M)
    b.cyl((-0.30, 1.44, 0.66), 0.012, 0.008, 0.60, mat=GUN_M, seg=6)
    return b


def build_u_lmr_b():
    b = new("u_lmr_b", "ip")
    truck_chassis(b, length=2.20, width=0.92, axles=(-0.82, -0.38, 0.44, 0.86), wheel_r=0.21, hull_mat=IP_OLIVE, hull_dk=IP_OLIVE_DK)
    truck_cab(b, -0.78, w=0.88, h=0.46, mat=IP_OLIVE)
    # launch rails tilted up with 6 munitions
    for row in range(2):
        y = 0.86 + row * 0.24
        for i in range(3):
            x = -0.26 + i * 0.26
            b.box((x, y + 0.10, 0.40), (0.20, 0.08, 1.05), rot=(0.42, 0, 0), mat=OLIVE_DK_M)
            b.cyl((x, y + 0.22, 0.18), 0.065, 0.065, 0.78, rot=(-math.pi / 2 + 0.42, 0, 0), seg=8, mat=IP_OLIVE)
            b.cyl((x, y + 0.22, -0.24), 0.065, 0.012, 0.22, rot=(-math.pi / 2 + 0.42, 0, 0), seg=8, mat=GUN_M)
    b.box((0, 0.82, 0.40), (0.88, 0.14, 0.94), mat=GUN_M)
    b.box((0, 0.92, 0.10), (0.14, 0.36, 0.50), rot=(-0.35, 0, 0), mat=GUN_M)
    b.cyl((0.34, 1.20, -0.80), 0.012, 0.008, 0.60, mat=GUN_M, seg=6)
    return b


def build_u_ew_b():
    b = new("u_ew_b", "ip")
    truck_chassis(b, length=2.30, width=0.94, axles=(-0.88, -0.44, 0.44, 0.88), wheel_r=0.21, hull_mat=IP_OLIVE, hull_dk=IP_OLIVE_DK)
    truck_cab(b, -0.84, w=0.90, h=0.46, mat=IP_OLIVE)
    # shelter box with equipment racks
    b.box((0, 1.00, 0.30), (0.94, 0.72, 1.28), mat=IP_OLIVE)
    b.box((0, 1.38, 0.30), (0.86, 0.06, 1.20), mat=OLIVE_DK_M)
    for i in range(3):
        b.box((-0.30, 0.92, 0.30 + (i - 1) * 0.34), (0.30, 0.36, 0.26), mat=IP_OLIVE_DK)
        b.box((-0.30, 1.02, 0.30 + (i - 1) * 0.34 - 0.135), (0.20, 0.05, 0.02), mat=ACCENT_M)
        b.box((-0.30, 0.94, 0.30 + (i - 1) * 0.34 - 0.135), (0.14, 0.04, 0.02), mat=GUN_M)
    # roof jammer panel + dish + whip antennas
    b.box((0.08, 1.52, 0.30), (0.62, 0.10, 0.86), rot=(0.0, 0, 0.0), mat=OLIVE_DK_M)
    for i in range(4):
        b.box((-0.14 + i * 0.14, 1.59, 0.30), (0.06, 0.06, 0.76), mat=ACCENT_M)
    dish_3d(b, -0.28, 1.62, 0.78, r=0.24, tilt=1.15)
    for x, z in ((-0.34, -0.10), (0.30, 0.86)):
        b.cyl((x, 1.72, z), 0.012, 0.008, 0.70, mat=GUN_M, seg=6)
    return b


def build_u_mcv_b():
    b = new("u_mcv_b", "ip")
    truck_chassis(b, length=2.40, width=0.96, axles=(-0.92, -0.46, 0.46, 0.92), wheel_r=0.22, hull_mat=IP_OLIVE, hull_dk=IP_OLIVE_DK)
    truck_cab(b, -0.86, w=0.92, h=0.48, mat=IP_OLIVE)
    # command shelter
    b.box((0, 1.02, 0.36), (0.98, 0.80, 1.46), mat=IP_OLIVE)
    b.box((0, 1.44, 0.36), (0.90, 0.06, 1.38), mat=OLIVE_DK_M)
    b.box((0, 1.10, -0.375), (0.72, 0.22, 0.03), mat=GLASS_M)
    b.box((0, 1.10, -0.39), (0.60, 0.04, 0.02), mat=ACCENT_M)
    for x in (-0.49, 0.49):
        b.box((x, 1.10, 0.20), (0.03, 0.18, 0.60), mat=GLASS_M)
    # roof dish, radar dome, crane boom, antennas, flag
    dish_3d(b, -0.20, 1.54, 0.76, r=0.28, tilt=1.10)
    b.cyl((0.24, 1.58, 0.10), 0.16, 0.10, 0.16, mat=IP_OLIVE, seg=12)
    b.box((0.34, 1.70, 0.56), (0.12, 0.12, 1.10), rot=(0.45, 0, 0), mat=GUN_M)
    b.box((0.34, 1.98, 0.12), (0.10, 0.10, 0.30), mat=GUN_M)
    b.cyl((0.42, 1.90, -0.20), 0.012, 0.008, 0.80, mat=GUN_M, seg=6)
    b.box((0.48, 2.24, -0.20), (0.28, 0.18, 0.02), mat=ACCENT_M)
    b.cyl((-0.42, 1.80, 0.30), 0.014, 0.010, 0.80, mat=GUN_M, seg=6)
    return b


def build_u_recon_b():
    b = new("u_recon_b", "ip")
    fixed_wing(b, span=2.7, length=2.0, chord=0.44, missiles=0, prop=True, v_tail=True, mat=IP_OLIVE, dk=IP_OLIVE_DK, hi=IP_OLIVE_DK)
    return b


# ---------------------------------------------------------------------------
# AutoSwarm units (graphite + amber)
# ---------------------------------------------------------------------------
def build_u_mcv_s():
    b = new("u_mcv_s", "as")
    truck_chassis(b, length=2.30, width=0.96, axles=(-0.88, -0.44, 0.44, 0.88), wheel_r=0.22, hull_mat=GRAPHITE_M if False else 0, hull_dk=1)
    truck_cab(b, -0.82, w=0.90, h=0.46, mat=0)
    # hexagonal hive module
    hex_prism(b, 0, 1.02, 0.36, 0.62, 1.34, mat=0)
    hex_prism(b, 0, 1.04, 0.36, 0.66, 0.36, mat=1)
    # glowing honeycomb cells on both sides
    for side in (-1, 1):
        for i, (dz, dy) in enumerate(((-0.34, 0.92), (0.0, 0.96), (0.32, 0.92), (-0.18, 1.20), (0.16, 1.20))):
            b.box((side * 0.60, dy, 0.36 + dz), (0.05, 0.18, 0.18), mat=ACCENT_M)
            b.box((side * 0.63, dy, 0.36 + dz), (0.03, 0.12, 0.12), mat=2)
    # entrance glow + antenna spire + side drones
    b.box((0, 0.80, -0.34), (0.44, 0.30, 0.06), mat=2)
    b.box((0, 0.80, -0.375), (0.30, 0.14, 0.03), mat=ACCENT_M)
    b.cyl((0, 1.86, 0.36), 0.025, 0.012, 0.90, mat=GUN_M, seg=6)
    b.box((0, 2.34, 0.36), (0.10, 0.10, 0.10), mat=ACCENT_M)
    for x in (-0.56, 0.56):
        b.box((x, 1.52, 0.36), (0.30, 0.05, 0.12), mat=GUN_M)
        b.cyl((x, 1.42, 0.36), 0.16, 0.16, 0.012, mat=STEEL_M, seg=12)
        b.box((x, 1.44, 0.36), (0.12, 0.08, 0.16), mat=2)
        b.box((x, 1.42, 0.30), (0.05, 0.04, 0.05), mat=ACCENT_M)
    return b


def build_u_recon_s():
    b = new("u_recon_s", "as")
    quad_drone(b, arm=0.52, rotor=0.24, body_mat=0, accent=True, mast=0.34, dish=True)
    return b


def build_u_ugv_s():
    b = new("u_ugv_s", "as")
    tracked_gear(b, width=0.84, length=1.26, wheels_n=4, wheel_r=0.16, hull_y=0.28, hull_h=0.22, hull_mat=0, up_mat=2)
    # remote turret + autocannon + sensor mast + ATGM box
    b.box((0, 0.72, -0.08), (0.44, 0.20, 0.52), mat=0)
    b.box((0, 0.82, -0.12), (0.30, 0.06, 0.38), mat=2)
    gun_barrel(b, 0.72, -0.34, 0.72, r=0.03, elev=0.03, mat=GUN_M)
    b.box((0.26, 0.74, -0.04), (0.12, 0.12, 0.40), mat=1)
    for z in (-0.18, 0.06):
        b.cyl((0.26, 0.74, z), 0.04, 0.04, 0.04, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=8)
    b.cyl((0.0, 1.00, -0.30), 0.02, 0.015, 0.34, mat=GUN_M, seg=6)
    b.box((0.0, 1.18, -0.30), (0.12, 0.08, 0.12), mat=GLASS_M)
    b.box((0.0, 1.19, -0.365), (0.06, 0.04, 0.02), mat=ACCENT_M)
    for x in (-0.30, 0.30):
        b.box((x, 0.60, -0.36), (0.10, 0.06, 0.04), mat=ACCENT_M)
    return b


def build_u_fpv_s():
    b = new("u_fpv_s", "as")
    quad_drone(b, arm=0.56, rotor=0.26, body_mat=1, accent=True, warhead=True)
    return b


def build_u_lmr_s():
    b = new("u_lmr_s", "as")
    truck_chassis(b, length=2.20, width=0.92, axles=(-0.82, -0.38, 0.44, 0.86), wheel_r=0.21, hull_mat=0, hull_dk=1)
    truck_cab(b, -0.78, w=0.88, h=0.46, mat=0)
    for row in range(3):
        y = 0.80 + row * 0.20
        for i in range(2):
            x = -0.22 + i * 0.44
            b.cyl((x, y + 0.16, 0.34), 0.085, 0.085, 1.00, rot=(-math.pi / 2 + 0.46, 0, 0), seg=10, mat=1)
            b.cyl((x, y + 0.16, -0.18), 0.09, 0.09, 0.05, rot=(-math.pi / 2 + 0.46, 0, 0), seg=10, mat=2)
            b.cyl((x, y + 0.16, -0.215), 0.05, 0.05, 0.03, rot=(-math.pi / 2 + 0.46, 0, 0), seg=8, mat=ACCENT_M)
    b.box((0, 0.80, 0.36), (0.88, 0.14, 0.92), mat=GUN_M)
    b.box((0, 0.88, 0.08), (0.14, 0.34, 0.50), rot=(-0.35, 0, 0), mat=GUN_M)
    return b


def build_u_bomber_s():
    b = new("u_bomber_s", "as")
    fixed_wing(b, span=2.9, length=2.1, chord=0.46, missiles=4, prop=True, v_tail=True, mat=0, dk=1, hi=2)
    return b


def build_u_ciws_s():
    b = new("u_ciws_s", "as")
    truck_chassis(b, length=2.20, width=0.92, axles=(-0.82, -0.38, 0.44, 0.86), wheel_r=0.21, hull_mat=0, hull_dk=1)
    truck_cab(b, -0.78, w=0.88, h=0.46, mat=0)
    b.box((0, 0.82, 0.42), (0.92, 0.40, 1.00), mat=0)
    # turret with twin gun + side missile pods
    b.box((0, 1.10, 0.32), (0.62, 0.26, 0.62), mat=0)
    b.box((0, 1.26, 0.32), (0.46, 0.08, 0.46), mat=2)
    elev = 0.34
    for dx in (-0.07, 0.07):
        b.cyl((dx, 1.22 + math.sin(elev) * 0.52, 0.14 - math.cos(elev) * 0.52), 0.032, 0.032, 0.95, rot=(-math.pi / 2 + elev, 0, 0), seg=8, mat=STEEL_M)
    for side in (-1, 1):
        b.box((side * 0.42, 1.14, 0.30), (0.18, 0.22, 0.56), mat=1)
        for iy in (-0.05, 0.05):
            for iz in (-0.14, 0.06):
                b.cyl((side * 0.42, 1.14 + iy, 0.30 + iz - 0.29), 0.04, 0.04, 0.04, rot=(-math.pi / 2, 0, 0), mat=ACCENT_M, seg=8)
    b.cyl((0.22, 1.40, 0.16), 0.12, 0.12, 0.30, rot=(0, 0, math.pi / 2), seg=12, mat=GUN_M)
    b.box((0.10, 1.40, 0.16), (0.12, 0.08, 0.14), mat=GLASS_M)
    b.cyl((-0.30, 1.42, 0.64), 0.012, 0.008, 0.60, mat=GUN_M, seg=6)
    return b


def build_u_jam_s():
    b = new("u_jam_s", "as")
    fixed_wing(b, span=2.6, length=1.8, chord=0.40, missiles=0, prop=True, v_tail=True, mat=0, dk=1, hi=2)
    # wing emitter pods
    for x in (-0.72, 0.72):
        b.cyl((x, 0.02, -0.16), 0.09, 0.09, 0.42, rot=(-math.pi / 2, 0, 0), seg=10, mat=1)
        b.cyl((x, 0.02, -0.38), 0.06, 0.06, 0.04, rot=(-math.pi / 2, 0, 0), seg=8, mat=ACCENT_M)
    b.box((0, 0.12, -0.80), (0.08, 0.08, 0.08), mat=ACCENT_M)
    return b


def build_u_rocket_s():
    b = new("u_rocket_s", "as")
    truck_chassis(b, length=2.20, width=0.92, axles=(-0.82, -0.38, 0.44, 0.86), wheel_r=0.21, hull_mat=0, hull_dk=1)
    truck_cab(b, -0.78, w=0.88, h=0.46, mat=0)
    for iy in (-0.16, 0.16):
        b.cyl((0, 1.02 + iy, 0.42), 0.13, 0.13, 1.12, rot=(-math.pi / 2 + 0.40, 0, 0), seg=12, mat=1)
        b.cyl((0, 1.02 + iy, -0.18), 0.135, 0.135, 0.06, rot=(-math.pi / 2 + 0.40, 0, 0), seg=12, mat=2)
        b.cyl((0, 1.02 + iy, 0.42), 0.135, 0.135, 0.08, rot=(-math.pi / 2 + 0.40, 0, 0), seg=12, mat=2)
    b.box((0, 0.84, 0.40), (0.88, 0.14, 0.94), mat=GUN_M)
    b.box((0, 0.92, 0.12), (0.14, 0.36, 0.50), rot=(-0.35, 0, 0), mat=GUN_M)
    return b


def build_u_mech_s():
    b = new("u_mech_s", "as")
    # reverse-joint legs
    for side in (-1, 1):
        x = side * 0.28
        b.box((x, 0.68, 0.10), (0.22, 0.56, 0.26), rot=(-0.35, 0, 0), mat=0)
        b.box((x, 0.40, -0.10), (0.20, 0.54, 0.24), rot=(0.30, 0, 0), mat=1)
        b.box((x, 0.08, -0.14), (0.30, 0.14, 0.50), mat=GUN_M)
        b.box((x, 0.68, 0.26), (0.26, 0.20, 0.26), mat=2)
        b.cyl((x, 0.72, -0.02), 0.11, 0.11, 0.26, rot=(0, 0, math.pi / 2), seg=10, mat=GUN_M)
    # pelvis + torso + cockpit
    b.box((0, 0.94, 0.06), (0.64, 0.20, 0.40), mat=1)
    b.box((0, 1.26, 0.02), (0.78, 0.46, 0.52), mat=0)
    b.box((0, 1.32, -0.26), (0.60, 0.30, 0.14), rot=(0.20, 0, 0), mat=2)
    b.box((0, 1.46, -0.18), (0.34, 0.20, 0.26), mat=0)
    b.box((0, 1.48, -0.315), (0.26, 0.10, 0.03), mat=GLASS_M)
    b.box((0, 1.50, -0.335), (0.18, 0.04, 0.02), mat=ACCENT_M)
    # shoulder missile pod + arm cannon
    b.box((-0.56, 1.44, 0.04), (0.34, 0.26, 0.48), mat=1)
    for iy in (-0.06, 0.06):
        for iz in (-0.12, 0.08):
            b.cyl((-0.56, 1.44 + iy, 0.04 + iz - 0.25), 0.05, 0.05, 0.04, rot=(-math.pi / 2, 0, 0), mat=ACCENT_M, seg=8)
    b.box((0.54, 1.28, 0.0), (0.26, 0.30, 0.40), mat=0)
    b.cyl((0.54, 1.20, -0.52), 0.065, 0.055, 0.92, rot=(-math.pi / 2 + 0.08, 0, 0), seg=10, mat=GUN_M)
    b.cyl((0.54, 1.24, -0.98), 0.085, 0.085, 0.08, rot=(-math.pi / 2 + 0.08, 0, 0), seg=10, mat=STEEL_M)
    # back thrusters
    for x in (-0.18, 0.18):
        b.cyl((x, 1.24, 0.30), 0.07, 0.09, 0.16, rot=(-math.pi / 2, 0, 0), seg=8, mat=ACCENT_M)
    return b


# ---------------------------------------------------------------------------
# IronPact buildings
# ---------------------------------------------------------------------------
def antenna(b, x, y, z, h, r=0.018, tip=ACCENT_M):
    b.cyl((x, y + h / 2, z), r, r * 0.6, h, mat=GUN_M, seg=6)
    b.box((x, y + h + 0.03, z), (0.07, 0.07, 0.07), mat=tip)


def build_b_hq_b():
    b = new("b_hq_b", "ip")
    b.box((0, 0.10, 0), (2.42, 0.20, 2.30), mat=CONC_DK_M)
    b.box((0, 0.50, 0.05), (2.10, 0.60, 1.90), mat=CONC_M)
    b.box((0, 1.00, 0.15), (1.50, 0.40, 1.30), mat=CONC_M)
    b.box((0, 1.22, 0.15), (1.62, 0.06, 1.42), mat=CONC_DK_M)
    b.box((0, 0.50, -0.90), (0.70, 0.56, 0.06), mat=GUN_M)
    b.box((0, 0.48, -0.935), (0.54, 0.48, 0.04), mat=RUBBER_M)
    b.box((0, 0.82, -0.935), (0.80, 0.08, 0.06), mat=CONC_DK_M)
    # window bands
    for row_y in (0.62,):
        for x in (-0.74, -0.44, 0.44, 0.74):
            b.box((x, row_y, -0.905), (0.22, 0.20, 0.04), mat=GLASS_M)
    for x in (-0.36, 0.0, 0.36):
        b.box((x, 1.02, -0.505), (0.22, 0.16, 0.04), mat=GLASS_M)
    # roof equipment: radar dome, dishes, antennas, flag, AC
    b.cyl((0.30, 1.36, 0.20), 0.26, 0.12, 0.24, mat=IP_OLIVE_DK, seg=14)
    dish_3d(b, -0.42, 1.38, 0.30, r=0.30, tilt=1.12)
    antenna(b, -0.60, 1.25, -0.10, 0.85)
    antenna(b, 0.62, 1.25, -0.20, 0.65)
    b.cyl((0.0, 1.90, 0.50), 0.022, 0.02, 1.30, mat=STEEL_M, seg=6)
    b.box((0.18, 2.46, 0.50), (0.36, 0.22, 0.02), mat=ACCENT_M)
    for x in (-0.86, 0.86):
        b.box((x, 0.30, -1.00), (0.34, 0.22, 0.24), mat=SAND_M)
        b.box((x, 0.44, -0.98), (0.28, 0.16, 0.20), mat=TAN_DK_M if False else OLIVE_DK_M)
    return b


def build_b_power_b():
    b = new("b_power_b", "ip")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.56), mat=CONC_DK_M)
    # turbine hall
    b.box((-0.30, 0.52, 0.0), (1.00, 0.72, 1.30), mat=CONC_M)
    b.box((-0.30, 0.90, 0.0), (1.06, 0.06, 1.36), mat=CONC_DK_M)
    for i in range(3):
        b.box((-0.60 + i * 0.30, 0.58, -0.665), (0.22, 0.20, 0.04), mat=GLASS_M)
    b.box((-0.30, 0.46, -0.665), (0.40, 0.30, 0.04), mat=ACCENT_M)
    # cooling towers
    for z in (-0.38, 0.38):
        b.cyl((0.50, 0.72, z), 0.30, 0.22, 0.90, mat=CONC_M, seg=14)
        b.cyl((0.50, 1.17, z), 0.22, 0.26, 0.10, mat=CONC_DK_M, seg=14)
        b.cyl((0.50, 1.28, z), 0.17, 0.17, 0.14, mat=STEEL_M, seg=12)
    # stack + pipes
    b.cyl((-0.66, 1.24, 0.42), 0.07, 0.055, 0.62, mat=STEEL_M, seg=10)
    b.cyl((-0.10, 0.30, -0.55), 0.05, 0.05, 0.90, rot=(0, 0, math.pi / 2), seg=8, mat=GUN_M)
    b.cyl((-0.30, 1.20, -0.30), 0.02, 0.02, 0.42, mat=GUN_M, seg=6)
    return b


def build_b_comp_b():
    b = new("b_comp_b", "ip")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((0, 0.56, 0.04), (1.46, 0.80, 1.26), mat=CONC_M)
    b.box((0, 0.98, 0.04), (1.54, 0.06, 1.34), mat=CONC_DK_M)
    # server rack glass strip with accent lights
    b.box((0, 0.52, -0.60), (1.20, 0.36, 0.05), mat=GLASS_M)
    for i in range(7):
        b.box((-0.50 + i * 0.165, 0.52, -0.63), (0.09, 0.26, 0.03), mat=1)
        b.box((-0.50 + i * 0.165, 0.60, -0.645), (0.07, 0.04, 0.02), mat=ACCENT_M)
        b.box((-0.50 + i * 0.165, 0.50, -0.645), (0.07, 0.04, 0.02), mat=GUN_M)
    # roof AC units + dish + antennas
    for i in range(3):
        b.box((-0.44 + i * 0.44, 1.10, 0.10), (0.34, 0.20, 0.44), mat=OLIVE_DK_M)
        b.cyl((-0.44 + i * 0.44, 1.21, 0.10), 0.13, 0.13, 0.03, mat=GUN_M, seg=12)
    dish_3d(b, 0.44, 1.16, 0.52, r=0.24, tilt=1.12)
    antenna(b, -0.60, 1.06, -0.36, 0.80)
    antenna(b, 0.62, 1.06, -0.30, 0.62)
    return b


def build_b_armor_b():
    b = new("b_armor_b", "ip")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    b.box((-0.10, 0.60, 0.10), (2.00, 0.88, 1.76), mat=CONC_M)
    # sawtooth roof
    for i in range(3):
        x = -0.76 + i * 0.66
        b.box((x, 1.20, 0.10), (0.70, 0.10, 1.86), rot=(0, 0, 0.5), mat=CONC_DK_M)
        b.box((x + 0.20, 1.28, 0.10), (0.05, 0.36, 1.80), mat=GLASS_M)
    # open bay with tank inside
    b.box((0.36, 0.56, -0.79), (1.10, 0.84, 0.10), mat=GUN_M)
    b.box((0.36, 0.52, -0.84), (0.96, 0.72, 0.06), mat=RUBBER_M)
    b.box((0.36, 0.36, -0.72), (0.76, 0.22, 0.50), mat=IP_OLIVE)
    b.box((0.36, 0.56, -0.76), (0.42, 0.16, 0.34), mat=OLIVE_DK_M)
    b.cyl((0.36, 0.58, -1.02), 0.035, 0.03, 0.42, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=8)
    # gantry beam + hoist
    b.box((0.36, 1.02, -0.86), (1.24, 0.08, 0.10), mat=GUN_M)
    b.box((0.36, 0.94, -0.86), (0.10, 0.12, 0.08), mat=ACCENT_M)
    # chimney + crates + side windows
    b.cyl((-0.86, 1.50, 0.74), 0.10, 0.08, 0.80, mat=STEEL_M, seg=10)
    for x in (-0.78, -0.50):
        b.box((x, 0.56, -0.80), (0.22, 0.18, 0.04), mat=GLASS_M)
    for i, (x, z) in enumerate(((0.90, -0.86), (0.68, -0.86), (0.90, -0.56))):
        b.box((x, 0.26 + (0.20 if i == 2 else 0), z), (0.30, 0.30, 0.30), mat=IP_OLIVE_DK if i != 2 else IP_OLIVE)
    return b


def build_b_arty_b():
    b = new("b_arty_b", "ip")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    # hardened hangar shell
    b.box((0, 0.64, 0.66), (2.16, 0.96, 0.30), mat=CONC_M)
    for x in (-0.94, 0.94):
        b.box((x, 0.64, 0.12), (0.30, 0.96, 1.50), mat=CONC_M)
    b.box((0, 1.20, 0.18), (2.16, 0.18, 1.66), rot=(0.0, 0, 0), mat=CONC_DK_M)
    b.box((0, 1.36, 0.20), (1.90, 0.12, 1.30), rot=(0.06, 0, 0), mat=OLIVE_DK_M)
    # open bay with SPG silhouette
    b.box((0, 0.56, -0.66), (1.56, 0.86, 0.10), mat=GUN_M)
    b.box((0, 0.52, -0.70), (1.40, 0.74, 0.06), mat=RUBBER_M)
    b.box((-0.10, 0.34, -0.56), (0.94, 0.26, 0.52), mat=IP_OLIVE)
    b.box((-0.14, 0.60, -0.60), (0.66, 0.24, 0.44), mat=OLIVE_DK_M)
    elev = 0.38
    b.cyl((-0.14, 0.62 + math.sin(elev) * 0.46, -0.78 - math.cos(elev) * 0.46), 0.055, 0.05, 0.92, rot=(-math.pi / 2 + elev, 0, 0), seg=10, mat=GUN_M)
    # ammo shells + crates + hoist rail
    for i in range(3):
        b.cyl((0.86 + i * 0.10, 0.26, -0.74), 0.05, 0.05, 0.30, mat=STEEL_M, seg=8)
        b.cyl((0.86 + i * 0.10, 0.44, -0.74), 0.05, 0.015, 0.10, mat=ACCENT_M, seg=8)
    b.box((0.0, 1.02, 0.02), (1.40, 0.06, 0.10), mat=GUN_M)
    for x in (-0.92, 0.92):
        b.box((x, 0.28, -0.92), (0.32, 0.22, 0.24), mat=SAND_M)
    return b


def build_b_radar_b():
    b = new("b_radar_b", "ip")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    # control shelter
    b.box((-0.34, 0.46, 0.10), (0.78, 0.62, 1.00), mat=CONC_M)
    b.box((-0.34, 0.78, 0.10), (0.86, 0.05, 1.08), mat=CONC_DK_M)
    b.box((-0.34, 0.50, -0.41), (0.50, 0.22, 0.04), mat=GLASS_M)
    b.box((-0.34, 0.34, -0.41), (0.34, 0.34, 0.04), mat=GUN_M)
    # pedestal + big tilted phased array panel
    b.box((0.34, 0.50, 0.10), (0.36, 0.68, 0.36), mat=OLIVE_DK_M)
    b.box((0.34, 0.92, 0.10), (0.52, 0.14, 0.52), mat=GUN_M)
    b.box((0.34, 1.34, -0.02), (1.10, 1.12, 0.12), rot=(-0.30, 0.0, 0.0), mat=CONC_DK_M)
    b.box((0.34, 1.36, -0.10), (0.96, 0.98, 0.06), rot=(-0.30, 0.0, 0.0), mat=OLIVE_DK_M)
    for iy in range(4):
        for ix in range(4):
            b.box((0.34 - 0.30 + ix * 0.20, 1.02 + iy * 0.22, -0.17 - (iy - 1.5) * 0.06), (0.10, 0.10, 0.04), mat=ACCENT_M)
    antenna(b, 0.34, 1.86, 0.22, 0.42, tip=ACCENT_M)
    b.box((0.10, 0.20, -0.50), (0.30, 0.06, 0.06), mat=GUN_M)
    return b


def build_b_laser_b():
    b = new("b_laser_b", "ip")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((0, 0.36, 0.0), (1.30, 0.42, 1.16), mat=CONC_M)
    b.box((0, 0.60, 0.0), (1.06, 0.10, 0.92), mat=OLIVE_DK_M)
    # turret housing
    b.box((0, 0.92, 0.06), (0.86, 0.54, 0.92), mat=IP_OLIVE)
    b.box((0, 1.18, 0.02), (0.66, 0.14, 0.68), mat=OLIVE_DK_M)
    # emitter lens angled forward-up
    b.cyl((0, 0.98, -0.42), 0.24, 0.22, 0.22, rot=(-math.pi / 2 + 0.16, 0, 0), seg=16, mat=GUN_M)
    b.cyl((0, 1.00, -0.545), 0.17, 0.17, 0.03, rot=(-math.pi / 2 + 0.16, 0, 0), seg=16, mat=ACCENT_M)
    b.cyl((0, 1.01, -0.565), 0.09, 0.09, 0.02, rot=(-math.pi / 2 + 0.16, 0, 0), seg=12, mat=GLASS_M)
    # cooling fins, dome, cable, sandbags
    for i in range(3):
        b.box((0.42, 0.86, -0.10 + i * 0.20), (0.10, 0.36, 0.12), mat=GUN_M)
    b.cyl((-0.28, 1.32, 0.26), 0.16, 0.10, 0.14, mat=IP_OLIVE, seg=12)
    antenna(b, 0.34, 1.24, 0.34, 0.46)
    for x in (-0.66, 0.66):
        b.box((x, 0.24, -0.66), (0.30, 0.22, 0.24), mat=SAND_M)
    return b


def build_b_ciws_b():
    b = new("b_ciws_b", "ip")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((0, 0.34, 0.0), (1.24, 0.38, 1.12), mat=CONC_M)
    b.box((0, 0.72, 0.02), (0.80, 0.38, 0.80), mat=IP_OLIVE)
    # radar dome
    b.cyl((0, 1.06, 0.06), 0.26, 0.15, 0.28, mat=OLIVE_DK_M, seg=14)
    # gatling barrels
    elev = 0.28
    for dx in (-0.06, 0.0, 0.06):
        b.cyl((dx, 0.86 + math.sin(elev) * 0.50, 0.02 - math.cos(elev) * 0.50), 0.03, 0.03, 0.98, rot=(-math.pi / 2 + elev, 0, 0), seg=8, mat=STEEL_M)
    b.cyl((0, 0.86 + math.sin(elev) * 1.0, 0.02 - math.cos(elev) * 1.0), 0.09, 0.09, 0.08, rot=(-math.pi / 2 + elev, 0, 0), seg=12, mat=GUN_M)
    b.cyl((0.42, 0.86, 0.10), 0.16, 0.16, 0.22, rot=(0, 0, math.pi / 2), seg=12, mat=GUN_M)
    b.box((0.22, 0.90, 0.10), (0.14, 0.10, 0.16), mat=GLASS_M)
    antenna(b, -0.32, 0.92, 0.34, 0.54)
    for x in (-0.66, 0.66):
        b.box((x, 0.24, -0.62), (0.30, 0.22, 0.24), mat=SAND_M)
    return b


def build_b_ew_b():
    b = new("b_ew_b", "ip")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((-0.28, 0.52, 0.10), (0.94, 0.72, 1.06), mat=CONC_M)
    b.box((-0.28, 0.88, 0.10), (1.00, 0.05, 1.12), mat=CONC_DK_M)
    b.box((-0.28, 0.58, -0.44), (0.66, 0.22, 0.04), mat=GLASS_M)
    for i in range(3):
        b.box((-0.28, 0.52, -0.47 + 0.0), (0.10, 0.05, 0.02), mat=ACCENT_M)
    b.box((0.30, 0.32, -0.30), (0.34, 0.44, 0.34), mat=OLIVE_DK_M)
    b.box((0.30, 0.44, -0.475), (0.18, 0.06, 0.02), mat=ACCENT_M)
    # lattice mast
    mx = 0.46
    for dx, dz in ((-0.16, -0.16), (0.16, -0.16), (-0.16, 0.16), (0.16, 0.16)):
        b.box((mx + dx, 1.20, 0.30 + dz), (0.05, 1.70, 0.05), rot=(dz * 0.18, 0, -dx * 0.18), mat=GUN_M)
    for i in range(4):
        y = 0.50 + i * 0.46
        s = 1.0 - i * 0.14
        b.box((mx, y, 0.30), (0.40 * s, 0.04, 0.40 * s), mat=GUN_M)
    dish_3d(b, mx, 1.86, 0.30, r=0.26, tilt=1.1)
    dish_3d(b, mx + 0.12, 1.30, 0.46, r=0.18, tilt=1.1)
    antenna(b, mx, 2.04, 0.30, 0.34)
    antenna(b, -0.64, 0.94, 0.48, 0.60)
    return b


def build_b_solar():
    b = new("b_solar", "ip")
    b.box((0, 0.06, 0), (2.40, 0.12, 2.10), mat=CONC_DK_M)
    for row in range(3):
        z = -0.66 + row * 0.66
        for i in range(3):
            x = -0.76 + i * 0.76
            b.box((x, 0.48, z), (0.70, 0.05, 0.52), rot=(0.55, 0, 0), mat=OLIVE_DK_M)
            b.box((x, 0.51, z - 0.02), (0.64, 0.02, 0.44), rot=(0.55, 0, 0), mat=ACCENT_M)
            for dx in (-0.26, 0.26):
                b.cyl((x + dx, 0.24, z), 0.025, 0.025, 0.46, mat=GUN_M, seg=6)
    # inverter shed
    b.box((0.92, 0.30, 0.86), (0.46, 0.48, 0.34), mat=CONC_M)
    b.box((0.92, 0.34, 0.685), (0.30, 0.18, 0.03), mat=GLASS_M)
    b.box((0.92, 0.34, 0.665), (0.18, 0.05, 0.02), mat=ACCENT_M)
    antenna(b, 0.92, 0.54, 0.86, 0.44)
    return b


def build_b_nuclear():
    b = new("b_nuclear", "ip")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    # containment building + dome
    b.box((-0.42, 0.50, 0.10), (1.26, 0.84, 1.30), mat=CONC_M)
    b.cyl((-0.42, 1.06, 0.10), 0.66, 0.42, 0.44, mat=CONC_M, seg=16)
    b.cyl((-0.42, 1.32, 0.10), 0.42, 0.20, 0.14, mat=CONC_DK_M, seg=16)
    for i in range(3):
        b.box((-0.82 + i * 0.40, 0.56, -0.56), (0.26, 0.22, 0.04), mat=GLASS_M)
    b.box((-0.42, 0.42, -0.565), (0.40, 0.34, 0.04), mat=ACCENT_M)
    # cooling tower
    b.cyl((0.66, 0.78, 0.30), 0.42, 0.30, 1.10, mat=CONC_M, seg=16)
    b.cyl((0.66, 1.38, 0.30), 0.30, 0.34, 0.12, mat=CONC_DK_M, seg=16)
    b.cyl((0.66, 1.52, 0.30), 0.22, 0.22, 0.16, mat=STEEL_M, seg=14)
    # pipes + stack
    b.cyl((-0.10, 0.34, -0.30), 0.06, 0.06, 0.80, rot=(0, 0, math.pi / 2), seg=8, mat=GUN_M)
    b.cyl((0.10, 0.42, 0.90), 0.05, 0.05, 0.60, rot=(0, 0, math.pi / 2), seg=8, mat=GUN_M)
    b.cyl((0.30, 1.44, -0.30), 0.07, 0.055, 0.60, mat=STEEL_M, seg=10)
    return b


def build_b_ore():
    b = new("b_ore", "ip")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    # crusher hall
    b.box((-0.50, 0.58, 0.10), (1.30, 0.88, 1.60), mat=CONC_M)
    b.box((-0.50, 1.06, 0.10), (1.38, 0.06, 1.68), mat=CONC_DK_M)
    for i in range(2):
        b.box((-0.80 + i * 0.46, 0.60, -0.715), (0.28, 0.24, 0.04), mat=GLASS_M)
    b.box((-0.50, 0.42, -0.715), (0.44, 0.36, 0.04), mat=GUN_M)
    # conveyor with rollers rising to silos
    b.box((0.28, 0.92, 0.20), (0.20, 0.08, 1.40), rot=(0.0, 0.0, 0.0), mat=GUN_M)
    b.box((0.28, 0.92, 0.20), (0.16, 0.10, 1.40), rot=(0.0, 0.0, 0.0), mat=OLIVE_DK_M)
    for i in range(5):
        b.cyl((0.28, 1.00, -0.40 + i * 0.30), 0.07, 0.07, 0.16, rot=(0, 0, math.pi / 2), seg=8, mat=STEEL_M)
    # silos
    for z in (-0.42, 0.44):
        b.cyl((0.78, 0.74, z), 0.34, 0.34, 1.28, mat=CONC_M, seg=14)
        b.cyl((0.78, 1.40, z), 0.34, 0.16, 0.14, mat=CONC_DK_M, seg=14)
        b.cyl((0.78, 0.74, z), 0.355, 0.355, 0.06, mat=GUN_M, seg=14)
        b.cyl((0.78, 1.08, z), 0.355, 0.355, 0.05, mat=GUN_M, seg=14)
    # smokestack + ore piles
    b.cyl((-1.02, 1.42, 0.70), 0.09, 0.07, 0.72, mat=STEEL_M, seg=10)
    for x, z, s in ((0.10, -0.70, 0.34), (0.42, -0.86, 0.26), (-0.20, -0.88, 0.22)):
        b.box((x, 0.12 + s * 0.4, z), (s, s * 0.8, s), rot=(0.1, 0.5, 0.1), mat=RUST_M)
    return b


# ---------------------------------------------------------------------------
# AutoSwarm buildings
# ---------------------------------------------------------------------------
def build_b_hive_s():
    b = new("b_hive_s", "as")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    hex_prism(b, 0, 0.34, 0.06, 1.10, 0.40, mat=0)
    hex_prism(b, 0, 0.86, 0.06, 0.86, 0.70, mat=1)
    hex_prism(b, 0, 1.36, 0.06, 0.60, 0.36, mat=0)
    hex_prism(b, 0, 1.62, 0.06, 0.36, 0.24, mat=2)
    # glowing honeycomb cells around the hive
    for i in range(6):
        ang = i * math.pi / 3 + math.pi / 6
        cx, cz = math.cos(ang) * 0.86, 0.06 + math.sin(ang) * 0.86
        b.box((cx, 0.92, cz), (0.20, 0.26, 0.20), rot=(0, -ang, 0), mat=ACCENT_M)
        b.box((cx * 1.04, 0.92, 0.06 + (cz - 0.06) * 1.04), (0.12, 0.16, 0.12), rot=(0, -ang, 0), mat=1)
    # entrance ramp + spire + side pads with drones
    b.box((0, 0.44, -0.92), (0.54, 0.30, 0.24), mat=2)
    b.box((0, 0.42, -1.05), (0.36, 0.16, 0.06), mat=ACCENT_M)
    b.cyl((0, 2.10, 0.06), 0.03, 0.015, 0.90, mat=GUN_M, seg=6)
    b.box((0, 2.58, 0.06), (0.10, 0.10, 0.10), mat=ACCENT_M)
    for x, z in ((-0.92, -0.60), (0.92, -0.60)):
        b.cyl((x, 0.34, z), 0.30, 0.30, 0.10, mat=1, seg=12)
        b.box((x, 0.46, z), (0.18, 0.08, 0.22), mat=2)
        b.cyl((x, 0.52, z), 0.24, 0.24, 0.012, mat=STEEL_M, seg=12)
        b.box((x, 0.44, z - 0.12), (0.06, 0.04, 0.06), mat=ACCENT_M)
    return b


def build_b_fusion_s():
    b = new("b_fusion_s", "as")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((0, 0.34, 0.0), (1.30, 0.36, 1.06), mat=0)
    # containment end caps
    for x in (-0.46, 0.46):
        b.box((x, 0.90, 0.0), (0.36, 0.72, 0.86), mat=0)
        b.box((x, 1.28, 0.0), (0.42, 0.08, 0.92), mat=2)
    # glowing plasma core + rings
    b.cyl((0, 0.90, 0.0), 0.32, 0.32, 0.60, rot=(0, 0, math.pi / 2), seg=16, mat=ACCENT_M)
    b.cyl((0, 0.90, 0.0), 0.22, 0.22, 0.64, rot=(0, 0, math.pi / 2), seg=14, mat=LAMP_M)
    for x in (-0.18, 0.0, 0.18):
        b.cyl((x, 0.90, 0.0), 0.36, 0.36, 0.06, rot=(0, 0, math.pi / 2), seg=16, mat=1)
    # coils + arcs + vent
    for i in range(3):
        b.box((-0.26 + i * 0.26, 0.56, -0.48), (0.14, 0.20, 0.12), mat=GUN_M)
    antenna(b, 0.0, 1.34, 0.0, 0.34)
    for x in (-0.36, 0.36):
        b.box((x, 1.40, 0.0), (0.06, 0.18, 0.30), mat=ACCENT_M)
    return b


def build_b_edge_s():
    b = new("b_edge_s", "as")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    # stacked container modules
    b.box((-0.14, 0.44, 0.0), (1.10, 0.56, 1.10), mat=0)
    b.box((-0.04, 0.86, 0.10), (0.92, 0.44, 0.86), mat=2)
    b.box((-0.04, 1.10, 0.10), (0.98, 0.05, 0.92), mat=1)
    for i in range(5):
        b.box((-0.54 + i * 0.20, 0.44, -0.565), (0.04, 0.50, 0.04), mat=1)
    for i in range(4):
        b.box((-0.34 + i * 0.20, 0.86, -0.345), (0.04, 0.36, 0.04), mat=1)
    for i in range(5):
        b.box((-0.52 + i * 0.19, 0.52, -0.58), (0.12, 0.06, 0.03), mat=ACCENT_M)
    b.box((-0.04, 0.96, -0.36), (0.34, 0.16, 0.04), mat=GLASS_M)
    b.box((-0.04, 0.96, -0.385), (0.22, 0.05, 0.02), mat=ACCENT_M)
    # cooling fan + mast + dish
    b.cyl((0.52, 0.44, -0.34), 0.20, 0.20, 0.08, rot=(-math.pi / 2, 0, 0), seg=12, mat=GUN_M)
    for i in range(3):
        b.box((0.52, 0.44, -0.39), (0.34, 0.03, 0.02), rot=(0, 0, i * 1.05), mat=STEEL_M)
    antenna(b, 0.52, 0.36, 0.46, 1.10)
    dish_3d(b, 0.52, 1.30, 0.46, r=0.24, tilt=1.12)
    return b


def build_b_uavfac_s():
    b = new("b_uavfac_s", "as")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    b.box((0, 0.62, 0.12), (2.16, 0.92, 1.80), mat=0)
    # angular roof
    for i in range(2):
        x = -0.52 + i * 1.04
        b.box((x, 1.22, 0.12), (1.06, 0.12, 1.90), rot=(0, 0, 0.42), mat=1)
        b.box((x + 0.22, 1.32, 0.12), (0.05, 0.34, 1.84), mat=ACCENT_M)
    # open bay + half-built UGV + conveyor + robot arm
    b.box((0, 0.56, -0.80), (1.50, 0.86, 0.10), mat=GUN_M)
    b.box((0, 0.52, -0.84), (1.34, 0.74, 0.06), mat=RUBBER_M)
    b.box((0.0, 0.42, -0.66), (0.96, 0.06, 0.36), mat=STEEL_M)
    b.box((-0.08, 0.58, -0.68), (0.62, 0.24, 0.40), mat=2)
    b.box((-0.08, 0.74, -0.70), (0.32, 0.14, 0.28), mat=0)
    b.cyl((-0.08, 0.76, -0.88), 0.03, 0.025, 0.34, rot=(-math.pi / 2, 0, 0), mat=GUN_M, seg=8)
    for x in (-0.38, -0.08, 0.22):
        b.cyl((x, 0.48, -0.68), 0.10, 0.10, 0.10, rot=(0, 0, math.pi / 2), seg=10, mat=GUN_M)
    b.box((0.52, 0.74, -0.62), (0.10, 0.70, 0.10), mat=GUN_M)
    b.box((0.38, 1.08, -0.62), (0.34, 0.08, 0.10), rot=(0, 0, 0.4), mat=GUN_M)
    b.box((0.20, 1.02, -0.62), (0.10, 0.14, 0.10), mat=ACCENT_M)
    for i in range(3):
        b.box((-0.86 + i * 0.26, 1.06, -0.84), (0.16, 0.08, 0.04), mat=ACCENT_M)
    antenna(b, 0.90, 1.10, 0.70, 0.56)
    return b


def build_b_airfac_s():
    b = new("b_airfac_s", "as")
    b.box((0, 0.08, 0), (2.44, 0.16, 2.20), mat=CONC_DK_M)
    # hive tower with launch bays
    hex_prism(b, 0.10, 0.66, 0.14, 0.78, 1.16, mat=0)
    hex_prism(b, 0.10, 1.42, 0.14, 0.54, 0.52, mat=1)
    hex_prism(b, 0.10, 1.78, 0.14, 0.32, 0.24, mat=2)
    for i in range(3):
        y = 0.50 + i * 0.38
        b.box((0.10, y, -0.56), (0.50, 0.22, 0.10), mat=GUN_M)
        b.box((0.10, y, -0.61), (0.34, 0.10, 0.04), mat=ACCENT_M)
    b.box((0.10, 1.36, -0.46), (0.30, 0.16, 0.05), mat=ACCENT_M)
    # landing pad + small drone + launched drones
    b.cyl((-0.82, 0.20, -0.50), 0.42, 0.42, 0.12, mat=1, seg=14)
    b.cyl((-0.82, 0.27, -0.50), 0.30, 0.30, 0.02, mat=ACCENT_M, seg=14)
    b.box((-0.82, 0.40, -0.50), (0.20, 0.10, 0.26), mat=2)
    for dx in (-0.24, 0.24):
        b.cyl((-0.82 + dx, 0.46, -0.50), 0.16, 0.16, 0.012, mat=STEEL_M, seg=12)
    b.box((-0.82, 0.36, -0.64), (0.06, 0.05, 0.06), mat=ACCENT_M)
    antenna(b, 0.10, 1.90, 0.14, 0.46)
    for x, z in ((0.86, -0.66), (0.90, 0.30)):
        b.box((x, 0.62, z), (0.18, 0.08, 0.24), mat=2)
        b.cyl((x, 0.68, z), 0.22, 0.22, 0.012, mat=STEEL_M, seg=12)
        b.box((x, 0.58, z - 0.12), (0.06, 0.04, 0.06), mat=ACCENT_M)
    return b


def build_b_relay_s():
    b = new("b_relay_s", "as")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((-0.34, 0.44, 0.20), (0.72, 0.56, 0.78), mat=0)
    b.box((-0.34, 0.72, 0.20), (0.78, 0.05, 0.84), mat=2)
    b.box((-0.34, 0.46, -0.20), (0.42, 0.20, 0.04), mat=GLASS_M)
    # lattice tower
    mx, mz = 0.36, 0.06
    for dx, dz in ((-0.22, -0.22), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)):
        b.box((mx + dx, 1.16, mz + dz), (0.06, 2.00, 0.06), rot=(dz * 0.20, 0, -dx * 0.20), mat=GUN_M)
    for i in range(5):
        y = 0.44 + i * 0.42
        s = 1.0 - i * 0.13
        b.box((mx, y, mz), (0.50 * s, 0.05, 0.50 * s), mat=GUN_M)
        if i in (1, 3):
            b.cyl((mx, y + 0.06, mz), 0.34 - i * 0.04, 0.34 - i * 0.04, 0.05, mat=ACCENT_M, seg=14)
    dish_3d(b, mx, 2.10, mz, r=0.26, tilt=1.10)
    antenna(b, mx, 2.30, mz, 0.34)
    return b


def build_b_laser_s():
    b = new("b_laser_s", "as")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    hex_prism(b, 0, 0.34, 0.0, 0.66, 0.40, mat=0)
    b.box((0, 0.86, 0.04), (0.84, 0.50, 0.90), mat=0)
    b.box((0, 1.12, 0.0), (0.64, 0.14, 0.66), mat=2)
    b.cyl((0, 0.94, -0.42), 0.23, 0.21, 0.22, rot=(-math.pi / 2 + 0.16, 0, 0), seg=16, mat=GUN_M)
    b.cyl((0, 0.96, -0.545), 0.165, 0.165, 0.03, rot=(-math.pi / 2 + 0.16, 0, 0), seg=16, mat=ACCENT_M)
    b.cyl((0, 0.97, -0.565), 0.085, 0.085, 0.02, rot=(-math.pi / 2 + 0.16, 0, 0), seg=12, mat=LAMP_M)
    for i in range(3):
        b.box((0.42, 0.84, -0.10 + i * 0.20), (0.10, 0.34, 0.12), mat=GUN_M)
    b.cyl((-0.28, 1.24, 0.24), 0.15, 0.10, 0.14, mat=1, seg=12)
    antenna(b, 0.34, 1.18, 0.32, 0.44)
    return b


def build_b_ciws_s():
    b = new("b_ciws_s", "as")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    hex_prism(b, 0, 0.32, 0.0, 0.62, 0.36, mat=0)
    b.box((0, 0.74, 0.02), (0.78, 0.36, 0.78), mat=0)
    b.box((0, 0.96, 0.0), (0.48, 0.12, 0.48), mat=2)
    elev = 0.30
    for dx in (-0.07, 0.07):
        b.cyl((dx, 0.88 + math.sin(elev) * 0.50, 0.02 - math.cos(elev) * 0.50), 0.032, 0.032, 0.98, rot=(-math.pi / 2 + elev, 0, 0), seg=8, mat=STEEL_M)
    b.cyl((0, 0.88 + math.sin(elev) * 1.0, 0.02 - math.cos(elev) * 1.0), 0.09, 0.09, 0.08, rot=(-math.pi / 2 + elev, 0, 0), seg=12, mat=GUN_M)
    b.cyl((0.40, 0.88, 0.08), 0.15, 0.15, 0.20, rot=(0, 0, math.pi / 2), seg=12, mat=GUN_M)
    b.box((0.0, 1.08, -0.22), (0.20, 0.12, 0.14), mat=GLASS_M)
    antenna(b, -0.32, 0.92, 0.32, 0.52)
    for i in range(3):
        ang = i * 2.1
        b.box((math.cos(ang) * 0.44, 0.30, math.sin(ang) * 0.44), (0.14, 0.08, 0.14), mat=ACCENT_M)
    return b


def build_b_jam_s():
    b = new("b_jam_s", "as")
    b.box((0, 0.08, 0), (1.66, 0.16, 1.50), mat=CONC_DK_M)
    b.box((-0.34, 0.44, 0.10), (0.80, 0.56, 0.92), mat=0)
    b.box((-0.34, 0.72, 0.10), (0.86, 0.05, 0.98), mat=2)
    b.box((-0.34, 0.48, -0.38), (0.46, 0.20, 0.04), mat=GLASS_M)
    mx, mz = 0.42, 0.08
    for dx, dz in ((-0.18, -0.18), (0.18, -0.18), (-0.18, 0.18), (0.18, 0.18)):
        b.box((mx + dx, 1.06, mz + dz), (0.05, 1.50, 0.05), rot=(dz * 0.22, 0, -dx * 0.22), mat=GUN_M)
    for y in (0.56, 1.00, 1.44):
        b.box((mx, y, mz), (0.44, 0.05, 0.44), mat=GUN_M)
    # jammer panels
    for x, y, z, rot in ((0.06, 1.28, 0.08, 0.4), (0.78, 1.20, 0.08, -0.4), (0.42, 0.74, -0.28, 0.0)):
        b.box((x, y, z), (0.52, 0.42, 0.10), rot=(0, rot, 0), mat=1)
        for i in range(3):
            b.box((x - 0.14 + i * 0.14, y, z - 0.065), (0.06, 0.34, 0.03), rot=(0, rot, 0), mat=ACCENT_M)
    antenna(b, mx, 1.72, mz, 0.40)
    return b


BUILDERS["units"].update({
    "u_mcv_b": build_u_mcv_b,
    "u_recon_b": build_u_recon_b,
    "u_ifv_b": build_u_ifv_b,
    "u_mbt_b": build_u_mbt_b,
    "u_how_b": build_u_how_b,
    "u_mlrs_b": build_u_mlrs_b,
    "u_laser_b": build_u_laser_b,
    "u_ciws_b": build_u_ciws_b,
    "u_lmr_b": build_u_lmr_b,
    "u_ew_b": build_u_ew_b,
    "u_mcv_s": build_u_mcv_s,
    "u_recon_s": build_u_recon_s,
    "u_ugv_s": build_u_ugv_s,
    "u_fpv_s": build_u_fpv_s,
    "u_lmr_s": build_u_lmr_s,
    "u_bomber_s": build_u_bomber_s,
    "u_ciws_s": build_u_ciws_s,
    "u_jam_s": build_u_jam_s,
    "u_rocket_s": build_u_rocket_s,
    "u_mech_s": build_u_mech_s,
})

BUILDERS["buildings"].update({
    "b_hq_b": build_b_hq_b,
    "b_power_b": build_b_power_b,
    "b_comp_b": build_b_comp_b,
    "b_armor_b": build_b_armor_b,
    "b_arty_b": build_b_arty_b,
    "b_radar_b": build_b_radar_b,
    "b_laser_b": build_b_laser_b,
    "b_ciws_b": build_b_ciws_b,
    "b_ew_b": build_b_ew_b,
    "b_solar": build_b_solar,
    "b_nuclear": build_b_nuclear,
    "b_ore": build_b_ore,
    "b_hive_s": build_b_hive_s,
    "b_fusion_s": build_b_fusion_s,
    "b_edge_s": build_b_edge_s,
    "b_uavfac_s": build_b_uavfac_s,
    "b_airfac_s": build_b_airfac_s,
    "b_relay_s": build_b_relay_s,
    "b_laser_s": build_b_laser_s,
    "b_ciws_s": build_b_ciws_s,
    "b_jam_s": build_b_jam_s,
})


if __name__ == "__main__":
    main()
