//! 3D battlefield renderer: procedural low-poly terrain, fog veil, entity sync with
//! articulated turrets & spinning radars, combat FX, placement ghosts and minimap texture.

pub mod models;

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::ScalingMode;
use bevy::image::{Image, ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Mesh, Mesh3d, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::mesh::Indices;
use bevy::math::Affine2;
use bevy::scene::SceneRoot;
use bevy::color::LinearRgba;

use crate::core::fog::{EXPLORED, UNSEEN, VISIBLE};
use crate::core::grid::{compound_perimeter, Terrain};
use crate::core::{cell_from_sub, isqrt, MAP_H, MAP_W, SUB};
use crate::rules::defs::{BuildingKind, Faction, UnitKind, WeaponKind};
use crate::rules::orders::Order;
use crate::session::{
    local_viewer_team, set_viewer_team, AppPhase, BuildPlacement, CameraRig, GameSim, LocalSelection,
    MatchMode, PendingMatch, SupportAim,
};
use crate::sim::{Building, SimEvent, SimWorld};

use models::{lmr_model, GltfModelRegistry, ModelCache, Part, Shape, Spinner, TurretPivot};

pub const MAP_WORLD: f32 = 96.0;

struct ViewObj {
    root: Entity,
    turret: Option<Entity>,
    spinners: Vec<Entity>,
    chassis_yaw: f32,
    kind_disc: u32,
}

#[derive(Resource, Default)]
pub struct ViewMap {
    units: HashMap<u32, ViewObj>,
    buildings: HashMap<u32, ViewObj>,
    lmrs: HashMap<u32, Entity>,
    projectiles: HashMap<u32, Entity>,
    status_rings: HashMap<u32, (Entity, u8)>,
    sel_rings: HashMap<u32, Entity>,
}

#[derive(Component)]
pub struct RtsCamera;

#[derive(Component)]
pub struct MatchSceneObject;

#[derive(Component)]
pub struct TerrainRoot;

#[derive(Resource, Clone, Default)]
pub struct TerrainMaterials {
    mats: HashMap<u8, Handle<StandardMaterial>>,
}

impl TerrainMaterials {
    pub fn get(&self, t: Terrain) -> Option<Handle<StandardMaterial>> {
        self.mats.get(&(t as u8)).cloned()
    }
}

#[derive(Component)]
struct WaterSurface;

#[derive(Component)]
struct FogUnseenTag;
#[derive(Component)]
struct FogExploredTag;

#[derive(Resource, Default)]
struct FogOverlayState {
    timer: f32,
    last_hash: u64,
    unseen_entity: Option<Entity>,
    explored_entity: Option<Entity>,
}

#[derive(Resource, Default)]
pub struct MinimapTexture {
    pub handle: Handle<Image>,
    timer: f32,
}

struct FxAnim {
    entity: Entity,
    age: f32,
    life: f32,
    kind: FxKind,
}

enum FxKind {
    FadeScale { start: Vec3, end: Vec3 },
    Ring { start: f32, end: f32 },
    Rise { start: Vec3 },
}

#[derive(Resource, Default)]
struct FxList(Vec<FxAnim>);

#[derive(Component)]
struct WaterGlint {
    origin: Vec3,
    phase: f32,
}

#[derive(Component)]
struct SelRingView;

#[derive(Component)]
struct GhostRoot;

struct GhostState {
    entity: Entity,
    kind: BuildingKind,
    valid: bool,
}

#[derive(Resource, Default)]
struct GhostCache(Option<GhostState>);

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ViewMap>()
            .init_resource::<FogOverlayState>()
            .init_resource::<MinimapTexture>()
            .init_resource::<FxList>()
            .init_resource::<GhostCache>()
            .init_resource::<ModelCache>()
            .add_systems(Startup, (init_minimap_handle, setup_terrain_materials, models::load_gltf_models))
            .add_systems(PostUpdate, ensure_hierarchy_components.before(bevy::app::ValidateParentHasComponentSystems))
            .add_systems(OnEnter(AppPhase::Match), (ensure_game_sim, setup_match_scene).chain())
            .add_systems(OnExit(AppPhase::Match), teardown_match_scene)
            .add_systems(OnEnter(AppPhase::Menu), setup_menu_diorama)
            .add_systems(OnExit(AppPhase::Menu), teardown_menu_diorama)
            .add_systems(Update, (menu_orbit_camera, spin_radars_and_rotors).run_if(in_state(AppPhase::Menu)))
            .add_systems(Update, (
                camera_rig_system,
                sync_units_and_buildings,
                sync_lmrs_and_projectiles,
                update_fog_overlay,
                update_selection_rings,
                update_rally_marker,
                update_status_rings,
                spawn_event_fx,
                advance_fx_system,
                spin_radars_and_rotors,
                animate_water_glints,
                scroll_water_uv,
                update_placement_ghost,
                update_minimap_texture,
            ).chain().run_if(in_state(AppPhase::Match)));
    }
}

fn ensure_hierarchy_components(world: &mut World) {
    use bevy::ecs::hierarchy::ChildOf;
    let mut t_missing = Vec::new();
    let mut q1 = world.query_filtered::<Entity, (With<Transform>, Without<GlobalTransform>)>();
    t_missing.extend(q1.iter(world).collect::<Vec<_>>());
    for e in t_missing { world.entity_mut(e).insert(GlobalTransform::default()); }

    let mut v_missing = Vec::new();
    let mut q2 = world.query_filtered::<Entity, (With<Visibility>, Without<InheritedVisibility>)>();
    v_missing.extend(q2.iter(world).collect::<Vec<_>>());
    for e in v_missing {
        world.entity_mut(e).insert((InheritedVisibility::default(), ViewVisibility::default()));
    }

    // Bevy B0004 checks the parent itself for GlobalTransform / InheritedVisibility:
    let mut gt_parents = std::collections::BTreeSet::new();
    let mut iv_parents = std::collections::BTreeSet::new();
    let mut qc = world.query::<(Entity, &ChildOf)>();
    let gq = world.query_filtered::<Entity, With<GlobalTransform>>().iter(world).collect::<std::collections::HashSet<_>>();
    let iq = world.query_filtered::<Entity, With<InheritedVisibility>>().iter(world).collect::<std::collections::HashSet<_>>();
    for (child, parent) in qc.iter(world) {
        if gq.contains(&child) { gt_parents.insert(parent.parent()); }
        if iq.contains(&child) { iv_parents.insert(parent.parent()); }
    }
    for parent in gt_parents {
        if let Ok(mut e) = world.get_entity_mut(parent) {
            let has_t = e.contains::<Transform>();
            if has_t { e.insert(GlobalTransform::default()); }
            else { e.insert((Transform::default(), GlobalTransform::default())); }
        }
    }
    for parent in iv_parents {
        if let Ok(mut e) = world.get_entity_mut(parent) {
            if !e.contains::<InheritedVisibility>() {
                e.insert((Visibility::Visible, InheritedVisibility::default(), ViewVisibility::default()));
            }
        }
    }
}

fn hash2(x: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374761393).wrapping_add((z as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

fn smooth_noise(x: f32, z: f32) -> f32 {
    let xi = x.floor(); let zi = z.floor();
    let xf = x - xi; let zf = z - zi;
    let h = |ix: i32, iz: i32| ((hash2(ix, iz) % 1000) as f32) / 1000.0;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = zf * zf * (3.0 - 2.0 * zf);
    let a = h(xi as i32, zi as i32);
    let b = h(xi as i32 + 1, zi as i32);
    let c = h(xi as i32, zi as i32 + 1);
    let d = h(xi as i32 + 1, zi as i32 + 1);
    a * (1.0 - u) * (1.0 - v) + b * u * (1.0 - v) + c * (1.0 - u) * v + d * u * v
}

fn terrain_color(world: &SimWorld, x: i32, z: i32, t: Terrain) -> [f32; 4] {
    let n1 = smooth_noise(x as f32 * 0.14, z as f32 * 0.14);
    let n2 = smooth_noise(x as f32 * 0.38 + 40.0, z as f32 * 0.38 + 40.0);
    let srgb = match t {
        Terrain::Plain | Terrain::Grass => {
            let k = (n1 * 0.65 + n2 * 0.35).clamp(0.0, 1.0);
            // Distinct regional palettes share the same continuous noise field.
            match world.grid.map_id {
                3 => [0.19 + k * 0.13, 0.34 + k * 0.10, 0.21 + k * 0.05],
                4 => [0.43 + k * 0.20, 0.31 + k * 0.10, 0.21 + k * 0.06],
                5 => [0.32 + k * 0.12, 0.37 + k * 0.07, 0.29 + k * 0.05],
                _ => [0.24 + k * 0.22, 0.42 + k * 0.05, 0.22 + (1.0 - k) * 0.09],
            }
        }
        Terrain::Road => [0.25, 0.26, 0.27],
        Terrain::Rough => [0.46, 0.40, 0.29],
        Terrain::Water => [0.07, 0.27, 0.48],
        Terrain::Ridge => [0.45, 0.41, 0.36],
        Terrain::Bridge => [0.52, 0.53, 0.51],
        Terrain::Urban => [0.37, 0.37, 0.39],
    };
    let c = Color::srgb(srgb[0], srgb[1], srgb[2]).to_linear();
    [c.red, c.green, c.blue, 1.0]
}

fn corner_terrain_color(world: &SimWorld, x: i32, z: i32, fallback: [f32; 4]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    let mut count = 0.0;
    for (cx, cz) in [(x-1,z-1), (x,z-1), (x-1,z), (x,z)] {
        if !world.grid.in_bounds(cx, cz) { continue; }
        let t = world.grid.get_terrain(cx, cz);
        if !matches!(t, Terrain::Plain | Terrain::Grass | Terrain::Rough | Terrain::Ridge) { continue; }
        let color = terrain_color(world, cx, cz, t);
        for i in 0..4 { sum[i] += color[i]; }
        count += 1.0;
    }
    if count == 0.0 { fallback } else { sum.map(|v| v / count) }
}

pub fn cell_ground_height(world: &SimWorld, cx: i32, cz: i32) -> f32 {
    if compound_perimeter(world.grid.map_id, cx, cz) && world.grid.get_terrain(cx, cz) == Terrain::Ridge {
        return 0.0;
    }
    match world.grid.get_terrain(cx, cz) {
        Terrain::Water => -0.34,
        Terrain::Ridge => 1.65,
        Terrain::Bridge => -0.30, // bridge deck rendered separately above
        _ => 0.0,
    }
}

fn push_quad(pos: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, idx: &mut Vec<u32>, p: [[f32; 3]; 4], color: [f32; 4]) {
    let base = pos.len() as u32;
    pos.extend_from_slice(&p);
    for _ in 0..4 { col.push(color); }
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

const TERRAIN_TILE_REPEAT: f32 = 48.0;

fn tiling_terrain_texture(asset_server: &AssetServer, path: &str) -> Handle<Image> {
    asset_server
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| {
            let mut desc = ImageSamplerDescriptor::linear();
            desc.set_address_mode(ImageAddressMode::Repeat);
            s.sampler = ImageSampler::Descriptor(desc);
        })
        .load(path)
}

/// One StandardMaterial per terrain type, textured with the procedural detail
/// tiles in assets/textures/terrain/ (tiled every two cells via uv_transform).
fn setup_terrain_materials(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let entries: [(Terrain, &str, f32, Color); 8] = [
        (Terrain::Plain, "textures/terrain/dirt.png", 0.95, Color::WHITE),
        (Terrain::Grass, "textures/terrain/grass.png", 0.95, Color::WHITE),
        (Terrain::Road, "textures/terrain/road.png", 0.84, Color::WHITE),
        (Terrain::Rough, "textures/terrain/dirt.png", 0.96, Color::srgb(0.94, 0.90, 0.82)),
        (Terrain::Water, "textures/terrain/water.png", 0.18, Color::WHITE),
        (Terrain::Ridge, "textures/terrain/ridge.png", 0.92, Color::WHITE),
        (Terrain::Bridge, "textures/terrain/bridge.png", 0.78, Color::WHITE),
        (Terrain::Urban, "textures/terrain/urban.png", 0.90, Color::WHITE),
    ];
    let mut mats = HashMap::new();
    for (t, path, rough, tint) in entries {
        let tex = tiling_terrain_texture(&asset_server, path);
        let mat = materials.add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(tex),
            uv_transform: Affine2::from_scale(Vec2::splat(TERRAIN_TILE_REPEAT)),
            perceptual_roughness: rough,
            metallic: 0.0,
            reflectance: 0.12,
            ..default()
        });
        mats.insert(t as u8, mat);
    }
    commands.insert_resource(TerrainMaterials { mats });
}

