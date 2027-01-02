#!/usr/bin/env python3
"""
Procedural low-poly 3D model exporter (glTF 2.0 binary .glb).

Builds original modern military equipment models purely by combining geometric
primitives (cuboids, cylinders, frustums/cones) with faction PBR materials.
Zero external model files are used. The game's Rust runtime builds matching
composite primitive models directly in Bevy for fast startup.

Requires only Python standard library + math.
"""
from __future__ import annotations

import json
import math
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "models" / "glb"
OUT.mkdir(parents=True, exist_ok=True)


def rot_point(p, rx, ry, rz):
    x, y, z = p
    cx, sx = math.cos(rx), math.sin(rx)
    y, z = y * cx - z * sx, y * sx + z * cx
    cy, sy = math.cos(ry), math.sin(ry)
    x, z = x * cy + z * sy, -x * sy + z * cy
    cz, sz = math.cos(rz), math.sin(rz)
    x, y = x * cz - y * sz, x * sz + y * cz
    return (x, y, z)


class Builder:
    def __init__(self, name, mats):
        self.name = name
        self.mats = mats  # list of dicts
        self.groups = {}  # mat_index -> [verts, norms, indices]

    def _grp(self, m):
        return self.groups.setdefault(m, [[], [], []])

    def _tri(self, m, a, b, c, n):
        v, nm, idx = self._grp(m)
        base = len(v)
        for p in (a, b, c):
            v.append(p)
            nm.append(n)
        idx.extend([base, base + 1, base + 2])

    def _quad(self, m, a, b, c, d):
        # face normal via cross product
        ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
        vx, vy, vz = d[0] - a[0], d[1] - a[1], d[2] - a[2]
        nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        ln = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
        n = (nx / ln, ny / ln, nz / ln)
        self._tri(m, a, b, c, n)
        self._tri(m, a, c, d, n)

    def box(self, center, size, rot=(0, 0, 0), mat=0):
        sx, sy, sz = size[0] / 2, size[1] / 2, size[2] / 2
        corners = [(-sx, -sy, -sz), (sx, -sy, -sz), (sx, sy, -sz), (-sx, sy, -sz),
                   (-sx, -sy, sz), (sx, -sy, sz), (sx, sy, sz), (-sx, sy, sz)]
        pts = []
        for p in corners:
            rp = rot_point(p, *rot)
            pts.append((rp[0] + center[0], rp[1] + center[1], rp[2] + center[2]))
        # Six distinct quads; the +Z face must not repeat vertex 4.
        # A repeated index collapses one triangle and leaves the back face missing.
        for a, b, c, d in ((0, 1, 2, 3), (4, 7, 6, 5), (4, 5, 1, 0), (3, 2, 6, 7), (1, 5, 6, 2), (4, 7, 3, 0)):
            # fix winding for outward faces by computing face center
            quad = (pts[a], pts[b], pts[c], pts[d])
            # outward check using dot(face normal, face center - box center)
            fcx = sum(q[0] for q in quad) / 4 - center[0]
            fcy = sum(q[1] for q in quad) / 4 - center[1]
            fcz = sum(q[2] for q in quad) / 4 - center[2]
            u = (quad[1][0] - quad[0][0], quad[1][1] - quad[0][1], quad[1][2] - quad[0][2])
            v = (quad[3][0] - quad[0][0], quad[3][1] - quad[0][1], quad[3][2] - quad[0][2])
            nx, ny, nz = u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]
            if nx * fcx + ny * fcy + nz * fcz >= 0:
                self._quad(mat, *quad)
            else:
                self._quad(mat, quad[0], quad[3], quad[2], quad[1])

    def cyl(self, center, r0, r1, h, rot=(0, 0, 0), seg=12, mat=0):
        ring0, ring1 = [], []
        for i in range(seg):
            a = 2 * math.pi * i / seg
            for ring, radius, yy in ((ring0, r0, -h / 2), (ring1, r1, h / 2)):
                rp = rot_point((math.cos(a) * radius, yy, math.sin(a) * radius), *rot)
                ring.append((rp[0] + center[0], rp[1] + center[1], rp[2] + center[2]))
        top_c = rot_point((0, h / 2, 0), *rot)
        bot_c = rot_point((0, -h / 2, 0), *rot)
        tc = (top_c[0] + center[0], top_c[1] + center[1], top_c[2] + center[2])
        bc = (bot_c[0] + center[0], bot_c[1] + center[1], bot_c[2] + center[2])
        for i in range(seg):
            j = (i + 1) % seg
            self._quad(mat, ring0[i], ring1[i], ring1[j], ring0[j])
            # Caps must wind counter-clockwise when viewed from outside so
            # backface culling keeps the end faces visible.
            self._tri(mat, tc, ring1[j], ring1[i], (0, 1, 0))
            self._tri(mat, bc, ring0[i], ring0[j], (0, -1, 0))

    def write_glb(self, path: Path):
        bin_data = bytearray()
        buffer_views = []
        accessors = []
        primitives = []

        def append_bytes(data_bytes, target):
            while len(bin_data) % 4:
                bin_data.append(0)
            off = len(bin_data)
            bin_data.extend(data_bytes)
            idx = len(buffer_views)
            buffer_views.append({"buffer": 0, "byteOffset": off, "byteLength": len(data_bytes), "target": target})
            return idx

        mats_out = []
        for m in self.mats:
            mats_out.append({
                "name": m["name"],
                "pbrMetallicRoughness": {
                    "baseColorFactor": m["color"],
                    "metallicFactor": m.get("metal", 0.35),
                    "roughnessFactor": m.get("rough", 0.55),
                },
                "emissiveFactor": m.get("emissive", [0, 0, 0]),
            })

        total_verts = 0
        for mi, (verts, norms, indices) in sorted(self.groups.items()):
            if not indices:
                continue
            # flatten
            pos_bytes = b"".join(struct.pack("<3f", *p) for p in verts)
            nrm_bytes = b"".join(struct.pack("<3f", *n) for n in norms)
            idx_bytes = b"".join(struct.pack("<I", i) for i in indices)
            bv_pos = append_bytes(pos_bytes, 34962)
            bv_nrm = append_bytes(nrm_bytes, 34962)
            bv_idx = append_bytes(idx_bytes, 34963)
            a_pos = len(accessors)
            mn = [min(p[k] for p in verts) for k in range(3)]
            mx = [max(p[k] for p in verts) for k in range(3)]
            accessors.append({"bufferView": bv_pos, "componentType": 5126, "count": len(verts), "type": "VEC3", "min": mn, "max": mx})
            a_nrm = len(accessors)
            accessors.append({"bufferView": bv_nrm, "componentType": 5126, "count": len(norms), "type": "VEC3"})
            a_idx = len(accessors)
            accessors.append({"bufferView": bv_idx, "componentType": 5125, "count": len(indices), "type": "SCALAR"})
            primitives.append({"attributes": {"POSITION": a_pos, "NORMAL": a_nrm}, "indices": a_idx, "material": mi})
            total_verts += len(verts)

        while len(bin_data) % 4:
            bin_data.append(0)
        gltf = {
            "asset": {"version": "2.0", "generator": "Iron Frontier original procedural primitive builder"},
            "scene": 0,
            "scenes": [{"name": self.name, "nodes": [0]}],
            "nodes": [{"name": self.name, "mesh": 0}],
            "meshes": [{"name": self.name, "primitives": primitives}],
            "materials": mats_out,
            "buffers": [{"byteLength": len(bin_data)}],
            "bufferViews": buffer_views,
            "accessors": accessors,
        }
        js = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
        while len(js) % 4:
            js += b" "
        total_len = 12 + 8 + len(js) + 8 + len(bin_data)
        with path.open("wb") as f:
            f.write(struct.pack("<III", 0x46546C67, 2, total_len))
            f.write(struct.pack("<II", len(js), 0x4E4F534A))
            f.write(js)
            f.write(struct.pack("<II", len(bin_data), 0x004E4942))
            f.write(bin_data)
        # Fail generation early if a malformed or truncated GLB would otherwise
        # be committed and only discovered when an artist opens the asset.
        validate_glb(path)
        return {"name": self.name, "vertices": total_verts, "triangles": sum(len(g[2]) // 3 for g in self.groups.values())}


def validate_glb(path: Path):
    data = path.read_bytes()
    if len(data) < 20:
        raise ValueError(f"{path}: GLB is shorter than its header and JSON chunk")
    magic, version, total_length = struct.unpack_from("<III", data, 0)
    if magic != 0x46546C67 or version != 2 or total_length != len(data):
        raise ValueError(f"{path}: invalid GLB header or total length")
    json_length, json_type = struct.unpack_from("<II", data, 12)
    if json_type != 0x4E4F534A or 20 + json_length + 8 > len(data):
        raise ValueError(f"{path}: invalid JSON chunk")
    document = json.loads(data[20:20 + json_length].decode("utf-8").rstrip(" \\t\\r\\n"))
    bin_header = 20 + json_length
    bin_length, bin_type = struct.unpack_from("<II", data, bin_header)
    if bin_type != 0x004E4942 or bin_header + 8 + bin_length != len(data):
        raise ValueError(f"{path}: invalid BIN chunk")
    if not document.get("meshes") or not document["meshes"][0].get("primitives"):
        raise ValueError(f"{path}: no mesh primitives were exported")
    for primitive in document["meshes"][0]["primitives"]:
        if "POSITION" not in primitive.get("attributes", {}) or "indices" not in primitive:
            raise ValueError(f"{path}: primitive is missing positions or indices")
    return document


def mats_for(team: str):
    paint = [0.16, 0.42, 0.64, 1.0] if team == "b" else [0.72, 0.32, 0.12, 1.0]
    glow = [0.15, 0.75, 1.0] if team == "b" else [1.0, 0.42, 0.08]
    return [
        {"name": "faction_paint", "color": paint, "metal": 0.45, "rough": 0.45},
        {"name": "gunmetal", "color": [0.14, 0.16, 0.19, 1.0], "metal": 0.7, "rough": 0.35},
        {"name": "rubber_track", "color": [0.06, 0.065, 0.07, 1.0], "metal": 0.05, "rough": 0.9},
        {"name": "armor_plate", "color": [0.28, 0.33, 0.39, 1.0], "metal": 0.55, "rough": 0.4},
        {"name": "sensor_glow", "color": [glow[0], glow[1], glow[2], 1.0], "emissive": glow, "metal": 0.2, "rough": 0.2},
        {"name": "optic_white", "color": [0.82, 0.88, 0.92, 1.0], "metal": 0.2, "rough": 0.35},
    ]


def tracked_chassis(b: Builder, width=2.2, length=3.6, hull_h=0.65):
    for side in (-1, 1):
        x = side * width * 0.44
        b.box((x, 0.42, 0), (0.46, 0.72, length), mat=2)
        for z in (-1.3, -0.65, 0.0, 0.65, 1.3):
            b.cyl((x * 1.06, 0.42, z), 0.27, 0.27, 0.5, rot=(0, 0, math.pi / 2), seg=10, mat=3)
    b.box((0, 0.85, 0), (width, hull_h, length * 0.94), rot=(0.04, 0, 0), mat=0)
    b.box((0, 1.05, length * 0.42), (width * 0.88, 0.36, 0.65), rot=(-0.42, 0, 0), mat=3)


def turret_with_gun(b: Builder, ty=1.48, barrel_len=2.4, turret_w=1.6, turret_l=1.9, mat=0):
    b.box((0, ty, -0.1), (turret_w, 0.55, turret_l), rot=(0, 0.05, 0), mat=mat)
    b.box((0, ty + 0.3, -0.2), (turret_w * 0.8, 0.18, turret_l * 0.72), mat=3)
    b.cyl((0, ty + 0.04, 0.9 + barrel_len / 2), 0.11, 0.085, barrel_len, rot=(math.pi / 2, 0, 0), mat=1)
    b.box((0, ty + 0.04, 0.9 + barrel_len), (0.3, 0.24, 0.32), mat=1)


def build_models():
    manifest = []
    # 1. MBT with APS plates (Heavy Brigade)
    b = Builder("MBT_Heavy_APS", mats_for("b"))
    tracked_chassis(b, 2.3, 3.8)
    turret_with_gun(b, 1.55, 2.8, 1.7, 2.0)
    for dx, dz, ry in ((0.88, 0.7, 0.5), (-0.88, 0.7, -0.5), (0.88, -0.8, 2.4), (-0.88, -0.8, -2.4)):
        b.box((dx, 1.62, dz), (0.12, 0.32, 0.45), rot=(0, ry, 0), mat=4)  # APS radar panels
    for dx in (-0.7, -0.35, 0, 0.35, 0.7):
        b.box((dx, 1.12, 1.55), (0.3, 0.22, 0.3), rot=(-0.4, 0, 0), mat=3)  # ERA blocks
    b.cyl((-0.5, 2.3, -0.8), 0.015, 0.012, 1.2, mat=1)  # antenna
    manifest.append(b.write_glb(OUT / "mbt_heavy.glb"))

    # 2. MLRS rocket artillery (Heavy Brigade)
    b = Builder("MLRS_Heavy", mats_for("b"))
    tracked_chassis(b, 2.2, 4.2)
    b.box((0, 1.55, -0.2), (2.0, 0.3, 2.2), mat=1)
    for row in range(3):
        for col in range(4):
            x = (col - 1.5) * 0.42
            y = 1.95 + row * 0.34
            b.cyl((x, y, 0.2), 0.15, 0.15, 2.3, rot=(math.pi / 2 - 0.35, 0, 0), seg=8, mat=0 if row % 2 == 0 else 3)
    manifest.append(b.write_glb(OUT / "mlrs_heavy.glb"))

    # 3. Laser air-defense vehicle (Heavy Brigade)
    b = Builder("LaserAD_Heavy", mats_for("b"))
    tracked_chassis(b, 2.2, 3.6)
    b.box((0, 1.5, -0.2), (1.6, 0.62, 1.8), mat=0)
    b.box((0.2, 1.58, 1.1), (1.05, 0.85, 0.8), mat=3)
    b.cyl((0.2, 1.62, 1.58), 0.28, 0.22, 0.2, rot=(math.pi / 2, 0, 0), mat=4)
    for dx in (-0.72, 0.72):
        b.box((dx, 1.65, -0.2), (0.1, 0.6, 1.2), mat=1)  # cooling fins
    manifest.append(b.write_glb(OUT / "laser_ad_heavy.glb"))

    # 4. EW vehicle with phased array panels
    b = Builder("EW_Armor_B", mats_for("b"))
    tracked_chassis(b, 2.2, 3.9)
    b.cyl((0, 2.3, 0.2), 0.08, 0.06, 2.2, mat=1)
    for s in (-1, 1):
        b.box((s * 0.85, 1.95, 0.2), (0.1, 1.1, 1.5), rot=(0, 0, s * 0.35), mat=0)
        b.box((s * 0.91, 1.95, 0.2), (0.04, 0.9, 1.3), rot=(0, 0, s * 0.35), mat=4)
    manifest.append(b.write_glb(OUT / "ew_heavy.glb"))

    # 5. Loitering munition swarm launcher (Swarm)
    b = Builder("LMR_Launcher_Swarm", mats_for("s"))
    tracked_chassis(b, 2.1, 3.8)
    for dx in (-0.5, 0, 0.5):
        for dy in (1.5, 1.95):
            b.cyl((dx, dy, 0), 0.17, 0.15, 2.5, rot=(math.pi / 2 - 0.4, 0, 0), mat=0)
            b.cyl((dx, dy + 0.46, 1.08), 0.12, 0.12, 0.05, rot=(math.pi / 2 - 0.4, 0, 0), mat=4)
    manifest.append(b.write_glb(OUT / "lmr_launcher_swarm.glb"))

    # 6. Heavy bipedal combat mech (Swarm)
    b = Builder("Heavy_Mech_Swarm", mats_for("s"))
    for s in (-1, 1):
        b.box((s * 0.65, 1.3, 0), (0.55, 1.2, 0.7), rot=(0.2, 0, s * 0.12), mat=0)
        b.box((s * 0.78, 0.55, 0.35), (0.48, 1.0, 0.55), rot=(-0.3, 0, -s * 0.12), mat=3)
        b.box((s * 0.85, 0.12, 0.45), (0.75, 0.24, 1.15), mat=1)
        b.box((s * 1.35, 2.75, 0), (0.6, 0.55, 1.6), mat=0)
        b.cyl((s * 1.35, 2.78, 1.3), 0.11, 0.1, 1.4, rot=(math.pi / 2, 0, 0), mat=1)
    b.box((0, 2.45, 0), (1.9, 1.15, 1.6), rot=(0.05, 0, 0), mat=0)
    b.box((0, 2.65, 0.82), (1.2, 0.2, 0.08), mat=4)  # sensor visor
    manifest.append(b.write_glb(OUT / "heavy_mech_swarm.glb"))

    # 7. FPV quadcopter suicide drone (Swarm)
    b = Builder("FPV_Quad_Swarm", mats_for("s"))
    b.box((0, 0.5, 0), (0.8, 0.35, 1.1), mat=1)
    b.box((0, 0.72, -0.05), (0.55, 0.22, 0.75), mat=3)
    for s in (-1, 1):
        b.box((s * 0.62, 0.55, 0.62), (0.12, 0.1, 1.6), rot=(0, s * 0.72, 0), mat=1)
        for z, sgn in ((0.9, 1), (0.9, -1)):
            x = s * 0.95
            zz = z * sgn
            b.cyl((x, 0.72, zz), 0.5, 0.5, 0.03, mat=4)
            b.cyl((x, 0.65, zz), 0.09, 0.09, 0.22, mat=1)
    b.cyl((0, 0.12, 0.25), 0.16, 0.22, 0.6, mat=0)
    manifest.append(b.write_glb(OUT / "fpv_quad_swarm.glb"))

    # 8. Phased-array radar station (Heavy Brigade)
    b = Builder("Radar_Brigade", mats_for("b"))
    b.box((0, 0.4, 0), (5.0, 0.8, 5.0), mat=3)
    b.box((0, 1.1, -0.5), (3.4, 0.8, 2.8), mat=0)
    for dx, dz in ((-0.7, -0.3), (0.7, -0.3), (-0.7, 0.3), (0.7, 0.3)):
        b.box((dx, 2.6, -0.4 + dz), (0.12, 2.8, 0.12), mat=1)
    b.box((0, 4.2, -0.4), (3.8, 2.1, 0.32), rot=(-0.2, 0, 0), mat=0)
    for r in (-1.2, -0.6, 0, 0.6, 1.2):
        b.box((r, 4.2, -0.22), (0.06, 1.8, 0.05), rot=(-0.2, 0, 0), mat=4)
    manifest.append(b.write_glb(OUT / "radar_station.glb"))

    # 9. Hardened command headquarters with comms mast and protected entrance.
    b = Builder("Command_HQ_Brigade", mats_for("b"))
    b.box((0, 0.18, 0), (5.2, 0.36, 4.8), mat=2)
    b.box((0, 0.82, 0.1), (4.4, 1.05, 3.8), mat=0)
    b.box((0, 1.48, -0.15), (3.7, 0.34, 3.1), mat=3)
    b.box((0, 1.82, -0.15), (2.2, 0.42, 1.8), mat=0)
    b.box((0, 1.72, 1.98), (1.8, 0.72, 0.10), mat=1)  # armored entrance
    for x in (-1.45, -0.75, 0.75, 1.45):
        b.box((x, 1.05, -1.84), (0.34, 0.42, 0.06), mat=5)  # observation glass
    for x in (-1.5, 1.5):
        b.box((x, 1.52, 0.2), (0.14, 0.46, 0.14), mat=1)  # roof corner piers
    b.cyl((0, 2.55, -0.3), 0.055, 0.045, 1.1, mat=1)
    b.cyl((0, 3.12, -0.3), 0.22, 0.22, 0.06, mat=4)
    for x in (-1.2, 1.2):
        b.box((x, 1.55, -0.2), (0.52, 0.18, 0.7), mat=1)  # roof HVAC
    manifest.append(b.write_glb(OUT / "command_hq_brigade.glb"))

    # 10. Armored vehicle production hall with recessed bay and overhead gantry.
    b = Builder("Armor_Factory_Brigade", mats_for("b"))
    b.box((0, 0.16, 0), (7.0, 0.32, 6.0), mat=2)
    b.box((0, 1.45, 0.15), (6.2, 2.35, 5.2), mat=0)
    b.box((0, 2.68, 0.15), (6.5, 0.18, 5.45), mat=3)
    b.box((0, 1.0, 2.78), (3.5, 1.55, 0.12), mat=1)  # hangar opening
    b.box((0, 1.85, 2.88), (3.65, 0.12, 0.10), mat=4)  # bay warning strip
    for x in (-2.35, 2.35):
        b.box((x, 1.4, 2.65), (0.18, 2.1, 0.28), mat=3)
        b.box((x, 2.65, -2.25), (0.16, 0.35, 0.16), mat=1)
    b.box((0, 2.95, 0.15), (4.8, 0.12, 0.12), mat=1)  # gantry beam
    for x in (-1.8, 1.8):
        b.box((x, 2.55, 0.15), (0.12, 0.82, 0.12), mat=1)
    for x in (-2.1, -1.4, 1.4, 2.1):
        b.box((x, 2.35, -1.65), (0.38, 0.20, 0.50), mat=1)  # roof vents
    manifest.append(b.write_glb(OUT / "armor_factory_brigade.glb"))

    # 11. Twin-module power station with exhaust stacks and protected cable ducts.
    b = Builder("Energy_Plant_Brigade", mats_for("b"))
    b.box((0, 0.16, 0), (5.0, 0.32, 4.6), mat=2)
    b.box((0, 0.78, 0.2), (4.1, 1.0, 3.5), mat=0)
    for x in (-1.0, 1.0):
        b.cyl((x, 1.45, -0.2), 0.58, 0.58, 1.25, seg=16, mat=1)
        b.cyl((x, 2.10, -0.2), 0.48, 0.48, 0.08, seg=16, mat=4)
        b.cyl((x, 2.42, -0.2), 0.10, 0.08, 0.62, mat=1)
        b.box((x, 0.78, 1.05), (0.76, 0.38, 0.12), mat=3)
    b.box((0, 0.55, 1.92), (3.2, 0.18, 0.12), mat=4)
    b.box((0, 0.38, -1.65), (3.4, 0.16, 0.22), mat=1)
    manifest.append(b.write_glb(OUT / "energy_plant_brigade.glb"))

    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False), encoding="utf-8")
    print("Exported", len(manifest), "procedural low-poly GLB models to", OUT)


if __name__ == "__main__":
    build_models()
