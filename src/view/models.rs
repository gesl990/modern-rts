//! Procedural low-poly 3D models assembled from geometric primitives.
//! Every unit & building has a bespoke silhouette, faction materials, articulated
//! turret pivot (`TurretPivot`) and spinning radars/rotors (`Spinner`).

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::color::LinearRgba;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::gltf::GltfAssetLabel;

use crate::rules::defs::{BuildingKind, Faction, UnitKind};

#[derive(Resource, Default, Clone)]
pub struct GltfModelRegistry {
    scenes: HashMap<String, Handle<WorldAsset>>,
}

impl GltfModelRegistry {
    pub fn unit(&self, kind: UnitKind) -> Option<Handle<WorldAsset>> {
        self.scenes.get(&format!("unit:{}", kind.def().icon)).cloned()
    }
    pub fn building(&self, kind: BuildingKind) -> Option<Handle<WorldAsset>> {
        self.scenes.get(&format!("bld:{}", kind.def().icon)).cloned()
    }
    pub fn len(&self) -> usize { self.scenes.len() }
    pub fn is_empty(&self) -> bool { self.scenes.is_empty() }
}

/// Scans `assets/models/units/**` and `assets/models/buildings/**` for GLB
/// scenes. Files are keyed by their stem so a model named `px_mcv.glb` or
/// `u_mbt_b.glb` binds to the unit/building sharing that icon key.
pub fn load_gltf_models(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mut scenes = HashMap::new();
    let root = crate::assets::resolve_asset_dir().join("models");
    for (sub, prefix) in [("units", "unit"), ("buildings", "bld")] {
        let dir = root.join(sub);
        collect_gltf_scenes(&dir, &dir, sub, prefix, &asset_server, &mut scenes);
    }
    commands.insert_resource(GltfModelRegistry { scenes });
}

fn collect_gltf_scenes(
    root: &std::path::Path,
    dir: &std::path::Path,
    sub: &str,
    prefix: &str,
    asset_server: &AssetServer,
    out: &mut HashMap<String, Handle<WorldAsset>>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_gltf_scenes(root, &path, sub, prefix, asset_server, out);
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("glb") { continue; }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let scene: Handle<WorldAsset> = asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{sub}/{rel}")));
        out.insert(format!("{prefix}:{stem}"), scene);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Chamfer,
    Cyl,  // Y-axis cylinder; scale.x = diameter, scale.y = height
    Cone, // Y-axis cone pointing +Y; scale.x = diameter, scale.y = height
    Sphere, // unit sphere radius 0.5; scale = diameter
}

#[derive(Clone, Debug)]
pub struct Part {
    pub shape: Shape,
    pub color: [f32; 3],
    pub emissive: f32,
    pub pos: Vec3,
    pub rot: Vec3, // radians XYZ Euler
    pub scale: Vec3,
}

impl Part {
    pub fn new(shape: Shape, color: [f32; 3], pos: [f32; 3], scale: [f32; 3]) -> Self {
        Self { shape, color, emissive: 0.0, pos: pos.into(), rot: Vec3::ZERO, scale: scale.into() }
    }
    pub fn em(mut self, e: f32) -> Self { self.emissive = e; self }
    pub fn rot_x(mut self, r: f32) -> Self { self.rot.x = r; self }
    pub fn rot_y(mut self, r: f32) -> Self { self.rot.y = r; self }
    pub fn rot_z(mut self, r: f32) -> Self { self.rot.z = r; self }
}

fn b(col: [f32; 3], pos: [f32; 3], scale: [f32; 3]) -> Part {
    let min = scale[0].min(scale[1]).min(scale[2]);
    let max = scale[0].max(scale[1]).max(scale[2]);
    let shape = if min >= 0.12 && max >= 0.45 { Shape::Chamfer } else { Shape::Box };
    Part::new(shape, col, pos, scale)
}
fn c(col: [f32; 3], pos: [f32; 3], scale: [f32; 3]) -> Part { Part::new(Shape::Cyl, col, pos, scale) }
fn cone(col: [f32; 3], pos: [f32; 3], scale: [f32; 3]) -> Part { Part::new(Shape::Cone, col, pos, scale) }
fn sph(col: [f32; 3], pos: [f32; 3], d: f32) -> Part { Part::new(Shape::Sphere, col, pos, [d, d, d]) }

pub struct ModelSpec {
    pub parts: Vec<Part>,
    pub turret_offset: Option<Vec3>,
    pub turret_parts: Vec<Part>,
    pub rotors: Vec<(Vec3, Vec<Part>)>,
    pub hover_y: f32,
}

#[derive(Resource, Default)]
pub struct ModelCache {
    meshes: HashMap<u8, Handle<Mesh>>,
    materials: HashMap<(u32, u32), Handle<StandardMaterial>>,
}

fn color_key(col: [f32; 3]) -> u32 {
    ((col[0].clamp(0.0, 1.0) * 255.0) as u32) | (((col[1].clamp(0.0, 1.0) * 255.0) as u32) << 8) | (((col[2].clamp(0.0, 1.0) * 255.0) as u32) << 16)
}