fn build_terrain_mesh_for(world: &SimWorld, only: Option<Terrain>) -> Option<Mesh> {
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();
    let mut normals = Vec::<[f32; 3]>::new();
    let mut uvs = Vec::<[f32; 2]>::new();
    for z in 0..MAP_H as i32 {
        for x in 0..MAP_W as i32 {
            let t = world.grid.get_terrain(x, z);
            if let Some(only) = only {
                if t != only { continue; }
            }
            let y = cell_ground_height(world, x, z);
            // Blend edge heights slightly with neighbors for less blocky cliffs.
            let xf = x as f32;
            let zf = z as f32;
            let y00 = corner_height(world, x, z);
            let y10 = corner_height(world, x + 1, z);
            let y11 = corner_height(world, x + 1, z + 1);
            let y01 = corner_height(world, x, z + 1);
            let _ = y;
            // Triangle order chosen for +Y normal (CCW looking down from +Y).
            let color = terrain_color(world, x, z, t);
            push_quad(&mut pos, &mut col, &mut idx, [
                [xf, y00, zf], [xf, y01, zf + 1.0], [xf + 1.0, y11, zf + 1.0], [xf + 1.0, y10, zf],
            ], color);
            if matches!(t, Terrain::Plain | Terrain::Grass | Terrain::Rough | Terrain::Ridge) {
                let n = col.len() - 4;
                for (i, (cx, cz)) in [(x,z), (x,z+1), (x+1,z+1), (x+1,z)].into_iter().enumerate() {
                    col[n+i] = corner_terrain_color(world, cx, cz, color);
                }
            }
            for [vx, _, vz] in [
                [xf, y00, zf], [xf, y01, zf + 1.0],
                [xf + 1.0, y11, zf + 1.0], [xf + 1.0, y10, zf],
            ] {
                uvs.push([vx / MAP_W as f32, vz / MAP_H as f32]);
            }
            // Sample the same height field at shared corners so slopes catch light
            // continuously across cell boundaries.
            for (cx, cz) in [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)] {
                let dx = (corner_height(world, cx + 1, cz) - corner_height(world, cx - 1, cz)) * 0.5;
                let dz = (corner_height(world, cx, cz + 1) - corner_height(world, cx, cz - 1)) * 0.5;
                normals.push(Vec3::new(-dx, 1.0, -dz).normalize().to_array());
            }

        }
    }
    if idx.is_empty() { return None; }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    Some(mesh)
}

fn build_terrain_mesh(world: &SimWorld) -> Mesh {
    build_terrain_mesh_for(world, None)
        .unwrap_or_else(|| Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()))
}

fn build_terrain_meshes(world: &SimWorld) -> Vec<(Terrain, Mesh)> {
    const ALL: [Terrain; 8] = [
        Terrain::Plain, Terrain::Grass, Terrain::Road, Terrain::Rough,
        Terrain::Water, Terrain::Ridge, Terrain::Bridge, Terrain::Urban,
    ];
    ALL.into_iter()
        .filter_map(|t| build_terrain_mesh_for(world, Some(t)).map(|m| (t, m)))
        .collect()
}

fn corner_height(world: &SimWorld, cx: i32, cz: i32) -> f32 {
    // Flat riverbed for water corners, natural smooth average elsewhere -> clean shoreline with no poking-through patches.
    let mut sum = 0.0;
    let mut n = 0.0;
    let mut wsum = 0.0;
    let mut wn = 0.0;
    for (dx, dz) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
        let nx = cx + dx;
        let nz = cz + dz;
        if nx < 0 || nz < 0 || nx >= MAP_W as i32 || nz >= MAP_H as i32 { continue; }
        let h = cell_ground_height(world, nx, nz);
        sum += h;
        n += 1.0;
        if matches!(world.grid.get_terrain(nx, nz), Terrain::Water | Terrain::Bridge) { wsum += h; wn += 1.0; }
    }
    if wn > 0.0 { wsum / wn } else if n > 0.0 { sum / n } else { 0.0 }
}

fn ensure_game_sim(
    mut commands: Commands,
    pm: Res<PendingMatch>,
    settings: Res<crate::settings::GameSettings>,
    existing: Option<Res<GameSim>>,
) {
    if existing.is_none() {
        let (world, rig) = crate::session::create_world_for_match(&pm, &settings);
        commands.insert_resource(GameSim {
            world,
            local_team: pm.local_team,
            accum: 0.0,
            carry_cmds: Vec::new(),
            ai_batches: Vec::new(),
            events: Vec::new(),
            alpha: 0.0,
            mode: pm.mode,
        });
        commands.insert_resource(rig);
    }
}

#[derive(Component)]
struct MenuDioramaTag;

fn teardown_menu_diorama(
    mut commands: Commands,
    q: Query<Entity, With<MenuDioramaTag>>,
) {
    for e in &q { commands.entity(e).despawn(); }
}

fn setup_menu_diorama(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    rig: Res<CameraRig>,
    existing_cam: Query<Entity, With<RtsCamera>>,
) {
    for e in &existing_cam { commands.entity(e).despawn(); }
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.70, 0.80, 0.96), brightness: 260.0, affects_lightmapped_meshes: false,
    });
    commands.insert_resource(ClearColor(Color::srgb(0.07, 0.11, 0.15)));

    let cfg = crate::sim::MatchConfig {
        map_id: 0,
        factions: [crate::rules::defs::Faction::IronPact, crate::rules::defs::Faction::AutoSwarm],
        ai_enabled: [false, false], difficulty: 0, seed: 7,
    };
    let world = SimWorld::new(cfg);
    let t_mesh = meshes.add(build_terrain_mesh(&world));
    let t_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, ..default() });
    commands.spawn((MenuDioramaTag, Mesh3d(t_mesh), MeshMaterial3d(t_mat), Transform::default()));

    let water_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.08, 0.33, 0.58, 0.97), alpha_mode: AlphaMode::Blend, unlit: true, ..default()
    });
    let water_quad = meshes.add(Plane3d::default().mesh().size(1.0, 1.0));
    for z in 0..72i32 {
        for x in 0..72i32 {
            if !matches!(world.grid.get_terrain(x, z), Terrain::Water | Terrain::Bridge) { continue; }
            commands.spawn((
                MenuDioramaTag,
                Mesh3d(water_quad.clone()),
                MeshMaterial3d(water_mat.clone()),
                Transform::from_xyz(x as f32 + 0.5, -0.12, z as f32 + 0.5),
            ));
        }
    }

    commands.spawn((
        MenuDioramaTag,
        DirectionalLight { color: Color::srgb(1.0, 0.96, 0.88), illuminance: 5400.0, shadow_maps_enabled: true, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.05, -0.62, 0.0)),
    ));
    commands.spawn((
        MenuDioramaTag,
        DirectionalLight { color: Color::srgb(0.72, 0.84, 1.0), illuminance: 1500.0, shadow_maps_enabled: false, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.85, 2.35, 0.0)),
    ));

    let mut cache = ModelCache::default();
    use crate::rules::defs::{BuildingKind as BK, UnitKind as UK};
    let blue_b = [
        (BK::BrigadeHq, 18.0, 31.0), (BK::EnergyPlant, 24.5, 30.0), (BK::EnergyPlant, 24.5, 34.0),
        (BK::ComputeCenter, 18.5, 37.0), (BK::ArmorFactory, 24.0, 38.0), (BK::ArtilleryYard, 17.5, 42.0),
        (BK::RadarStation, 22.0, 27.0), (BK::LaserSite, 28.0, 32.0), (BK::CiwsSite, 28.5, 39.0),
        (BK::EwStation, 14.5, 33.0),
    ];
    for (k, x, z) in blue_b {
        let e = cache.build_building(&mut commands, &mut meshes, &mut materials, k, 0, Vec3::new(x, 0.0, z)); commands.entity(e).insert(MenuDioramaTag);
    }
    let orange_b = [
        (BK::SwarmHive, 47.0, 31.0), (BK::FusionCell, 41.0, 29.0), (BK::EdgeCompute, 41.0, 34.0),
        (BK::DroneAssembly, 48.0, 37.0), (BK::AeroHive, 41.0, 39.0), (BK::RelayMast, 45.0, 42.0),
        (BK::LaserNest, 39.5, 33.0), (BK::MicroCiws, 40.0, 43.0), (BK::JammerNode, 52.0, 34.0),
    ];
    for (k, x, z) in orange_b {
        let e = cache.build_building(&mut commands, &mut meshes, &mut materials, k, 1, Vec3::new(x, 0.0, z)); commands.entity(e).insert(MenuDioramaTag);
    }
    let blue_u = [
        (UK::BrigadeMbt, 28.0, 36.0), (UK::BrigadeMbt, 29.5, 37.5), (UK::BrigadeIfv, 31.0, 35.0),
        (UK::BrigadeHowitzer, 22.0, 44.5), (UK::BrigadeHowitzer, 24.0, 45.0), (UK::BrigadeLaserAd, 30.5, 41.0),
        (UK::BrigadeRecon, 32.5, 33.0), (UK::BrigadeLmr, 26.0, 46.5),
    ];
    for (k, x, z) in blue_u {
        let e = cache.build_unit(&mut commands, &mut meshes, &mut materials, k, 0, Vec3::new(x, 0.0, z)); commands.entity(e).insert(MenuDioramaTag);
    }
    let orange_u = [
        (UK::SwarmUgv, 43.0, 36.0), (UK::SwarmUgv, 44.5, 38.0), (UK::SwarmHeavy, 42.0, 41.0),
        (UK::SwarmFpv, 40.0, 35.5), (UK::SwarmFpv, 41.0, 37.0), (UK::SwarmFpv, 39.5, 39.0),
        (UK::SwarmLmr, 46.0, 44.5), (UK::SwarmRecon, 38.0, 32.0),
    ];
    for (k, x, z) in orange_u {
        let e = cache.build_unit(&mut commands, &mut meshes, &mut materials, k, 1, Vec3::new(x, 0.0, z)); commands.entity(e).insert(MenuDioramaTag);
    }

    // Camera framing diorama center (mid bridge around x=36,z=36) biased right so left UI card doesn't cover it.
    commands.spawn((
        MenuDioramaTag,
        RtsCamera,
        Camera3d::default(),
        Camera::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: 27.0 },
            near: -200.0, far: 600.0, ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(52.0, 32.0, 58.0).looking_at(Vec3::new(36.0, 0.0, 36.0), Vec3::Y),
    ));
    let _ = rig;
}

fn menu_orbit_camera(time: Res<Time>, mut q: Query<&mut Transform, With<RtsCamera>>, mut angle: Local<f32>) {
    *angle += time.delta_secs() * 0.08;
    for mut t in &mut q {
        // Keep framing focused slightly right of center bridge, gentle orbit around diorama
        let c = Vec3::new(41.0, 0.0, 36.5);
        let r = 36.0;
        let ang = -0.58 + (*angle).sin() * 0.22;
        let pos = c + Vec3::new(ang.cos() * r * 0.72, 31.0, ang.sin() * r);
        t.translation = pos;
        t.look_at(Vec3::new(36.0, 0.0, 36.0), Vec3::Y);
    }
}

