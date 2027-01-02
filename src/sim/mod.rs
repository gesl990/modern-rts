//! Deterministic pure-Rust simulation world.
//! Sim/AI/net all call `SimWorld::step(inputs)` — identical code path everywhere.

use serde::{Deserialize, Serialize};

pub mod ai;
pub mod combat;
pub mod seats;

use crate::core::fog::{FogOfWar, UNSEEN};
use crate::core::grid::Grid;
use crate::core::pathfind::{find_path, formation_offsets};
use crate::core::{cell_from_sub, dist_sq, isqrt, range_sq, sub_from_cell, Hasher, Rng, SUB, MAP_H, MAP_W};
use crate::rules::defs::{hq_for_faction, is_mcv, BuildingKind, Faction, UnitKind, WeaponKind};
use crate::rules::orders::{pack_cell, Cmd, Order};

pub const TICKS_PER_SEC: u32 = 20;
pub const BUILD_RADIUS_CELLS: u32 = 24;
pub const MAX_QUEUE: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(Serialize, Deserialize)]
pub struct MatchConfig {
    pub map_id: usize,
    pub factions: [Faction; 2],
    pub ai_enabled: [bool; 2],
    pub difficulty: u8, // 0 easy, 1 normal, 2 hard
    pub seed: u64,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            map_id: 0,
            factions: [Faction::IronPact, Faction::AutoSwarm],
            ai_enabled: [false, true],
            difficulty: 1,
            seed: 20261229,
        }
    }
}

pub fn player_spawn_cells(map_id: usize) -> [(i32, i32); 2] {
    let offset = (map_id % 3) as i32;
    // 72格出生点 (11,11)/(60,60) → 96格 ×4/3 ≈ (15,15)/(80,80)
    [(15 + offset, 15), (80 - offset, 80)]
}

fn local_spawn_positions(grid: &Grid, count: usize) -> Vec<(i32, i32)> {
    let mut starts = player_spawn_cells(grid.map_id).to_vec();
    // 72格额外出生点 (11,60)/(60,11)/(24,11)/(48,60) → 96格 ×4/3
    let candidates = [(15, 80), (80, 15), (32, 15), (64, 80)];
    for (cx, cz) in candidates.into_iter().take(count.saturating_sub(2)) {
        let mut best: Option<(i32, i32, i32)> = None;
        for z in 5..MAP_H as i32 - 5 {
            for x in 5..MAP_W as i32 - 5 {
                if starts.iter().any(|&(sx, sz)| (sx - x).pow(2) + (sz - z).pow(2) < 16 * 16) { continue; }
                if !(-2..=2).all(|dz| (-2..=2).all(|dx| grid.get_terrain(x + dx, z + dz).ground_passable())) { continue; }
                let score = (cx - x).pow(2) + (cz - z).pow(2);
                if best.map_or(true, |(old, _, _)| score < old) { best = Some((score, x, z)); }
            }
        }
        let (_, x, z) = best.unwrap_or((0, cx, cz));
        starts.push((x, z));
    }
    starts
}

#[derive(Clone, Debug)]
#[derive(Serialize, Deserialize)]
pub struct ProdItem {
    pub unit: UnitKind,
    pub remaining: u32,
    pub total: u32,
    pub paid_e: u32,
    pub paid_c: u32,
}

#[derive(Clone, Debug)]
#[derive(Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub kind: UnitKind,
    pub team: u8,
    pub air: bool,
    pub x: i64,
    pub z: i64,
    pub prev_x: i64,
    pub prev_z: i64,
    pub hp: i32,
    pub order: Order,
    pub reload: u32,
    pub jam_ticks: u32,
    pub emp_ticks: u32,
    pub reveal_ticks: u32,
    pub aps: u32,
    pub aps_cd: u32,
    pub stuck_ticks: u32,
    pub aim_x: i64,
    pub aim_z: i64,
    pub path_cache: Vec<u16>,
}

#[derive(Clone, Debug)]
#[derive(Serialize, Deserialize)]
pub struct Building {
    pub id: u32,
    pub kind: BuildingKind,
    pub team: u8,
    pub x: i32,
    pub z: i32,
    pub hp: i32,
    pub progress: u32,
    pub total_build: u32,
    pub queue: Vec<ProdItem>,
    pub reload: u32,
    pub emp_ticks: u32,
    pub rally_x: i32,
    pub rally_z: i32,
    pub repairing: bool,
    pub under_attack_ticks: u32,
}