// A shared beveled mesh for substantial hull and building surfaces. The
// smaller fittings retain the lighter cuboid mesh.
fn chamfer_mesh() -> Mesh {
    fn ring(y: f32, a: f32, cut: f32) -> [Vec3; 8] {
        [
            Vec3::new(-a+cut,y,-a), Vec3::new(a-cut,y,-a),
            Vec3::new(a,y,-a+cut), Vec3::new(a,y,a-cut),
            Vec3::new(a-cut,y,a), Vec3::new(-a+cut,y,a),
            Vec3::new(-a,y,a-cut), Vec3::new(-a,y,-a+cut),
        ]
    }
    fn triangle(pos: &mut Vec<[f32;3]>, norm: &mut Vec<[f32;3]>,
                a: Vec3, mut b: Vec3, mut c: Vec3, outward: Vec3) {
        let mut n = (b-a).cross(c-a).normalize_or_zero();
        if n.dot(outward) < 0.0 {
            std::mem::swap(&mut b, &mut c);
            n = -n;
        }
        pos.extend([a.to_array(), b.to_array(), c.to_array()]);
        norm.extend([n.to_array(); 3]);
    }
    let rings = [
        ring(-0.5, 0.47, 0.025), ring(-0.47, 0.5, 0.035),
        ring(0.47, 0.5, 0.035), ring(0.5, 0.47, 0.025),
    ];
    let mut pos = Vec::new();
    let mut norm = Vec::new();
    for layer in 0..3 {
        for i in 0..8 {
            let j = (i+1)%8;
            let (a,b,c,d) = (rings[layer][i], rings[layer][j], rings[layer+1][j], rings[layer+1][i]);
            let outward = Vec3::new(a.x+b.x, 0.0, a.z+b.z);
            triangle(&mut pos, &mut norm, a,b,c,outward);
            triangle(&mut pos, &mut norm, a,c,d,outward);
        }
    }
    for (layer, up) in [(0, -Vec3::Y), (3, Vec3::Y)] {
        let center = Vec3::new(0.0, if layer == 0 { -0.5 } else { 0.5 }, 0.0);
        for i in 0..8 {
            triangle(&mut pos, &mut norm, center, rings[layer][i], rings[layer][(i+1)%8], up);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, norm);
    mesh
}

impl ModelCache {
    fn mesh_for(&mut self, shape: Shape, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        let key = match shape { Shape::Box => 0, Shape::Cyl => 1, Shape::Cone => 2, Shape::Sphere => 3, Shape::Chamfer => 4 };
        self.meshes.entry(key).or_insert_with(|| match shape {
            Shape::Box => meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            Shape::Chamfer => meshes.add(chamfer_mesh()),
            Shape::Cyl => meshes.add(Cylinder::new(0.5, 1.0)),
            Shape::Cone => meshes.add(Cone::new(0.5, 1.0)),
            Shape::Sphere => meshes.add(Sphere::new(0.5)),
        }).clone()
    }

    fn mat_for(&mut self, color: [f32; 3], emissive: f32, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        let tier = (emissive * 10.0) as u32;
        let key = (color_key(color), tier);
        self.materials.entry(key).or_insert_with(|| {
            let base = Color::srgb(color[0], color[1], color[2]);
            let em = if emissive > 0.001 {
                LinearRgba::new(color[0] * emissive * 2.2, color[1] * emissive * 2.2, color[2] * emissive * 2.2, 1.0)
            } else { LinearRgba::new(0.0, 0.0, 0.0, 1.0) };
            materials.add(StandardMaterial {
                base_color: base,
                emissive: em,
                // Painted armor, exposed steel and optics use distinct PBR response.
                // Keep emissive surfaces smooth; matte field paint remains rough enough
                // to avoid the plastic toy look under the battlefield key light.
                perceptual_roughness: if emissive > 0.1 { 0.24 } else { 0.78 },
                metallic: if emissive > 0.1 { 0.18 } else { 0.22 },
                ..default()
            })
        }).clone()
    }

    pub fn spawn_part(&mut self, parent: &mut ChildSpawnerCommands, p: &Part, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
        let mh = self.mesh_for(p.shape, meshes);
        let mat = self.mat_for(p.color, p.emissive, materials);
        parent.spawn((
            Mesh3d(mh),
            MeshMaterial3d(mat),
            Transform::from_translation(p.pos).with_rotation(Quat::from_euler(EulerRot::XYZ, p.rot.x, p.rot.y, p.rot.z)).with_scale(p.scale),
        ));
    }

    pub fn build_unit(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, kind: UnitKind, team: u8, position: Vec3) -> Entity {
        let spec = unit_model(kind, team);
        let root = commands.spawn((Transform::from_translation(position), Visibility::Visible, UnitRoot)).id();
        commands.entity(root).with_children(|p| {
            for part in &spec.parts {
                let mh = self.mesh_for(part.shape, meshes);
                let mat = self.mat_for(part.color, part.emissive, materials);
                p.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
            }
            if let Some(off) = spec.turret_offset {
                p.spawn((Transform::from_translation(off), Visibility::Visible, TurretPivot)).with_children(|tp| {
                    for part in &spec.turret_parts {
                        let mh = self.mesh_for(part.shape, meshes);
                        let mat = self.mat_for(part.color, part.emissive, materials);
                        tp.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
                    }
                });
            }
            for (off, parts) in &spec.rotors {
                p.spawn((Transform::from_translation(*off), Spinner::Rotor)).with_children(|sp| {
                    for part in parts {
                        let mh = self.mesh_for(part.shape, meshes);
                        let mat = self.mat_for(part.color, part.emissive, materials);
                        sp.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
                    }
                });
            }
        });
        root
    }

    pub fn build_building(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, kind: BuildingKind, team: u8, position: Vec3) -> Entity {
        let spec = building_model(kind, team);
        let root = commands.spawn((Transform::from_translation(position), Visibility::Visible, BuildingRoot)).id();
        commands.entity(root).with_children(|p| {
            for part in &spec.parts {
                let mh = self.mesh_for(part.shape, meshes);
                let mat = self.mat_for(part.color, part.emissive, materials);
                p.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
            }
            if let Some(off) = spec.turret_offset {
                p.spawn((Transform::from_translation(off), Visibility::Visible, TurretPivot)).with_children(|tp| {
                    for part in &spec.turret_parts {
                        let mh = self.mesh_for(part.shape, meshes);
                        let mat = self.mat_for(part.color, part.emissive, materials);
                        tp.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
                    }
                });
            }
            for (off, parts) in &spec.rotors {
                p.spawn((Transform::from_translation(*off), Spinner::Radar)).with_children(|sp| {
                    for part in parts {
                        let mh = self.mesh_for(part.shape, meshes);
                        let mat = self.mat_for(part.color, part.emissive, materials);
                        sp.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
                    }
                });
            }
        });
        root
    }

    pub fn build_simple_entity(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, parts: &[Part], position: Vec3) -> Entity {
        let root = commands.spawn((Transform::from_translation(position), Visibility::Visible)).id();
        commands.entity(root).with_children(|p| {
            for part in parts {
                let mh = self.mesh_for(part.shape, meshes);
                let mat = self.mat_for(part.color, part.emissive, materials);
                p.spawn((Mesh3d(mh), MeshMaterial3d(mat), part_transform(part)));
            }
        });
        root
    }
}

fn part_transform(part: &Part) -> Transform {
    Transform::from_translation(part.pos)
        .with_rotation(Quat::from_euler(EulerRot::XYZ, part.rot.x, part.rot.y, part.rot.z))
        .with_scale(part.scale)
}

#[derive(Component)]
pub struct UnitRoot;
#[derive(Component)]
pub struct BuildingRoot;
#[derive(Component)]
pub struct TurretPivot;
#[derive(Component, Clone, Copy)]
pub enum Spinner { Rotor, Radar }

// Palette
const TRACK: [f32; 3] = [0.13, 0.14, 0.15];
const WHEEL: [f32; 3] = [0.22, 0.23, 0.25];
const GUNMETAL: [f32; 3] = [0.24, 0.27, 0.30];
const BARREL: [f32; 3] = [0.16, 0.18, 0.20];

fn heavy_cols() -> ([f32; 3], [f32; 3], [f32; 3]) {
    // hull, upper deck, accent (steel blue)
    ([0.23, 0.33, 0.40], [0.30, 0.42, 0.50], [0.25, 0.78, 1.0])
}
fn swarm_cols() -> ([f32; 3], [f32; 3], [f32; 3]) {
    // warm bronze-tan hull, dark chassis, vivid amber accent so Swarm reads clearly distinct from blue-steel Heavy
    ([0.44, 0.32, 0.20], [0.56, 0.40, 0.22], [1.0, 0.62, 0.12])
}
fn proxy_cols() -> ([f32; 3], [f32; 3], [f32; 3]) {
    // sun-bleached sand hull, dusty tan deck, desert-yellow accent for the irregular militia
    ([0.58, 0.48, 0.30], [0.70, 0.60, 0.38], [0.95, 0.78, 0.22])
}

fn tracked_base(hull: [f32; 3], up: [f32; 3], w: f32, len: f32) -> Vec<Part> {
    let mut parts = vec![
        b(TRACK, [-w * 0.5, 0.16, 0.0], [0.20, 0.30, len]),
        b(TRACK, [ w * 0.5, 0.16, 0.0], [0.20, 0.30, len]),
        b(hull, [0.0, 0.34, 0.0], [w * 0.88, 0.24, len * 0.92]),
        b(up, [0.0, 0.48, -len * 0.05], [w * 0.74, 0.10, len * 0.72]),
    ];
    // Individually modeled road wheels, hubs and return rollers create a readable
    // tracked running gear silhouette at the normal RTS camera distance.
    for side in [-1.0_f32, 1.0] {
        for wheel in 0..5 {
            let z = -len * 0.34 + wheel as f32 * (len * 0.68 / 4.0);
            parts.push(c(WHEEL, [side * w * 0.50, 0.18, z], [0.23, 0.20, 0.23]).rot_z(std::f32::consts::FRAC_PI_2));
            parts.push(c(TRACK, [side * w * 0.615, 0.18, z], [0.09, 0.105, 0.09]).rot_z(std::f32::consts::FRAC_PI_2));
        }
        for z in [-len * 0.24, 0.0, len * 0.24] {
            parts.push(c(GUNMETAL, [side * w * 0.50, 0.34, z], [0.12, 0.10, 0.12]).rot_z(std::f32::consts::FRAC_PI_2));
        }
    }
    parts
}

fn wheeled_base(hull: [f32; 3], up: [f32; 3], axles: usize, w: f32, len: f32) -> Vec<Part> {
    let mut v = vec![
        b(hull, [0.0, 0.34, 0.0], [w * 0.86, 0.28, len * 0.94]),
        b(up, [0.0, 0.52, -len * 0.14], [w * 0.80, 0.14, len * 0.42]),
    ];
    for i in 0..axles {
        let z = -len * 0.34 + (i as f32) * (len * 0.68 / (axles.saturating_sub(1).max(1) as f32));
        v.push(b(TRACK, [-w * 0.48, 0.18, z], [0.18, 0.34, 0.24]));
        v.push(b(TRACK, [ w * 0.48, 0.18, z], [0.18, 0.34, 0.24]));
    }
    v
}

fn quad_drone(hull: [f32; 3], accent: [f32; 3], arm: f32) -> (Vec<Part>, Vec<(Vec3, Vec<Part>)>) {
    let mut parts = vec![
        b(hull, [0.0, 0.0, 0.0], [0.32, 0.12, 0.38]),
        b(accent, [0.0, 0.07, -0.08], [0.14, 0.03, 0.18]).em(1.2),
        sph(GUNMETAL, [0.0, -0.09, -0.14], 0.13),
        b(hull, [0.0, 0.0, 0.0], [arm * 1.85, 0.045, 0.06]).rot_y(std::f32::consts::FRAC_PI_4),
        b(hull, [0.0, 0.0, 0.0], [arm * 1.85, 0.045, 0.06]).rot_y(-std::f32::consts::FRAC_PI_4),
    ];
    let mut rotors = Vec::new();
    let d = arm * 0.68;
    for (x, z) in [(-d, -d), (d, -d), (-d, d), (d, d)] {
        parts.push(c(GUNMETAL, [x, 0.04, z], [0.09, 0.06, 0.09]));
        let blade = vec![
            b(TRACK, [0.0, 0.09, 0.0], [0.42, 0.015, 0.045]),
            b(TRACK, [0.0, 0.09, 0.0], [0.045, 0.015, 0.42]),
        ];
        rotors.push((Vec3::new(x, 0.0, z), blade));
    }
    (parts, rotors)
}

/// Lightweight hover height lookup without allocating the model part tree every frame.
pub fn unit_hover_y(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::BrigadeRecon => 2.35,
        UnitKind::SwarmRecon => 2.45,
        UnitKind::SwarmFpv => 1.75,
        UnitKind::SwarmBomber => 3.15,
        UnitKind::SwarmJammer => 2.25,
        UnitKind::ProxySuicideDrone => 1.75,
        UnitKind::ProxyFpvTeam => 1.90,
        _ => 0.04,
    }
}