fn setup_match_scene(
    mut commands: Commands,
    pm: Res<PendingMatch>,
    mut sim: ResMut<GameSim>,
    mut rig: ResMut<CameraRig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    terrain_mats: Res<TerrainMaterials>,
    gltf: Res<GltfModelRegistry>,
) {
    set_viewer_team(sim.local_team);
    let world = &sim.world;

    // Camera
    let mut proj = OrthographicProjection::default_3d();
    proj.scaling_mode = ScalingMode::FixedVertical { viewport_height: rig.zoom };
    proj.near = -200.0;
    proj.far = 600.0;
    commands.spawn((
        RtsCamera,
        Camera3d::default(),
        Camera { order: 0, ..default() },
        Projection::Orthographic(proj),
        Transform::from_translation(rig.target + Vec3::new(0.0, 30.0, 24.0)).looking_at(rig.target, Vec3::Y),
        MatchSceneObject,
    ));

    // Lighting
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.70, 0.80, 0.96),
        brightness: 260.0,
        affects_lightmapped_meshes: false,
    });
    commands.insert_resource(ClearColor(Color::srgb(0.07, 0.11, 0.15)));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.88),
            illuminance: 5400.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.05, -0.62, 0.0)),
        MatchSceneObject,
    ));
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.72, 0.84, 1.0), illuminance: 1500.0, shadow_maps_enabled: false, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.85, 2.35, 0.0)),
        MatchSceneObject,
    ));

    // Static terrain: one submesh + material per terrain type (nearest-cell lookup).
    let terrain_root = commands.spawn((TerrainRoot, MatchSceneObject, Transform::default())).id();
    let terrain_fallback = materials.add(StandardMaterial {
        base_color: Color::srgb(0.34, 0.40, 0.30), perceptual_roughness: 0.95, metallic: 0.0, reflectance: 0.12, ..default()
    });
    for (t, mesh) in build_terrain_meshes(world) {
        let mat = terrain_mats.get(t).unwrap_or_else(|| terrain_fallback.clone());
        commands.spawn((MatchSceneObject, Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Transform::default()));
    }

    // Perimeter dark apron outside the map so edges look finished.
    let apron_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.10, 0.13, 0.16), perceptual_roughness: 0.95, ..default() });
    let apron_mesh = meshes.add(Cuboid::new(240.0, 0.2, 240.0));

    commands.entity(terrain_root).with_children(|p| {
        p.spawn((Mesh3d(apron_mesh), MeshMaterial3d(apron_mat), Transform::from_xyz(36.0, -0.95, 36.0)));
    });

    // Water surface quads & bridge decks & static props built with ModelCache shared parts.
    let mut cache = ModelCache::default();
    let mut static_parts: Vec<Part> = Vec::new();
    let tree_spacing = match world.grid.map_id {
        3 => 7,
        4 => 35,
        5 => 24,
        6 => 18,
        7 => 27,
        _ => 13,
    };

    for z in 0..MAP_H as i32 {
        for x in 0..MAP_W as i32 {
            let t = world.grid.get_terrain(x, z);
            if t == Terrain::Water {
                // Subtle water surface slightly below bank tops.
            }
            if t == Terrain::Bridge {
                static_parts.push(Part {
                    shape: Shape::Box, color: [0.42, 0.43, 0.44], emissive: 0.0,
                    pos: Vec3::new(x as f32 + 0.5, -0.05, z as f32 + 0.5), rot: Vec3::ZERO,
                    scale: Vec3::new(1.0, 0.18, 1.0),
                });
            }
            if t == Terrain::Road {
                // Follow the road's actual connections, including east-west
                // segments. Junctions remain unmarked at their center.
                let along_x = world.grid.get_terrain(x - 1, z) == Terrain::Road
                    && world.grid.get_terrain(x + 1, z) == Terrain::Road;
                let along_z = world.grid.get_terrain(x, z - 1) == Terrain::Road
                    && world.grid.get_terrain(x, z + 1) == Terrain::Road;
                if along_x != along_z {
                    static_parts.push(Part {
                        shape: Shape::Box, color: [0.68, 0.64, 0.48], emissive: 0.0,
                        pos: Vec3::new(x as f32 + 0.5, 0.025, z as f32 + 0.5),
                        rot: Vec3::ZERO,
                        scale: if along_x { Vec3::new(0.48, 0.018, 0.055) } else { Vec3::new(0.055, 0.018, 0.48) },
                    });
                }
            }
            // Deterministic mixed woodland: layered conifers, broadleaf crowns,
            // undergrowth and occasional fallen timber. All placements stay outside
            // the main bases and central maneuver corridor.
            let near_lane = (x >= 28 && x <= 44) || (z >= 32 && z <= 40);
            let seed = hash2(x, z);
            let woodland = world.grid.map_id == 0
                || t == Terrain::Grass
                || smooth_noise(x as f32 * 0.09 + 3.0, z as f32 * 0.09) > 0.68;
            if (t == Terrain::Grass || t == Terrain::Plain) && woodland && seed % tree_spacing == 0 && !near_lane {
                let sx = x as f32 + 0.3 + (seed % 40) as f32 * 0.01;
                let sz = z as f32 + 0.3 + (hash2(z, x) % 40) as f32 * 0.01;
                let d0 = (sx - 11.0).hypot(sz - 11.0);
                let d1 = (sx - 60.0).hypot(sz - 60.0);
                if d0 > 15.0 && d1 > 15.0 {
                    let variant = seed % 3;
                    let foliage = if seed % 2 == 0 { [0.13, 0.29, 0.17] } else { [0.19, 0.34, 0.20] };
                    static_parts.push(Part { shape: Shape::Cyl, color: [0.25, 0.17, 0.10], emissive: 0.0, pos: Vec3::new(sx, 0.34, sz), rot: Vec3::ZERO, scale: Vec3::new(0.14, 0.68, 0.14) });
                    if variant == 0 {
                        // Three overlapping conifer tiers create a fuller silhouette.
                        static_parts.push(Part { shape: Shape::Cone, color: foliage, emissive: 0.0, pos: Vec3::new(sx, 0.78, sz), rot: Vec3::ZERO, scale: Vec3::new(0.92, 0.82, 0.92) });
                        static_parts.push(Part { shape: Shape::Cone, color: [foliage[0] * 0.88, foliage[1] * 0.92, foliage[2] * 0.88], emissive: 0.0, pos: Vec3::new(sx, 1.14, sz), rot: Vec3::ZERO, scale: Vec3::new(0.70, 0.76, 0.70) });
                        static_parts.push(Part { shape: Shape::Cone, color: foliage, emissive: 0.0, pos: Vec3::new(sx, 1.47, sz), rot: Vec3::ZERO, scale: Vec3::new(0.46, 0.68, 0.46) });
                    } else {
                        // Broadleaf crown built from several offset canopy masses.
                        static_parts.push(Part { shape: Shape::Sphere, color: foliage, emissive: 0.0, pos: Vec3::new(sx, 1.02, sz), rot: Vec3::ZERO, scale: Vec3::new(0.78, 0.72, 0.74) });
                        static_parts.push(Part { shape: Shape::Sphere, color: [foliage[0] * 0.90, foliage[1] * 0.92, foliage[2] * 0.88], emissive: 0.0, pos: Vec3::new(sx - 0.24, 0.96, sz + 0.16), rot: Vec3::ZERO, scale: Vec3::new(0.48, 0.52, 0.50) });
                        static_parts.push(Part { shape: Shape::Sphere, color: [foliage[0] * 1.08, foliage[1] * 1.04, foliage[2] * 1.02], emissive: 0.0, pos: Vec3::new(sx + 0.22, 1.08, sz - 0.14), rot: Vec3::ZERO, scale: Vec3::new(0.50, 0.48, 0.52) });
                    }
                }
            }
            // Low scrub and grass clumps soften the transition between trees and open ground.
            if (t == Terrain::Grass || t == Terrain::Plain) && seed % 7 == 0 && !near_lane {
                let bx = x as f32 + 0.2 + (seed % 60) as f32 * 0.01;
                let bz = z as f32 + 0.2 + (hash2(x + 9, z + 5) % 60) as f32 * 0.01;
                let shrub = if seed % 2 == 0 { [0.20, 0.31, 0.16] } else { [0.25, 0.34, 0.18] };
                static_parts.push(Part { shape: Shape::Sphere, color: shrub, emissive: 0.0, pos: Vec3::new(bx, 0.17, bz), rot: Vec3::ZERO, scale: Vec3::new(0.38, 0.22, 0.34) });
                if seed % 4 == 0 {
                    static_parts.push(Part { shape: Shape::Sphere, color: [shrub[0] * 0.92, shrub[1] * 0.90, shrub[2] * 0.88], emissive: 0.0, pos: Vec3::new(bx + 0.16, 0.20, bz - 0.10), rot: Vec3::ZERO, scale: Vec3::new(0.26, 0.20, 0.25) });
                }
            }
            // Fallen logs add natural variation without changing pathing or collision.
            if t == Terrain::Rough && seed % 23 == 0 {
                let lx = x as f32 + 0.5;
                let lz = z as f32 + 0.5;
                static_parts.push(Part { shape: Shape::Cyl, color: [0.22, 0.16, 0.10], emissive: 0.0, pos: Vec3::new(lx, 0.12, lz), rot: Vec3::new(0.0, (seed % 100) as f32 * 0.0628, std::f32::consts::FRAC_PI_2), scale: Vec3::new(0.10, 0.82, 0.10) });
            }
            // Painted industrial apron markings remain traversable.
            if t == Terrain::Urban && x % 3 == 0 && z % 3 == 0 {
                static_parts.push(Part {
                    shape: Shape::Box, color: [0.62, 0.53, 0.32], emissive: 0.0,
                    pos: Vec3::new(x as f32 + 0.5, 0.025, z as f32 + 0.5),
                    rot: Vec3::ZERO, scale: Vec3::new(0.70, 0.025, 0.055),
                });
            }
            // Industrial perimeter walls occupy the same cells used by ground pathing.
            if t == Terrain::Ridge && compound_perimeter(world.grid.map_id, x, z) {
                let x0 = x as f32 + 0.5;
                let z0 = z as f32 + 0.5;
                let along_x = compound_perimeter(world.grid.map_id, x - 1, z)
                    || compound_perimeter(world.grid.map_id, x + 1, z);
                let (sx, sz) = if along_x { (0.98, 0.20) } else { (0.20, 0.98) };
                let part = |pos: Vec3, scale: Vec3, color: [f32; 3]| Part {
                    shape: Shape::Box, color, emissive: 0.0, pos, rot: Vec3::ZERO, scale,
                };
                if world.grid.map_id == 6 {
                    static_parts.push(part(Vec3::new(x0, 0.40, z0), Vec3::new(sx, 0.80, sz), [0.47, 0.46, 0.41]));
                    static_parts.push(part(Vec3::new(x0, 0.83, z0), Vec3::new(sx, 0.06, sz + 0.03), [0.55, 0.53, 0.46]));
                } else {
                    static_parts.push(part(Vec3::new(x0, 0.25, z0), Vec3::new(sx, 0.50, sz * 1.5), [0.48, 0.42, 0.29]));
                    for y in [0.53, 0.72, 0.91] {
                        static_parts.push(part(Vec3::new(x0, y, z0), Vec3::new(sx, 0.025, sz * 0.35), [0.35, 0.38, 0.35]));
                    }
                    static_parts.push(part(Vec3::new(x0, 0.52, z0), Vec3::new(0.045, 0.85, 0.045), [0.36, 0.39, 0.36]));
                }
            }
            // Original rock scatter gives rough ground and ridge lines a readable,
            // irregular silhouette instead of leaving the whole map as a flat color tile.
            if (t == Terrain::Rough || t == Terrain::Ridge) && !compound_perimeter(world.grid.map_id, x, z) && hash2(x, z) % 9 == 0 {
                let seed = hash2(z, x);
                let sx = x as f32 + 0.22 + (seed % 55) as f32 * 0.01;
                let sz = z as f32 + 0.22 + (hash2(x + 17, z + 31) % 55) as f32 * 0.01;
                let rock = if t == Terrain::Ridge { [0.34, 0.33, 0.31] } else { [0.29, 0.28, 0.25] };
                let yaw = (seed % 100) as f32 * 0.0628;
                static_parts.push(Part {
                    shape: Shape::Sphere, color: rock, emissive: 0.0,
                    pos: Vec3::new(sx, cell_ground_height(world, x, z) + 0.16, sz), rot: Vec3::new(0.08, yaw, 0.12),
                    scale: Vec3::new(0.34 + (seed % 20) as f32 * 0.012, 0.22, 0.28 + (seed % 17) as f32 * 0.014),
                });
                if seed % 3 == 0 {
                    static_parts.push(Part {
                        shape: Shape::Sphere, color: [rock[0] * 0.82, rock[1] * 0.82, rock[2] * 0.82], emissive: 0.0,
                        pos: Vec3::new(sx + 0.18, cell_ground_height(world, x, z) + 0.11, sz + 0.13), rot: Vec3::new(0.0, yaw + 0.4, 0.0),
                        scale: Vec3::new(0.19, 0.14, 0.16),
                    });
                }
            }
        }
    }
    // Bridge side guardrails & piers (visual only, clean straight spans at bridge bands).
    for &(z0, z1) in &[(14, 16), (35, 37), (56, 58)] {
        let mid_z = (z0 + z1) as f32 * 0.5 + 0.5;
        let bridge_w = (z1 - z0 + 1) as f32;
        // Continuous deck slab across river width (~9 cells from x=32 to x=41).
        static_parts.push(Part { shape: Shape::Box, color: [0.40, 0.41, 0.42], emissive: 0.0, pos: Vec3::new(36.0, 0.02, mid_z), rot: Vec3::ZERO, scale: Vec3::new(10.0, 0.16, bridge_w) });
        static_parts.push(Part { shape: Shape::Box, color: [0.62, 0.64, 0.66], emissive: 0.0, pos: Vec3::new(36.0, 0.24, z0 as f32 - 0.05), rot: Vec3::ZERO, scale: Vec3::new(10.0, 0.28, 0.10) });
        static_parts.push(Part { shape: Shape::Box, color: [0.62, 0.64, 0.66], emissive: 0.0, pos: Vec3::new(36.0, 0.24, z1 as f32 + 1.05), rot: Vec3::ZERO, scale: Vec3::new(10.0, 0.28, 0.10) });
        for px in [33.0, 36.0, 39.0] {
            for pz in [z0 as f32 + 0.4, z1 as f32 + 0.6] {
                static_parts.push(Part { shape: Shape::Cyl, color: [0.30, 0.31, 0.32], emissive: 0.0, pos: Vec3::new(px, -0.55, pz), rot: Vec3::ZERO, scale: Vec3::new(0.36, 1.1, 0.36) });
            }
        }
    }

    // Static props entity (not parented under terrain mesh entity to keep hierarchy flat).
    let props_root = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &static_parts, Vec3::ZERO);
    commands.entity(props_root).insert(MatchSceneObject);

    // Translucent water sheet over river cells (separate semi-transparent surface plane segments).
    let water_tint = match world.grid.map_id {
        3 => Color::srgba(0.12, 0.39, 0.36, 0.72),
        4 => Color::srgba(0.21, 0.36, 0.42, 0.72),
        5 => Color::srgba(0.19, 0.36, 0.43, 0.72),
        _ => Color::srgba(0.12, 0.42, 0.66, 0.72),
    };
    let water_mat = materials.add(StandardMaterial {
        base_color: water_tint,
        base_color_texture: Some(tiling_terrain_texture(&asset_server, "textures/terrain/water.png")),
        uv_transform: Affine2::from_scale(Vec2::splat(TERRAIN_TILE_REPEAT)),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.12,
        metallic: 0.35,
        ..default()
    });
    let glint_mesh = meshes.add(Cuboid::new(0.30, 0.006, 0.035));
    let glint_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.50, 0.75, 0.78, 0.48),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.25,
        ..default()
    });
    let mut water_pos = Vec::<[f32; 3]>::new();
    let mut water_col = Vec::<[f32; 4]>::new();
    let mut water_idx = Vec::<u32>::new();
    let mut shore_pos = Vec::<[f32; 3]>::new();
    let mut shore_col = Vec::<[f32; 4]>::new();
    let mut shore_idx = Vec::<u32>::new();
    for z in 0..MAP_H as i32 {
        for x in 0..MAP_W as i32 {
            if world.grid.get_terrain(x, z) != Terrain::Water { continue; }
            let xf = x as f32;
            let zf = z as f32;
            let seed = hash2(x, z);
            if seed % 4 == 0 {
                let origin = Vec3::new(xf + 0.25 + (seed % 50) as f32 * 0.01, -0.115, zf + 0.5);
                commands.spawn((
                    Mesh3d(glint_mesh.clone()), MeshMaterial3d(glint_mat.clone()),
                    Transform::from_translation(origin),
                    WaterGlint { origin, phase: (seed % 628) as f32 * 0.01 },
                    MatchSceneObject,
                ));
            }
            // A continuous surface shares one material and draw batch.
            let base = water_pos.len() as u32;
            water_pos.extend_from_slice(&[
                [xf, -0.14, zf], [xf, -0.14, zf + 1.0],
                [xf + 1.0, -0.14, zf + 1.0], [xf + 1.0, -0.14, zf],
            ]);
            water_idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            for (cx, cz) in [(x, z), (x, z + 1), (x + 1, z + 1), (x + 1, z)] {
                let k = smooth_noise(cx as f32 * 0.65, cz as f32 * 0.65);
                water_col.push([0.75 + 0.20 * k, 0.80 + 0.15 * k, 0.85 + 0.12 * k, 1.0]);
            }
            // Narrow edge highlights follow the actual water boundary.
            for (dx, dz, p) in [
                (-1, 0, [[xf, -0.125, zf], [xf, -0.125, zf + 1.0], [xf + 0.055, -0.125, zf + 1.0], [xf + 0.055, -0.125, zf]]),
                (1, 0, [[xf + 0.945, -0.125, zf], [xf + 0.945, -0.125, zf + 1.0], [xf + 1.0, -0.125, zf + 1.0], [xf + 1.0, -0.125, zf]]),
                (0, -1, [[xf, -0.125, zf], [xf, -0.125, zf + 0.055], [xf + 1.0, -0.125, zf + 0.055], [xf + 1.0, -0.125, zf]]),
                (0, 1, [[xf, -0.125, zf + 0.945], [xf, -0.125, zf + 1.0], [xf + 1.0, -0.125, zf + 1.0], [xf + 1.0, -0.125, zf + 0.945]]),
            ] {
                let nx = x + dx;
                let nz = z + dz;
                if nx < 0 || nz < 0 || nx >= MAP_W as i32 || nz >= MAP_H as i32 { continue; }
                if !matches!(world.grid.get_terrain(nx, nz), Terrain::Water | Terrain::Bridge) {
                    let k = smooth_noise(xf * 1.7, zf * 1.7);
                    push_quad(&mut shore_pos, &mut shore_col, &mut shore_idx, p, [0.19 + k * 0.08, 0.27 + k * 0.08, 0.27 + k * 0.08, 1.0]);
                }
            }
        }
    }
    if !water_pos.is_empty() {
        let surface = |positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, indices: Vec<u32>| {
            let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
            let uvs: Vec<[f32; 2]> = positions.iter().map(|p| [p[0] / MAP_W as f32, p[2] / MAP_H as f32]).collect();
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
            mesh.insert_indices(Indices::U32(indices));
            mesh
        };
        commands.spawn((Mesh3d(meshes.add(surface(water_pos, water_col, water_idx))), MeshMaterial3d(water_mat), Transform::default(), WaterSurface, MatchSceneObject));
        if !shore_pos.is_empty() {
            let shore_mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.7, ..default() });
            commands.spawn((Mesh3d(meshes.add(surface(shore_pos, shore_col, shore_idx))), MeshMaterial3d(shore_mat), Transform::default(), MatchSceneObject));
        }
    }

    // Faction-tinted ground overlay around each spawn area (radius 5 cells, alpha 0.15).
    for (i, &(sx, sz)) in world.spawn_positions.iter().enumerate() {
        let faction = world.players.get(i).map(|p| p.faction).unwrap_or(Faction::IronPact);
        let tint = match faction {
            Faction::IronPact => Color::srgba(0.36, 0.66, 0.95, 0.15),
            Faction::AutoSwarm => Color::srgba(1.0, 0.72, 0.28, 0.15),
            Faction::ProxyForce => Color::srgba(0.91, 0.77, 0.28, 0.15),
        };
        let mat = materials.add(StandardMaterial { base_color: tint, alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
        commands.spawn((
            Mesh3d(meshes.add(Circle::new(5.0))),
            MeshMaterial3d(mat),
            Transform::from_xyz(sx as f32 + 0.5, 0.035, sz as f32 + 0.5)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            MatchSceneObject,
        ));
    }

    // Fog overlay meshes (transparent unlit quads above ground level).
    let fog_unseen_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.012, 0.02, 0.04, 0.86),
        alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, ..default()
    });
    let fog_exp_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.02, 0.035, 0.06, 0.40),
        alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, ..default()
    });
    // Must use two DISTINCT mesh handles, otherwise writing one overwrites the other!
    let empty_u = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
    let empty_e = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
    let u_ent = commands.spawn((FogUnseenTag, Mesh3d(empty_u), MeshMaterial3d(fog_unseen_mat), Transform::default(), MatchSceneObject)).id();
    let e_ent = commands.spawn((FogExploredTag, Mesh3d(empty_e), MeshMaterial3d(fog_exp_mat), Transform::default(), MatchSceneObject)).id();

    commands.insert_resource(FogOverlayState { timer: 99.0, last_hash: 0, unseen_entity: Some(u_ent), explored_entity: Some(e_ent) });
    commands.insert_resource(pm.clone());

    // Spawn node crystals immediately so they are present on frame 1.
    let mut vmap = ViewMap::default();
    spawn_missing_views(world, &mut vmap, &mut commands, &mut meshes, &mut materials, &mut cache, &gltf);
    for i in 0..world.nodes.len() {
        spawn_node_crystals(world, i, &mut commands, &mut meshes, &mut materials, &mut cache);
    }
    commands.insert_resource(vmap);


    // Expose camera override from PM (env demo).
    let _ = &pm;
}

