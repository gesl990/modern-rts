//! Match session runtime: App phase state, SimWorld fixed-step loop, lockstep LAN
//! driving, local selection/orders/modes (strictly client-local state), and demo presets.

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::Real;

use crate::core::{sub_from_cell, MAP_H, MAP_W, SUB};
use crate::net::LanManager;
use crate::rules::defs::{hq_for_faction, BuildingKind, Faction, UnitKind};
use crate::rules::orders::Cmd;
use crate::settings::GameSettings;
use crate::sim::{player_spawn_cells, MatchConfig, SimEvent, SimWorld};
use crate::sim::seats::LocalOpponent;

pub const TICKS_PER_SEC: f32 = 20.0;
pub const STEP_DT: f32 = 1.0 / TICKS_PER_SEC;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppPhase {
    #[default]
    Menu,
    Match,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MatchMode {
    SinglePlayer,
    Lan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    Normal,
    AttackMove,
    Rally,
}

#[derive(Resource, Clone)]
pub struct PendingMatch {
    pub config: MatchConfig,
    pub extra_opponents: Vec<LocalOpponent>,
    pub teams: Vec<u8>,
    pub local_team: u8,
    pub mode: MatchMode,
    pub demo: Option<String>,
    pub camera_override: Option<(f32, f32, f32)>,
}

impl Default for PendingMatch {
    fn default() -> Self {
        Self {
            config: MatchConfig {
                map_id: 0,
                factions: [Faction::IronPact, Faction::AutoSwarm],
                ai_enabled: [false, true],
                difficulty: 1,
                seed: 20261229,
            },
            extra_opponents: Vec::new(),
            teams: Vec::new(),
            local_team: 0,
            mode: MatchMode::SinglePlayer,
            demo: None,
            camera_override: None,
        }
    }
}

#[derive(Resource)]
pub struct LanSessionResource(pub LanManager);

#[derive(Resource)]
pub struct GameSim {
    pub world: SimWorld,
    pub local_team: u8,
    pub accum: f32,
    pub carry_cmds: Vec<Cmd>,
    pub ai_batches: Vec<(u8, Vec<Cmd>)>,
    pub alpha: f32, // interpolation factor between prev_x and x (0..1)
    pub events: Vec<SimEvent>, // events produced during the latest render frame
    pub mode: MatchMode,
}

/// Client-local match controls. LAN simulation always advances at its fixed rate.
#[derive(Resource, Default)]
pub struct MatchControls {
    pub open: bool,
    pub speed_index: u8,
    pub message: String,
}

impl MatchControls {
    pub fn speed(&self) -> f32 {
        match self.speed_index { 0 => 0.5, 2 => 2.0, _ => 1.0 }
    }
}

fn reset_match_controls(mut controls: ResMut<MatchControls>, settings: Res<crate::settings::GameSettings>) {
    controls.open = false;
    controls.speed_index = settings.game_speed.min(2); // 读取设置里的默认速度（局域网时后续会被覆盖为1）
    controls.message.clear();
}

#[derive(Resource, Default)]
pub struct FrameSimEvents(pub Vec<SimEvent>);

#[derive(Resource, Default)]
pub struct LocalSelection(pub Vec<u32>);

#[derive(Resource, Default)]
pub struct PendingCmds(pub Vec<Cmd>);

#[derive(Resource, Default)]
pub struct ControlGroups {
    pub groups: [Vec<u32>; 9],
}

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub struct BuildPlacement(pub Option<BuildingKind>);

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub struct SupportAim(pub Option<u8>); // Some(0) EMP, Some(1) recon pulse

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub struct OrderMode(pub SelectionMode);

impl Default for SelectionMode {
    fn default() -> Self { Self::Normal }
}

#[derive(Resource, Clone)]
pub struct CameraRig {
    pub target: Vec3, // ground focus point
    pub yaw: f32,     // azimuth around target (0 = south of target looking north)
    pub zoom: f32,    // orthographic viewport height in world units
}

impl Default for CameraRig {
    fn default() -> Self {
        Self { target: Vec3::new(18.0, 0.0, 18.0), yaw: 0.0, zoom: 28.0 }
    }
}

pub fn local_viewer_team() -> u8 {
    VIEWER_TEAM.load(std::sync::atomic::Ordering::Relaxed)
}

static VIEWER_TEAM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_viewer_team(t: u8) {
    VIEWER_TEAM.store(t, std::sync::atomic::Ordering::Relaxed);
}

/// Game-loop runtime plugin.
pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppPhase>()
            .insert_resource(PendingMatch::default())
            .init_resource::<LocalSelection>()
            .init_resource::<PendingCmds>()
            .init_resource::<ControlGroups>()
            .init_resource::<BuildPlacement>()
            .init_resource::<SupportAim>()
            .init_resource::<OrderMode>()
            .init_resource::<CameraRig>()
            .init_resource::<FrameSimEvents>()
            .init_resource::<MatchControls>()
            .add_systems(OnEnter(AppPhase::Match), reset_match_controls)
            .init_resource::<crate::commanders::CloudCommanders>()
            .add_systems(Update, (lan_pump_system, sim_step_system).chain().run_if(in_state(AppPhase::Match)));
    }
}