pub fn unit_model(kind: UnitKind, team: u8) -> ModelSpec {
    let team = kind.def().faction as u8; // model belongs to its own faction
    let _ = team;
    let (hull, up, accent) = match kind.def().faction {
        Faction::IronPact => heavy_cols(),
        Faction::AutoSwarm => swarm_cols(),
        Faction::ProxyForce => proxy_cols(),
    };
    let mut parts = Vec::new();
    let mut turret_parts = Vec::new();
    let mut turret_offset = None;
    let mut rotors = Vec::new();
    let mut hover_y = 0.04;

    match kind {
        UnitKind::BrigadeMcv => {
            parts = wheeled_base(hull, up, 5, 0.95, 1.45);
            // Armored cab forward (-Z), cargo module, crane.
            parts.push(b(up, [0.0, 0.78, -0.44], [0.82, 0.34, 0.40]));
            parts.push(b([0.12, 0.20, 0.26], [0.0, 0.86, -0.64], [0.68, 0.13, 0.03]));
            parts.push(b([0.34, 0.38, 0.42], [0.0, 0.76, 0.22], [0.76, 0.42, 0.78]));
            parts.push(b(accent, [0.0, 0.99, 0.22], [0.55, 0.04, 0.06]).em(1.4));
            parts.push(b(GUNMETAL, [0.34, 1.06, 0.36], [0.07, 0.08, 0.72]).rot_x(-0.5));
            parts.push(c(GUNMETAL, [-0.28, 1.15, -0.18], [0.03, 0.42, 0.03]));
        }
        UnitKind::BrigadeRecon => {
            (parts, rotors) = quad_drone(hull, accent, 0.48);
            hover_y = 2.35;
            parts.push(c(GUNMETAL, [0.0, 0.15, 0.08], [0.03, 0.26, 0.03]));
            parts.push(sph([0.35, 0.85, 1.0], [0.0, 0.30, 0.08], 0.10).em(1.2));
        }
        UnitKind::BrigadeIfv => {
            parts = tracked_base(hull, up, 0.88, 1.05);
            turret_offset = Some(Vec3::new(0.0, 0.56, -0.04));
            turret_parts = vec![
                b(up, [0.0, 0.09, 0.0], [0.42, 0.18, 0.44]),
                c(BARREL, [0.0, 0.12, -0.34], [0.055, 0.44, 0.055]).rot_x(std::f32::consts::FRAC_PI_2),
                b(accent, [0.14, 0.20, -0.05], [0.08, 0.07, 0.10]).em(1.3),
            ];
        }
        UnitKind::BrigadeMbt => {
            parts = tracked_base(hull, up, 0.96, 1.18);
            // Sloped glacis and modular side armor break up the single-box hull silhouette.
            parts.push(b([0.27, 0.34, 0.39], [0.0, 0.48, -0.48], [0.82, 0.17, 0.30]).rot_x(-0.34));
            parts.push(b([0.18, 0.25, 0.30], [0.0, 0.57, 0.43], [0.72, 0.12, 0.20]).rot_x(0.18));
            // Six road wheels and outer track guards on each side.
            for side in [-1.0_f32, 1.0] {
                parts.push(b([0.18, 0.20, 0.22], [side * 0.51, 0.23, 0.0], [0.08, 0.25, 0.94]));
                // Running wheels and hubs are supplied by tracked_base; this outer
                // guard adds the MBT-specific armored skirt above that assembly.
                // ERA reactive armor tiles along both skirts.
                for k in 0..4 {
                    let z = -0.36 + k as f32 * 0.24;
                    parts.push(b([0.27, 0.30, 0.33], [side * 0.55, 0.39, z], [0.08, 0.20, 0.19]).rot_z(side * -0.08));
                }
                // Headlamp clusters and tow points at the front corners.
                parts.push(sph([0.82, 0.86, 0.78], [side * 0.34, 0.48, -0.61], 0.075).em(0.22));
                parts.push(c(GUNMETAL, [side * 0.39, 0.27, -0.60], [0.06, 0.10, 0.06]));
            }
            // Rear exhausts and engine access panels.
            parts.push(b([0.16, 0.18, 0.20], [-0.28, 0.55, 0.49], [0.18, 0.06, 0.16]));
            parts.push(b([0.16, 0.18, 0.20], [0.28, 0.55, 0.49], [0.18, 0.06, 0.16]));
            parts.push(b([0.34, 0.39, 0.42], [0.0, 0.61, 0.25], [0.48, 0.035, 0.28]));
            
            turret_offset = Some(Vec3::new(0.0, 0.56, 0.02));
            turret_parts = vec![
                b(up, [0.0, 0.11, 0.0], [0.58, 0.22, 0.64]),
                b(hull, [0.0, 0.14, -0.30], [0.50, 0.18, 0.20]),
                // 120mm smoothbore barrel with thermal sleeve
                c(BARREL, [0.0, 0.13, -0.68], [0.07, 0.72, 0.07]).rot_x(std::f32::consts::FRAC_PI_2),
                c(GUNMETAL, [0.0, 0.13, -0.52], [0.09, 0.28, 0.09]).rot_x(std::f32::consts::FRAC_PI_2),
                // Commander optic & APS radar panels on turret corners
                b(GUNMETAL, [0.16, 0.28, 0.05], [0.16, 0.12, 0.18]),
                b(accent, [0.16, 0.30, -0.04], [0.10, 0.05, 0.02]).em(1.5),
                b([0.32, 0.48, 0.56], [-0.28, 0.14, -0.22], [0.04, 0.13, 0.18]).rot_y(0.4),
                b([0.32, 0.48, 0.56], [0.28, 0.14, -0.22], [0.04, 0.13, 0.18]).rot_y(-0.4),
                b(BARREL, [-0.24, 0.08, -0.30], [0.10, 0.06, 0.12]),
                b(BARREL, [0.24, 0.08, -0.30], [0.10, 0.06, 0.12]),
            ];
        }
        UnitKind::BrigadeHowitzer => {
            parts = tracked_base(hull, up, 0.92, 1.14);
            parts.push(b(GUNMETAL, [-0.34, 0.14, 0.62], [0.12, 0.10, 0.30]).rot_y(0.35));
            parts.push(b(GUNMETAL, [0.34, 0.14, 0.62], [0.12, 0.10, 0.30]).rot_y(-0.35));
            turret_offset = Some(Vec3::new(0.0, 0.56, 0.10));
            turret_parts = vec![
                b(up, [0.0, 0.15, 0.0], [0.62, 0.30, 0.66]),
                c(BARREL, [0.0, 0.34, -0.56], [0.09, 1.05, 0.09]).rot_x(std::f32::consts::FRAC_PI_2 - 0.34),
                b(BARREL, [0.0, 0.52, -1.04], [0.13, 0.09, 0.16]),
            ];
        }
        UnitKind::BrigadeMlrs => {
            parts = wheeled_base(hull, up, 4, 0.92, 1.42);
            parts.push(b(up, [0.0, 0.78, -0.46], [0.82, 0.32, 0.36]));
            turret_offset = Some(Vec3::new(0.0, 0.64, 0.22));
            let mut pods = vec![b(GUNMETAL, [0.0, 0.10, 0.0], [0.56, 0.14, 0.56])];
            for x in [-0.18, 0.0, 0.18] {
                for y in [0.20, 0.34] {
                    pods.push(b([0.20, 0.26, 0.31], [x, y, -0.10], [0.15, 0.13, 0.78]).rot_x(0.55));
                    pods.push(b(accent, [x, y + 0.21, -0.43], [0.12, 0.10, 0.05]).rot_x(0.55).em(0.8));
                }
            }
            turret_parts = pods;
        }
        UnitKind::BrigadeLaserAd => {
            parts = wheeled_base(hull, up, 4, 0.90, 1.30);
            turret_offset = Some(Vec3::new(0.0, 0.60, 0.0));
            turret_parts = vec![
                b(up, [0.0, 0.14, 0.0], [0.56, 0.28, 0.56]),
                b([0.14, 0.95, 1.0], [0.0, 0.16, -0.29], [0.36, 0.14, 0.04]).em(2.5),
                // Rotating phased array plate
                b(GUNMETAL, [0.0, 0.44, 0.10], [0.05, 0.34, 0.05]),
                b(up, [0.0, 0.64, 0.10], [0.48, 0.24, 0.05]).rot_x(-0.2),
                b(accent, [0.0, 0.64, 0.07], [0.38, 0.16, 0.02]).em(1.4),
            ];
        }
        UnitKind::BrigadeCiws => {
            parts = wheeled_base(hull, up, 4, 0.92, 1.32);
            parts.push(c(GUNMETAL, [0.0, 0.70, 0.26], [0.32, 0.22, 0.32]));
            parts.push(sph(up, [0.0, 0.88, 0.26], 0.34));
            turret_offset = Some(Vec3::new(0.0, 0.58, -0.18));
            turret_parts = vec![
                b(up, [0.0, 0.14, 0.0], [0.46, 0.26, 0.44]),
                c(BARREL, [0.0, 0.18, -0.40], [0.16, 0.56, 0.16]).rot_x(std::f32::consts::FRAC_PI_2),
            ];
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                turret_parts.push(c(BARREL, [a.cos() * 0.09, 0.18 + a.sin() * 0.09, -0.46], [0.04, 0.54, 0.04]).rot_x(std::f32::consts::FRAC_PI_2));
            }
        }
        UnitKind::BrigadeLmr => {
            parts = wheeled_base(hull, up, 4, 0.90, 1.36);
            parts.push(b(up, [0.0, 0.76, -0.42], [0.80, 0.28, 0.34]));
            turret_offset = Some(Vec3::new(0.0, 0.62, 0.22));
            for x in [-0.20, 0.20] {
                for y in [0.12, 0.28] {
                    turret_parts.push(c([0.42, 0.45, 0.48], [x, y + 0.06, 0.0], [0.16, 0.86, 0.16]).rot_x(std::f32::consts::FRAC_PI_2 - 0.58));
                    turret_parts.push(c(accent, [x, y + 0.31, -0.35], [0.14, 0.06, 0.14]).rot_x(std::f32::consts::FRAC_PI_2 - 0.58).em(1.2));
                }
            }
        }
        UnitKind::BrigadeEw => {
            parts = wheeled_base(hull, up, 3, 0.92, 1.26);
            // Big flat AESA jamming panel on mast + whip antennas + cooling unit
            parts.push(c(GUNMETAL, [0.0, 0.90, 0.10], [0.10, 0.66, 0.10]));
            turret_offset = Some(Vec3::new(0.0, 1.18, 0.10));
            turret_parts = vec![
                b(up, [0.0, 0.0, 0.0], [0.86, 0.48, 0.09]),
                b(accent, [0.0, 0.0, -0.05], [0.70, 0.34, 0.02]).em(1.3),
            ];
            parts.push(c(BARREL, [-0.32, 0.95, -0.44], [0.02, 0.56, 0.02]));
            parts.push(c(BARREL, [0.32, 0.95, -0.44], [0.02, 0.56, 0.02]));
        }
        // ---------------- Swarm ----------------
        UnitKind::SwarmMcv => {
            parts = wheeled_base(hull, up, 4, 1.08, 1.36);
            for sx in [-1.0_f32, 1.0] {
                for z in [-0.48, 0.0, 0.48] {
                    parts.push(b(up, [sx * 0.58, 0.30, z], [0.22, 0.26, 0.22]).rot_z(-sx * 0.3));
                    parts.push(b(TRACK, [sx * 0.70, 0.14, z], [0.16, 0.18, 0.28]));
                }
            }
            parts.push(b(hull, [0.0, 0.86, 0.05], [0.78, 0.52, 0.90]));
            parts.push(b(accent, [0.0, 0.88, -0.41], [0.56, 0.10, 0.03]).em(1.8));
            parts.push(c(GUNMETAL, [0.0, 1.30, 0.16], [0.06, 0.36, 0.06]));
            parts.push(sph(accent, [0.0, 1.50, 0.16], 0.12).em(2.0));
        }
        UnitKind::SwarmRecon => {
            (parts, rotors) = quad_drone(up, accent, 0.46);
            hover_y = 2.45;
            parts.push(sph(accent, [0.0, -0.11, -0.15], 0.13).em(1.6));
        }
        UnitKind::SwarmUgv => {
            parts = wheeled_base(up, hull, 4, 0.82, 1.06);
            parts.push(c(GUNMETAL, [0.0, 0.62, -0.34], [0.16, 0.14, 0.16]));
            parts.push(c(accent, [0.0, 0.64, -0.34], [0.17, 0.04, 0.17]).em(1.6));
            turret_offset = Some(Vec3::new(0.0, 0.58, 0.06));
            turret_parts = vec![
                b(hull, [0.0, 0.08, 0.0], [0.38, 0.16, 0.38]),
                c(BARREL, [0.0, 0.10, -0.30], [0.055, 0.42, 0.055]).rot_x(std::f32::consts::FRAC_PI_2),
            ];
        }
        UnitKind::SwarmFpv => {
            (parts, rotors) = quad_drone(up, accent, 0.30);
            // Explosive charge strapped under belly (makes it immediately read as kamikaze FPV).
            parts.push(c([0.55, 0.20, 0.10], [0.0, -0.15, 0.0], [0.15, 0.26, 0.15]).em(0.4));
            parts.push(b(accent, [0.0, -0.15, -0.08], [0.06, 0.06, 0.02]).em(2.0));
            hover_y = 1.75;
        }
        UnitKind::SwarmLmr => {
            parts = tracked_base(hull, up, 0.84, 1.06);
            turret_offset = Some(Vec3::new(0.0, 0.56, 0.04));
            turret_parts = vec![b(GUNMETAL, [0.0, 0.08, 0.0], [0.66, 0.14, 0.66])];
            for x in [-0.20, 0.0, 0.20] {
                for z in [-0.20, 0.0, 0.20] {
                    turret_parts.push(b([0.30, 0.28, 0.26], [x, 0.30, z], [0.17, 0.42, 0.17]).rot_x(0.45));
                    turret_parts.push(b(accent, [x, 0.49, z - 0.08], [0.13, 0.05, 0.13]).rot_x(0.45).em(1.2));
                }
            }
        }
        UnitKind::SwarmBomber => {
            // Flying-wing UAV with two underwing glide munitions
            parts = vec![
                b(up, [0.0, 0.0, 0.0], [0.36, 0.11, 0.86]),
                b(up, [-0.44, 0.0, 0.10], [0.62, 0.06, 0.48]).rot_y(0.38),
                b(up, [0.44, 0.0, 0.10], [0.62, 0.06, 0.48]).rot_y(-0.38),
                b(accent, [0.0, 0.06, -0.22], [0.22, 0.02, 0.24]).em(1.6),
                c([0.42, 0.42, 0.44], [-0.32, -0.10, -0.06], [0.10, 0.52, 0.10]).rot_x(std::f32::consts::FRAC_PI_2),
                c([0.42, 0.42, 0.44], [0.32, -0.10, -0.06], [0.10, 0.52, 0.10]).rot_x(std::f32::consts::FRAC_PI_2),
                sph(accent, [0.0, -0.07, -0.36], 0.09).em(1.8),
            ];
            hover_y = 3.15;
        }
        UnitKind::SwarmCiws => {
            parts = wheeled_base(hull, up, 4, 0.88, 1.18);
            turret_offset = Some(Vec3::new(0.0, 0.56, 0.0));
            turret_parts = vec![
                b(up, [0.0, 0.12, 0.0], [0.42, 0.24, 0.40]),
                b(BARREL, [-0.08, 0.18, -0.36], [0.07, 0.07, 0.54]),
                b(BARREL, [0.08, 0.18, -0.36], [0.07, 0.07, 0.54]),
                b(accent, [0.0, 0.28, 0.04], [0.20, 0.06, 0.20]).em(1.2),
            ];
        }
        UnitKind::SwarmJammer => {
            (parts, rotors) = quad_drone(hull, accent, 0.55);
            hover_y = 2.25;
            parts.push(c(GUNMETAL, [0.0, -0.18, 0.0], [0.42, 0.08, 0.42]));
            parts.push(c(accent, [0.0, -0.23, 0.0], [0.34, 0.03, 0.34]).em(2.4));
            for (x, z) in [(-0.28, 0.0), (0.28, 0.0), (0.0, -0.28), (0.0, 0.28)] {
                parts.push(c(accent, [x, 0.24, z], [0.025, 0.40, 0.025]).em(1.4));
            }
        }
        UnitKind::SwarmRocket => {
            parts = wheeled_base(up, hull, 3, 0.88, 1.28);
            parts.push(b(up, [0.0, 0.72, -0.42], [0.78, 0.26, 0.32]));
            turret_offset = Some(Vec3::new(0.0, 0.58, 0.16));
            for x in [-0.24, -0.08, 0.08, 0.24] {
                for y in [0.16, 0.30] {
                    turret_parts.push(c([0.28, 0.26, 0.24], [x, y, 0.0], [0.13, 0.92, 0.13]).rot_x(std::f32::consts::FRAC_PI_2 - 0.5));
                    turret_parts.push(c(accent, [x, y + 0.22, -0.40], [0.12, 0.08, 0.12]).rot_x(std::f32::consts::FRAC_PI_2 - 0.5).em(1.4));
                }
            }
        }
        UnitKind::SwarmHeavy => {
            // Heavy bipedal combat mech silhouette (two legs, hip, torso pod, twin shoulder pods)
            parts = vec![
                b(TRACK, [-0.24, 0.10, -0.06], [0.26, 0.18, 0.42]),
                b(TRACK, [0.24, 0.10, -0.06], [0.26, 0.18, 0.42]),
                b(GUNMETAL, [-0.24, 0.40, 0.02], [0.18, 0.44, 0.20]),
                b(GUNMETAL, [0.24, 0.40, 0.02], [0.18, 0.44, 0.20]),
                b(hull, [0.0, 0.68, 0.0], [0.66, 0.20, 0.44]),
            ];
            turret_offset = Some(Vec3::new(0.0, 0.80, 0.0));
            turret_parts = vec![
                b(up, [0.0, 0.22, 0.0], [0.68, 0.36, 0.58]),
                b(accent, [0.0, 0.24, -0.30], [0.46, 0.07, 0.04]).em(2.2),
                b(hull, [-0.44, 0.34, 0.02], [0.22, 0.28, 0.46]),
                b(hull, [0.44, 0.34, 0.02], [0.22, 0.28, 0.46]),
                c(BARREL, [-0.44, 0.30, -0.34], [0.09, 0.50, 0.09]).rot_x(std::f32::consts::FRAC_PI_2),
                c(BARREL, [0.44, 0.30, -0.34], [0.09, 0.50, 0.09]).rot_x(std::f32::consts::FRAC_PI_2),
            ];
        }
        // ---------------- ProxyForce ----------------
        UnitKind::ProxyCommandTruck => {
            parts = wheeled_base(hull, up, 4, 0.94, 1.38);
            parts.push(b(up, [0.0, 0.74, -0.20], [0.74, 0.26, 0.56]));
            parts.push(b([0.10, 0.12, 0.12], [0.0, 0.74, -0.50], [0.62, 0.20, 0.04]));
            parts.push(c(GUNMETAL, [0.0, 1.10, 0.26], [0.05, 0.62, 0.05]));
            parts.push(sph(accent, [0.0, 1.44, 0.26], 0.11).em(2.2));
            parts.push(b(accent, [0.0, 0.44, -0.70], [0.70, 0.10, 0.03]).em(1.4));
            parts.push(c(GUNMETAL, [-0.30, 0.80, 0.10], [0.16, 0.10, 0.16]));
            parts.push(c(GUNMETAL, [0.30, 0.80, 0.10], [0.16, 0.10, 0.16]));
        }
        UnitKind::ProxyGunTruck => {
            parts = wheeled_base(hull, up, 3, 0.82, 1.16);
            parts.push(b(up, [0.0, 0.70, -0.22], [0.68, 0.22, 0.48]));
            parts.push(b([0.10, 0.12, 0.12], [0.0, 0.72, -0.46], [0.56, 0.16, 0.04]));
            turret_offset = Some(Vec3::new(0.0, 0.62, 0.16));
            turret_parts = vec![
                b(GUNMETAL, [0.0, 0.06, 0.0], [0.16, 0.16, 0.16]),
                c(GUNMETAL, [0.0, 0.10, 0.0], [0.24, 0.06, 0.24]),
                b(BARREL, [0.0, 0.16, -0.32], [0.05, 0.05, 0.62]),
                b(BARREL, [0.0, 0.16, -0.10], [0.09, 0.14, 0.20]),
                b(accent, [0.0, 0.20, 0.12], [0.12, 0.05, 0.12]).em(1.6),
            ];
        }
        UnitKind::ProxyRocketTruck => {
            parts = wheeled_base(hull, up, 3, 0.86, 1.24);
            parts.push(b(up, [0.0, 0.68, -0.26], [0.70, 0.22, 0.44]));
            parts.push(b([0.10, 0.12, 0.12], [0.0, 0.70, -0.50], [0.56, 0.16, 0.04]));
            turret_offset = Some(Vec3::new(0.0, 0.58, 0.20));
            turret_parts = vec![b(GUNMETAL, [0.0, 0.06, 0.0], [0.26, 0.14, 0.26])];
            for x in [-0.15, 0.0, 0.15] {
                for y in [0.16, 0.30] {
                    turret_parts.push(c([0.30, 0.28, 0.24], [x, y, 0.02], [0.12, 0.80, 0.12]).rot_x(std::f32::consts::FRAC_PI_2 - 0.5));
                    turret_parts.push(c(accent, [x, y + 0.18, -0.34], [0.11, 0.07, 0.11]).rot_x(std::f32::consts::FRAC_PI_2 - 0.5).em(1.4));
                }
            }
        }
        UnitKind::ProxyMotorbike => {
            // Light motorbike scout with a single rider.
            parts = vec![
                b(hull, [0.0, 0.34, 0.0], [0.22, 0.18, 0.78]),
                c(TRACK, [0.0, 0.20, -0.38], [0.22, 0.08, 0.22]).rot_z(std::f32::consts::FRAC_PI_2),
                c(TRACK, [0.0, 0.20, 0.38], [0.22, 0.08, 0.22]).rot_z(std::f32::consts::FRAC_PI_2),
                b(up, [0.0, 0.46, -0.14], [0.20, 0.10, 0.40]),
                b(GUNMETAL, [0.0, 0.62, 0.02], [0.24, 0.30, 0.20]),
                sph(hull, [0.0, 0.84, 0.02], 0.16),
                b(accent, [0.0, 0.74, -0.10], [0.26, 0.06, 0.04]).em(1.6),
                b(GUNMETAL, [0.0, 0.54, -0.44], [0.24, 0.04, 0.04]),
            ];
        }
        UnitKind::ProxySuicideDrone => {
            (parts, rotors) = quad_drone(hull, accent, 0.30);
            parts.push(c([0.50, 0.28, 0.10], [0.0, -0.15, 0.0], [0.15, 0.24, 0.15]).em(0.4));
            parts.push(b(accent, [0.0, -0.15, -0.09], [0.06, 0.06, 0.02]).em(2.0));
            hover_y = 1.75;
        }
        UnitKind::ProxyFpvTeam => {
            (parts, rotors) = quad_drone(up, accent, 0.33);
            parts.push(c([0.52, 0.22, 0.10], [0.0, -0.16, 0.0], [0.14, 0.22, 0.14]).em(0.4));
            parts.push(b(accent, [0.0, 0.08, 0.14], [0.08, 0.03, 0.08]).em(2.0));
            hover_y = 1.90;
        }
        UnitKind::ProxyRpgSquad => {
            // Three irregular fighters, one with a shoulder RPG tube.
            for (x, z) in [(-0.24, 0.0), (0.0, -0.12), (0.24, 0.06)] {
                parts.push(b(GUNMETAL, [x, 0.22, z], [0.12, 0.30, 0.12]));
                parts.push(b(up, [x, 0.46, z], [0.22, 0.26, 0.16]));
                parts.push(sph(hull, [x, 0.66, z], 0.15));
                parts.push(b(accent, [x, 0.56, z - 0.08], [0.18, 0.05, 0.03]).em(1.0));
            }
            parts.push(c(GUNMETAL, [-0.16, 0.56, -0.36], [0.07, 0.84, 0.07]).rot_x(std::f32::consts::FRAC_PI_2 - 0.25));
            parts.push(c(accent, [-0.16, 0.66, -0.76], [0.06, 0.10, 0.06]).rot_x(std::f32::consts::FRAC_PI_2 - 0.25).em(1.6));
        }
        UnitKind::ProxySniper => {
            // Two camouflaged marksmen, one with a long rifle.
            for (x, z) in [(-0.18, 0.02), (0.18, -0.08)] {
                parts.push(b(TRACK, [x, 0.18, z], [0.16, 0.22, 0.16]));
                parts.push(b(up, [x, 0.40, z], [0.24, 0.24, 0.18]));
                parts.push(sph(hull, [x, 0.60, z], 0.14));
                parts.push(b(accent, [x, 0.50, z - 0.09], [0.18, 0.04, 0.03]).em(0.8));
            }
            parts.push(b(GUNMETAL, [-0.18, 0.56, -0.48], [0.04, 0.04, 0.70]));
            parts.push(b(BARREL, [-0.18, 0.56, -0.86], [0.03, 0.03, 0.26]));
        }
        UnitKind::ProxyManpads => {
            // Two-man air-defence team with a shoulder launcher.
            for (x, z) in [(-0.18, 0.04), (0.16, -0.02)] {
                parts.push(b(GUNMETAL, [x, 0.22, z], [0.13, 0.30, 0.13]));
                parts.push(b(up, [x, 0.46, z], [0.22, 0.26, 0.17]));
                parts.push(sph(hull, [x, 0.66, z], 0.14));
            }
            parts.push(c(GUNMETAL, [0.16, 0.78, -0.14], [0.10, 0.78, 0.10]).rot_x(std::f32::consts::FRAC_PI_2 - 0.9));
            parts.push(c(accent, [0.16, 0.98, -0.34], [0.08, 0.10, 0.08]).rot_x(std::f32::consts::FRAC_PI_2 - 0.9).em(2.0));
        }
        UnitKind::ProxyTunnelRaiders => {
            // Compact raider cell with packs and a demolition charge.
            for (x, z) in [(-0.26, 0.02), (0.0, -0.10), (0.26, 0.04)] {
                parts.push(b(TRACK, [x, 0.20, z], [0.13, 0.28, 0.13]));
                parts.push(b(hull, [x, 0.44, z], [0.24, 0.26, 0.18]));
                parts.push(sph(up, [x, 0.64, z], 0.14));
                parts.push(b(up, [x, 0.50, z + 0.12], [0.18, 0.24, 0.10]));
                parts.push(b(accent, [x, 0.54, z - 0.09], [0.18, 0.04, 0.03]).em(1.0));
            }
            parts.push(b([0.50, 0.28, 0.10], [0.36, 0.20, -0.20], [0.18, 0.16, 0.18]).em(0.4));
            parts.push(c(GUNMETAL, [-0.20, 0.50, -0.34], [0.05, 0.44, 0.05]).rot_x(std::f32::consts::FRAC_PI_2 - 0.3));
        }
        UnitKind::ProxyScudLauncher => {
            parts = wheeled_base(hull, up, 4, 1.0, 1.62);
            parts.push(b(up, [0.0, 0.70, -0.34], [0.76, 0.22, 0.42]));
            parts.push(b([0.10, 0.12, 0.12], [0.0, 0.72, -0.58], [0.60, 0.16, 0.04]));
            turret_offset = Some(Vec3::new(0.0, 0.66, 0.18));
            turret_parts = vec![
                b(GUNMETAL, [0.0, 0.06, 0.0], [0.30, 0.14, 0.30]),
                c([0.42, 0.40, 0.34], [0.0, 0.30, -0.10], [0.22, 1.34, 0.22]).rot_x(0.42),
                cone(accent, [0.0, 0.58, -0.82], [0.20, 0.30, 0.20]).rot_x(0.42).em(0.8),
                b(accent, [0.0, 0.18, 0.22], [0.28, 0.05, 0.10]).em(1.4),
            ];
        }
    }

    ModelSpec { parts, turret_offset, turret_parts, rotors, hover_y }
}