fn animate_water_glints(time: Res<Time>, mut glints: Query<(&WaterGlint, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (glint, mut transform) in &mut glints {
        let phase = t * 1.6 + glint.phase;
        transform.translation = glint.origin + Vec3::new(phase.sin() * 0.12, 0.0, 0.0);
        transform.scale = Vec3::new(0.55 + 0.40 * phase.sin(), 1.0, 0.75 + 0.20 * (phase * 0.7).cos());
    }
}

fn scroll_water_uv(
    time: Res<Time>,
    water: Query<&MeshMaterial3d<StandardMaterial>, With<WaterSurface>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.elapsed_secs();
    for handle in &water {
        if let Some(mut mat) = materials.get_mut(&handle.0) {
            mat.uv_transform = Affine2::from_scale_angle_translation(
                Vec2::splat(TERRAIN_TILE_REPEAT),
                0.0,
                Vec2::new(t * 0.035, t * 0.018),
            );
        }
    }
}

fn teardown_match_scene(
    mut commands: Commands,
    query: Query<Entity, Or<(With<MatchSceneObject>, With<SelRingView>, With<GhostRoot>)>>,
    mut vmap: ResMut<ViewMap>,
    mut fx: ResMut<FxList>,
    mut ghost: ResMut<GhostCache>,
) {
    for e in &query { commands.entity(e).despawn(); }
    // Also despawn roots of views stored in maps (already covered by MatchSceneObject on roots).
    vmap.units.clear();
    vmap.buildings.clear();
    vmap.lmrs.clear();
    vmap.projectiles.clear();
    vmap.status_rings.clear();
    vmap.sel_rings.clear();
    fx.0.clear();
    ghost.0 = None;
}

fn unit_disc(kind: UnitKind) -> u32 { kind as u32 }

fn spawn_missing_views(
    world: &SimWorld,
    vmap: &mut ViewMap,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    cache: &mut ModelCache,
    gltf: &GltfModelRegistry,
) {
    let mut existing_u = std::collections::HashSet::new();
    for u in world.units.iter().flatten() {
        if u.hp <= 0 { continue; }
        existing_u.insert(u.id);
        if !vmap.units.contains_key(&u.id) {
            let pos = Vec3::new(u.x as f32 / SUB as f32, model_base_y(world, u.x, u.z, true), u.z as f32 / SUB as f32);
            let root = if let Some(scene) = gltf.unit(u.kind) {
                commands.spawn((SceneRoot(scene), Transform::from_translation(pos))).id()
            } else {
                cache.build_unit(commands, meshes, materials, u.kind, u.team, pos)
            };
            commands.entity(root).insert((MatchSceneObject, Transform::from_translation(pos)));
            // Collect turret & spinner child entities via helper using Children after spawn.
            vmap.units.insert(u.id, ViewObj { root, turret: None, spinners: Vec::new(), chassis_yaw: 0.0, kind_disc: unit_disc(u.kind) });
        }
    }
    vmap.units.retain(|id, _| existing_u.contains(id));

    let mut existing_b = std::collections::HashSet::new();
    for b in world.buildings.iter().flatten() {
        if b.hp <= 0 { continue; }
        existing_b.insert(b.id);
        if !vmap.buildings.contains_key(&b.id) {
            let pos = building_world_pos(world, b);
            let root = if let Some(scene) = gltf.building(b.kind) {
                commands.spawn((SceneRoot(scene), Transform::from_translation(pos))).id()
            } else {
                cache.build_building(commands, meshes, materials, b.kind, b.team, pos)
            };
            commands.entity(root).insert(MatchSceneObject);
            vmap.buildings.insert(b.id, ViewObj { root, turret: None, spinners: Vec::new(), chassis_yaw: 0.0, kind_disc: b.kind as u32 });
        }
    }
    vmap.buildings.retain(|id, _| existing_b.contains(id));
}

fn model_base_y(world: &SimWorld, x_sub: i64, z_sub: i64, air: bool) -> f32 {
    let cx = cell_from_sub(x_sub);
    let cz = cell_from_sub(z_sub);
    let ground = if world.grid.get_terrain(cx, cz) == Terrain::Bridge { 0.10 } else { cell_ground_height(world, cx, cz).max(-0.05) };
    let _ = air;
    ground + 0.03
}

fn building_world_pos(world: &SimWorld, b: &Building) -> Vec3 {
    let d = b.kind.def();
    let cx = b.x as f32 + d.w as f32 * 0.5;
    let cz = b.z as f32 + d.h as f32 * 0.5;
    let gx = b.x + d.w as i32 / 2;
    let gz = b.z + d.h as i32 / 2;
    let _ = world;
    Vec3::new(cx, cell_ground_height(world, gx, gz).max(0.0), cz)
}

#[allow(clippy::too_many_arguments)]
fn sync_units_and_buildings(
    sim: Res<GameSim>,
    mut vmap: ResMut<ViewMap>,
    mut cache: ResMut<ModelCache>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform, Without<RtsCamera>>,
    children_q: Query<&Children>,
    name_q: Query<&Name>,
    turret_q: Query<(), With<TurretPivot>>,
    spinner_q: Query<&Spinner>,
    local_sel: Res<LocalSelection>,
    gltf: Res<GltfModelRegistry>,
) {
    let world = &sim.world;
    let local_team = sim.local_team;
    spawn_missing_views(world, &mut vmap, &mut commands, &mut meshes, &mut materials, &mut cache, &gltf);

    // Bind turret & spinner child handles once per newly created root.
    let missing_links: Vec<(u32, Entity)> = vmap.units.iter()
        .filter(|(_, v)| v.turret.is_none() && v.spinners.is_empty())
        .map(|(&id, v)| (id, v.root)).collect();
    for (id, root) in missing_links {
        if let Some((tur, spins)) = find_sub_entities(root, &mut commands, &children_q, &name_q, &turret_q, &spinner_q) {
            if let Some(v) = vmap.units.get_mut(&id) { v.turret = tur; v.spinners = spins; }
        }
    }
    let missing_b_links: Vec<(u32, Entity)> = vmap.buildings.iter()
        .filter(|(_, v)| v.turret.is_none() && v.spinners.is_empty())
        .map(|(&id, v)| (id, v.root)).collect();
    for (id, root) in missing_b_links {
        if let Some((tur, spins)) = find_sub_entities(root, &mut commands, &children_q, &name_q, &turret_q, &spinner_q) {
            if let Some(v) = vmap.buildings.get_mut(&id) { v.turret = tur; v.spinners = spins; }
        }
    }

    for u in world.units.iter().flatten() {
        if u.hp <= 0 { continue; }
        let Some(view) = vmap.units.get(&u.id) else { continue };
        let ix = (u.prev_x as f32 + (u.x - u.prev_x) as f32 * sim.alpha) / SUB as f32;
        let iz = (u.prev_z as f32 + (u.z - u.prev_z) as f32 * sim.alpha) / SUB as f32;
        let ud = u.kind.def();
        let hover = crate::view::models::unit_hover_y(u.kind);
        let gy = if u.air { hover } else { if world.grid.get_terrain(cell_from_sub(u.x), cell_from_sub(u.z)) == Terrain::Bridge { 0.11 } else { cell_ground_height(world, cell_from_sub(u.x), cell_from_sub(u.z)).max(0.0) + 0.03 } };

        let vx = (u.x - u.prev_x) as f32;
        let vz = (u.z - u.prev_z) as f32;
        let mut yaw = view.chassis_yaw;
        if vx * vx + vz * vz > 36.0 {
            let target_yaw = (-vx).atan2(-vz);
            yaw = lerp_angle(yaw, target_yaw, 0.22);
        }
        let mut vis = Visibility::Visible;
        if u.team != local_team {
            if !world.unit_visible_to(u, local_team) { vis = Visibility::Hidden; }
        }
        // Placement-free slight render lift when selected ring underneath
        let selected = local_sel.0.contains(&u.id);
        let y_off = if selected && !u.air { 0.01 } else { 0.0 };
        let new_t = Transform::from_translation(Vec3::new(ix, gy + y_off, iz)).with_rotation(Quat::from_rotation_y(yaw));
        if let Ok(mut t) = transforms.get_mut(view.root) { *t = new_t; }
        commands.entity(view.root).insert(vis);

        if let Some(t_ent) = view.turret {
            let aim = (u.aim_x, u.aim_z);
            let has_aim = aim.0 != 0 || aim.1 != 0;
            let want_world_yaw = if has_aim {
                let dx = (aim.0 - u.x) as f32;
                let dz = (aim.1 - u.z) as f32;
                if dx * dx + dz * dz > 1.0 { (-dx).atan2(-dz) } else { yaw }
            } else { yaw };
            let local_turret = want_world_yaw - yaw;
            if let Ok(mut tt) = transforms.get_mut(t_ent) {
                tt.rotation = Quat::from_rotation_y(local_turret);
            }
        }
        let _ = ud;
    }

    for b in world.buildings.iter().flatten() {
        if b.hp <= 0 { continue; }
        let Some(view) = vmap.buildings.get(&b.id) else { continue };
        let mut vis = Visibility::Visible;
        if b.team != local_team {
            if !world.building_visible_to(b, local_team) { vis = Visibility::Hidden; }
        }
        let p = if b.completed() { 1.0 } else { (b.progress as f32 / b.total_build.max(1) as f32).clamp(0.15, 0.98) };
        let base_pos = building_world_pos(world, b);
        let s = Vec3::new(if b.completed() { 1.0 } else { 0.85 + 0.15 * p }, p, if b.completed() { 1.0 } else { 0.85 + 0.15 * p });
        if let Ok(mut t) = transforms.get_mut(view.root) {
            t.translation = base_pos;
            t.scale = s;
        }
        commands.entity(view.root).insert(vis);
    }
}

fn find_sub_entities(
    root: Entity,
    commands: &mut Commands,
    children_q: &Query<&Children>,
    name_q: &Query<&Name>,
    turret_q: &Query<(), With<TurretPivot>>,
    spinner_q: &Query<&Spinner>,
) -> Option<(Option<Entity>, Vec<Entity>)> {
    let mut tur = None;
    let mut spins = Vec::new();
    fn recurse(
        e: Entity,
        commands: &mut Commands,
        children_q: &Query<&Children>,
        name_q: &Query<&Name>,
        turret_q: &Query<(), With<TurretPivot>>,
        spinner_q: &Query<&Spinner>,
        tur: &mut Option<Entity>,
        spins: &mut Vec<Entity>,
        depth: usize,
    ) {
        if depth > 2 { return; }
        if let Ok(ch) = children_q.get(e) {
            for &c in ch {
                if tur.is_none() && turret_q.get(c).is_ok() { *tur = Some(c); }
                let mut has_spinner = spinner_q.get(c).is_ok();
                if has_spinner { spins.push(c); }
                if let Ok(name) = name_q.get(c) {
                    let n = name.as_str();
                    if tur.is_none() && n.eq_ignore_ascii_case("turret") {
                        commands.entity(c).insert(TurretPivot);
                        *tur = Some(c);
                    }
                    if !has_spinner {
                        if n.eq_ignore_ascii_case("radar") {
                            commands.entity(c).insert(Spinner::Radar);
                            spins.push(c);
                            has_spinner = true;
                        } else if n.to_ascii_lowercase().starts_with("rotor") {
                            commands.entity(c).insert(Spinner::Rotor);
                            spins.push(c);
                            has_spinner = true;
                        }
                    }
                }
                let _ = has_spinner;
                recurse(c, commands, children_q, name_q, turret_q, spinner_q, tur, spins, depth + 1);
            }
        }
    }
    recurse(root, commands, children_q, name_q, turret_q, spinner_q, &mut tur, &mut spins, 0);
    Some((tur, spins))
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI { d -= std::f32::consts::TAU; }
    if d < -std::f32::consts::PI { d += std::f32::consts::TAU; }
    a + d * t
}

fn spin_radars_and_rotors(
    time: Res<Time>,
    mut q: Query<(&Spinner, &mut Transform), Without<RtsCamera>>,
) {
    let dt = time.delta_secs();
    for (s, mut t) in &mut q {
        match s {
            Spinner::Rotor => t.rotation *= Quat::from_rotation_y(dt * 38.0),
            Spinner::Radar => t.rotation *= Quat::from_rotation_y(dt * 1.4),
        }
    }
}

fn sync_lmrs_and_projectiles(
    sim: Res<GameSim>,
    mut vmap: ResMut<ViewMap>,
    mut cache: ResMut<ModelCache>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform, Without<RtsCamera>>,
) {
    let world = &sim.world;
    // LMRs
    let mut live_lmr = std::collections::HashSet::new();
    for l in world.lmrs.iter().flatten() {
        if l.hp <= 0 { continue; }
        live_lmr.insert(l.id);
        let ix = (l.prev_x as f32 + (l.x - l.prev_x) as f32 * sim.alpha) / SUB as f32;
        let iz = (l.prev_z as f32 + (l.z - l.prev_z) as f32 * sim.alpha) / SUB as f32;
        let y = 0.6 + l.alt as f32 / 42.0;
        let vx = (l.x - l.prev_x) as f32;
        let vz = (l.z - l.prev_z) as f32;
        let mut yaw = (-(l.dest_x - l.x) as f32).atan2(-(l.dest_z - l.z) as f32);
        if vx * vx + vz * vz > 9.0 { yaw = (-vx).atan2(-vz); }
        let pos = Vec3::new(ix, y, iz);
        if let Some(&e) = vmap.lmrs.get(&l.id) {
            if let Ok(mut t) = transforms.get_mut(e) {
                t.translation = pos;
                t.rotation = Quat::from_rotation_y(yaw);
            }
            // Visibility in fog
            let vis = l.team == sim.local_team || world.fog.cell_visible(sim.local_team as usize, cell_from_sub(l.x), cell_from_sub(l.z));
            commands.entity(e).insert(if vis { Visibility::Visible } else { Visibility::Hidden });
        } else {
            let parts = lmr_model(l.team);
            let e = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &parts, pos);
            commands.entity(e).insert(MatchSceneObject);
            vmap.lmrs.insert(l.id, e);
        }
    }
    let lmrs_map = &mut vmap.lmrs;
    lmrs_map.retain(|id, _| live_lmr.contains(id));

    // Projectiles (keyed by sequential index using tracked map of Vec<(u32,Entity)> via ids)
    let mut live_proj = std::collections::HashSet::new();
    for p in &world.projectiles {
        if p.hp <= 0 { continue; }
        live_proj.insert(p.id);
        let ix = (p.prev_x as f32 + (p.x - p.prev_x) as f32 * sim.alpha) / SUB as f32;
        let iz = (p.prev_z as f32 + (p.z - p.prev_z) as f32 * sim.alpha) / SUB as f32;
        let prog = (p.flight as f32 / p.total_flight.max(1) as f32).clamp(0.0, 1.0);
        let peak = if p.kind == WeaponKind::Artillery { 3.8 } else if p.interceptable { 1.2 } else { 1.6 };
        let y = 0.55 + 4.0 * prog * (1.0 - prog) * peak;
        let dx = (p.dx - p.x) as f32;
        let dz = (p.dz - p.z) as f32;
        let yaw = (-dx).atan2(-dz);
        let pos = Vec3::new(ix, y, iz);
        if let Some(&e) = vmap.projectiles.get(&p.id) {
            if let Ok(mut t) = transforms.get_mut(e) {
                t.translation = pos;
                t.rotation = Quat::from_rotation_y(yaw);
            }
            let vis = p.team == sim.local_team || world.fog.cell_visible(sim.local_team as usize, cell_from_sub(p.x), cell_from_sub(p.z));
            commands.entity(e).insert(if vis { Visibility::Visible } else { Visibility::Hidden });
        } else {
            let accent = if p.team == 0 { [0.35, 0.88, 1.0] } else { [1.0, 0.6, 0.12] };
            let parts = if p.kind == WeaponKind::Artillery {
                vec![Part { shape: Shape::Cyl, color: [0.30, 0.28, 0.24], emissive: 0.0, pos: Vec3::new(0.0, 0.0, 0.0), rot: Vec3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0), scale: Vec3::new(0.14, 0.42, 0.14) }]
            } else {
                vec![
                    Part { shape: Shape::Cyl, color: [0.82, 0.83, 0.80], emissive: 0.1, pos: Vec3::new(0.0, 0.0, 0.0), rot: Vec3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0), scale: Vec3::new(0.15, 0.80, 0.15) },
                    Part { shape: Shape::Cone, color: accent, emissive: 0.8, pos: Vec3::new(0.0, 0.0, -0.44), rot: Vec3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.0), scale: Vec3::new(0.15, 0.22, 0.15) },
                    Part { shape: Shape::Cone, color: [1.0, 0.72, 0.24], emissive: 3.0, pos: Vec3::new(0.0, 0.0, 0.58), rot: Vec3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0), scale: Vec3::new(0.20, 0.55, 0.20) },
                ]
            };
            let e = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &parts, pos);
            commands.entity(e).insert(MatchSceneObject);
            vmap.projectiles.insert(p.id, e);
        }
    }
    vmap.projectiles.retain(|id, _| live_proj.contains(id));
}