fn lan_pump_system(mut lan: Option<ResMut<LanSessionResource>>) {
    if let Some(ref mut l) = lan {
        l.0.pump();
    }
}

pub(crate) fn sim_step_system(
    time: Res<Time<Real>>,
    mut sim: ResMut<GameSim>,
    mut pending: ResMut<PendingCmds>,
    mut lan: Option<ResMut<LanSessionResource>>,
    mut frame_events: ResMut<FrameSimEvents>,
    mut commanders: ResMut<crate::commanders::CloudCommanders>,
    controls: Res<MatchControls>,
) {
    frame_events.0.clear();
    sim.events.clear();

    match sim.mode {
        MatchMode::SinglePlayer => {
            if controls.open {
                sim.alpha = 1.0;
                return;
            }
            let batches = commanders.poll(&mut sim.world);
            sim.ai_batches.extend(batches);
            sim.accum = (sim.accum + time.delta().as_secs_f32() * controls.speed()).min(0.25);
            sim.carry_cmds.extend(std::mem::take(&mut pending.0));
            let mut guard = 0;
            while sim.accum >= STEP_DT && guard < 6 {
                guard += 1;
                let mut inputs = vec![Vec::new(); sim.world.players.len()];
                inputs[sim.local_team as usize] = std::mem::take(&mut sim.carry_cmds);
                for (team, cmds) in sim.ai_batches.drain(..) {
                    if let Some(input) = inputs.get_mut(team as usize) { input.extend(cmds); }
                }
                sim.world.step(&inputs);
                let evs = sim.world.drain_events();
                frame_events.0.extend(evs.clone());
                sim.events.extend(evs);
                sim.accum -= STEP_DT;
                sim.alpha = sim.accum / STEP_DT;
                if sim.world.game_over {
                    sim.accum = 0.0;
                    break;
                }
            }
            if sim.world.game_over { sim.carry_cmds.clear(); }
        }
        MatchMode::Lan => {
            let Some(ref mut lan_res) = lan else { return };
            let mgr = &mut lan_res.0;
            sim.accum = (sim.accum + time.delta().as_secs_f32()).min(STEP_DT * 4.0);
            if !mgr.peer_offline() {
                while sim.accum >= STEP_DT {
                    let mut batch = std::mem::take(&mut pending.0);
                    batch.append(&mut sim.carry_cmds);
                    sim.carry_cmds = mgr.submit_local_window(sim.world.tick, batch);
                    if !sim.carry_cmds.is_empty() {
                        break; // wait until carry can be scheduled on next input window
                    }
                    if let Some(arr) = mgr.consume_frame(sim.world.tick) {
                        sim.world.step(&[arr[0].clone(), arr[1].clone()]);
                        let evs = sim.world.drain_events();
                        frame_events.0.extend(evs.clone());
                        sim.events.extend(evs);
                        if sim.world.tick % 40 == 0 {
                            mgr.report_hash(sim.world.tick, sim.world.state_hash());
                        }
                        sim.accum -= STEP_DT;
                        sim.alpha = (sim.accum / STEP_DT).clamp(0.0, 1.0);
                    } else {
                        sim.accum = sim.accum.min(STEP_DT * 2.0);
                        break; // lockstep: never run ahead of missing peer inputs
                    }
                }
            }
        }
    }
}