impl Building {
    pub fn completed(&self) -> bool {
        self.progress >= self.total_build
    }
    pub fn center_sub(&self) -> (i64, i64) {
        let d = self.kind.def();
        (self.x as i64 * SUB + (d.w as i64) * SUB / 2, self.z as i64 * SUB + (d.h as i64) * SUB / 2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(Serialize, Deserialize)]
pub enum LmrStage {
    Approach,
    Loiter,
    Dive,
}

#[derive(Clone, Debug)]
#[derive(Serialize, Deserialize)]
pub struct Lmr {
    pub id: u32,
    pub team: u8,
    pub x: i64,
    pub z: i64,
    pub prev_x: i64,
    pub prev_z: i64,
    pub alt: i32, // visual height in decimeters (100 = 10.0 world meters scaled in view)
    pub dest_x: i64,
    pub dest_z: i64,
    pub stage: LmrStage,
    pub timer: u32,
    pub orbit_step: u8,
    pub dive_target: u32, // unit or building id, 0 = ground dest point
    pub hp: i32,
    pub damage: i32,
    pub splash_tenths: u32,
}

#[derive(Clone, Debug)]
#[derive(Serialize, Deserialize)]
pub struct Projectile {
    pub id: u32,
    pub team: u8,
    pub kind: WeaponKind,
    pub x: i64,
    pub z: i64,
    pub prev_x: i64,
    pub prev_z: i64,
    pub sx: i64,
    pub sz: i64,
    pub dx: i64,
    pub dz: i64,
    pub target_unit: u32,
    pub speed_sub: u32,
    pub damage: i32,
    pub splash_sub: i64,
    pub flight: u32,
    pub total_flight: u32,
    pub interceptable: bool,
    pub hp: i32,
}

#[derive(Clone, Debug)]
#[derive(Serialize, Deserialize)]
pub struct ResourceNode {
    pub id: u32,
    pub is_compute: bool,
    pub x: i32,
    pub z: i32,
    pub owner: i8, // -1 neutral
    pub cap_progress: i32, // 0..100 for capturing_team
    pub cap_team: i8,
}

/// ProxyForce tunnel link between two cells; at most `TUNNEL_MAX_LINKS` per team.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelLink {
    pub from_x: i32,
    pub from_z: i32,
    pub to_x: i32,
    pub to_z: i32,
    pub team: u8,
}

pub const TUNNEL_MAX_LINKS: usize = 3;
pub const TUNNEL_MAX_RANGE: i32 = 20;
pub const TUNNEL_COST_E: i64 = 200;
pub const IED_RADIUS: u32 = 3;
pub const IED_PERIOD: u32 = 40;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct BattleStats {
    pub units_produced: u32,
    pub buildings_completed: u32,
    pub units_lost: u32,
    pub buildings_lost: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayerState {
    pub faction: Faction,
    pub energy: i64,
    pub compute: i64,
    pub income_e_milli: i64,
    pub income_c_milli: i64,
    pub income_e_rem: i64, // milli-unit fractional remainder for exact integer accounting
    pub income_c_rem: i64,
    pub power_gen: i32,
    pub power_load: i32,
    pub brownout: bool,
    pub emp_cd: u32,
    pub recon_cd: u32,
    pub defeated: bool,
    pub stats: BattleStats,
}

#[derive(Clone, Debug)]
pub enum SimEvent {
    Shot { sx: i64, sz: i64, tx: i64, tz: i64, salt: i32, talt: i32, team: u8, kind: WeaponKind },
    Explosion { x: i64, z: i64, big: bool, air: bool },
    DataLink { sx: i64, sz: i64, px: i64, pz: i64, tx: i64, tz: i64, team: u8 },
    EmpPulse { x: i64, z: i64, team: u8 },
    ReconPulse { x: i64, z: i64, team: u8 },
    BuildingPlaced { team: u8 },
    BuildingDone { team: u8 },
    UnitReady { team: u8 },
    UnderAttack { team: u8 },
    GameOver { winner: Option<u8> },
}

#[derive(Serialize, Deserialize)]
pub struct SimWorld {
    pub tick: u32,
    pub rng: Rng,
    pub next_id: u32,
    pub config: MatchConfig,
    pub grid: Grid,
    pub fog: FogOfWar,
    pub players: Vec<PlayerState>,
    /// Seat-indexed local controller settings and map starts.
    pub ai_difficulties: Vec<Option<u8>>,
    /// Alliance ID per seat. Ownership remains seat-specific.
    pub teams: Vec<u8>,
    pub spawn_positions: Vec<(i32, i32)>,
    pub units: Vec<Option<Unit>>,       // indexed directly by object ID
    pub buildings: Vec<Option<Building>>, // shares the same object ID namespace with units
    pub lmrs: Vec<Option<Lmr>>,         // separate array indexed by slot, Lmr.id unique object ID
    pub projectiles: Vec<Projectile>,
    pub nodes: Vec<ResourceNode>,
    #[serde(default)]
    pub tunnel_links: Vec<TunnelLink>,
    #[serde(skip)]
    pub events: Vec<SimEvent>,
    pub winner: Option<u8>,
    pub game_over: bool,
}

/// Distance squared from a point to an axis-aligned footprint rectangle (in sub coords).
pub fn dist_sq_to_rect(px: i64, pz: i64, x0: i64, z0: i64, w: u32, h: u32) -> i64 {
    let x1 = x0 + (w as i64) * SUB;
    let z1 = z0 + (h as i64) * SUB;
    let cx = px.clamp(x0, x1);
    let cz = pz.clamp(z0, z1);
    dist_sq(px, pz, cx, cz)
}

pub fn step_towards(x: i64, z: i64, tx: i64, tz: i64, step: u32) -> (i64, i64) {
    let s = step as i64;
    let dx = tx - x;
    let dz = tz - z;
    let dist = isqrt((dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz))) as u64) as i64;
    if dist == 0 || dist <= s {
        return (tx, tz);
    }
    let mut nx = x + dx * s / dist;
    let mut nz = z + dz * s / dist;
    if nx == x && nz == z {
        if dx.abs() >= dz.abs() { nx += dx.signum(); } else { nz += dz.signum(); }
    }
    (nx, nz)
}

impl SimWorld {
    pub fn new(config: MatchConfig) -> Self {
        Self::new_with_opponents(config, &[])
    }

    /// Local free-for-all matches support up to four additional computer seats.
    /// LAN continues to use the two-seat configuration until its protocol is migrated.
    pub fn new_with_opponents(config: MatchConfig, extra: &[seats::LocalOpponent]) -> Self {
        let extra = &extra[..extra.len().min(seats::MAX_SEATS - 2)];
        let grid = Grid::new(config.map_id);
        let mut factions = config.factions.to_vec();
        factions.extend(extra.iter().map(|o| o.faction));
        let mut ai_difficulties: Vec<Option<u8>> = config.ai_enabled.iter()
            .map(|&enabled| enabled.then_some(config.difficulty.min(2))).collect();
        ai_difficulties.extend(extra.iter().map(|o| Some(o.difficulty.min(2))));
        let spawn_positions = local_spawn_positions(&grid, factions.len());
        let players = factions.iter().map(|&faction| PlayerState {
            faction, energy: 3200, compute: 1600, income_e_milli: 0, income_c_milli: 0,
            income_e_rem: 0, income_c_rem: 0, power_gen: 0, power_load: 0,
            brownout: false, emp_cd: 0, recon_cd: 0, defeated: false, stats: BattleStats::default(),
        }).collect();
        let mut sim = Self {
            tick: 0,
            rng: Rng::new(config.seed),
            next_id: 1,
            config,
            grid,
            fog: FogOfWar::new(),
            players,
            ai_difficulties,
            teams: (0..factions.len() as u8).collect(),
            spawn_positions,
            units: vec![None],
            buildings: vec![None], // ID 0 reserved as "none"
            lmrs: Vec::new(),
            projectiles: Vec::new(),
            nodes: Vec::new(),
            tunnel_links: Vec::new(),
            events: Vec::new(),
            winner: None,
            game_over: false,
        };
        sim.spawn_map_nodes();
        for team in 0..sim.players.len() as u8 {
            let (sx, sz) = sim.spawn_positions[team as usize];
            sim.spawn_building(hq_for_faction(sim.players[team as usize].faction), team, sx - 1, sz - 1, true);
            let off = if sx < MAP_W as i32 / 2 { 4 } else { -4 };
            let faction = sim.players[team as usize].faction;
            let mcv = match faction {
                Faction::IronPact => UnitKind::BrigadeMcv,
                Faction::AutoSwarm => UnitKind::SwarmMcv,
                Faction::ProxyForce => UnitKind::ProxyCommandTruck,
            };
            sim.spawn_unit_near(mcv, team, sx + off, sz + 3);
            // Starting escort/recon units so command & combat work from second 0.
            let u1 = match faction {
                Faction::IronPact => UnitKind::BrigadeIfv,
                Faction::AutoSwarm => UnitKind::SwarmUgv,
                Faction::ProxyForce => UnitKind::ProxyGunTruck,
            };
            let u2 = match faction {
                Faction::IronPact => UnitKind::BrigadeRecon,
                Faction::AutoSwarm => UnitKind::SwarmRecon,
                Faction::ProxyForce => UnitKind::ProxyMotorbike,
            };
            sim.spawn_unit_near(u1, team, sx + off, sz - 2);
            sim.spawn_unit_near(u2, team, sx + off + 1, sz + 1);
        }
        sim.recompute_power_and_fog();
        sim
    }

    pub fn allied(&self, a: u8, b: u8) -> bool {
        self.teams.get(a as usize).zip(self.teams.get(b as usize))
            .is_some_and(|(a, b)| a == b)
    }

    pub fn set_teams(&mut self, teams: &[u8]) -> bool {
        if teams.len() != self.players.len() || teams.iter().any(|&t| t as usize >= seats::MAX_SEATS)
            || !teams.iter().any(|&t| t != teams[0]) { return false; }
        self.teams.clone_from_slice(teams);
        self.recompute_power_and_fog();
        true
    }