fn update_fog_overlay(
    sim: Res<GameSim>,
    time: Res<Time>,
    mut fog: ResMut<FogOverlayState>,
    mut meshes: ResMut<Assets<Mesh>>,
    u_q: Query<&Mesh3d, With<FogUnseenTag>>,
    e_q: Query<&Mesh3d, With<FogExploredTag>>,
) {
    fog.timer += time.delta_secs();
    if fog.timer < 0.30 { return; }
    fog.timer = 0.0;
    let map = sim.world.fog.map(sim.local_team as usize);
    let mut h: u64 = 1469598103934665603;
    for &b in map { h = (h ^ b as u64).wrapping_mul(1099511628211); }
    if h == fog.last_hash { return; }
    fog.last_hash = h;

    let build_state_mesh = |state_val: u8| -> Mesh {
        let mut pos = Vec::new();
        let mut col = Vec::new();
        let mut idx = Vec::new();
        for z in 0..MAP_H {
            for x in 0..MAP_W {
                if map[z * MAP_W + x] != state_val { continue; }
                let lift = if state_val == UNSEEN { 0.55 } else { 0.40 };
                let x0 = x as i32; let z0 = z as i32; let x1 = x0 + 1; let z1 = z0 + 1;
                let y00 = corner_height(&sim.world, x0, z0) + lift;
                let y01 = corner_height(&sim.world, x0, z1) + lift;
                let y11 = corner_height(&sim.world, x1, z1) + lift;
                let y10 = corner_height(&sim.world, x1, z0) + lift;
                push_quad(&mut pos, &mut col, &mut idx, [
                    [x as f32, y00, z as f32], [x as f32, y01, (z + 1) as f32], [(x + 1) as f32, y11, (z + 1) as f32], [(x + 1) as f32, y10, z as f32],
                ], [1.0, 1.0, 1.0, 1.0]);
            }
        }
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        if pos.is_empty() {
            pos.push([0.0, -50.0, 0.0]); pos.push([0.0, -50.0, 0.0]); pos.push([0.0, -50.0, 0.0]);
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3]);
        } else {
            m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; pos.len()]);
            m.insert_indices(Indices::U32(idx));
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        }
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m
    };
    if let Ok(mh) = u_q.single() {
        if let Some(mut m) = meshes.get_mut(&mh.0) { *m = build_state_mesh(UNSEEN); }
    }
    if let Ok(mh) = e_q.single() {
        if let Some(mut m) = meshes.get_mut(&mh.0) { *m = build_state_mesh(EXPLORED); }
    }
}