/// Queue a command to be executed on the local player's behalf.
pub fn push_cmd(pending: &mut PendingCmds, cmd: Cmd) {
    pending.0.push(cmd);
}

pub fn filter_own_living(world: &SimWorld, ids: &[u32], local_team: u8) -> Vec<u32> {
    let mut out: Vec<u32> = ids.iter().copied().filter(|&id| world.entity_team(id) == Some(local_team) && (
        world.unit(id).map_or(false, |u| u.hp > 0) || world.building(id).map_or(false, |b| b.hp > 0)
    )).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Build a move command with formation offsets around target cell.
pub fn formation_move_cmd(unit_ids: &[u32], x: i32, z: i32, attack_move: bool) -> Cmd {
    // Group move: send units with formation offsets encoded into waypoints per small batches
    // via separate commands so each squad lands on its own non-overlapping slot.
    Cmd::Move { units: unit_ids.to_vec(), x, z, attack_move }
}

pub fn issue_group_move(pending: &mut PendingCmds, unit_ids: &[u32], x: i32, z: i32, attack_move: bool) {
    if unit_ids.is_empty() { return; }
    // Emit one batched Cmd::Move: SimWorld::apply_cmd already expands deterministic formation_offsets
    // for every unit ID. Keeping IDs in one command keeps LAN UDP JSON datagrams compact.
    let tx = x.clamp(1, MAP_W as i32 - 2);
    let tz = z.clamp(1, MAP_H as i32 - 2);
    pending.0.push(Cmd::Move { units: unit_ids.to_vec(), x: tx, z: tz, attack_move });
}

/// Setup initial world on entering Match phase, including optional automated demo scenarios.
pub fn create_world_for_match(pm: &PendingMatch, _settings: &GameSettings) -> (SimWorld, CameraRig) {
    let cfg = pm.config;
    let mut world = SimWorld::new_with_opponents(cfg, &pm.extra_opponents);
    if !pm.teams.is_empty() { world.set_teams(&pm.teams); }
    set_viewer_team(pm.local_team);
    let mut rig = CameraRig::default();
    let (sx, sz) = player_spawn_cells(cfg.map_id)[pm.local_team as usize];
    rig.target = Vec3::new(sx as f32, 0.0, sz as f32 + 2.0);
    rig.zoom = 28.0;

    if let Some(demo) = &pm.demo {
        match demo.as_str() {
            "base" => apply_base_demo(&mut world, pm.local_team, &mut rig),
            "combat" => apply_combat_demo(&mut world, pm.local_team, &mut rig),
            "strike" => apply_strike_demo(&mut world, pm.local_team, &mut rig),
            _ => {}
        }
    }
    if let Some((x, z, zoom)) = pm.camera_override {
        rig.target = Vec3::new(x, 0.0, z);
        rig.zoom = zoom;
    }
    (world, rig)
}

fn place_base_cluster(world: &mut SimWorld, team: u8, anchor: (i32, i32), types: &[BuildingKind]) {
    let mut placed = Vec::new();
    for &kind in types {
        let mut found = None;
        'search: for r in 2..18i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r { continue; }
                    let x = anchor.0 + dx - kind.def().w as i32 / 2;
                    let z = anchor.1 + dz - kind.def().h as i32 / 2;
                    // Avoid overlap with already placed demo footprints (strict check incl non-ground-occ).
                    if footprint_free_of_demo(world, x, z, kind, &placed) && world.grid.ground_passable(x, z) {
                        // Verify all footprint cells passable & inside map bounds.
                        let mut ok = true;
                        for zz in z..z + kind.def().h as i32 {
                            for xx in x..x + kind.def().w as i32 {
                                if !world.grid.ground_passable(xx, zz) { ok = false; }
                            }
                        }
                        if ok { found = Some((x, z)); break 'search; }
                    }
                }
            }
        }
        if let Some((x, z)) = found {
            world.spawn_building(kind, team, x, z, true);
            placed.push((x, z, kind.def().w as i32, kind.def().h as i32));
        }
    }
}