    pub fn spawn_map_nodes(&mut self) {
        // Symmetric resource geography: 6 geothermal energy vents + 6 compute data sites.
        let e_pts = [(26, 19), (20, 36), (42, 24)];
        let c_pts = [(14, 27), (30, 8), (31, 28)];
        for (is_comp, pts) in [(false, &e_pts), (true, &c_pts)] {
            for &(bx, by) in pts {
                for (nx, ny) in [(bx, by), (MAP_W as i32 - 1 - bx, MAP_H as i32 - 1 - by)] {
                    let (cx, cz) = self.grid.nearest_ground_cell(nx, ny, 5).unwrap_or((nx.clamp(1, MAP_W as i32 - 2), ny.clamp(1, MAP_H as i32 - 2)));
                    self.nodes.push(ResourceNode {
                        id: self.nodes.len() as u32 + 1,
                        is_compute: is_comp,
                        x: cx,
                        z: cz,
                        owner: -1,
                        cap_progress: 0,
                        cap_team: -1,
                    });
                }
            }
        }
    }

    pub fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let need = (id + 1) as usize;
        if self.units.len() < need { self.units.resize_with(need, || None); }
        if self.buildings.len() < need { self.buildings.resize_with(need, || None); }
        id
    }

    pub fn unit(&self, id: u32) -> Option<&Unit> {
        self.units.get(id as usize).and_then(|u| u.as_ref())
    }
    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.get(id as usize).and_then(|b| b.as_ref())
    }
    pub fn entity_team(&self, id: u32) -> Option<u8> {
        if let Some(u) = self.unit(id) { return Some(u.team); }
        if let Some(b) = self.building(id) { return Some(b.team); }
        None
    }
    pub fn entity_center(&self, id: u32) -> Option<(i64, i64)> {
        if let Some(u) = self.unit(id) { return Some((u.x, u.z)); }
        if let Some(b) = self.building(id) { return Some(b.center_sub()); }
        None
    }

    pub fn spawn_unit(&mut self, kind: UnitKind, team: u8, x_sub: i64, z_sub: i64) -> u32 {
        let id = self.alloc_id();
        let d = kind.def();
        let mut x = x_sub.clamp(SUB, (MAP_W as i64 - 1) * SUB);
        let mut z = z_sub.clamp(SUB, (MAP_H as i64 - 1) * SUB);
        if !d.air {
            let (cx, cz) = self.grid.nearest_ground_cell(cell_from_sub(x), cell_from_sub(z), 10).unwrap_or((1, 1));
            x = sub_from_cell(cx);
            z = sub_from_cell(cz);
        }
        let u = Unit {
            id, kind, team, air: d.air, x, z, prev_x: x, prev_z: z, hp: d.max_hp,
            order: Order::Idle, reload: 0, jam_ticks: 0, emp_ticks: 0, reveal_ticks: 0,
            aps: if matches!(kind, UnitKind::BrigadeMbt) { 3 } else { 0 },
            aps_cd: 0, stuck_ticks: 0, aim_x: x, aim_z: z, path_cache: Vec::new(),
        };
        if !d.air {
            let i = self.grid.idx(cell_from_sub(x), cell_from_sub(z));
            if self.grid.ground_occ[i] == 0 { self.grid.ground_occ[i] = id; }
        }
        self.units[id as usize] = Some(u);
        id
    }

    pub fn spawn_unit_near(&mut self, kind: UnitKind, team: u8, cx: i32, cz: i32) -> u32 {
        let (tx, tz) = self.grid.nearest_ground_cell(cx, cz, 12).unwrap_or((cx.clamp(1, MAP_W as i32 - 2), cz.clamp(1, MAP_H as i32 - 2)));
        if kind.def().air {
            self.spawn_unit(kind, team, sub_from_cell(tx), sub_from_cell(tz))
        } else {
            self.spawn_unit(kind, team, sub_from_cell(tx), sub_from_cell(tz))
        }
    }

    pub fn spawn_building(&mut self, kind: BuildingKind, team: u8, x: i32, z: i32, instant: bool) -> Option<u32> {
        let d = kind.def();
        if !self.grid.in_bounds(x, z) || !self.grid.in_bounds(x + d.w as i32 - 1, z + d.h as i32 - 1) {
            return None;
        }
        let id = self.alloc_id();
        for dz in 0..d.h as i32 {
            for dx in 0..d.w as i32 {
                let i = self.grid.idx(x + dx, z + dz);
                self.grid.building_at[i] = id;
                if self.grid.ground_occ[i] != 0 { self.grid.ground_occ[i] = 0; }
            }
        }
        let b = Building {
            id, kind, team, x, z,
            hp: if instant { d.max_hp } else { (d.max_hp / 6).max(50) },
            progress: if instant { d.build_ticks } else { 0 },
            total_build: d.build_ticks,
            queue: Vec::new(),
            reload: 0,
            emp_ticks: 0,
            rally_x: x + (d.w as i32) / 2,
            rally_z: z + d.h as i32 + 2,
            repairing: false,
            under_attack_ticks: 0,
        };
        self.buildings[id as usize] = Some(b);
        Some(id)
    }

    pub fn find_nearby_spawn_cell(&self, bx: i32, bz: i32, bw: u32, bh: u32, air: bool) -> (i32, i32) {
        if air {
            return (bx + bw as i32 / 2, bz + bh as i32 + 1);
        }
        let cx = bx + bw as i32 / 2;
        let cz = bz + bh as i32 / 2;
        for r in (bh as i32 / 2 + 1)..18 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r { continue; }
                    let nx = cx + dx;
                    let nz = cz + dz;
                    if self.grid.ground_passable(nx, nz) && self.grid.ground_occ[self.grid.idx(nx, nz)] == 0 {
                        return (nx, nz);
                    }
                }
            }
        }
        (cx.clamp(1, MAP_W as i32 - 2), (bz + bh as i32 + 1).clamp(1, MAP_H as i32 - 2))
    }

    pub fn placement_valid_for(&self, team: u8, kind: BuildingKind, x: i32, z: i32, check_radius: bool) -> bool {
        let d = kind.def();
        if !kind.shared() && d.faction != self.players[team as usize].faction { return false; }
        if !self.grid.footprint_free(x, z, d.w, d.h) { return false; }
        if let Some(req) = d.requires {
            if !self.has_completed_building(team, req) { return false; }
        }
        if check_radius {
            let cx = (x as i64) * SUB + (d.w as i64) * SUB / 2;
            let cz = (z as i64) * SUB + (d.h as i64) * SUB / 2;
            let mut in_range = false;
            for b in self.buildings.iter().flatten() {
                if b.team == team && b.completed() {
                    let (bx, bz) = b.center_sub();
                    if dist_sq(cx, cz, bx, bz) <= range_sq(BUILD_RADIUS_CELLS) { in_range = true; break; }
                }
            }
            if !in_range { return false; }
        }
        true
    }

    pub fn has_completed_building(&self, team: u8, kind: BuildingKind) -> bool {
        self.buildings.iter().flatten().any(|b| b.team == team && b.kind == kind && b.completed())
    }

    pub fn count_buildings(&self, team: u8, kind: BuildingKind, include_constructing: bool) -> usize {
        self.buildings.iter().flatten().filter(|b| b.team == team && b.kind == kind && (include_constructing || b.completed())).count()
    }

    pub fn count_units(&self, team: u8, kind: UnitKind) -> usize {
        self.units.iter().flatten().filter(|u| u.team == team && u.kind == kind).count()
    }

    pub fn entity_pos_for_targeting(&self, id: u32) -> Option<(i64, i64)> {
        if let Some(u) = self.unit(id) { Some((u.x, u.z)) } else { self.building(id).map(|b| b.center_sub()) }
    }

    pub fn building_damageable_at(&self, b: &Building, px: i64, pz: i64) -> bool {
        let d = b.kind.def();
        dist_sq_to_rect(px, pz, b.x as i64 * SUB, b.z as i64 * SUB, d.w, d.h) <= (SUB * 2) * (SUB * 2)
    }

    // ---------------- main tick ----------------

    pub fn step(&mut self, inputs: &[Vec<Cmd>]) {
        if self.game_over {
            self.tick += 1;
            self.events.clear();
            return;
        }
        self.events.clear();
        for (team, cmds) in inputs.iter().take(self.players.len()).enumerate() {
            for cmd in cmds {
                self.apply_cmd(team as u8, cmd);
            }
        }
        // 1. Economy & power grid.
        self.update_economy_and_power();
        // 2. AI commanders issue normal `Cmd`s through exact same entry point.
        for team in 0..self.players.len() {
            if self.ai_difficulties[team].is_some() && !self.players[team].defeated {
                self.run_ai_commander(team);
            }
        }
        // 3. Building construction & production queues.
        self.update_buildings_production();
        // 4. EW jamming fields & timer decay.
        self.update_jamming_and_timers();
        // 5. Unit orders, movement & firing.
        self.update_units();
        // 5b. ProxyForce roadside IED field passive damage.
        self.update_ied_fields();
        // 6. Loitering munitions FSM.
        self.update_lmrs();
        // 7. Projectiles, air-defense interception & tank APS.
        self.update_projectiles_and_air_defense();
        // 8. Resource node capture & control income.
        self.update_nodes();
        // 9. Remove destroyed entities, release grid cells.
        self.cleanup_dead();
        // 10. Fog & victory check.
        self.recompute_power_and_fog();
        self.check_victory();
        self.tick += 1;
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    fn apply_cmd(&mut self, team: u8, cmd: &Cmd) {
        let teams = &self.teams;
        match cmd {
            Cmd::Move { units, x, z, attack_move } => {
                let mut ids: Vec<u32> = units.iter().copied().filter(|&id| self.unit(id).map_or(false, |u| u.team == team)).collect();
                ids.sort_unstable();
                ids.dedup();
                let offsets = formation_offsets(ids.len());
                for (k, id) in ids.into_iter().enumerate() {
                    let is_air = self.unit(id).map_or(false, |u| u.air);
                    let raw = (x + offsets[k].0, z + offsets[k].1);
                    let dest = if is_air {
                        (raw.0.clamp(1, MAP_W as i32 - 2), raw.1.clamp(1, MAP_H as i32 - 2))
                    } else {
                        self.grid.nearest_ground_cell(raw.0, raw.1, 12).unwrap_or(((*x).clamp(1, MAP_W as i32 - 2), (*z).clamp(1, MAP_H as i32 - 2)))
                    };
                    if let Some(mut u) = self.units[id as usize].take() {
                        let cur = (cell_from_sub(u.x), cell_from_sub(u.z));
                        let wps = if is_air {
                            vec![pack_cell(dest.0, dest.1)]
                        } else {
                            find_path(&self.grid, cur, dest, false, 1800).into_iter().map(|(px, pz)| pack_cell(px, pz)).collect()
                        };
                        u.order = Order::Move { waypoints: wps, goal_x: dest.0, goal_z: dest.1, attack_move: *attack_move };
                        u.stuck_ticks = 0;
                        self.units[id as usize] = Some(u);
                    }
                }
            }
            Cmd::Attack { units, target } => {
                let eteam = self.entity_team(*target);
                if eteam.is_none_or(|other| self.allied(team, other)) { return; }
                let (tx, tz) = self.entity_center(*target).unwrap_or((sub_from_cell(10), sub_from_cell(10)));
                for &id in units {
                    if let Some(mut u) = self.units[id as usize].take() {
                        if u.team != team { self.units[id as usize] = Some(u); continue; }
                        let w = u.kind.def().weapon;
                        if w.kind == WeaponKind::None {
                            let cur = (cell_from_sub(u.x), cell_from_sub(u.z));
                            let dest = self.grid.nearest_ground_cell(cell_from_sub(tx), cell_from_sub(tz), 8).unwrap_or((cell_from_sub(tx), cell_from_sub(tz)));
                            let wps: Vec<u16> = if u.air { vec![pack_cell(dest.0, dest.1)] } else { find_path(&self.grid, cur, dest, false, 1500).into_iter().map(|(a, b)| pack_cell(a, b)).collect() };
                            u.order = Order::Move { waypoints: wps, goal_x: dest.0, goal_z: dest.1, attack_move: true };
                        } else {
                            u.order = Order::Attack { target: *target, pursue: true };
                        }
                        self.units[id as usize] = Some(u);
                    }
                }
            }
            Cmd::AttackGround { units, x, z } => {
                for &id in units {
                    if let Some(mut u) = self.units[id as usize].take() {
                        if u.team == team {
                            let w = u.kind.def().weapon;
                            if w.suicide {
                                // FPV suicide strike to ground coordinate.
                                u.order = Order::Move { waypoints: vec![pack_cell(*x, *z)], goal_x: *x, goal_z: *z, attack_move: true };
                            } else if w.vs_ground && w.kind != WeaponKind::None {
                                u.order = Order::AttackGround { x: sub_from_cell(*x), z: sub_from_cell(*z) };
                            }
                        }
                        self.units[id as usize] = Some(u);
                    }
                }
            }
            Cmd::Stop { units } => {
                for &id in units {
                    if let Some(u) = self.unit_mut_checked(id, team) {
                        u.order = Order::Idle;
                    }
                }
            }
            Cmd::Hold { units } => {
                for &id in units {
                    if let Some(u) = self.unit_mut_checked(id, team) {
                        u.order = Order::Hold;
                    }
                }
            }
            Cmd::DeployMcv { units } => {
                for &id in units {
                    let Some(u) = self.unit(id) else { continue };
                    if u.team != team || !is_mcv(u.kind) { continue; }
                    let (ucx, ucz) = (cell_from_sub(u.x), cell_from_sub(u.z));
                    let hq = hq_for_faction(self.players[team as usize].faction);
                    let d = hq.def();
                    let mut spot = None;
                    for r in 0..10i32 {
                        for dz in -r..=r {
                            for dx in -r..=r {
                                if spot.is_some() { break; }
                                let fx = ucx - (d.w as i32 / 2) + dx;
                                let fz = ucz - (d.h as i32 / 2) + dz;
                                if self.deploy_terrain_free(fx, fz, d.w, d.h) { spot = Some((fx, fz)); }
                            }
                        }
                        if spot.is_some() { break; }
                    }
                    if let Some((fx, fz)) = spot {
                        self.units[id as usize] = None;
                        self.clear_unit_occ(id);
                        self.spawn_building(hq, team, fx, fz, true);
                        self.push_overlap_units(fx, fz, d.w, d.h);
                    }
                }
            }
            Cmd::PlaceBuilding { kind, x, z } => {
                let d = kind.def();
                if self.placement_valid_for(team, *kind, *x, *z, true)
                    && self.players[team as usize].energy >= d.cost_e as i64
                    && self.players[team as usize].compute >= d.cost_c as i64
                {
                    self.players[team as usize].energy -= d.cost_e as i64;
                    self.players[team as usize].compute -= d.cost_c as i64;
                    self.spawn_building(*kind, team, *x, *z, false);
                    self.events.push(SimEvent::BuildingPlaced { team });
                }
            }
            Cmd::QueueUnit { unit } => {
                let d = unit.def();
                if d.faction != self.players[team as usize].faction { return; }
                if self.players[team as usize].energy < d.cost_e as i64 || self.players[team as usize].compute < d.cost_c as i64 { return; }
                // Choose completed producer with shortest queue.
                let mut best: Option<(usize, usize)> = None;
                for b in self.buildings.iter().flatten() {
                    if b.team == team && b.completed() && b.emp_ticks == 0 && d.producers.contains(&b.kind) && b.queue.len() < MAX_QUEUE {
                        let qlen = b.queue.len();
                        if best.map_or(true, |(_, cur_len)| qlen < cur_len) { best = Some((b.id as usize, qlen)); }
                    }
                }
                if let Some((bidx, _)) = best {
                    self.players[team as usize].energy -= d.cost_e as i64;
                    self.players[team as usize].compute -= d.cost_c as i64;
                    if let Some(b) = self.buildings[bidx].as_mut() {
                        b.queue.push(ProdItem { unit: *unit, remaining: d.build_ticks, total: d.build_ticks, paid_e: d.cost_e, paid_c: d.cost_c });
                    }
                }
            }
            Cmd::CancelQueue { building_id, slot } => {
                if let Some(b) = self.buildings.get_mut(*building_id as usize).and_then(|b| b.as_mut()) {
                    if b.team == team && (*slot as usize) < b.queue.len() {
                        let item = b.queue.remove(*slot as usize);
                        let num = item.remaining as i64;
                        let den = item.total.max(1) as i64;
                        self.players[team as usize].energy += item.paid_e as i64 * num / den;
                        self.players[team as usize].compute += item.paid_c as i64 * num / den;
                    }
                }
            }
            Cmd::SetRally { building_id, x, z } => {
                if *x < 1 || *z < 1 || *x >= MAP_W as i32 - 1 || *z >= MAP_H as i32 - 1 { return; }
                let faction = self.players[team as usize].faction;
                let producer = self.building(*building_id).is_some_and(|b| b.team == team && b.completed()
                    && UnitKind::for_faction(faction).iter().any(|k| k.def().producers.contains(&b.kind)));
                if !producer { return; }
                if let Some(b) = self.buildings.get_mut(*building_id as usize).and_then(|b| b.as_mut()) {
                    if b.team == team {
                        b.rally_x = *x; b.rally_z = *z;
                    }
                }
            }
            Cmd::SellBuilding { building_id } => {
                let sell_info = self.building(*building_id).map(|b| (b.team, b.kind.def().cost_e, b.kind.def().cost_c, b.center_sub(), !matches!(b.kind, BuildingKind::BrigadeHq | BuildingKind::SwarmHive)));
                if let Some((bteam, cost_e, cost_c, (bx, bz), can_sell)) = sell_info {
                    if bteam == team && can_sell {
                        self.players[team as usize].energy += (cost_e / 2) as i64;
                        self.players[team as usize].compute += (cost_c / 2) as i64;
                        self.events.push(SimEvent::Explosion { x: bx, z: bz, big: false, air: false });
                        self.remove_building(*building_id);
                    }
                }
            }
            Cmd::RepairBuilding { building_id } => {
                if let Some(b) = self.buildings.get_mut(*building_id as usize).and_then(|b| b.as_mut()) {
                    if b.team == team { b.repairing = !b.repairing; }
                }
            }
            Cmd::SupportPower { power, x, z } => {
                let sx = sub_from_cell(*x);
                let sz = sub_from_cell(*z);
                if *power == 0 {
                    let cost_e = 300; let cost_c = 400;
                    if self.players[team as usize].emp_cd == 0 && self.players[team as usize].energy >= cost_e && self.players[team as usize].compute >= cost_c {
                        self.players[team as usize].energy -= cost_e;
                        self.players[team as usize].compute -= cost_c;
                        self.players[team as usize].emp_cd = 900; // 45s
                        let r2 = range_sq(7);
                        for u in self.units.iter_mut().flatten() {
                            if teams[u.team as usize] != teams[team as usize] && dist_sq(u.x, u.z, sx, sz) <= r2 {
                                u.jam_ticks = u.jam_ticks.max(260);
                                u.emp_ticks = u.emp_ticks.max(200);
                            }
                        }
                        for b in self.buildings.iter_mut().flatten() {
                            let (bx, bz) = b.center_sub();
                            if teams[b.team as usize] != teams[team as usize] && dist_sq(bx, bz, sx, sz) <= r2 {
                                b.emp_ticks = b.emp_ticks.max(200);
                            }
                        }
                        for l in self.lmrs.iter_mut().flatten() {
                            if teams[l.team as usize] != teams[team as usize] && dist_sq(l.x, l.z, sx, sz) <= r2 { l.hp = 0; }
                        }
                        self.events.push(SimEvent::EmpPulse { x: sx, z: sz, team });
                    }
                } else {
                    let cost_e = 150; let cost_c = 200;
                    if self.players[team as usize].recon_cd == 0 && self.players[team as usize].energy >= cost_e && self.players[team as usize].compute >= cost_c {
                        self.players[team as usize].energy -= cost_e;
                        self.players[team as usize].compute -= cost_c;
                        self.players[team as usize].recon_cd = 600; // 30s
                        self.fog.add_temp_reveal(team as usize, *x, *z, 10, self.tick + 200);
                        self.events.push(SimEvent::ReconPulse { x: sx, z: sz, team });
                    }
                }
            }
            Cmd::BuildTunnel { from_x, from_z, to_x, to_z } => {
                let in_bounds = |x: i32, z: i32| x >= 1 && z >= 1 && x < MAP_W as i32 - 1 && z < MAP_H as i32 - 1;
                if !in_bounds(*from_x, *from_z) || !in_bounds(*to_x, *to_z) { return; }
                if !self.grid.ground_passable(*from_x, *from_z) || !self.grid.ground_passable(*to_x, *to_z) { return; }
                let dx = (*to_x - *from_x) as i64;
                let dz = (*to_z - *from_z) as i64;
                if dx * dx + dz * dz > (TUNNEL_MAX_RANGE as i64) * (TUNNEL_MAX_RANGE as i64) { return; }
                let owned = self.tunnel_links.iter().filter(|l| l.team == team).count();
                if owned >= TUNNEL_MAX_LINKS { return; }
                if self.players[team as usize].energy < TUNNEL_COST_E { return; }
                self.players[team as usize].energy -= TUNNEL_COST_E;
                self.tunnel_links.push(TunnelLink { from_x: *from_x, from_z: *from_z, to_x: *to_x, to_z: *to_z, team });
            }
        }
    }

    fn unit_mut_checked(&mut self, id: u32, team: u8) -> Option<&mut Unit> {
        self.units.get_mut(id as usize).and_then(|u| u.as_mut()).filter(|u| u.team == team)
    }

    fn deploy_terrain_free(&self, fx: i32, fz: i32, w: u32, h: u32) -> bool {
        for dz in 0..h as i32 {
            for dx in 0..w as i32 {
                let x = fx + dx; let z = fz + dz;
                if !self.grid.in_bounds(x, z) { return false; }
                let i = self.grid.idx(x, z);
                if !self.grid.get_terrain(x, z).ground_passable() || self.grid.building_at[i] != 0 { return false; }
            }
        }
        true
    }

    fn push_overlap_units(&mut self, fx: i32, fz: i32, w: u32, h: u32) {
        let mut to_move = Vec::new();
        for dz in 0..h as i32 {
            for dx in 0..w as i32 {
                let i = self.grid.idx(fx + dx, fz + dz);
                let uid = self.grid.ground_occ[i];
                if uid != 0 { to_move.push((i, uid)); }
            }
        }
        for (old_i, uid) in to_move {
            self.grid.ground_occ[old_i] = 0;
            let (nx, nz) = self.find_nearby_spawn_cell(fx, fz, w, h, false);
            let new_i = self.grid.idx(nx, nz);
            if let Some(u) = self.units.get_mut(uid as usize).and_then(|u| u.as_mut()) {
                u.x = sub_from_cell(nx); u.z = sub_from_cell(nz); u.prev_x = u.x; u.prev_z = u.z;
                self.grid.ground_occ[new_i] = uid;
            }
        }
    }

    pub fn remove_building(&mut self, id: u32) {
        if let Some(b) = self.buildings.get_mut(id as usize).and_then(|slot| slot.take()) {
            let d = b.kind.def();
            for dz in 0..d.h as i32 {
                for dx in 0..d.w as i32 {
                    if self.grid.in_bounds(b.x + dx, b.z + dz) {
                        let i = self.grid.idx(b.x + dx, b.z + dz);
                        if self.grid.building_at[i] == id { self.grid.building_at[i] = 0; }
                    }
                }
            }
        }
    }

    fn clear_unit_occ(&mut self, id: u32) {
        for i in 0..self.grid.ground_occ.len() {
            if self.grid.ground_occ[i] == id { self.grid.ground_occ[i] = 0; }
        }
    }

    fn update_economy_and_power(&mut self) {
        let tps = TICKS_PER_SEC as i64;
        for team in 0..self.players.len() {
            let mut gen_sum: i32 = 0;
            let mut load = 0;
            let mut e_rate = 4; // base command post trickle
            let mut c_rate = 2;
            for b in self.buildings.iter().flatten() {
                if b.team as usize != team || !b.completed() || b.emp_ticks > 0 { continue; }
                let d = b.kind.def();
                gen_sum += d.power_gen;
                load += d.power_load;
                e_rate += d.energy_per_sec;
                c_rate += d.compute_per_sec;
            }
            for n in &self.nodes {
                if n.owner == team as i8 {
                    if n.is_compute { c_rate += 8; } else { e_rate += 10; }
                }
            }
            let p = &mut self.players[team];
            p.power_gen = gen_sum;
            p.power_load = load;
            p.brownout = load > gen_sum;
            p.income_e_milli = (e_rate as i64) * 1000;
            p.income_c_milli = (c_rate as i64) * 1000;
            // Exact integer fractional carry: add per-second rate each tick, distribute /tps.
            p.income_e_rem += e_rate as i64;
            p.energy += p.income_e_rem / tps;
            p.income_e_rem %= tps;
            p.income_c_rem += c_rate as i64;
            p.compute += p.income_c_rem / tps;
            p.income_c_rem %= tps;
            if p.emp_cd > 0 { p.emp_cd -= 1; }
            if p.recon_cd > 0 { p.recon_cd -= 1; }
        }
    }


    fn update_buildings_production(&mut self) {
        for i in 0..self.buildings.len() {
            if self.buildings[i].is_none() { continue; }
            let b = self.buildings[i].as_ref().unwrap();
            if b.hp <= 0 { continue; }
            let (id, team, kind, completed, emp) = (b.id, b.team, b.kind, b.completed(), b.emp_ticks > 0);
            let mut finished_spawn: Option<(UnitKind, i32, i32, u32, u32)> = None;
            let brownout = self.players[team as usize].brownout;
            if let Some(b) = self.buildings[i].as_mut() {
                if !completed {
                    // Construction speed halves in brownout.
                    if !brownout || self.tick % 2 == 0 {
                        b.progress = (b.progress + 1).min(b.total_build);
                    }
                    let d = b.kind.def();
                    b.hp = ((d.max_hp / 6) as u32 + (d.max_hp * 5 / 6) as u32 * b.progress / b.total_build.max(1)) as i32;
                    if b.progress >= b.total_build {
                        self.players[team as usize].stats.buildings_completed += 1;
                        self.events.push(SimEvent::BuildingDone { team });
                    }
                } else {
                    if b.repairing && b.hp < b.kind.def().max_hp && self.players[team as usize].energy >= 2 {
                        self.players[team as usize].energy -= 2;
                        b.hp = (b.hp + (b.kind.def().max_hp / 80).max(8)).min(b.kind.def().max_hp);
                        if b.hp >= b.kind.def().max_hp { b.repairing = false; }
                    }
                    if emp {
                        continue;
                    }
                    if !b.queue.is_empty() && (b.queue[0].remaining == 0 || !brownout || self.tick % 2 == 0) {
                        if b.queue[0].remaining > 0 { b.queue[0].remaining -= 1; }
                        if b.queue[0].remaining == 0 {
                            let item = b.queue.remove(0);
                            let (sx, sz) = (b.x, b.z);
                            let d = b.kind.def();
                            finished_spawn = Some((item.unit, sx, sz, d.w, d.h));
                            self.players[team as usize].stats.units_produced += 1;
                            self.events.push(SimEvent::UnitReady { team });
                        }
                    }
                }
            }
            if let Some((ukind, bx, bz, bw, bh)) = finished_spawn {
                let air = ukind.def().air;
                let (scx, scz) = self.find_nearby_spawn_cell(bx, bz, bw, bh, air);
                let nid = self.spawn_unit(ukind, team, sub_from_cell(scx), sub_from_cell(scz));
                // Rally point move order if rally differs from spawn exit.
                let rally = self.building(id).map(|b| (b.rally_x, b.rally_z)).unwrap_or((scx, scz));
                if rally != (scx, scz) {
                    if let Some(mut u) = self.units[nid as usize].take() {
                        let dest = if air { (rally.0.clamp(1, MAP_W as i32 - 2), rally.1.clamp(1, MAP_H as i32 - 2)) } else { self.grid.nearest_ground_cell(rally.0, rally.1, 8).unwrap_or((scx, scz)) };
                        let cur = (cell_from_sub(u.x), cell_from_sub(u.z));
                        let wps: Vec<u16> = if air { vec![pack_cell(dest.0, dest.1)] } else { find_path(&self.grid, cur, dest, false, 1200).into_iter().map(|(x, z)| pack_cell(x, z)).collect() };
                        u.order = Order::Move { waypoints: wps, goal_x: dest.0, goal_z: dest.1, attack_move: false };
                        self.units[nid as usize] = Some(u);
                    }
                }
            }
            let _ = kind;
        }
    }

    fn update_jamming_and_timers(&mut self) {
        for u in self.units.iter_mut().flatten() {
            if u.jam_ticks > 0 { u.jam_ticks -= 1; }
            if u.emp_ticks > 0 { u.emp_ticks -= 1; }
            if u.reveal_ticks > 0 { u.reveal_ticks -= 1; }
            if u.reload > 0 { u.reload -= 1; }
            u.prev_x = u.x; u.prev_z = u.z;
            if u.aps < 3 {
                u.aps_cd += 1;
                if u.aps_cd >= 100 { u.aps_cd = 0; u.aps += 1; }
            }
        }
        for b in self.buildings.iter_mut().flatten() {
            if b.emp_ticks > 0 { b.emp_ticks -= 1; }
            if b.reload > 0 { b.reload -= 1; }
            if b.under_attack_ticks > 0 { b.under_attack_ticks -= 1; }
        }
        for l in self.lmrs.iter_mut().flatten() {
            l.prev_x = l.x; l.prev_z = l.z;
        }
        for p in self.projectiles.iter_mut() {
            p.prev_x = p.x; p.prev_z = p.z;
        }
        // Collect active jammer sources: (team, x, z, radius_sq).
        let mut jammers: Vec<(u8, i64, i64, i64)> = Vec::new();
        for u in self.units.iter().flatten() {
            let r = u.kind.def().jammer_radius;
            if r > 0 && u.emp_ticks == 0 {
                jammers.push((u.team, u.x, u.z, range_sq(r)));
            }
        }
        for b in self.buildings.iter().flatten() {
            let d = b.kind.def();
            if d.jammer_radius > 0 && b.completed() && b.emp_ticks == 0 && !self.players[b.team as usize].brownout {
                let (bx, bz) = b.center_sub();
                jammers.push((b.team, bx, bz, range_sq(d.jammer_radius)));
            }
        }
        for (jteam, jx, jz, jr2) in jammers {
            for u in self.units.iter_mut().flatten() {
                if u.team != jteam && dist_sq(u.x, u.z, jx, jz) <= jr2 {
                    u.jam_ticks = u.jam_ticks.max(8);
                }
            }
        }
        for l in self.lmrs.iter_mut().flatten() {
            // LMRs inside heavy jamming lose link briefly (handled as speed reduction in lmr step via jam lookup)
            let _ = l;
        }
    }

    fn update_nodes(&mut self) {
        for n in &mut self.nodes {
            let nx = sub_from_cell(n.x);
            let nz = sub_from_cell(n.z);
            let r2 = range_sq(3);
            let mut counts = vec![0u32; self.players.len()];
            for u in self.units.iter().flatten() {
                if !u.air && dist_sq(u.x, u.z, nx, nz) <= r2 { counts[u.team as usize] += 1; }
            }
            for b in self.buildings.iter().flatten() {
                if b.completed() {
                    let d = b.kind.def();
                    if dist_sq_to_rect(nx, nz, b.x as i64 * SUB, b.z as i64 * SUB, d.w, d.h) <= range_sq(3) {
                        counts[b.team as usize] += 1;
                    }
                }
            }
            let mut present = counts.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, _)| i as i8);
            if let Some(team) = present.next() {
                if present.next().is_none() {
                    if n.owner == team { n.cap_progress = 100; n.cap_team = team; }
                    else {
                        if n.cap_team != team { n.cap_progress = 0; n.cap_team = team; }
                        n.cap_progress = (n.cap_progress + 5).min(100);
                        if n.cap_progress >= 100 { n.owner = team; }
                    }
                }
            }
        }
    }

    fn cleanup_dead(&mut self) {
        for i in 0..self.units.len() {
            let dead = self.units[i].as_ref().map_or(false, |u| u.hp <= 0);
            if dead {
                if let Some(u) = self.units[i].take() {
                    self.players[u.team as usize].stats.units_lost += 1;
                    self.events.push(SimEvent::Explosion { x: u.x, z: u.z, big: u.kind.def().max_hp > 1500, air: u.air });
                }
            }
        }
        // Rebuild ground occupancy cleanly from surviving units (fast and guarantees zero stale cells).
        for v in self.grid.ground_occ.iter_mut() { *v = 0; }
        for u in self.units.iter().flatten() {
            if !u.air && u.hp > 0 {
                let i = self.grid.idx(cell_from_sub(u.x), cell_from_sub(u.z));
                if self.grid.ground_occ[i] == 0 { self.grid.ground_occ[i] = u.id; }
            }
        }
        let mut dead_blds = Vec::new();
        for (i, slot) in self.buildings.iter().enumerate() {
            if slot.as_ref().map_or(false, |b| b.hp <= 0) { dead_blds.push(i as u32); }
        }
        for bid in dead_blds {
            if let Some(b) = self.building(bid) {
                let (x, z) = b.center_sub();
                let team = b.team;
                self.players[team as usize].stats.buildings_lost += 1;
                self.events.push(SimEvent::Explosion { x, z, big: true, air: false });
            }
            self.remove_building(bid);
        }
        self.lmrs.retain(|l| l.as_ref().map_or(false, |l| l.hp > 0));
    }

    fn check_victory(&mut self) {
        if self.game_over { return; }
        for team in 0..self.players.len() as u8 {
            let has_bld = self.buildings.iter().flatten().any(|b| b.team == team);
            let has_mcv = self.units.iter().flatten().any(|u| u.team == team && is_mcv(u.kind));
            if !has_bld && !has_mcv && !self.players[team as usize].defeated {
                self.players[team as usize].defeated = true;
            }
        }
        let mut remaining = self.players.iter().enumerate()
            .filter(|(_, p)| !p.defeated).map(|(i, _)| i as u8);
        let winner = remaining.next();
        if remaining.all(|seat| winner.is_some_and(|w| self.allied(w, seat))) {
            self.game_over = true;
            self.winner = winner;
            self.events.push(SimEvent::GameOver { winner: self.winner });
        }
    }

    pub fn state_hash(&self) -> u64 {
        let mut h = Hasher::new();
        h.write_u32(self.tick);
        h.write_u64(self.rng.state);
        h.write_u32(self.next_id);
        h.write_u32(self.players.len() as u32);
        for (i, &(x, z)) in self.spawn_positions.iter().enumerate() {
            h.write_i64(x as i64); h.write_i64(z as i64);
            h.write_u32(self.ai_difficulties[i].map_or(0, |d| d as u32 + 1));
            h.write_u32(self.teams[i] as u32);
        }
        for p in &self.players {
            h.write_i64(p.energy); h.write_i64(p.compute);
            h.write_u32(p.power_gen as u32); h.write_u32(p.power_load as u32);
            h.write_u32(p.brownout as u32); h.write_u32(p.emp_cd); h.write_u32(p.recon_cd);
            h.write_u32(p.defeated as u32);
            h.write_u32(p.stats.units_produced); h.write_u32(p.stats.buildings_completed);
            h.write_u32(p.stats.units_lost); h.write_u32(p.stats.buildings_lost);
            h.write_u32(p.faction as u32); h.write_i64(p.income_e_rem); h.write_i64(p.income_c_rem);
        }
        for slot in &self.units {
            if let Some(u) = slot {
                h.write_u32(u.id); h.write_u32(u.kind as u32); h.write_u32(u.team as u32);
                h.write_i64(u.x); h.write_i64(u.z); h.write_u32(u.hp as u32);
                h.write_u32(u.reload); h.write_u32(u.jam_ticks); h.write_u32(u.emp_ticks); h.write_u32(u.aps);
                h.write_u32(u.reveal_ticks); h.write_u32(u.aps_cd); h.write_u32(u.stuck_ticks);
                h.write_u32(u.path_cache.len() as u32);
                for wp in &u.path_cache { h.write_u32(*wp as u32); }
                match &u.order {
                    Order::Idle => h.write_u32(1),
                    Order::Hold => h.write_u32(2),
                    Order::Move { waypoints, goal_x, goal_z, attack_move } => {
                        h.write_u32(3); h.write_u32(waypoints.len() as u32);
                        for w in waypoints { h.write_u32(*w as u32); }
                        h.write_u32(*goal_x as u32); h.write_u32(*goal_z as u32); h.write_u32(*attack_move as u32);
                    }
                    Order::Attack { target, pursue } => { h.write_u32(4); h.write_u32(*target); h.write_u32(*pursue as u32); }
                    Order::AttackGround { x, z } => { h.write_u32(5); h.write_i64(*x); h.write_i64(*z); }
                    Order::UseTunnel { exit_x, exit_z } => { h.write_u32(6); h.write_u32(*exit_x as u32); h.write_u32(*exit_z as u32); }
                }
            }
        }
        for slot in &self.buildings {
            if let Some(b) = slot {
                h.write_u32(b.id); h.write_u32(b.kind as u32); h.write_u32(b.team as u32);
                h.write_u32(b.x as u32); h.write_u32(b.z as u32); h.write_u32(b.hp as u32);
                h.write_u32(b.progress); h.write_u32(b.queue.len() as u32);
                for q in &b.queue { h.write_u32(q.unit as u32); h.write_u32(q.remaining); h.write_u32(q.total); }
                h.write_u32(b.total_build); h.write_u32(b.reload); h.write_u32(b.emp_ticks);
                h.write_i64(b.rally_x as i64); h.write_i64(b.rally_z as i64); h.write_u32(b.repairing as u32);
            }
        }
        for l in self.lmrs.iter().flatten() {
            h.write_u32(l.id); h.write_u32(l.team as u32); h.write_i64(l.x); h.write_i64(l.z);
            h.write_u32(l.hp as u32); h.write_u32(l.stage as u32); h.write_u32(l.timer);
            h.write_i64(l.alt as i64); h.write_i64(l.dest_x); h.write_i64(l.dest_z);
            h.write_u32(l.orbit_step as u32); h.write_u32(l.dive_target); h.write_i64(l.damage as i64); h.write_u32(l.splash_tenths);
        }
        for p in &self.projectiles {
            h.write_u32(p.id); h.write_i64(p.x); h.write_i64(p.z); h.write_u32(p.hp as u32); h.write_u32(p.damage as u32);
            h.write_u32(p.team as u32); h.write_u32(p.kind as u32); h.write_i64(p.dx); h.write_i64(p.dz);
            h.write_u32(p.target_unit); h.write_u32(p.speed_sub); h.write_i64(p.splash_sub);
            h.write_u32(p.flight); h.write_u32(p.total_flight); h.write_u32(p.interceptable as u32);
        }
        for n in &self.nodes {
            h.write_u32(n.owner as u32); h.write_u32(n.cap_progress as u32);
            h.write_u32(n.is_compute as u32); h.write_i64(n.cap_team as i64);
        }
        for l in &self.tunnel_links {
            h.write_u32(l.team as u32);
            h.write_i64(l.from_x as i64); h.write_i64(l.from_z as i64);
            h.write_i64(l.to_x as i64); h.write_i64(l.to_z as i64);
        }
        h.finish()
    }

    pub fn unit_visible_to(&self, u: &Unit, viewer: u8) -> bool {
        if self.allied(u.team, viewer) { return true; }
        let cx = cell_from_sub(u.x); let cz = cell_from_sub(u.z);
        // Firing muzzle-flash (`reveal_ticks`) only defeats stealth inside an already visible cell.
        // It must never expose a unit through UNSEEN/EXPLORED shroud across the map.
        if !self.fog.cell_visible(viewer as usize, cx, cz) { return false; }
        let ud = u.kind.def();
        if ud.stealth > 0 && u.reveal_ticks == 0 {
            // Requires an active unjammed detector in range.
            let mut detected = false;
            for other in self.units.iter().flatten() {
                if !self.allied(other.team, viewer) || other.jam_ticks > 0 || other.emp_ticks > 0 { continue; }
                let d = other.kind.def();
                let det = d.detect.max(d.sight / 2);
                if det > 0 && dist_sq(other.x, other.z, u.x, u.z) <= range_sq(det) { detected = true; break; }
            }
            if !detected {
                for b in self.buildings.iter().flatten() {
                    if !self.allied(b.team, viewer) || !b.completed() || b.emp_ticks > 0 { continue; }
                    let d = b.kind.def();
                    let det = if d.sight >= 18 && self.players[b.team as usize].brownout { d.detect / 3 } else { d.detect };
                    if det > 0 {
                        let (bx, bz) = b.center_sub();
                        if dist_sq(bx, bz, u.x, u.z) <= range_sq(det) { detected = true; break; }
                    }
                }
            }
            if !detected { return false; }
        }
        true
    }

    /// Shared visibility predicate for enemy buildings: live state is only visible in currently visible cells.
    pub fn building_visible_to(&self, b: &Building, viewer: u8) -> bool {
        if b.hp <= 0 { return false; }
        if self.allied(b.team, viewer) { return true; }
        let d = b.kind.def();
        let cx = cell_from_sub(b.x as i64 * SUB + d.w as i64 * SUB / 2);
        let cz = cell_from_sub(b.z as i64 * SUB + d.h as i64 * SUB / 2);
        self.fog.cell_visible(viewer as usize, cx, cz)
    }

    pub fn recompute_power_and_fog(&mut self) {
        for team in 0..self.players.len() {
            let mut sources: Vec<(i32, i32, i32)> = Vec::new();
            for u in self.units.iter().flatten() {
                if !self.allied(u.team, team as u8) { continue; }
                let base = u.kind.def().sight as i32;
                let eff = if u.emp_ticks > 0 { (base / 5).max(2) } else if u.jam_ticks > 0 { (base * 3 / 10).max(3) } else { base };
                sources.push((cell_from_sub(u.x), cell_from_sub(u.z), eff));
            }
            for b in self.buildings.iter().flatten() {
                if !self.allied(b.team, team as u8) || !b.completed() { continue; }
                let d = b.kind.def();
                let eff = if b.emp_ticks > 0 { 2 } else if d.sight >= 18 && self.players[b.team as usize].brownout { 7 } else { d.sight as i32 };
                sources.push((b.x + d.w as i32 / 2, b.z + d.h as i32 / 2, eff));
            }
            self.fog.update(team, self.tick, &sources);
            let _ = UNSEEN;
        }
    }
}

#[cfg(test)]
mod tests;