pub fn building_model(kind: BuildingKind, team: u8) -> ModelSpec {
    let team = if kind.shared() { team } else { kind.def().faction as u8 };
    let (hull, up, accent) = match team {
        0 => heavy_cols(),
        2 => proxy_cols(),
        _ => swarm_cols(),
    };
    let concrete = [0.28, 0.30, 0.32];
    let dark_concrete = [0.20, 0.22, 0.24];
    let w = kind.def().w as f32;
    let h = kind.def().h as f32;
    let span = (w.min(h) * 0.82).max(1.3);

    let mut parts = vec![
        b(concrete, [0.0, 0.06, 0.0], [span, 0.12, span]),
        b(dark_concrete, [0.0, 0.13, 0.0], [span * 0.92, 0.04, span * 0.92]),
    ];
    // Paved access apron, edge markings and service panels give each building
    // a consistent architectural scale without changing its footprint.
    parts.push(b(dark_concrete, [0.0, 0.145, -span * 0.40], [span * 0.56, 0.025, span * 0.18]));
    for side in [-1.0, 1.0] {
        for slot in [-0.24, 0.0, 0.24] {
            parts.push(b([0.42, 0.45, 0.45], [side * span * 0.46, 0.19, slot * span], [span * 0.035, 0.07, span * 0.15]));
        }
        parts.push(b([0.68, 0.60, 0.36], [side * span * 0.27, 0.17, -span * 0.40], [span * 0.035, 0.025, span * 0.15]));
    }
    let mut turret_parts = Vec::new();
    let mut turret_offset = None;
    let mut rotors = Vec::new();

    // Corner team accent trim lights so base silhouettes read team alignment from afar.
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        parts.push(b(accent, [sx * span * 0.44, 0.17, sz * span * 0.44], [0.12, 0.06, 0.12]).em(1.5));
        // Reinforced concrete corner piers and inset footing bands.
        parts.push(b(dark_concrete, [sx * span * 0.39, 0.27, sz * span * 0.39], [0.16, 0.22, 0.16]));
    }
    // Roof service details: raised ventilation banks and access hatches.
    for x in [-0.28, 0.0, 0.28] {
        parts.push(b(GUNMETAL, [x * span, 0.16, span * 0.27], [span * 0.16, 0.10, span * 0.18]));
        parts.push(b([0.38, 0.42, 0.45], [x * span, 0.22, span * 0.27], [span * 0.12, 0.025, span * 0.14]));
    }
    parts.push(b(dark_concrete, [0.0, 0.16, -span * 0.28], [span * 0.22, 0.08, span * 0.18]));

    match kind {
        BuildingKind::SolarStation => {
            for x in [-0.78, 0.0, 0.78] {
                for z in [-0.72, 0.18] {
                    parts.push(c(GUNMETAL, [x, 0.30, z], [0.10, 0.35, 0.10]));
                    parts.push(b([0.23, 0.29, 0.32], [x, 0.52, z], [0.70, 0.07, 0.78]).rot_x(0.18));
                    parts.push(b([0.09, 0.22, 0.34], [x, 0.57, z], [0.64, 0.035, 0.72]).rot_x(0.18));
                    for dx in [-0.16, 0.0, 0.16] {
                        parts.push(b([0.34, 0.46, 0.53], [x + dx, 0.595, z], [0.012, 0.012, 0.66]).rot_x(0.18));
                    }
                }
            }
            parts.push(b(hull, [0.0, 0.36, 0.92], [1.85, 0.38, 0.40]));
            parts.push(b(accent, [0.0, 0.44, 1.13], [1.4, 0.10, 0.03]).em(1.0));
        }
        BuildingKind::NuclearStation => {
            parts.push(b(hull, [0.0, 0.38, 0.38], [2.1, 0.46, 1.0]));
            for x in [-0.62, 0.62] {
                parts.push(c(concrete, [x, 0.55, -0.42], [0.85, 0.70, 0.85]));
                parts.push(c(up, [x, 1.05, -0.42], [0.75, 0.30, 0.75]));
                parts.push(c(dark_concrete, [x, 1.22, -0.42], [0.79, 0.06, 0.79]));
            }
            for x in [-0.75, -0.38, 0.0, 0.38, 0.75] {
                parts.push(b(GUNMETAL, [x, 0.65, 0.40], [0.22, 0.10, 0.62]));
            }
            parts.push(b(accent, [0.0, 0.38, 0.90], [1.8, 0.12, 0.04]).em(1.2));
        }
        BuildingKind::OreProcessing => {
            parts.push(b(hull, [-0.42, 0.49, 0.0], [1.15, 0.66, 1.85]));
            parts.push(b(up, [-0.42, 0.85, 0.0], [1.23, 0.09, 1.92]));
            for z in [-0.62, 0.0, 0.62] {
                parts.push(c(concrete, [0.65, 0.62, z], [0.55, 0.94, 0.55]));
                parts.push(c(up, [0.65, 1.11, z], [0.57, 0.08, 0.57]));
            }
            for z in [-0.65, -0.32, 0.0, 0.32, 0.65] {
                parts.push(b(GUNMETAL, [-0.42, 0.91, z], [0.85, 0.035, 0.12]));
            }
            parts.push(b(accent, [-0.42, 0.43, -0.94], [0.85, 0.10, 0.04]).em(1.0));
        }
        BuildingKind::BrigadeHq => {
            parts.extend([
                b(hull, [0.0, 0.42, 0.0], [2.1, 0.56, 2.1]),
                b(up, [0.0, 0.86, -0.15], [1.5, 0.42, 1.4]),
                b(GUNMETAL, [0.0, 1.28, -0.15], [0.95, 0.44, 0.95]),
                b(accent, [0.0, 1.12, -0.63], [0.78, 0.08, 0.04]).em(2.0),
                b(concrete, [0.68, 0.72, 0.72], [0.75, 0.04, 0.75]), // helipad
                b([0.9, 0.9, 0.92], [0.68, 0.745, 0.72], [0.08, 0.01, 0.42]),
                b([0.9, 0.9, 0.92], [0.68, 0.745, 0.72], [0.30, 0.01, 0.08]),
            ]);
            rotors.push((Vec3::new(-0.22, 1.54, -0.15), vec![
                c(GUNMETAL, [0.0, 0.08, 0.0], [0.06, 0.16, 0.06]),
                b(up, [0.0, 0.20, 0.0], [0.62, 0.26, 0.06]).rot_x(-0.25),
            ]));
            parts.push(sph(up, [0.34, 1.56, -0.18], 0.42));
        }
        BuildingKind::SwarmHive => {
            parts.extend([
                b(up, [0.0, 0.38, 0.0], [2.2, 0.50, 2.2]),
                b(hull, [0.0, 0.82, 0.0], [1.6, 0.42, 1.6]).rot_y(std::f32::consts::FRAC_PI_4),
                b(hull, [0.0, 0.86, 0.0], [1.6, 0.42, 1.6]),
                c(accent, [0.0, 1.16, 0.0], [0.86, 0.34, 0.86]).em(1.4),
                cone(up, [0.0, 1.46, 0.0], [1.25, 0.36, 1.25]),
            ]);
            for (x, z) in [(-0.9, -0.9), (0.9, -0.9), (-0.9, 0.9), (0.9, 0.9)] {
                parts.push(c(GUNMETAL, [x, 0.65, z], [0.30, 0.92, 0.30]));
                parts.push(c(accent, [x, 1.14, z], [0.24, 0.08, 0.24]).em(2.2));
            }
            rotors.push((Vec3::new(0.0, 1.72, 0.0), vec![
                b(GUNMETAL, [0.0, 0.0, 0.0], [1.1, 0.05, 0.08]),
                b(GUNMETAL, [0.0, 0.0, 0.0], [0.08, 0.05, 1.1]),
            ]));
        }
        BuildingKind::EnergyPlant | BuildingKind::FusionCell => {
            let power_col = if kind == BuildingKind::EnergyPlant { [0.2, 0.85, 1.0] } else { [1.0, 0.62, 0.12] };
            parts.extend([
                b(hull, [0.0, 0.40, 0.0], [span * 0.86, 0.52, span * 0.86]),
                c(GUNMETAL, [-0.35, 0.78, 0.15], [0.48, 0.64, 0.48]),
                c(GUNMETAL, [0.35, 0.78, 0.15], [0.48, 0.64, 0.48]),
                c(power_col, [-0.35, 1.12, 0.15], [0.40, 0.06, 0.40]).em(2.2),
                c(power_col, [0.35, 1.12, 0.15], [0.40, 0.06, 0.40]).em(2.2),
                b(accent, [0.0, 0.55, -span * 0.43], [span * 0.62, 0.14, 0.04]).em(1.6),
            ]);
            if kind == BuildingKind::EnergyPlant {
                parts.push(c(GUNMETAL, [0.0, 0.85, 0.0], [0.22, 1.1, 0.22]));
            }
        }
        BuildingKind::ComputeCenter | BuildingKind::EdgeCompute => {
            parts.push(b(dark_concrete, [0.0, 0.55, 0.0], [span * 0.88, 0.86, span * 0.88]));
            for x in [-0.42, -0.14, 0.14, 0.42] {
                for z in [-0.42, 0.42] {
                    parts.push(b(GUNMETAL, [x, 1.02, z], [0.20, 0.42, 0.20]));
                    parts.push(b(accent, [x, 1.25, z], [0.16, 0.06, 0.16]).em(2.0));
                }
            }
            parts.push(b(accent, [0.0, 0.62, -span * 0.45], [span * 0.72, 0.28, 0.03]).em(1.5));
        }
        BuildingKind::ArmorFactory | BuildingKind::ArtilleryYard | BuildingKind::DroneAssembly | BuildingKind::AeroHive => {
            let span_x = span * 0.90;
            parts.extend([
                b(hull, [0.0, 0.48, 0.15], [span_x, 0.68, span_x * 0.90]),
                b(up, [0.0, 0.86, 0.15], [span_x * 1.02, 0.10, span_x * 0.92]),
                // Large dark hangar entrance facing -Z
                b([0.07, 0.09, 0.11], [0.0, 0.42, -span_x * 0.30 - 0.14], [span_x * 0.56, 0.54, 0.05]),
                b(accent, [0.0, 0.73, -span_x * 0.30 - 0.16], [span_x * 0.62, 0.06, 0.05]).em(1.8),
            ]);
            // Roof gantry crane or radar mast
            parts.push(b(GUNMETAL, [-0.55, 1.14, 0.15], [0.10, 0.52, 0.10]));
            parts.push(b(GUNMETAL, [0.0, 1.38, 0.15], [1.4, 0.08, 0.10]));
            if kind == BuildingKind::AeroHive || kind == BuildingKind::DroneAssembly {
                parts.push(cone(accent, [0.45, 1.10, 0.30], [0.24, 0.40, 0.24]).em(1.4));
                parts.push(cone(accent, [-0.45, 1.10, 0.30], [0.24, 0.40, 0.24]).em(1.4));
            }
        }
        BuildingKind::RadarStation | BuildingKind::RelayMast => {
            parts.extend([
                b(hull, [0.0, 0.34, 0.0], [1.1, 0.38, 1.1]),
                b(GUNMETAL, [0.0, 0.88, 0.0], [0.32, 0.74, 0.32]),
            ]);
            rotors.push((Vec3::new(0.0, 1.30, 0.0), vec![
                b(GUNMETAL, [0.0, 0.0, 0.0], [0.20, 0.14, 0.20]),
                b(up, [0.0, 0.22, 0.0], [1.32, 0.58, 0.08]).rot_x(-0.2),
                b(accent, [0.0, 0.22, -0.05], [1.12, 0.40, 0.02]).rot_x(-0.2).em(1.5),
            ]));
            if kind == BuildingKind::RelayMast {
                parts.push(c(accent, [0.0, 1.88, 0.0], [0.08, 0.56, 0.08]).em(2.0));
            }
        }
        BuildingKind::LaserSite | BuildingKind::LaserNest => {
            parts.extend([
                b(dark_concrete, [0.0, 0.38, 0.0], [1.22, 0.48, 1.22]),
                c(GUNMETAL, [0.0, 0.72, 0.0], [0.88, 0.24, 0.88]),
            ]);
            turret_offset = Some(Vec3::new(0.0, 0.86, 0.0));
            turret_parts = vec![
                b(up, [0.0, 0.20, 0.0], [0.66, 0.38, 0.72]),
                c(GUNMETAL, [0.0, 0.34, -0.52], [0.36, 0.76, 0.36]).rot_x(std::f32::consts::FRAC_PI_2 - 0.35),
                c(accent, [0.0, 0.47, -0.88], [0.30, 0.05, 0.30]).rot_x(std::f32::consts::FRAC_PI_2 - 0.35).em(2.8),
            ];
        }
        BuildingKind::CiwsSite | BuildingKind::MicroCiws => {
            parts.extend([
                b(concrete, [0.0, 0.36, 0.0], [1.3, 0.46, 1.3]),
                sph(up, [0.0, 0.82, 0.22], 0.56),
            ]);
            turret_offset = Some(Vec3::new(0.0, 0.58, -0.12));
            turret_parts = vec![
                b(up, [0.0, 0.18, 0.0], [0.58, 0.34, 0.56]),
                b(BARREL, [-0.11, 0.26, -0.46], [0.10, 0.10, 0.70]),
                b(BARREL, [0.11, 0.26, -0.46], [0.10, 0.10, 0.70]),
            ];
        }
        BuildingKind::EwStation | BuildingKind::JammerNode => {
            parts.extend([
                b(hull, [0.0, 0.42, 0.0], [1.2, 0.56, 1.2]),
                c(GUNMETAL, [0.0, 0.95, 0.0], [0.30, 0.62, 0.30]),
            ]);
            rotors.push((Vec3::new(0.0, 1.32, 0.0), vec![
                c(GUNMETAL, [0.0, 0.08, 0.0], [0.10, 0.16, 0.10]),
                b(up, [0.0, 0.26, 0.0], [1.24, 0.52, 0.08]).rot_x(-0.25),
                b(accent, [0.0, 0.26, -0.05], [1.0, 0.34, 0.02]).rot_x(-0.25).em(2.2),
            ]));
            parts.push(c(accent, [-0.44, 0.96, 0.35], [0.05, 0.72, 0.05]).em(1.4));
            parts.push(c(accent, [0.44, 0.96, 0.35], [0.05, 0.72, 0.05]).em(1.4));
        }
        // ---------------- ProxyForce ----------------
        BuildingKind::ProxyCave => {
            // Low fortified command bunker dug into a sandbagged mound.
            parts.extend([
                b(hull, [0.0, 0.44, 0.0], [span * 0.92, 0.56, span * 0.92]),
                b(up, [0.0, 0.82, -0.10], [span * 0.70, 0.26, span * 0.66]),
                b([0.07, 0.08, 0.09], [0.0, 0.42, -span * 0.40], [span * 0.30, 0.42, 0.06]),
                b(accent, [0.0, 0.68, -span * 0.42], [span * 0.36, 0.06, 0.05]).em(1.6),
                c(GUNMETAL, [span * 0.28, 1.02, 0.18], [0.06, 0.86, 0.06]),
                sph(accent, [span * 0.28, 1.48, 0.18], 0.11).em(2.0),
            ]);
            for x in [-0.72_f32, -0.36, 0.0, 0.36, 0.72] {
                parts.push(b([0.48, 0.42, 0.28], [x * span * 0.5, 0.22, span * 0.40], [span * 0.14, 0.16, 0.22]));
            }
            rotors.push((Vec3::new(-span * 0.26, 1.0, -0.10), vec![
                b(GUNMETAL, [0.0, 0.0, 0.0], [0.06, 0.06, 0.06]),
                b(up, [0.0, 0.06, 0.0], [0.56, 0.05, 0.08]),
                b(up, [0.0, 0.06, 0.0], [0.08, 0.05, 0.56]),
            ]));
        }
        BuildingKind::ProxyGenerator => {
            parts.extend([
                b(hull, [0.0, 0.44, 0.0], [span * 0.86, 0.54, span * 0.70]),
                b(GUNMETAL, [0.0, 0.86, 0.10], [span * 0.42, 0.30, span * 0.42]),
                c(GUNMETAL, [-span * 0.26, 0.96, 0.26], [0.16, 0.62, 0.16]),
                c(GUNMETAL, [span * 0.26, 0.96, 0.26], [0.16, 0.62, 0.16]),
                c([0.10, 0.10, 0.10], [-span * 0.26, 1.28, 0.26], [0.18, 0.05, 0.18]),
                c([0.10, 0.10, 0.10], [span * 0.26, 1.28, 0.26], [0.18, 0.05, 0.18]),
                b(accent, [0.0, 0.52, -span * 0.36], [span * 0.56, 0.10, 0.04]).em(1.8),
            ]);
            parts.push(c([0.50, 0.42, 0.24], [0.0, 0.56, span * 0.30], [0.42, 0.34, 0.42]));
        }
        BuildingKind::ProxyCachePit => {
            parts.extend([
                b(hull, [0.0, 0.36, 0.0], [span * 0.80, 0.42, span * 0.72]),
                b(up, [0.0, 0.62, 0.0], [span * 0.60, 0.14, span * 0.54]),
            ]);
            for (x, z) in [(-0.34_f32, -0.20_f32), (0.0, -0.24), (0.34, -0.16), (-0.30, 0.22), (0.08, 0.20), (0.40, 0.18)] {
                parts.push(b([0.44, 0.36, 0.22], [x * span * 0.5, 0.32, z * span * 0.5], [0.28, 0.26, 0.28]));
                parts.push(b(accent, [x * span * 0.5, 0.46, z * span * 0.5], [0.20, 0.03, 0.20]).em(0.8));
            }
        }
        BuildingKind::ProxyDroneShop => {
            parts.extend([
                b(hull, [0.0, 0.42, 0.0], [span * 0.84, 0.56, span * 0.76]),
                b(up, [0.0, 0.78, 0.0], [span * 0.88, 0.10, span * 0.80]),
                b([0.07, 0.08, 0.09], [0.0, 0.40, -span * 0.38], [span * 0.44, 0.46, 0.05]),
                b(accent, [0.0, 0.66, -span * 0.40], [span * 0.50, 0.06, 0.05]).em(1.8),
            ]);
            for x in [-0.30_f32, 0.30] {
                parts.push(cone(accent, [x, 1.00, 0.10], [0.20, 0.32, 0.20]).em(1.2));
                parts.push(b(GUNMETAL, [x, 0.94, 0.10], [0.06, 0.20, 0.06]));
            }
        }
        BuildingKind::ProxyGarage => {
            parts.extend([
                b(hull, [0.0, 0.46, 0.10], [span * 0.88, 0.62, span * 0.74]),
                b(up, [0.0, 0.80, 0.10], [span * 0.92, 0.08, span * 0.78]),
                b([0.07, 0.08, 0.09], [0.0, 0.40, -span * 0.30], [span * 0.50, 0.46, 0.05]),
                b(accent, [0.0, 0.68, -span * 0.32], [span * 0.56, 0.06, 0.05]).em(1.6),
            ]);
            // Gantry hoist over a part-assembled pickup frame.
            parts.push(b(GUNMETAL, [-span * 0.36, 0.98, 0.12], [0.08, 0.60, 0.08]));
            parts.push(b(GUNMETAL, [span * 0.36, 0.98, 0.12], [0.08, 0.60, 0.08]));
            parts.push(b(GUNMETAL, [0.0, 1.28, 0.12], [span * 0.78, 0.07, 0.08]));
            parts.push(b(hull, [0.0, 0.30, 0.16], [0.50, 0.16, 0.86]));
        }
        BuildingKind::ProxyTunnel => {
            // Timber-framed tunnel mouth in a sandbagged mound.
            parts.extend([
                b([0.46, 0.40, 0.26], [0.0, 0.30, 0.0], [span * 0.92, 0.36, span * 0.80]),
                b([0.06, 0.06, 0.07], [0.0, 0.34, -span * 0.30], [span * 0.34, 0.40, 0.06]),
                b([0.36, 0.26, 0.16], [-span * 0.20, 0.58, -span * 0.30], [0.08, 0.08, 0.10]),
                b([0.36, 0.26, 0.16], [span * 0.20, 0.58, -span * 0.30], [0.08, 0.08, 0.10]),
                b([0.36, 0.26, 0.16], [0.0, 0.64, -span * 0.30], [span * 0.48, 0.08, 0.10]),
                b(accent, [0.0, 0.74, -span * 0.30], [span * 0.30, 0.05, 0.04]).em(1.4),
            ]);
            for x in [-0.42_f32, 0.42] {
                parts.push(b([0.48, 0.42, 0.28], [x * span * 0.5, 0.16, span * 0.20], [span * 0.18, 0.14, 0.24]));
            }
        }
        BuildingKind::ProxySniperNest => {
            // Sandbagged hide with a camo-net canopy and firing slit.
            parts.extend([
                b(hull, [0.0, 0.26, 0.0], [span * 0.84, 0.30, span * 0.84]),
                b([0.06, 0.07, 0.07], [0.0, 0.38, -span * 0.30], [span * 0.50, 0.12, 0.06]),
                b(up, [0.0, 0.62, 0.0], [span * 0.80, 0.06, span * 0.80]).rot_x(0.08),
                b(accent, [0.0, 0.56, -span * 0.40], [span * 0.34, 0.05, 0.04]).em(1.2),
            ]);
            for (x, z) in [(-0.40_f32, -0.34_f32), (0.40, -0.34), (-0.40, 0.34), (0.40, 0.34)] {
                parts.push(c(GUNMETAL, [x * span, 0.44, z * span], [0.05, 0.44, 0.05]));
            }
            parts.push(b(BARREL, [0.0, 0.44, -span * 0.46], [0.035, 0.035, 0.50]));
        }
        BuildingKind::ProxyIedField => {
            // Scattered buried charges, command wire and warning stakes.
            for (x, z) in [(-0.36_f32, -0.28_f32), (0.0, -0.36), (0.38, -0.20), (-0.30, 0.14), (0.12, 0.06), (0.42, 0.26), (-0.10, 0.40)] {
                parts.push(c([0.30, 0.28, 0.22], [x * span, 0.16, z * span], [0.22, 0.12, 0.22]));
                parts.push(b(accent, [x * span, 0.23, z * span], [0.08, 0.03, 0.08]).em(1.2));
            }
            parts.push(c(GUNMETAL, [-0.36 * span, 0.30, -0.28 * span], [0.05, 0.30, 0.05]));
            parts.push(c(GUNMETAL, [0.42 * span, 0.30, 0.26 * span], [0.05, 0.30, 0.05]));
            parts.push(b(hull, [0.0, 0.30, 0.0], [0.10, 0.06, span * 0.76]).rot_y(0.7));
        }
        BuildingKind::ProxyManpad => {
            parts.extend([
                b(hull, [0.0, 0.32, 0.0], [span * 0.86, 0.40, span * 0.86]),
                b(up, [0.0, 0.58, 0.0], [span * 0.62, 0.14, span * 0.62]),
            ]);
            for x in [-0.32_f32, 0.0, 0.32] {
                parts.push(b([0.48, 0.42, 0.28], [x * span, 0.24, -span * 0.34], [span * 0.16, 0.16, 0.22]));
            }
            turret_offset = Some(Vec3::new(0.0, 0.70, 0.0));
            turret_parts = vec![
                b(GUNMETAL, [0.0, 0.06, 0.0], [0.24, 0.14, 0.24]),
                c(GUNMETAL, [-0.12, 0.34, -0.08], [0.09, 0.78, 0.09]).rot_x(std::f32::consts::FRAC_PI_2 - 1.0),
                c(GUNMETAL, [0.12, 0.34, -0.08], [0.09, 0.78, 0.09]).rot_x(std::f32::consts::FRAC_PI_2 - 1.0),
                c(accent, [-0.12, 0.54, -0.24], [0.08, 0.08, 0.08]).rot_x(std::f32::consts::FRAC_PI_2 - 1.0).em(1.8),
                c(accent, [0.12, 0.54, -0.24], [0.08, 0.08, 0.08]).rot_x(std::f32::consts::FRAC_PI_2 - 1.0).em(1.8),
            ];
        }
        BuildingKind::ProxyScanner => {
            // Tripod mast with a scavenged parabolic dish.
            parts.extend([
                b(hull, [0.0, 0.24, 0.0], [span * 0.70, 0.24, span * 0.70]),
                c(GUNMETAL, [0.0, 0.80, 0.0], [0.14, 0.92, 0.14]),
            ]);
            for a in [0.0_f32, 2.094, 4.189] {
                parts.push(b(GUNMETAL, [a.sin() * 0.26, 0.34, a.cos() * 0.26], [0.05, 0.52, 0.05]).rot_z(a.sin() * 0.4).rot_x(a.cos() * 0.4));
            }
            rotors.push((Vec3::new(0.0, 1.28, 0.0), vec![
                c(GUNMETAL, [0.0, 0.04, 0.0], [0.16, 0.12, 0.16]),
                b(up, [0.0, 0.16, -0.02], [0.96, 0.60, 0.08]).rot_x(-0.35),
                b(accent, [0.0, 0.18, -0.07], [0.78, 0.42, 0.02]).rot_x(-0.35).em(1.8),
            ]));
        }
    }

    // Architectural detailing for the civilian-industrial surfaces of the
    // command and production buildings. Keep all additions inside the base.
    let glazing = [0.15, 0.24, 0.29];
    let frame = [0.36, 0.40, 0.42];
    let roof_panel = [0.29, 0.33, 0.35];
    if matches!(kind, BuildingKind::BrigadeHq | BuildingKind::SwarmHive) {
        let edge = if kind == BuildingKind::BrigadeHq { 1.06 } else { 1.11 };
        for side in [-1.0_f32, 1.0] {
            for i in 0..5 {
                let z = -0.70 + i as f32 * 0.35;
                parts.push(b(glazing, [side * edge, 0.46, z], [0.025, 0.20, 0.27]));
                parts.push(b(frame, [side * (edge + 0.018), 0.58, z], [0.055, 0.035, 0.30]));
                parts.push(b(dark_concrete, [side * (edge + 0.018), 0.34, z], [0.045, 0.035, 0.30]));
            }
        }
        // Segmented parapet and roof seams make the broad base readable.
        for side in [-1.0_f32, 1.0] {
            parts.push(b(roof_panel, [side * (edge - 0.05), 0.72, 0.0], [0.045, 0.08, 1.95]));
        }
    }
    if matches!(kind, BuildingKind::ArmorFactory | BuildingKind::DroneAssembly | BuildingKind::AeroHive) {
        let sx = span * 0.90;
        for side in [-1.0_f32, 1.0] {
            for i in 0..4 {
                let z = 0.15 + (i as f32 - 1.5) * sx * 0.19;
                parts.push(b(glazing, [side * (sx * 0.5 + 0.012), 0.57, z], [0.03, 0.19, sx * 0.15]));
                parts.push(b(frame, [side * (sx * 0.5 + 0.025), 0.69, z], [0.055, 0.035, sx * 0.17]));
            }
            parts.push(b(roof_panel, [side * sx * 0.46, 0.93, 0.15], [0.045, 0.07, sx * 0.82]));
        }
        for x in [-0.32_f32, 0.32] {
            parts.push(b(GUNMETAL, [x * sx, 0.96, 0.43], [sx * 0.18, 0.12, sx * 0.17]));
            for i in 0..3 {
                parts.push(b(frame, [x * sx, 1.03, 0.43 + (i as f32 - 1.0) * sx * 0.045], [sx * 0.15, 0.025, sx * 0.018]));
            }
        }
    }
    if matches!(kind, BuildingKind::ComputeCenter | BuildingKind::EdgeCompute) {
        for side in [-1.0_f32, 1.0] {
            for i in 0..5 {
                let z = (i as f32 - 2.0) * span * 0.15;
                parts.push(b(roof_panel, [side * (span * 0.44 + 0.012), 0.57, z], [0.035, 0.50, span * 0.10]));
                parts.push(b(frame, [side * (span * 0.44 + 0.03), 0.79, z], [0.04, 0.035, span * 0.10]));
            }
        }
    }

    ModelSpec { parts, turret_offset, turret_parts, rotors, hover_y: 0.0 }
}

/// Loitering munition flying model (sleek delta-wing loitering drone).
pub fn lmr_model(team: u8) -> Vec<Part> {
    let accent = if team == 0 { [0.25, 0.85, 1.0] } else { [1.0, 0.62, 0.14] };
    vec![
        b([0.62, 0.64, 0.62], [0.0, 0.0, 0.0], [0.18, 0.07, 0.62]),
        b([0.52, 0.54, 0.52], [-0.22, 0.0, 0.08], [0.36, 0.04, 0.24]).rot_y(0.45),
        b([0.52, 0.54, 0.52], [0.22, 0.0, 0.08], [0.36, 0.04, 0.24]).rot_y(-0.45),
        b(accent, [0.0, 0.0, 0.28], [0.12, 0.08, 0.10]).em(2.2),
    ]
}