fn footprint_free_of_demo(world: &SimWorld, x: i32, z: i32, kind: BuildingKind, placed: &[(i32, i32, i32, i32)]) -> bool {
    let w = kind.def().w as i32;
    let h = kind.def().h as i32;
    for (px, pz, pw, ph) in placed {
        if x < *px + *pw + 1 && x + w + 1 > *px && z < *pz + *ph + 1 && z + h + 1 > *pz { return false; }
    }
    x >= 1 && z >= 1 && x + w < MAP_W as i32 - 1 && z + h < MAP_H as i32 - 1 && world.grid.footprint_free(x, z, kind.def().w, kind.def().h)
}

fn apply_base_demo(world: &mut SimWorld, team: u8, rig: &mut CameraRig) {
    let faction = world.players[team as usize].faction;
    let spawn = player_spawn_cells(world.config.map_id)[team as usize];
    // Player base with full base economy & production.
    let heavy_types: &[BuildingKind] = &[
        BuildingKind::EnergyPlant, BuildingKind::ComputeCenter, BuildingKind::ArmorFactory,
        BuildingKind::EnergyPlant, BuildingKind::RadarStation, BuildingKind::ArtilleryYard,
        BuildingKind::CiwsSite, BuildingKind::LaserSite, BuildingKind::EwStation, BuildingKind::ComputeCenter,
    ];
    let swarm_types: &[BuildingKind] = &[
        BuildingKind::FusionCell, BuildingKind::EdgeCompute, BuildingKind::DroneAssembly,
        BuildingKind::FusionCell, BuildingKind::RelayMast, BuildingKind::AeroHive,
        BuildingKind::MicroCiws, BuildingKind::LaserNest, BuildingKind::JammerNode, BuildingKind::EdgeCompute,
    ];
    let proxy_types: &[BuildingKind] = &[
        BuildingKind::ProxyGenerator, BuildingKind::ProxyCachePit, BuildingKind::ProxyGarage,
        BuildingKind::ProxyGenerator, BuildingKind::ProxyScanner, BuildingKind::ProxyDroneShop,
        BuildingKind::ProxyIedField, BuildingKind::ProxyManpad, BuildingKind::ProxySniperNest, BuildingKind::ProxyCachePit,
    ];
    let faction_types = |f: Faction| match f { Faction::IronPact => heavy_types, Faction::AutoSwarm => swarm_types, Faction::ProxyForce => proxy_types };
    place_base_cluster(world, team, spawn, faction_types(faction));
    let other = 1 - team;
    place_base_cluster(world, other, player_spawn_cells(world.config.map_id)[1], faction_types(world.players[1].faction));

    let blue_pool = [
        UnitKind::BrigadeMbt, UnitKind::BrigadeMbt, UnitKind::BrigadeIfv, UnitKind::BrigadeLaserAd,
        UnitKind::BrigadeCiws, UnitKind::BrigadeHowitzer, UnitKind::BrigadeLmr, UnitKind::BrigadeEw,
        UnitKind::BrigadeMbt, UnitKind::BrigadeIfv, UnitKind::BrigadeRecon, UnitKind::BrigadeRecon,
    ];
    let orange_pool = [
        UnitKind::SwarmUgv, UnitKind::SwarmLmr, UnitKind::SwarmUgv, UnitKind::SwarmCiws,
        UnitKind::SwarmRocket, UnitKind::SwarmHeavy, UnitKind::SwarmFpv, UnitKind::SwarmBomber,
        UnitKind::SwarmLmr, UnitKind::SwarmRecon, UnitKind::SwarmJammer, UnitKind::SwarmHeavy,
    ];
    let proxy_pool = [
        UnitKind::ProxyGunTruck, UnitKind::ProxyRocketTruck, UnitKind::ProxyGunTruck, UnitKind::ProxyManpads,
        UnitKind::ProxySuicideDrone, UnitKind::ProxyRpgSquad, UnitKind::ProxyFpvTeam, UnitKind::ProxyMotorbike,
        UnitKind::ProxyRocketTruck, UnitKind::ProxyMotorbike, UnitKind::ProxySniper, UnitKind::ProxySuicideDrone,
    ];
    let pool: &[UnitKind] = match faction { Faction::IronPact => &blue_pool, Faction::AutoSwarm => &orange_pool, Faction::ProxyForce => &proxy_pool };
    for (i, &uk) in pool.iter().enumerate() {
        let col = i as i32 % 5;
        let row = i as i32 / 5;
        let bx = (spawn.0 - 4 + col * 2 + if team == 0 { 0 } else { 0 }).clamp(2, 66);
        let bz = (spawn.1 + 6 + row * 2).clamp(2, 66);
        world.spawn_unit_near(uk, team, bx, bz);
    }
    world.recompute_power_and_fog();
    rig.target = Vec3::new(spawn.0 as f32 + 2.0, 0.0, spawn.1 as f32 + 5.0);
    rig.zoom = 25.0;
}