fn update_selection_rings(
    sim: Res<GameSim>,
    local_sel: Res<LocalSelection>,
    mut vmap: ResMut<ViewMap>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform>,
) {
    let valid: std::collections::HashSet<u32> = local_sel.0.iter().copied().filter(|&id| {
        sim.world.unit(id).map_or(false, |u| u.hp > 0) || sim.world.building(id).map_or(false, |b| b.hp > 0)
    }).collect();
    let stale: Vec<u32> = vmap.sel_rings.keys().filter(|k| !valid.contains(k)).copied().collect();
    for k in stale {
        if let Some(e) = vmap.sel_rings.remove(&k) { commands.entity(e).despawn(); }
    }
    let ring_mesh = ring_mesh_cached(&mut meshes);
    let own_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.95, 1.0), emissive: LinearRgba::new(0.3, 1.8, 2.2, 1.0), unlit: true, ..default()
    });
    for &id in &local_sel.0 {
        if !valid.contains(&id) || vmap.sel_rings.contains_key(&id) { continue; }
        if let Some(u) = sim.world.unit(id) {
            let pos = Vec3::new(u.x as f32 / SUB as f32, 0.08, u.z as f32 / SUB as f32);
            let root = commands.spawn((SelRingView, Transform::from_translation(pos), Visibility::Visible, MatchSceneObject)).id();
            commands.entity(root).with_children(|p| {
                p.spawn((Mesh3d(ring_mesh.clone()), MeshMaterial3d(own_mat.clone()), Transform::default()));
            });
            vmap.sel_rings.insert(id, root);
        } else if let Some(b) = sim.world.building(id) {
            let d = b.kind.def();
            let root = commands.spawn((SelRingView, Transform::from_xyz(b.x as f32 + d.w as f32 * 0.5, 0.12, b.z as f32 + d.h as f32 * 0.5), Visibility::Visible, MatchSceneObject)).id();
            let w = d.w as f32 + 0.3;
            let h = d.h as f32 + 0.3;
            commands.entity(root).with_children(|p| {
                for (ox, oz, sx, sz) in [(0.0, -h * 0.5, w, 0.08), (0.0, h * 0.5, w, 0.08), (-w * 0.5, 0.0, 0.08, h), (w * 0.5, 0.0, 0.08, h)] {
                    p.spawn((Mesh3d(meshes.add(Cuboid::new(sx, 0.04, sz))), MeshMaterial3d(own_mat.clone()), Transform::from_xyz(ox, 0.0, oz)));
                }
            });
            vmap.sel_rings.insert(id, root);
        }
    }
    // Update positions of selection rings (with camera-independent ground height).
    let mut sel_trans: Vec<(Entity, Vec3)> = Vec::new();
    for (&id, &e) in &vmap.sel_rings {
        if let Some(u) = sim.world.unit(id) {
            let y = if u.air { 0.18 } else if sim.world.grid.get_terrain(cell_from_sub(u.x), cell_from_sub(u.z)) == Terrain::Bridge { 0.16 } else { 0.06 };
            sel_trans.push((e, Vec3::new(u.x as f32 / SUB as f32, y, u.z as f32 / SUB as f32)));
        } else if let Some(b) = sim.world.building(id) {
            let d = b.kind.def();
            sel_trans.push((e, Vec3::new(b.x as f32 + d.w as f32 * 0.5, 0.12, b.z as f32 + d.h as f32 * 0.5)));
        }
    }
    for (e, pos) in sel_trans {
        if let Ok(mut t) = transforms.get_mut(e) { t.translation = pos; }
    }
}

#[derive(Component)]
struct RallyMarker;

fn update_rally_marker(
    sim: Res<GameSim>,
    selection: Res<LocalSelection>,
    mut commands: Commands,
    mut markers: Query<(&mut Transform, &mut Visibility), With<RallyMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let faction = sim.world.players[sim.local_team as usize].faction;
    let target = selection.0.iter().find_map(|&id| {
        let b = sim.world.building(id)?;
        (b.team == sim.local_team && b.completed()
            && UnitKind::for_faction(faction).iter().any(|k| k.def().producers.contains(&b.kind)))
            .then_some(Vec3::new(b.rally_x as f32 + 0.5, 0.20, b.rally_z as f32 + 0.5))
    });
    if let Ok((mut transform, mut visibility)) = markers.single_mut() {
        if let Some(pos) = target {
            transform.translation = pos;
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    } else if let Some(pos) = target {
        let mesh = ring_mesh_cached(&mut meshes);
        let material = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.75, 0.22),
            emissive: LinearRgba::new(1.2, 0.65, 0.08, 1.0),
            unlit: true,
            ..default()
        });
        commands.spawn((RallyMarker, MatchSceneObject, Mesh3d(mesh), MeshMaterial3d(material),
            Transform::from_translation(pos), Visibility::Visible));
    }
}

fn ring_mesh_cached(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();
    let outer = 0.80_f32;
    let inner = 0.71_f32;
    let segs = 36;
    for i in 0..segs {
        let a0 = i as f32 * std::f32::consts::TAU / segs as f32;
        let a1 = (i + 1) as f32 * std::f32::consts::TAU / segs as f32;
        let (s0, c0) = (a0.sin(), a0.cos());
        let (s1, c1) = (a1.sin(), a1.cos());
        push_quad(&mut pos, &mut col, &mut idx, [
            [s0 * inner, 0.0, c0 * inner], [s0 * outer, 0.0, c0 * outer], [s1 * outer, 0.0, c1 * outer], [s1 * inner, 0.0, c1 * inner],
        ], [1.0, 1.0, 1.0, 1.0]);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let nrm_count = pos.len();
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; nrm_count]);
    meshes.add(m)
}