fn apply_combat_demo(world: &mut SimWorld, team: u8, rig: &mut CameraRig) {
    apply_base_demo(world, team, rig);
    // Stage forces on both banks around middle bridge row 35..37 and river banks.
    let blue_positions: Vec<(UnitKind, i32, i32)> = vec![
        (UnitKind::BrigadeMbt, 29, 33), (UnitKind::BrigadeMbt, 29, 35), (UnitKind::BrigadeMbt, 28, 37),
        (UnitKind::BrigadeIfv, 27, 34), (UnitKind::BrigadeIfv, 27, 38),
        (UnitKind::BrigadeLaserAd, 25, 33), (UnitKind::BrigadeCiws, 25, 36),
        (UnitKind::BrigadeHowitzer, 23, 32), (UnitKind::BrigadeHowitzer, 23, 35), (UnitKind::BrigadeMlrs, 22, 38),
        (UnitKind::BrigadeLmr, 21, 35), (UnitKind::BrigadeEw, 25, 39), (UnitKind::BrigadeRecon, 36, 33),
    ];
    let swarm_positions: Vec<(UnitKind, i32, i32)> = vec![
        (UnitKind::SwarmHeavy, 44, 34), (UnitKind::SwarmHeavy, 45, 37), (UnitKind::SwarmUgv, 43, 32),
        (UnitKind::SwarmUgv, 43, 39), (UnitKind::SwarmLmr, 47, 35), (UnitKind::SwarmLmr, 48, 33),
        (UnitKind::SwarmRocket, 49, 36), (UnitKind::SwarmCiws, 44, 31), (UnitKind::SwarmCiws, 46, 40),
        (UnitKind::SwarmBomber, 39, 32), (UnitKind::SwarmFpv, 38, 34), (UnitKind::SwarmFpv, 38, 35),
        (UnitKind::SwarmFpv, 37, 36), (UnitKind::SwarmJammer, 40, 37),
    ];
    let other = 1 - team;
    for (k, x, z) in blue_positions {
        world.spawn_unit_near(k, 0, x, z);
    }
    for (k, x, z) in swarm_positions {
        world.spawn_unit_near(k, 1, x, z);
    }
    // Reveal central front to viewer so demo screenshot shows the cross-river battle.
    world.fog.add_temp_reveal(team as usize, 36, 35, 16, world.tick + 8000);
    world.recompute_power_and_fog();
    // Pre-advance ~75 ticks so missiles, artillery shells, loitering munitions and laser beams are mid-exchange.
    for t in 0..75 {
        let mut inputs = [Vec::new(), Vec::new()];
        if t == 10 {
            inputs[0].push(Cmd::AttackGround { units: world.units.iter().flatten().filter(|u| u.team == 0).map(|u| u.id).collect(), x: 44, z: 35 });
            inputs[0].push(Cmd::SupportPower { power: 0, x: 45, z: 36 });
        }
        if t == 25 {
            inputs[1].push(Cmd::AttackGround { units: world.units.iter().flatten().filter(|u| u.team == 1 && u.kind != UnitKind::SwarmFpv).map(|u| u.id).collect(), x: 28, z: 35 });
        }
        world.step(&inputs);
        world.events.clear();
    }
    // Fresh reinforcements & synchronized volley just 12 ticks before frame 1 -> lasers, CIWS tracers & missiles all in flight.
    for i in 0..6 {
        world.spawn_unit_near(UnitKind::BrigadeMbt, 0, 26 + (i % 3) as i32 * 2, 31 + (i / 3) as i32 * 3);
        world.spawn_unit_near(UnitKind::SwarmUgv, 1, 44 + (i % 3) as i32 * 2, 32 + (i / 3) as i32 * 3);
        world.spawn_unit_near(UnitKind::SwarmFpv, 1, 39 + (i % 3) as i32, 30 + (i / 3) as i32 * 4);
    }
    for t in 0..12u32 {
        let mut inputs = [Vec::new(), Vec::new()];
        if t == 0 {
            let b: Vec<u32> = world.units.iter().flatten().filter(|u| u.team == 0).map(|u| u.id).collect();
            let o: Vec<u32> = world.units.iter().flatten().filter(|u| u.team == 1).map(|u| u.id).collect();
            inputs[0].push(Cmd::AttackGround { units: b, x: 42, z: 35 });
            inputs[1].push(Cmd::AttackGround { units: o, x: 30, z: 35 });
        }
        world.step(&inputs);
    }
    world.fog.add_temp_reveal(team as usize, 36, 35, 20, world.tick + 8000);
    world.recompute_power_and_fog();
    rig.target = Vec3::new(48.0, 0.0, 48.0);  // 96格中心
    rig.zoom = 28.0;
}