fn update_status_rings(
    sim: Res<GameSim>,
    mut vmap: ResMut<ViewMap>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut active = std::collections::HashSet::new();
    for u in sim.world.units.iter().flatten() {
        if u.hp <= 0 { continue; }
        let code = if u.emp_ticks > 0 { 1 } else if u.jam_ticks > 0 { 2 } else { 0 };
        if code == 0 { continue; }
        active.insert(u.id);
        let x = u.x as f32 / SUB as f32;
        let z = u.z as f32 / SUB as f32;
        let y = if u.air { 2.0 } else { 1.35 };
        let col = if code == 1 { [0.65, 0.25, 1.0] } else { [0.2, 0.85, 1.0] };
        let rot = (sim.world.tick as f32 * 0.12).sin() * 0.2;
        if let Some(&(e, prev_code)) = vmap.status_rings.get(&u.id) {
            if prev_code != code { commands.entity(e).despawn(); vmap.status_rings.remove(&u.id); }
        }
        let e = if let Some(&(e, _)) = vmap.status_rings.get(&u.id) { e } else {
            let parts = vec![
                Part { shape: Shape::Box, color: col, emissive: 1.6, pos: Vec3::new(0.0, 0.0, -0.62), rot: Vec3::ZERO, scale: Vec3::new(1.1, 0.04, 0.06) },
                Part { shape: Shape::Box, color: col, emissive: 1.6, pos: Vec3::new(0.0, 0.0, 0.62), rot: Vec3::ZERO, scale: Vec3::new(1.1, 0.04, 0.06) },
                Part { shape: Shape::Box, color: col, emissive: 1.6, pos: Vec3::new(-0.62, 0.0, 0.0), rot: Vec3::ZERO, scale: Vec3::new(0.06, 0.04, 1.1) },
                Part { shape: Shape::Box, color: col, emissive: 1.6, pos: Vec3::new(0.62, 0.0, 0.0), rot: Vec3::ZERO, scale: Vec3::new(0.06, 0.04, 1.1) },
                Part { shape: Shape::Cone, color: col, emissive: 2.2, pos: Vec3::new(0.0, 0.85, 0.0), rot: Vec3::new(std::f32::consts::PI, 0.0, 0.0), scale: Vec3::new(0.18, 0.22, 0.18) },
            ];
            let e = cache_local_spawn(&mut commands, &mut meshes, &mut materials, &parts);
            commands.entity(e).insert(MatchSceneObject);
            vmap.status_rings.insert(u.id, (e, code));
            e
        };
        commands.entity(e).insert(Transform::from_translation(Vec3::new(x, y, z)).with_rotation(Quat::from_rotation_y(rot)));
    }
    let stale: Vec<u32> = vmap.status_rings.keys().filter(|k| !active.contains(k)).copied().collect();
    for k in stale {
        if let Some((e, _)) = vmap.status_rings.remove(&k) { commands.entity(e).despawn(); }
    }
}

fn cache_local_spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, parts: &[Part]) -> Entity {
    let mut cache = ModelCache::default();
    cache.build_simple_entity(commands, meshes, materials, parts, Vec3::ZERO)
}

fn spawn_event_fx(
    events: Res<crate::session::FrameSimEvents>,
    sim: Res<GameSim>,
    mut fx: ResMut<FxList>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if events.0.is_empty() { return; }
    let local_team = sim.local_team;
    let mut cache = ModelCache::default();
    for ev in &events.0 {
        match ev {
            SimEvent::Shot { sx, sz, tx, tz, salt, talt, team, kind } => {
                // Fog-filter enemy distant tracers to avoid revealing hidden positions.
                if *team != local_team && !sim.world.fog.cell_visible(local_team as usize, cell_from_sub(*sx), cell_from_sub(*sz)) {
                    continue;
                }
                let from = Vec3::new(*sx as f32 / SUB as f32, *salt as f32 * 0.04, *sz as f32 / SUB as f32);
                let to = Vec3::new(*tx as f32 / SUB as f32, *talt as f32 * 0.04, *tz as f32 / SUB as f32);
                let (col, thickness, life) = match kind {
                    WeaponKind::Laser => ([0.20, 1.0, 1.0], 0.13, 0.20),
                    WeaponKind::Ciws | WeaponKind::Autocannon => ([1.0, 0.80, 0.25], 0.055, 0.09),
                    WeaponKind::Cannon => ([1.0, 0.88, 0.50], 0.085, 0.13),
                    _ => ([1.0, 0.62, 0.20], 0.07, 0.10),
                };
                if matches!(kind, WeaponKind::Laser | WeaponKind::Ciws | WeaponKind::Autocannon | WeaponKind::Cannon) {
                    let parts = vec![beam_part(from, to, thickness, col)];
                    let e = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &parts, Vec3::ZERO);
                    commands.entity(e).insert(MatchSceneObject);
                    fx.0.push(FxAnim { entity: e, age: 0.0, life, kind: FxKind::FadeScale { start: Vec3::ONE, end: Vec3::ONE } });
                }
                // Muzzle flash at shooter
                let flash = vec![Part { shape: Shape::Sphere, color: [1.0, 0.85, 0.40], emissive: 3.0, pos: Vec3::ZERO, rot: Vec3::ZERO, scale: Vec3::ONE * 0.55 }];
                let fe = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &flash, from);
                commands.entity(fe).insert(MatchSceneObject);
                fx.0.push(FxAnim { entity: fe, age: 0.0, life: 0.12, kind: FxKind::FadeScale { start: Vec3::ONE * 0.8, end: Vec3::ONE * 1.8 } });
            }
            SimEvent::Explosion { x, z, big, air } => {
                let pos = Vec3::new(*x as f32 / SUB as f32, if *air { 2.2 } else { 0.45 }, *z as f32 / SUB as f32);
                let scale = if *big { 1.9 } else { 0.95 };
                let fire = vec![
                    Part { shape: Shape::Sphere, color: [1.0, 0.48, 0.10], emissive: 3.6, pos: Vec3::ZERO, rot: Vec3::ZERO, scale: Vec3::ONE * 0.9 },
                    Part { shape: Shape::Sphere, color: [1.0, 0.90, 0.38], emissive: 4.2, pos: Vec3::ZERO, rot: Vec3::ZERO, scale: Vec3::ONE * 0.52 },
                ];
                let e = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &fire, pos);
                commands.entity(e).insert(MatchSceneObject);
                fx.0.push(FxAnim { entity: e, age: 0.0, life: if *big { 0.78 } else { 0.55 }, kind: FxKind::FadeScale { start: Vec3::ONE * 0.6 * scale, end: Vec3::ONE * 2.1 * scale } });

                let smoke = vec![Part { shape: Shape::Sphere, color: [0.55, 0.50, 0.46], emissive: 0.42, pos: Vec3::ZERO, rot: Vec3::ZERO, scale: Vec3::ONE * 0.62 }];
                let se = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &smoke, pos + Vec3::Y * 0.3);
                commands.entity(se).insert(MatchSceneObject);
                fx.0.push(FxAnim { entity: se, age: 0.0, life: 0.85, kind: FxKind::Rise { start: pos + Vec3::Y * 0.3 } });

                if *big {
                    let rm = ring_mesh_cached(&mut meshes);
                {
                        let mat = materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.62, 0.18), emissive: LinearRgba::new(2.6, 1.2, 0.2, 1.0), unlit: true, ..default() });
                        let re = commands.spawn((Mesh3d(rm), MeshMaterial3d(mat), Transform::from_translation(Vec3::new(pos.x, 0.25, pos.z)))).id();
                        commands.entity(re).insert(MatchSceneObject);
                        fx.0.push(FxAnim { entity: re, age: 0.0, life: 0.36, kind: FxKind::Ring { start: 0.5, end: 2.3 } });
                    }
                }
            }
            SimEvent::DataLink { sx, sz, px, pz, tx, tz, team } => {
                if *team != local_team { continue; }
                let cyan = [0.20, 0.92, 1.0];
                let amber = [1.0, 0.75, 0.20];
                let p_shooter = Vec3::new(*sx as f32 / SUB as f32, 3.6, *sz as f32 / SUB as f32);
                let p_spot = Vec3::new(*px as f32 / SUB as f32, 4.2, *pz as f32 / SUB as f32);
                let p_target = Vec3::new(*tx as f32 / SUB as f32, 3.8, *tz as f32 / SUB as f32);
                let parts = vec![beam_part(p_shooter, p_spot, 0.07, cyan), beam_part(p_spot, p_target, 0.07, amber)];
                let e = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &parts, Vec3::ZERO);
                commands.entity(e).insert(MatchSceneObject);
                fx.0.push(FxAnim { entity: e, age: 0.0, life: 0.85, kind: FxKind::FadeScale { start: Vec3::ONE, end: Vec3::ONE } });
            }
            SimEvent::EmpPulse { x, z, .. } => {
                let rm = ring_mesh_cached(&mut meshes);
                {
                    let mat = materials.add(StandardMaterial { base_color: Color::srgb(0.65, 0.30, 1.0), emissive: LinearRgba::new(1.8, 0.7, 3.0, 1.0), unlit: true, ..default() });
                    let pos = Vec3::new(*x as f32 / SUB as f32, 0.35, *z as f32 / SUB as f32);
                    let re = commands.spawn((Mesh3d(rm), MeshMaterial3d(mat), Transform::from_translation(pos))).id();
                    commands.entity(re).insert(MatchSceneObject);
                    fx.0.push(FxAnim { entity: re, age: 0.0, life: 0.95, kind: FxKind::Ring { start: 1.2, end: 7.5 } });
                }
            }
            SimEvent::ReconPulse { x, z, .. } => {
                let rm = ring_mesh_cached(&mut meshes);
                {
                    let mat = materials.add(StandardMaterial { base_color: Color::srgb(0.25, 0.95, 1.0), emissive: LinearRgba::new(0.3, 2.2, 2.6, 1.0), unlit: true, ..default() });
                    let pos = Vec3::new(*x as f32 / SUB as f32, 0.4, *z as f32 / SUB as f32);
                    let re = commands.spawn((Mesh3d(rm), MeshMaterial3d(mat), Transform::from_translation(pos))).id();
                    commands.entity(re).insert(MatchSceneObject);
                    fx.0.push(FxAnim { entity: re, age: 0.0, life: 1.1, kind: FxKind::Ring { start: 1.0, end: 11.0 } });
                }
            }
            _ => {}
        }
    }
}

fn beam_part(from: Vec3, to: Vec3, thickness: f32, color: [f32; 3]) -> Part {
    let mid = (from + to) * 0.5;
    let dir = to - from;
    let len = dir.length().max(0.1);
    let q = Quat::from_rotation_arc(Vec3::NEG_Z, dir.normalize_or_zero());
    let euler = q.to_euler(EulerRot::XYZ);
    Part { shape: Shape::Box, color, emissive: 3.2, pos: mid, rot: Vec3::new(euler.0, euler.1, euler.2), scale: Vec3::new(thickness, thickness, len) }
}

fn advance_fx_system(
    time: Res<Time>,
    mut fx: ResMut<FxList>,
    mut commands: Commands,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs();
    fx.0.retain_mut(|item| {
        item.age += dt;
        if item.age >= item.life {
            commands.entity(item.entity).despawn();
            return false;
        }
        let u = (item.age / item.life).clamp(0.0, 1.0);
        if let Ok(mut t) = transforms.get_mut(item.entity) {
            match &item.kind {
                FxKind::FadeScale { start, end } => {
                    let s = if start.x == 1.0 && end.x == 1.0 { Vec3::ONE } else if u < 0.35 { start.lerp(*end, u / 0.35) } else { end.lerp(Vec3::ZERO, (u - 0.35) / 0.65) };
                    t.scale = s;
                }
                FxKind::Ring { start, end } => {
                    let r = start + (end - start) * u;
                    t.scale = Vec3::new(r, 1.0, r);
                }
                FxKind::Rise { start } => {
                    t.translation = *start + Vec3::Y * (u * 1.4);
                    let s = 1.0 + u * 0.9;
                    t.scale = Vec3::splat(s * if u > 0.8 { (1.0 - u) * 5.0 } else { 1.0 });
                }
            }
        }
        true
    });
}

fn update_placement_ghost(
    placement: Res<BuildPlacement>,
    hover: Res<crate::input::HoverCell>,
    sim: Res<GameSim>,
    mut ghost: ResMut<GhostCache>,
    mut cache: ResMut<ModelCache>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let want = placement.0;
    if let Some(cur) = &ghost.0 {
        if want.is_none() || Some(cur.kind) != want {
            commands.entity(cur.entity).despawn();
            ghost.0 = None;
        }
    }
    if let Some(kind) = want {
        let (cx, cz) = hover.0.unwrap_or((sim.world.buildings.iter().flatten().find(|b| b.team == sim.local_team).map(|b| b.x).unwrap_or(10), 10));
        let valid = sim.world.placement_valid_for(sim.local_team, kind, cx, cz, true)
            && sim.world.players[sim.local_team as usize].energy >= kind.def().cost_e as i64
            && sim.world.players[sim.local_team as usize].compute >= kind.def().cost_c as i64;
        if let Some(cur) = ghost.0.take() {
            commands.entity(cur.entity).despawn();
        }
        let spec = models::building_model(kind, sim.local_team);
        let col = if valid { [0.25, 1.0, 0.45] } else { [1.0, 0.28, 0.22] };
        let parts = vec![
            Part { shape: Shape::Box, color: col, emissive: 1.5, pos: Vec3::new(0.0, 0.08, 0.0), rot: Vec3::ZERO, scale: Vec3::new(kind.def().w as f32, 0.12, kind.def().h as f32) },
            Part { shape: Shape::Box, color: col, emissive: 0.8, pos: Vec3::new(0.0, 0.7, 0.0), rot: Vec3::ZERO, scale: Vec3::new(kind.def().w as f32 * 0.78, 1.3, kind.def().h as f32 * 0.78) },
        ];
        let _ = spec;
        let e = cache.build_simple_entity(&mut commands, &mut meshes, &mut materials, &parts, Vec3::new(cx as f32 + kind.def().w as f32 * 0.5, 0.0, cz as f32 + kind.def().h as f32 * 0.5));
        commands.entity(e).insert(GhostRoot);
        ghost.0 = Some(GhostState { entity: e, kind, valid });
    } else {
        ghost.0 = None;
    }
}

fn camera_rig_system(
    time: Res<Time>,
    mut rig: ResMut<CameraRig>,
    mut q: Query<(&mut Transform, &mut Projection), With<RtsCamera>>,
) {
    for (mut t, mut proj) in &mut q {
        let zoom = rig.zoom.clamp(11.0, 44.0);
        rig.zoom = zoom;
        let dist = zoom * 1.12;
        let height = zoom * 0.98;
        let offset = Vec3::new(rig.yaw.sin() * dist, height, rig.yaw.cos() * dist);
        let pos = rig.target + offset;
        let target = rig.target;
        t.translation = pos;
        t.look_at(target, Vec3::Y);
        if let Projection::Orthographic(o) = proj.as_mut() {
            o.scaling_mode = ScalingMode::FixedVertical { viewport_height: zoom };
        }
    }
    let _ = time;
}

// ---------------------------------------------------------------------------
// Resource node crystals and minimap texture generation
// ---------------------------------------------------------------------------

fn spawn_node_crystals(
    world: &SimWorld, idx: usize, commands: &mut Commands, meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>, cache: &mut ModelCache,
) {
    let n = &world.nodes[idx];
    let base = Vec3::new(n.x as f32 + 0.5, 0.0, n.z as f32 + 0.5);
    let parts = if !n.is_compute {
        // Geothermal energy vent: dark basalt mound + glowing orange crystal cluster
        vec![
            Part { shape: Shape::Cyl, color: [0.20, 0.18, 0.17], emissive: 0.0, pos: Vec3::new(0.0, 0.08, 0.0), rot: Vec3::ZERO, scale: Vec3::new(1.25, 0.16, 1.25) },
            Part { shape: Shape::Cone, color: [1.0, 0.45, 0.10], emissive: 2.2, pos: Vec3::new(0.0, 0.58, 0.0), rot: Vec3::new(0.1, 0.0, -0.12), scale: Vec3::new(0.36, 1.05, 0.36) },
            Part { shape: Shape::Cone, color: [1.0, 0.62, 0.14], emissive: 1.8, pos: Vec3::new(-0.32, 0.40, 0.15), rot: Vec3::new(0.0, 0.3, 0.3), scale: Vec3::new(0.26, 0.72, 0.26) },
            Part { shape: Shape::Cone, color: [1.0, 0.62, 0.14], emissive: 1.8, pos: Vec3::new(0.30, 0.44, -0.16), rot: Vec3::new(-0.2, 0.0, -0.28), scale: Vec3::new(0.28, 0.78, 0.28) },
        ]
    } else {
        // Compute data cache: server monoliths with glowing cyan cores
        vec![
            Part { shape: Shape::Cyl, color: [0.18, 0.24, 0.28], emissive: 0.0, pos: Vec3::new(0.0, 0.08, 0.0), rot: Vec3::ZERO, scale: Vec3::new(1.25, 0.16, 1.25) },
            Part { shape: Shape::Box, color: [0.22, 0.36, 0.44], emissive: 0.3, pos: Vec3::new(-0.24, 0.44, 0.0), rot: Vec3::new(0.0, 0.3, 0.0), scale: Vec3::new(0.30, 0.80, 0.30) },
            Part { shape: Shape::Box, color: [0.22, 0.36, 0.44], emissive: 0.3, pos: Vec3::new(0.24, 0.50, 0.0), rot: Vec3::new(0.0, -0.3, 0.0), scale: Vec3::new(0.30, 0.92, 0.30) },
            Part { shape: Shape::Box, color: [0.20, 0.95, 1.0], emissive: 2.8, pos: Vec3::new(0.0, 0.50, -0.16), rot: Vec3::ZERO, scale: Vec3::new(0.52, 0.10, 0.05) },
        ]
    };
    let e = cache.build_simple_entity(commands, meshes, materials, &parts, base);
    commands.entity(e).insert(MatchSceneObject);
    // Subtle ground ring marking capture zone
    let rm = ring_mesh_cached(meshes);
    let col = if n.is_compute { Color::srgb(0.2, 0.85, 1.0) } else { Color::srgb(1.0, 0.55, 0.15) };
    let mat = materials.add(StandardMaterial { base_color: col, emissive: LinearRgba::new(0.6, 0.6, 0.6, 1.0), unlit: true, ..default() });
    let r = commands.spawn((Mesh3d(rm), MeshMaterial3d(mat), Transform::from_xyz(base.x, 0.08, base.z).with_scale(Vec3::new(1.3, 1.0, 1.3)), MatchSceneObject)).id();
    let _ = r;
}

fn minimap_terrain_rgb(t: Terrain) -> [u8; 3] {
    match t {
        Terrain::Plain => [86, 92, 68],
        Terrain::Grass => [56, 94, 54],
        Terrain::Road => [84, 86, 90],
        Terrain::Rough => [98, 86, 64],
        Terrain::Water => [30, 82, 136],
        Terrain::Ridge => [118, 106, 90],
        Terrain::Bridge => [150, 148, 138],
        Terrain::Urban => [96, 100, 104],
    }
}

fn blank_minimap_image() -> Image {
    let size = 144usize;
    let data = vec![24u8; size * size * 4];
    let mut img = Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::nearest();
    img
}

fn init_minimap_handle(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut mini: ResMut<MinimapTexture>) {
    mini.handle = images.add(blank_minimap_image());
    commands.insert_resource(MinimapTexture { handle: mini.handle.clone(), timer: 0.0 });
}

fn update_minimap_texture(
    sim: Res<GameSim>,
    time: Res<Time>,
    rig: Res<CameraRig>,
    mut mini: ResMut<MinimapTexture>,
    mut images: ResMut<Assets<Image>>,
) {
    mini.timer += time.delta_secs();
    if mini.timer < 0.18 { return; }
    mini.timer = 0.0;
    if let Some(mut img) = images.get_mut(&mini.handle) {
        render_minimap_bytes(&mut img, &sim.world, sim.local_team, &rig);
    }
}

fn render_minimap_bytes(img: &mut Image, world: &SimWorld, local_team: u8, rig: &CameraRig) {
    let w = 144usize;
    let fog_map = world.fog.map(local_team as usize);
    let mut buf = vec![0u8; w * w * 4];
    for cy in 0..w {
        for cx in 0..w {
            let gx = (cx / 2) as i32;
            let gz = (cy / 2) as i32;
            let f = fog_map[gz as usize * MAP_W + gx as usize];
            let mut rgb = minimap_terrain_rgb(world.grid.get_terrain(gx, gz));
            let m = match f { UNSEEN => 0.16, EXPLORED => 0.45, _ => 1.0 };
            for v in &mut rgb { *v = (*v as f32 * m) as u8; }
            let o = (cy * w + cx) * 4;
            buf[o] = rgb[0]; buf[o + 1] = rgb[1]; buf[o + 2] = rgb[2]; buf[o + 3] = 255;
        }
    }
    let mut dot = |x: i32, z: i32, r: i32, c: [u8; 3]| {
        for dz in -r..=r {
            for dx in -r..=r {
                let px = (x * 2 + dx).clamp(0, w as i32 - 1) as usize;
                let pz = (z * 2 + dz).clamp(0, w as i32 - 1) as usize;
                let o = (pz * w + px) * 4;
                buf[o] = c[0]; buf[o + 1] = c[1]; buf[o + 2] = c[2]; buf[o + 3] = 255;
            }
        }
    };
    for n in &world.nodes {
        dot(n.x, n.z, 1, if n.is_compute { [40, 220, 255] } else { [255, 150, 40] });
    }
    for b in world.buildings.iter().flatten() {
        if b.team == local_team {
            dot(b.x, b.z, 1, [90, 220, 255]);
        } else if world.allied(b.team, local_team) {
            dot(b.x, b.z, 1, [95, 220, 130]);
        } else if fog_map[(b.z.max(0) as usize) * MAP_W + (b.x.max(0) as usize)] != UNSEEN {
            dot(b.x, b.z, 1, [255, 85, 50]);
        }
    }
    for u in world.units.iter().flatten() {
        let gx = cell_from_sub(u.x);
        let gz = cell_from_sub(u.z);
        if u.team == local_team {
            dot(gx, gz, 0, [140, 245, 255]);
        } else if world.allied(u.team, local_team) {
            dot(gx, gz, 0, [95, 220, 130]);
        } else if world.unit_visible_to(u, local_team) {
            dot(gx, gz, 0, [255, 115, 60]);
        }
    }
    // Viewport rectangle outline in bright white
    let vw = (rig.zoom * 1.45) as i32 / 2;
    let vh = (rig.zoom * 1.05) as i32 / 2;
    let cx = rig.target.x as i32;
    let cz = rig.target.z as i32;
    for px in (cx - vw).max(0)..=(cx + vw).min(71) {
        for pz in [cz - vh, cz + vh] {
            if pz >= 0 && pz < 72 {
                let o = ((pz * 2) as usize * w + (px * 2) as usize) * 4;
                if o + 3 < buf.len() { buf[o] = 255; buf[o + 1] = 255; buf[o + 2] = 255; }
            }
        }
    }
    img.data = Some(buf);
}