fn apply_strike_demo(world: &mut SimWorld, team: u8, rig: &mut CameraRig) {
    apply_base_demo(world, team, rig);
    let other = 1 - team;
    let esp = player_spawn_cells(world.config.map_id)[1];
    // Fortified enemy air-defense & power hub around SE base, pushed toward midpoint so both fit one frame.
    let hub_x = esp.0 - 5;
    let hub_z = esp.1 - 4;
    let _ = world.spawn_building(BuildingKind::LaserSite, other, hub_x, hub_z, true);
    let _ = world.spawn_building(BuildingKind::CiwsSite, other, hub_x + 4, hub_z + 1, true);
    let _ = world.spawn_building(BuildingKind::LaserSite, other, hub_x + 1, hub_z + 5, true);
    let _ = world.spawn_building(BuildingKind::CiwsSite, other, hub_x + 5, hub_z + 5, true);
    place_base_cluster(world, other, esp, &[BuildingKind::EnergyPlant, BuildingKind::ComputeCenter, BuildingKind::RadarStation]);

    // Wide, well-spaced MLRS + LMR firing line on west bank (avoids stacking loiter circles).
    let mut artillery = Vec::new();
    let rocket_k = match world.players[team as usize].faction { crate::rules::defs::Faction::IronPact => UnitKind::BrigadeMlrs, _ => UnitKind::SwarmRocket };
    for i in 0..14 {
        let k = if i % 5 == 4 { UnitKind::BrigadeLmr } else { rocket_k };
        let cx = 23 + (i % 5) as i32 * 2;
        let cz = 42 + (i / 5) as i32 * 3;
        artillery.push(world.spawn_unit_near(k, team, cx, cz));
    }
    world.fog.add_temp_reveal(team as usize, 44, 50, 28, world.tick + 8000);
    world.fog.add_temp_reveal(team as usize, hub_x + 2, hub_z + 2, 14, world.tick + 8000);
    world.recompute_power_and_fog();

    // Recon spotter over target for BVR data-link, pre-launch loiter wave for sky density.
    let _spot = world.spawn_unit(UnitKind::BrigadeRecon, team, sub_from_cell(hub_x - 4), sub_from_cell(hub_z + 2));
    for t in 0..40u32 {
        let mut inputs = [Vec::new(), Vec::new()];
        if t == 2 {
            inputs[0].push(Cmd::AttackGround { units: artillery.clone(), x: hub_x + 2, z: hub_z + 2 });
        }
        if t == 6 {
            // EMP support pulse over target + incoming swarm interceptors to trigger laser/CIWS intercept.
            inputs[0].push(Cmd::SupportPower { power: 0, x: hub_x + 2, z: hub_z + 2 });
        }
        world.step(&inputs);
        world.events.clear();
    }
    // Launch a SECOND full salvo right now and step only 9 ticks -> bright missiles just leaving rails + earlier wave overhead.
    for i in 0..6 {
        world.spawn_unit_near(UnitKind::SwarmFpv, other, hub_x - 6 + (i % 3) as i32 * 2, hub_z - 5 + (i / 3) as i32 * 3);
    }
    // Ensure launchers are off cooldown & EMP/jam-free so the full battery salvo leaves at once.
    for u in world.units.iter_mut().flatten() {
        if u.team == team && matches!(u.kind, UnitKind::BrigadeMlrs | UnitKind::BrigadeHowitzer | UnitKind::SwarmRocket | UnitKind::BrigadeLmr) {
            u.reload = 0;
            u.emp_ticks = 0;
            u.jam_ticks = 0;
        }
    }
    for t in 0..7u32 {
        let mut inputs = [Vec::new(), Vec::new()];
        if t == 0 {
            let mlrs: Vec<u32> = world.units.iter().flatten()
                .filter(|u| u.team == team && matches!(u.kind, UnitKind::BrigadeMlrs | UnitKind::BrigadeHowitzer | UnitKind::SwarmRocket))
                .map(|u| u.id).collect();
            inputs[0].push(Cmd::AttackGround { units: mlrs, x: hub_x + 2, z: hub_z + 3 });
        }
        world.step(&inputs);
    }
    world.fog.add_temp_reveal(team as usize, 44, 50, 30, world.tick + 8000);
    world.recompute_power_and_fog();
    rig.target = Vec3::new(42.0, 0.0, 50.0);
    rig.zoom = 40.0;
}

#[cfg(test)]
mod group_move_batch_tests {
    use super::*;

    #[test]
    fn group_move_emits_single_compact_command_for_large_group() {
        let mut pending = PendingCmds::default();
        let ids: Vec<u32> = (1..=60).collect();
        issue_group_move(&mut pending, &ids, 36, 40, true);
        assert_eq!(pending.0.len(), 1, "group move must be batched into one command");
        match &pending.0[0] {
            Cmd::Move { units, x, z, attack_move } => {
                assert_eq!(units.len(), 60);
                assert_eq!((*x, *z, *attack_move), (36, 40, true));
            }
            other => panic!("expected Cmd::Move, got {other:?}"),
        }
    }
}
