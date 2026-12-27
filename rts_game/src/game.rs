//! Core simulation: deployment, base construction, economy, production,
//! flow-field movement, combat, faction mechanics, AI and win conditions.
//!
//! Gameplay math uses `I32F32` fixed-point and integer tick counts only.

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::flow_field::FlowCache;
use crate::model::*;
use crate::net::NetSession;
pub use crate::settings::GameSettings;
use crate::settings::{Difficulty, ServerMode};

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamePhase {
    #[default]
    MainMenu,
    Playing,
    GameOver,
}

/// Commands issued by the local player this frame. In single player they are
/// applied on the next tick; in LAN they are scheduled into the lockstep.
#[derive(Resource, Default, Clone, Debug)]
pub struct LocalCmds {
    pub cmds: Vec<Cmd>,
}

/// Team controlled by the local player (0 in single player / LAN host, 1 for
/// the LAN client).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct LocalTeam(pub u8);

/// Deterministic per-match unit identifier used by networked move orders.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitId(pub u32);

#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct NextUnitId(pub u32);

/// Label for the deterministic simulation chain in `FixedUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SimSet;

#[derive(Resource, Clone, Copy, Debug)]
pub struct Factions {
    pub team: [Faction; 2],
}

impl Factions {
    pub fn from_player(faction: Faction) -> Self {
        Self {
            team: [faction, faction.other()],
        }
    }
}

#[derive(Resource, Default, Clone, Debug)]
pub struct Economy {
    pub credits: [i32; 2],
    pub power_prod: [i32; 2],
    pub power_use: [i32; 2],
    pub compute_prod: [i32; 2],
    pub compute_use: [i32; 2],
}

impl Economy {
    pub fn fresh() -> Self {
        Self {
            credits: [3000, 3000],
            power_prod: [0, 0],
            power_use: [0, 0],
            compute_prod: [0, 0],
            compute_use: [0, 0],
        }
    }
}

#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct GameClock(pub u64);

#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct GameResult {
    pub winner: Option<u8>,
}

#[derive(Resource, Clone, Debug)]
pub struct Battlefield {
    pub name: &'static str,
    pub terrain: Vec<TerrainKind>,
    pub ore: Vec<u32>,
    pub spawns: [(u16, u16); 2],
}

impl Battlefield {
    pub fn from_map(index: usize) -> Self {
        let generated = generate_map(index);
        Self {
            name: MAPS[index % MAPS.len()].name,
            terrain: generated.terrain,
            ore: generated.ore,
            spawns: generated.spawns,
        }
    }

    fn idx(cell: (u16, u16)) -> Option<usize> {
        if cell.0 >= MAP_W || cell.1 >= MAP_H {
            None
        } else {
            Some(cell.1 as usize * MAP_W as usize + cell.0 as usize)
        }
    }

    pub fn terrain_at(&self, cell: (u16, u16)) -> TerrainKind {
        Self::idx(cell)
            .map(|i| self.terrain[i])
            .unwrap_or(TerrainKind::Rock)
    }

    pub fn ore_at(&self, cell: (u16, u16)) -> u32 {
        Self::idx(cell).map(|i| self.ore[i]).unwrap_or(0)
    }

    pub fn take_ore(&mut self, cell: (u16, u16), amount: u32) -> u32 {
        if let Some(i) = Self::idx(cell) {
            let taken = self.ore[i].min(amount);
            self.ore[i] -= taken;
            taken
        } else {
            0
        }
    }
}

#[derive(Resource, Default, Clone, Debug)]
pub struct Occupancy {
    pub cells: Vec<Option<Entity>>,
}

impl Occupancy {
    pub fn new() -> Self {
        Self {
            cells: vec![None; MAP_W as usize * MAP_H as usize],
        }
    }

    fn idx(cell: (u16, u16)) -> Option<usize> {
        if cell.0 >= MAP_W || cell.1 >= MAP_H {
            None
        } else {
            Some(cell.1 as usize * MAP_W as usize + cell.0 as usize)
        }
    }

    pub fn entity_at(&self, cell: (u16, u16)) -> Option<Entity> {
        Self::idx(cell).and_then(|i| self.cells.get(i).copied().flatten())
    }

    pub fn is_free(&self, cell: (u16, u16)) -> bool {
        Self::idx(cell)
            .and_then(|i| self.cells.get(i))
            .map(|c| c.is_none())
            .unwrap_or(false)
    }

    pub fn set(&mut self, cell: (u16, u16), entity: Entity) {
        if let Some(i) = Self::idx(cell) {
            self.cells[i] = Some(entity);
        }
    }

    pub fn clear(&mut self, cell: (u16, u16)) {
        if let Some(i) = Self::idx(cell) {
            self.cells[i] = None;
        }
    }

    pub fn clear_entity(&mut self, entity: Entity) {
        for c in self.cells.iter_mut() {
            if *c == Some(entity) {
                *c = None;
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct QueueItem {
    pub unit: UnitKind,
    pub remaining: u32,
    pub total: u32,
}

#[derive(Resource, Default, Clone, Debug)]
pub struct Queues {
    pub queues: [[Vec<QueueItem>; 4]; 2],
}

impl Queues {
    pub fn clear(&mut self) {
        for team in 0..2 {
            for p in 0..4 {
                self.queues[team][p].clear();
            }
        }
    }

    pub fn len(&self, team: u8, producer: ProducerKind) -> usize {
        self.queues[team as usize][producer.index()].len()
    }

    pub fn pending_compute(&self, team: u8) -> i32 {
        let mut sum = 0;
        for p in 0..4 {
            for item in &self.queues[team as usize][p] {
                sum += item.unit.compute_cost();
            }
        }
        sum
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Cmd {
    Deploy {
        team: u8,
    },
    PlaceBuilding {
        team: u8,
        kind: BuildingKind,
        cell: (u16, u16),
    },
    Train {
        team: u8,
        unit: UnitKind,
    },
    Cancel {
        team: u8,
        producer: ProducerKind,
        index: usize,
    },
    Move {
        team: u8,
        units: Vec<u32>,
        cell: (u16, u16),
    },
}

#[derive(Resource, Default)]
pub struct GameCommands {
    pub cmds: Vec<Cmd>,
}

impl GameCommands {
    pub fn push(&mut self, cmd: Cmd) {
        self.cmds.push(cmd);
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    Unit(UnitKind),
    Building(BuildingKind),
}

impl Actor {
    pub fn name(self) -> &'static str {
        match self {
            Actor::Unit(k) => k.name(),
            Actor::Building(k) => k.name(),
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            Actor::Unit(k) => k.cost(),
            Actor::Building(k) => k.cost(),
        }
    }

    pub fn is_building(self) -> bool {
        matches!(self, Actor::Building(_))
    }

    pub fn is_air(self) -> bool {
        matches!(self, Actor::Unit(k) if k.is_air())
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Team(pub u8);

#[derive(Component, Clone, Copy, Debug)]
pub struct Pos {
    pub x: I32F32,
    pub y: I32F32,
}

impl Pos {
    pub fn new(x: I32F32, y: I32F32) -> Self {
        Self { x, y }
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

impl Health {
    pub fn new(max: i32) -> Self {
        Self { current: max, max }
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct MoveGoal {
    pub cell: (u16, u16),
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Selected;

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Cooldown(pub u32);

#[derive(Component, Clone, Copy, Debug)]
pub struct Building {
    pub kind: BuildingKind,
    pub cell: (u16, u16),
    pub under_construction: u32,
    pub total_build: u32,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Harvester {
    pub cargo: u32,
    pub returning: bool,
}

impl Default for Harvester {
    fn default() -> Self {
        Self {
            cargo: 0,
            returning: false,
        }
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TerrainTile;

#[derive(Component, Clone, Copy, Debug)]
pub struct OreVisual(pub (u16, u16));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Click,
    Deploy,
    BuildStart,
    BuildComplete,
    TrainDone,
    Cannon,
    Laser,
    Missile,
    Explosion,
    Alert,
    Victory,
    Defeat,
}

#[derive(Resource, Default)]
pub struct SfxQueue {
    pub queue: Vec<Sfx>,
}

impl SfxQueue {
    pub fn push(&mut self, sfx: Sfx) {
        if self.queue.len() < 24 {
            self.queue.push(sfx);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TracerFx {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub color: Color,
    pub ttl: u32,
    pub weapon: WeaponKind,
}

#[derive(Clone, Copy, Debug)]
pub struct ExplosionFx {
    pub pos: (f32, f32),
    pub radius: f32,
    pub ttl: u32,
    pub max_ttl: u32,
}

#[derive(Resource, Default)]
pub struct Effects {
    pub tracers: Vec<TracerFx>,
    pub explosions: Vec<ExplosionFx>,
}

impl Effects {
    pub fn clear(&mut self) {
        self.tracers.clear();
        self.explosions.clear();
    }
}

#[derive(Clone, Copy, Debug)]
struct ActorInfo {
    entity: Entity,
    team: u8,
    pos: (I32F32, I32F32),
    actor: Actor,
}

#[derive(Resource, Default)]
struct ActorIndex {
    actors: Vec<ActorInfo>,
}

#[derive(Clone, Copy, Debug)]
struct Hit {
    target: Entity,
    damage: i32,
    splash_radius: I32F32,
    team: u8,
    attacker: Entity,
    self_kill: Option<Entity>,
}

#[derive(Resource, Default)]
struct DamageQueue {
    hits: Vec<Hit>,
}

#[derive(Resource, Default, Debug)]
struct AiState {
    build_index: usize,
    prod_cursor: usize,
    deployed: bool,
}

const AI_BUILD_ORDER: [BuildingKind; 12] = [
    BuildingKind::PowerPlant,
    BuildingKind::Refinery,
    BuildingKind::PowerPlant,
    BuildingKind::ArmsFactory,
    BuildingKind::ComputeCenter,
    BuildingKind::WarFactory,
    BuildingKind::Refinery,
    BuildingKind::DroneFactory,
    BuildingKind::AirDefense,
    BuildingKind::RadarStation,
    BuildingKind::RobotFactory,
    BuildingKind::EwStation,
];

const AI_TRAIN_ORDER: [UnitKind; 13] = [
    UnitKind::ExoSquad,
    UnitKind::FpvTeam,
    UnitKind::RobotDog,
    UnitKind::SwarmDrone,
    UnitKind::CompositeMbt,
    UnitKind::ReconDrone,
    UnitKind::SpLaserAa,
    UnitKind::LoiteringMunition,
    UnitKind::Humanoid,
    UnitKind::BoxRocket,
    UnitKind::StealthDrone,
    UnitKind::EwVehicle,
    UnitKind::FpvTeam,
];

fn arrive_radius() -> I32F32 {
    I32F32::from_num(35) / I32F32::from_num(100)
}

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GamePhase>()
            .insert_resource(Economy::fresh())
            .init_resource::<Queues>()
            .init_resource::<GameSettings>()
            .init_resource::<LocalCmds>()
            .init_resource::<LocalTeam>()
            .init_resource::<NextUnitId>()
            .init_resource::<GameCommands>()
            .init_resource::<GameResult>()
            .init_resource::<SfxQueue>()
            .init_resource::<FlowCache>()
            .init_resource::<AiState>()
            .init_resource::<GameClock>()
            .init_resource::<Effects>()
            .init_resource::<ActorIndex>()
            .init_resource::<DamageQueue>()
            .add_systems(OnEnter(GamePhase::Playing), setup_battle)
            .add_systems(OnExit(GamePhase::Playing), cleanup_battle)
            .add_systems(
                FixedUpdate,
                (
                    tick_clock,
                    sync_occupancy,
                    process_commands,
                    construction_system,
                    economy_system,
                    index_actors,
                    combat_system,
                    apply_damage_system,
                    cleanup_deaths,
                    production_system,
                    harvester_system,
                    movement_system,
                    sync_ore_visuals,
                    decay_effects,
                    ai_system,
                    game_over_system,
                )
                    .chain()
                    .in_set(SimSet)
                    .run_if(in_state(GamePhase::Playing))
                    .run_if(crate::net::net_can_step),
            )
            .add_systems(
                Update,
                sync_transforms.run_if(in_state(GamePhase::Playing)),
            );
    }
}

fn tick_clock(mut clock: ResMut<GameClock>) {
    clock.0 += 1;
}

// ---------------------------------------------------------------------------
// Setup / cleanup
// ---------------------------------------------------------------------------

fn spawn_unit(
    commands: &mut Commands,
    next_id: &mut NextUnitId,
    kind: UnitKind,
    team: u8,
    pos: (I32F32, I32F32),
    faction: Faction,
    select: bool,
) -> Entity {
    let mut hp_max = kind.hp();
    if faction == Faction::RedForge && (kind == UnitKind::CompositeMbt || kind == UnitKind::Humanoid)
    {
        hp_max = hp_max * 115 / 100;
    }
    let color = unit_color(kind, faction);
    let z = if kind.is_air() { 3.0 } else { 2.0 + pos.1.to_num::<f32>() * 0.0001 };
    let id = UnitId(next_id.0);
    next_id.0 += 1;
    let mut entity = commands.spawn((
        Actor::Unit(kind),
        Team(team),
        UnitId(id.0),
        Pos::new(pos.0, pos.1),
        Health::new(hp_max),
        Cooldown(0),
        Sprite::from_color(color, Vec2::splat(kind.visual_size())),
        Transform::from_xyz(pos.0.to_num::<f32>(), pos.1.to_num::<f32>(), z),
    ));
    if select {
        entity.insert(Selected);
    }
    if kind.is_harvester() {
        entity.insert(Harvester::default());
    }
    entity.id()
}

fn tint(base: Color, toward: Color, t: f32) -> Color {
    let a = base.to_srgba();
    let b = toward.to_srgba();
    Color::srgb(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
    )
}

fn unit_color(kind: UnitKind, faction: Faction) -> Color {
    let base = faction.color();
    match kind {
        UnitKind::ReconDrone | UnitKind::StealthDrone => tint(base, Color::WHITE, 0.38),
        UnitKind::SwarmDrone | UnitKind::LoiteringMunition => tint(base, Color::WHITE, 0.22),
        UnitKind::MiningDrone => tint(base, Color::srgb(0.95, 0.78, 0.25), 0.55),
        UnitKind::ExoSquad | UnitKind::FpvTeam | UnitKind::RobotDog | UnitKind::Humanoid => {
            tint(base, Color::WHITE, 0.2)
        }
        _ => base,
    }
}

fn building_color(kind: BuildingKind, faction: Faction, under_construction: bool) -> Color {
    let base = tint(kind.vision_color(), faction.color(), 0.35);
    if under_construction {
        let c = base.to_srgba();
        Color::srgb(c.red * 0.42, c.green * 0.42, c.blue * 0.42)
    } else {
        base
    }
}

fn spawn_building(
    commands: &mut Commands,
    kind: BuildingKind,
    team: u8,
    cell: (u16, u16),
    faction: Faction,
    under_construction: u32,
) -> Entity {
    let (cx, cy) = building_center_pos(kind, cell);
    let (w, h) = kind.footprint();
    let mut hp_max = kind.hp();
    if faction == Faction::RedForge {
        hp_max = hp_max * 115 / 100;
    }
    let color = building_color(kind, faction, under_construction > 0);
    commands
        .spawn((
            Actor::Building(kind),
            Team(team),
            Pos::new(cx, cy),
            Health::new(hp_max),
            Cooldown(0),
            Building {
                kind,
                cell,
                under_construction,
                total_build: kind.build_ticks().max(1),
            },
            Sprite::from_color(color, Vec2::new(w as f32 * 0.9, h as f32 * 0.9)),
            Transform::from_xyz(cx.to_num::<f32>(), cy.to_num::<f32>(), 1.0),
        ))
        .id()
}

fn setup_battle(
    mut commands: Commands,
    settings: Res<GameSettings>,
    mut cmds: ResMut<GameCommands>,
    mut local_cmds: ResMut<LocalCmds>,
    mut economy: ResMut<Economy>,
    mut queues: ResMut<Queues>,
    mut clock: ResMut<GameClock>,
    mut result: ResMut<GameResult>,
    mut cache: ResMut<FlowCache>,
    mut effects: ResMut<Effects>,
    mut sfx: ResMut<SfxQueue>,
    mut ai_state: ResMut<AiState>,
    mut next_id: ResMut<NextUnitId>,
    mut local_team: ResMut<LocalTeam>,
    net: Option<Res<NetSession>>,
    mut fixed_time: ResMut<Time<Fixed>>,
) {
    let battlefield = Battlefield::from_map(settings.map_index);
    let map_index = settings.map_index % MAPS.len();
    let factions = Factions::from_player(settings.player_faction);
    let terrain_snapshot = battlefield.terrain.clone();
    let ore_snapshot = battlefield.ore.clone();
    let spawns = battlefield.spawns;

    commands.insert_resource(battlefield);
    commands.insert_resource(Occupancy::new());
    commands.insert_resource(factions);

    *economy = Economy::fresh();
    if settings.server_mode == ServerMode::SinglePlayer {
        economy.credits[ENEMY as usize] = settings.difficulty.ai_credits();
    }
    queues.clear();
    clock.0 = 0;
    result.winner = None;
    cache.clear();
    effects.clear();
    cmds.cmds.clear();
    local_cmds.cmds.clear();
    sfx.queue.clear();
    *ai_state = AiState::default();
    *next_id = NextUnitId(0);
    local_team.0 = net.map_or(0, |n| n.local_team);
    fixed_time.set_timestep_seconds(1.0 / (64.0 * settings.game_speed.multiplier()));

    // Static terrain sprites (GPU batched).
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            let idx = y as usize * MAP_W as usize + x as usize;
            let kind = terrain_snapshot[idx];
            let mut color = kind.color();
            if (x + y) % 2 == 1 {
                let c = color.to_srgba();
                color = Color::srgb(c.red * 0.92, c.green * 0.92, c.blue * 0.92);
            }
            commands.spawn((
                Sprite::from_color(color, Vec2::splat(1.02)),
                Transform::from_xyz(x as f32 + 0.5, y as f32 + 0.5, 0.0),
                TerrainTile,
            ));
        }
    }
    // Ore overlays.
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            let idx = y as usize * MAP_W as usize + x as usize;
            if ore_snapshot[idx] > 0 {
                commands.spawn((
                    Sprite::from_color(ore_color(), Vec2::splat(0.34)),
                    Transform::from_xyz(x as f32 + 0.5, y as f32 + 0.5, 0.4),
                    OreVisual((x, y)),
                ));
            }
        }
    }

    let blue = cell_center(spawns[0]);
    let red = cell_center(spawns[1]);
    spawn_unit(
        &mut commands,
        &mut next_id,
        UnitKind::Mcv,
        PLAYER,
        blue,
        factions.team[0],
        local_team.0 == 0,
    );
    spawn_unit(
        &mut commands,
        &mut next_id,
        UnitKind::Mcv,
        ENEMY,
        red,
        factions.team[1],
        local_team.0 == 1,
    );

    let _ = map_index;
}

fn cleanup_battle(
    mut commands: Commands,
    entities: Query<Entity, Or<(With<Actor>, With<TerrainTile>, With<OreVisual>)>>,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// Geometry helpers
// ---------------------------------------------------------------------------

/// Find the nearest non-blocked map cell to `cell` (deterministic ring search).
pub fn nearest_open_cell(terrain: &[TerrainKind], cell: (u16, u16)) -> (u16, u16) {
    let get = |x: i32, y: i32| -> Option<TerrainKind> {
        if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            None
        } else {
            Some(terrain[y as usize * MAP_W as usize + x as usize])
        }
    };
    if let Some(k) = get(cell.0 as i32, cell.1 as i32) {
        if !k.is_blocked() {
            return cell;
        }
    }
    for r in 1..=MAP_W as i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let x = cell.0 as i32 + dx;
                let y = cell.1 as i32 + dy;
                if let Some(k) = get(x, y) {
                    if !k.is_blocked() {
                        return (x as u16, y as u16);
                    }
                }
            }
        }
    }
    cell
}

fn center2(kind: BuildingKind, cell: (u16, u16)) -> (i32, i32) {
    let (w, h) = kind.footprint();
    (cell.0 as i32 * 2 + w as i32, cell.1 as i32 * 2 + h as i32)
}

/// True when `kind` can be placed at `cell` for the team owning `team_buildings`.
/// Radius is measured from every existing Command Center of the team.
pub fn placement_valid(
    battlefield: &Battlefield,
    occupancy: &Occupancy,
    kind: BuildingKind,
    cell: (u16, u16),
    team_buildings: &[(BuildingKind, (u16, u16))],
) -> bool {
    let footprint = footprint_cells(kind, cell);
    for c in footprint {
        if c.0 >= MAP_W || c.1 >= MAP_H {
            return false;
        }
        if !battlefield.terrain_at(c).is_buildable() {
            return false;
        }
        if battlefield.ore_at(c) > 0 {
            return false;
        }
        if !occupancy.is_free(c) {
            return false;
        }
    }
    if kind == BuildingKind::CommandCenter {
        return true;
    }
    let (cx, cy) = center2(kind, cell);
    let radius2 = (BUILD_RADIUS * 2) * (BUILD_RADIUS * 2);
    team_buildings.iter().any(|&(bkind, bcell)| {
        if bkind != BuildingKind::CommandCenter {
            return false;
        }
        let (ox, oy) = center2(bkind, bcell);
        let dx = cx - ox;
        let dy = cy - oy;
        dx * dx + dy * dy <= radius2
    })
}

/// Find a valid placement cell near `around` for AI.
pub fn find_placement_cell_around(
    battlefield: &Battlefield,
    occupancy: &Occupancy,
    kind: BuildingKind,
    around: (u16, u16),
    team_buildings: &[(BuildingKind, (u16, u16))],
) -> Option<(u16, u16)> {
    let (w, h) = kind.footprint();
    let cx = around.0 as i32 + 1;
    let cy = around.1 as i32 + 1;
    for radius in 2..=9i32 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let x = cx + dx - (w as i32) / 2;
                let y = cy + dy - (h as i32) / 2;
                if x < 0 || y < 0 {
                    continue;
                }
                let cell = (x as u16, y as u16);
                if placement_valid(battlefield, occupancy, kind, cell, team_buildings) {
                    return Some(cell);
                }
            }
        }
    }
    None
}

fn find_free_area(
    battlefield: &Battlefield,
    occupancy: &Occupancy,
    around: (u16, u16),
) -> Option<(u16, u16)> {
    let w = 3i32;
    let h = 3i32;
    let cx = around.0 as i32;
    let cy = around.1 as i32;
    for radius in 0..=6i32 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if radius > 0 && dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let x = cx + dx - w / 2;
                let y = cy + dy - h / 2;
                if x < 0 || y < 0 {
                    continue;
                }
                let mut ok = true;
                for fy in 0..h {
                    for fx in 0..w {
                        let c = ((x + fx) as u16, (y + fy) as u16);
                        if c.0 >= MAP_W
                            || c.1 >= MAP_H
                            || !battlefield.terrain_at(c).is_buildable()
                            || battlefield.ore_at(c) > 0
                            || !occupancy.is_free(c)
                        {
                            ok = false;
                        }
                    }
                }
                if ok {
                    return Some((x as u16, y as u16));
                }
            }
        }
    }
    None
}

fn find_spawn_cell(
    battlefield: &Battlefield,
    occupancy: &Occupancy,
    building: (u16, u16),
    footprint: (u16, u16),
) -> (u16, u16) {
    let cx = building.0 as i32 + footprint.0 as i32 / 2;
    let cy = building.1 as i32 + footprint.1 as i32 / 2;
    for radius in 1..=6i32 {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
                    continue;
                }
                let cell = (x as u16, y as u16);
                if !battlefield.terrain_at(cell).is_blocked() && occupancy.is_free(cell) {
                    return cell;
                }
            }
        }
    }
    (cx as u16 % MAP_W, cy as u16 % MAP_H)
}

pub fn nearest_ore_cell(battlefield: &Battlefield, from: (u16, u16)) -> Option<(u16, u16)> {
    let mut best: Option<(u32, (u16, u16))> = None;
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            if battlefield.ore_at((x, y)) == 0 {
                continue;
            }
            let dx = x as i32 - from.0 as i32;
            let dy = y as i32 - from.1 as i32;
            let d2 = (dx * dx + dy * dy) as u32;
            match best {
                Some((bd, _)) if bd <= d2 => {}
                _ => best = Some((d2, (x, y))),
            }
        }
    }
    best.map(|(_, c)| c)
}

fn team_building_list(
    buildings: &Query<(Entity, &Team, &Building)>,
    _occupancy: &Occupancy,
    team: u8,
) -> Vec<(BuildingKind, (u16, u16))> {
    buildings
        .iter()
        .filter(|(_, t, _)| t.0 == team)
        .map(|(_, _, b)| (b.kind, b.cell))
        .collect()
}

fn active_building_kinds(buildings: &Query<(Entity, &Team, &Building)>, team: u8) -> Vec<BuildingKind> {
    buildings
        .iter()
        .filter(|(_, t, b)| t.0 == team && b.under_construction == 0)
        .map(|(_, _, b)| b.kind)
        .collect()
}

fn building_requirements_met(kind: BuildingKind, active: &[BuildingKind]) -> bool {
    if kind == BuildingKind::CommandCenter {
        return false;
    }
    if !active.contains(&BuildingKind::CommandCenter) {
        return false;
    }
    match kind.prerequisite() {
        Some(p) => active.contains(&p),
        None => true,
    }
}

fn unit_requirements_met(unit: UnitKind, active: &[BuildingKind]) -> bool {
    let Some(producer) = unit.producer() else {
        return false;
    };
    if !active.contains(&producer.building()) {
        return false;
    }
    match unit.required_building() {
        Some(req) => active.contains(&req),
        None => true,
    }
}

// ---------------------------------------------------------------------------
// Commands & construction
// ---------------------------------------------------------------------------

fn sync_occupancy(
    buildings: Query<(Entity, &Building)>,
    mut occupancy: ResMut<Occupancy>,
) {
    occupancy.cells.fill(None);
    for (entity, building) in &buildings {
        for cell in footprint_cells(building.kind, building.cell) {
            occupancy.set(cell, entity);
        }
    }
}

fn process_commands(
    mut commands: Commands,
    mut cmd_queue: ResMut<GameCommands>,
    battle: Res<Battlefield>,
    mut occupancy: ResMut<Occupancy>,
    factions: Res<Factions>,
    mut economy: ResMut<Economy>,
    mut queues: ResMut<Queues>,
    actors: Query<(Entity, &Team, &Actor, &Pos)>,
    buildings: Query<(Entity, &Team, &Building)>,
    units: Query<(Entity, &Team, &UnitId)>,
    mut sfx: ResMut<SfxQueue>,
) {
    let pending: Vec<Cmd> = cmd_queue.cmds.drain(..).collect();
    for cmd in pending {
        match cmd {
            Cmd::Deploy { team } => {
                let Some((entity, _team, _actor, pos)) = actors.iter().find(|(_, t, actor, _)| {
                    t.0 == team && matches!(actor, Actor::Unit(UnitKind::Mcv))
                }) else {
                    continue;
                };
                let around = world_to_cell(pos.x, pos.y).unwrap_or(battle.spawns[team as usize]);
                if let Some(cell) = find_free_area(&battle, &occupancy, around) {
                    let faction = factions.team[team as usize];
                    commands.entity(entity).despawn();
                    let new_entity = spawn_building(
                        &mut commands,
                        BuildingKind::CommandCenter,
                        team,
                        cell,
                        faction,
                        0,
                    );
                    for c in footprint_cells(BuildingKind::CommandCenter, cell) {
                        occupancy.set(c, new_entity);
                    }
                    sfx.push(Sfx::Deploy);
                }
            }
            Cmd::PlaceBuilding { team, kind, cell } => {
                let active = active_building_kinds(&buildings, team);
                if !building_requirements_met(kind, &active) {
                    continue;
                }
                let cost = kind.cost();
                if !economy.can_afford(team, cost) {
                    continue;
                }
                let team_buildings = team_building_list(&buildings, &occupancy, team);
                if !placement_valid(&battle, &occupancy, kind, cell, &team_buildings) {
                    continue;
                }
                if !economy.spend(team, cost) {
                    continue;
                }
                let faction = factions.team[team as usize];
                let under = kind.build_ticks();
                let new_entity = spawn_building(&mut commands, kind, team, cell, faction, under);
                for c in footprint_cells(kind, cell) {
                    occupancy.set(c, new_entity);
                }
                sfx.push(Sfx::BuildStart);
            }
            Cmd::Train { team, unit } => {
                let Some(producer) = unit.producer() else {
                    continue;
                };
                let active = active_building_kinds(&buildings, team);
                if !unit_requirements_met(unit, &active) {
                    continue;
                }
                if queues.len(team, producer) >= 5 {
                    continue;
                }
                let cost = unit.cost();
                if !economy.can_afford(team, cost) {
                    continue;
                }
                let pending_compute = queues.pending_compute(team);
                if economy.compute_use[team as usize] + pending_compute + unit.compute_cost()
                    > economy.compute_prod[team as usize]
                {
                    continue;
                }
                if !economy.spend(team, cost) {
                    continue;
                }
                let remaining = unit.build_ticks();
                queues.queues[team as usize][producer.index()].push(QueueItem {
                    unit,
                    remaining,
                    total: remaining,
                });
                sfx.push(Sfx::Click);
            }
            Cmd::Cancel {
                team,
                producer,
                index,
            } => {
                let q = &mut queues.queues[team as usize][producer.index()];
                if index < q.len() {
                    let item = q.remove(index);
                    economy.credits[team as usize] += item.unit.cost();
                }
            }
            Cmd::Move { team, units: ids, cell } => {
                let goal = nearest_open_cell(&battle.terrain, cell);
                for (entity, unit_team, unit_id) in &units {
                    if unit_team.0 == team && ids.contains(&unit_id.0) {
                        commands.entity(entity).insert(MoveGoal { cell: goal });
                    }
                }
            }
        }
    }
}

impl Economy {
    pub fn can_afford(&self, team: u8, cost: i32) -> bool {
        self.credits[team as usize] >= cost
    }

    pub fn spend(&mut self, team: u8, cost: i32) -> bool {
        let i = team as usize;
        if self.credits[i] < cost {
            return false;
        }
        self.credits[i] -= cost;
        true
    }
}

fn construction_system(
    mut commands: Commands,
    mut buildings: Query<(Entity, &Team, &mut Building, &mut Sprite)>,
    battle: Res<Battlefield>,
    occupancy: Res<Occupancy>,
    factions: Res<Factions>,
    mut sfx: ResMut<SfxQueue>,
    mut next_id: ResMut<NextUnitId>,
) {
    for (_entity, team, mut building, mut sprite) in &mut buildings {
        if building.under_construction == 0 {
            continue;
        }
        building.under_construction -= 1;
        if building.under_construction == 0 {
            sprite.color = building_color(building.kind, factions.team[team.0 as usize], false);
            sfx.push(Sfx::BuildComplete);
            if building.kind == BuildingKind::Refinery {
                let spawn_cell = find_spawn_cell(
                    &battle,
                    &occupancy,
                    building.cell,
                    building.kind.footprint(),
                );
                let faction = factions.team[team.0 as usize];
                spawn_unit(
                    &mut commands,
                    &mut next_id,
                    UnitKind::MiningDrone,
                    team.0,
                    cell_center(spawn_cell),
                    faction,
                    false,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Economy, production, harvesting, movement
// ---------------------------------------------------------------------------

fn economy_system(
    buildings: Query<(&Team, &Building)>,
    units: Query<(&Team, &Actor)>,
    mut economy: ResMut<Economy>,
) {
    let mut power_prod = [0i32; 2];
    let mut power_use = [0i32; 2];
    let mut compute_prod = [0i32; 2];
    let mut compute_use = [0i32; 2];
    for (team, building) in &buildings {
        if building.under_construction > 0 {
            continue;
        }
        let i = team.0 as usize;
        power_prod[i] += building.kind.power_out();
        power_use[i] += building.kind.power_use();
        compute_prod[i] += building.kind.compute_out();
        compute_use[i] += building.kind.compute_use();
    }
    for (team, actor) in &units {
        if let Actor::Unit(kind) = actor {
            compute_use[team.0 as usize] += kind.compute_cost();
        }
    }
    economy.power_prod = power_prod;
    economy.power_use = power_use;
    economy.compute_prod = compute_prod;
    economy.compute_use = compute_use;
}

fn production_system(
    mut commands: Commands,
    mut queues: ResMut<Queues>,
    economy: Res<Economy>,
    battle: Res<Battlefield>,
    occupancy: Res<Occupancy>,
    factions: Res<Factions>,
    buildings: Query<(&Team, &Building)>,
    mut sfx: ResMut<SfxQueue>,
    clock: Res<GameClock>,
    mut next_id: ResMut<NextUnitId>,
) {
    for team in 0..2u8 {
        for producer in ProducerKind::ALL {
            let pidx = producer.index();
            let queue_empty = queues.queues[team as usize][pidx].is_empty();
            if queue_empty {
                continue;
            }
            let producer_kind = producer.building();
            let producer_cell = buildings
                .iter()
                .filter(|(t, b)| {
                    t.0 == team && b.kind == producer_kind && b.under_construction == 0
                })
                .map(|(_, b)| b.cell)
                .min();
            let Some(cell) = producer_cell else {
                continue;
            };
            let has_power = economy.power_use[team as usize] <= economy.power_prod[team as usize];
            if !has_power && clock.0 % 2 == 1 {
                continue;
            }
            if queues.queues[team as usize][pidx][0].remaining > 0 {
                queues.queues[team as usize][pidx][0].remaining -= 1;
            }
            if queues.queues[team as usize][pidx][0].remaining > 0 {
                continue;
            }
            let unit = queues.queues[team as usize][pidx][0].unit;
            if economy.compute_use[team as usize] + unit.compute_cost()
                > economy.compute_prod[team as usize]
            {
                continue;
            }
            let spawn = find_spawn_cell(&battle, &occupancy, cell, producer_kind.footprint());
            let faction = factions.team[team as usize];
            spawn_unit(&mut commands, &mut next_id, unit, team, cell_center(spawn), faction, false);
            queues.queues[team as usize][pidx].remove(0);
            sfx.push(Sfx::TrainDone);
        }
    }
}

fn harvester_system(
    mut commands: Commands,
    mut battle: ResMut<Battlefield>,
    mut economy: ResMut<Economy>,
    occupancy: Res<Occupancy>,
    actors: Query<(Entity, &Team, &Actor, &Pos, &mut Harvester, Option<&MoveGoal>)>,
    buildings: Query<(&Team, &Building)>,
    clock: Res<GameClock>,
) {
    if clock.0 % 2 != 0 {
        return;
    }
    for (entity, team, actor, pos, mut harvester, goal) in actors {
        if !matches!(actor, Actor::Unit(UnitKind::MiningDrone)) {
            continue;
        }
        let refinery_cell = buildings
            .iter()
            .filter(|(t, b)| {
                t.0 == team.0
                    && b.kind == BuildingKind::Refinery
                    && b.under_construction == 0
            })
            .min_by_key(|(_, b)| {
                let (rx, ry) = building_center_pos(b.kind, b.cell);
                let dx = rx.to_num::<i32>() - pos.x.to_num::<i32>();
                let dy = ry.to_num::<i32>() - pos.y.to_num::<i32>();
                dx * dx + dy * dy
            })
            .map(|(_, b)| b.cell);
        let Some(refinery_cell) = refinery_cell else {
            if goal.is_some() {
                commands.entity(entity).remove::<MoveGoal>();
            }
            continue;
        };
        let Some(cell) = world_to_cell(pos.x, pos.y) else {
            continue;
        };
        if harvester.returning {
            if goal.is_none() {
                let dest = find_spawn_cell(
                    &battle,
                    &occupancy,
                    refinery_cell,
                    BuildingKind::Refinery.footprint(),
                );
                commands.entity(entity).insert(MoveGoal { cell: dest });
            }
            let (rx, ry) = building_center_pos(BuildingKind::Refinery, refinery_cell);
            let dx = pos.x - rx;
            let dy = pos.y - ry;
            if dx * dx + dy * dy <= fx(9) {
                economy.credits[team.0 as usize] += harvester.cargo as i32;
                harvester.cargo = 0;
                harvester.returning = false;
                commands.entity(entity).remove::<MoveGoal>();
            }
        } else {
            if harvester.cargo >= 100 {
                harvester.returning = true;
                continue;
            }
            if goal.is_none() {
                if let Some(ore_cell) = nearest_ore_cell(&battle, cell) {
                    commands.entity(entity).insert(MoveGoal { cell: ore_cell });
                }
            }
            if battle.ore_at(cell) > 0 {
                let taken = battle.take_ore(cell, 4);
                harvester.cargo += taken;
                if harvester.cargo >= 100 {
                    harvester.returning = true;
                }
            }
        }
    }
}

fn movement_system(
    mut commands: Commands,
    battle: Res<Battlefield>,
    occupancy: Res<Occupancy>,
    mut cache: ResMut<FlowCache>,
    mut units: Query<(Entity, &Actor, &mut Pos, Option<&MoveGoal>)>,
) {
    for (entity, actor, mut pos, goal) in &mut units {
        let Actor::Unit(kind) = *actor else {
            continue;
        };
        let Some(goal) = goal else {
            continue;
        };
        let target = cell_center(goal.cell);
        let dx = target.0 - pos.x;
        let dy = target.1 - pos.y;
        let dist2 = dx * dx + dy * dy;
        let arrive = arrive_radius();
        if dist2 <= arrive * arrive {
            commands.entity(entity).remove::<MoveGoal>();
            continue;
        }
        let (dir_x, dir_y) = if kind.is_air() {
            let len = dist2.sqrt();
            if len <= I32F32::ZERO {
                continue;
            }
            (dx / len, dy / len)
        } else {
            let field = cache.field_mut(&battle.terrain, goal.cell, false);
            match field.direction_at(pos.x, pos.y) {
                Some(v) => v,
                None => continue,
            }
        };
        let terrain = world_to_cell(pos.x, pos.y)
            .map(|c| battle.terrain_at(c))
            .unwrap_or(TerrainKind::Open);
        let speed = if kind.is_air() {
            kind.speed()
        } else {
            kind.speed() * fx(terrain.speed_percent()) / fx(100)
        };
        let nx = pos.x + dir_x * speed;
        let ny = pos.y + dir_y * speed;
        let nx = nx.clamp(fx(0) + fx(4) / fx(10), fx(MAP_W as i32) - fx(4) / fx(10));
        let ny = ny.clamp(fx(0) + fx(4) / fx(10), fx(MAP_H as i32) - fx(4) / fx(10));
        if let Some(ncell) = world_to_cell(nx, ny) {
            if battle.terrain_at(ncell).is_blocked() {
                continue;
            }
            if !kind.is_air() && occupancy.entity_at(ncell).is_some() {
                continue;
            }
        }
        pos.x = nx;
        pos.y = ny;
    }
}

fn sync_ore_visuals(
    mut commands: Commands,
    battle: Res<Battlefield>,
    visuals: Query<(Entity, &OreVisual)>,
) {
    for (entity, visual) in &visuals {
        if battle.ore_at(visual.0) == 0 {
            commands.entity(entity).despawn();
        }
    }
}

fn decay_effects(mut effects: ResMut<Effects>) {
    effects.tracers.retain_mut(|t| {
        t.ttl = t.ttl.saturating_sub(1);
        t.ttl > 0
    });
    effects.explosions.retain_mut(|e| {
        e.ttl = e.ttl.saturating_sub(1);
        e.ttl > 0
    });
}

fn sync_transforms(
    mut actors: Query<(&Pos, &Actor, &Health, &mut Transform, &mut Sprite), Without<TerrainTile>>,
) {
    for (pos, actor, health, mut transform, mut sprite) in &mut actors {
        let x = pos.x.to_num::<f32>();
        let y = pos.y.to_num::<f32>();
        let base_z = if actor.is_building() {
            1.0
        } else if actor.is_air() {
            3.0
        } else {
            2.0 + y * 0.0001
        };
        transform.translation.x = x;
        transform.translation.y = y;
        transform.translation.z = base_z;
        if health.current <= 0 {
            sprite.color = Color::srgba(0.15, 0.15, 0.15, 0.4);
        }
    }
}

// ---------------------------------------------------------------------------
// Combat
// ---------------------------------------------------------------------------

fn index_actors(
    mut index: ResMut<ActorIndex>,
    actors: Query<(Entity, &Team, &Pos, &Actor, &Health)>,
) {
    index.actors.clear();
    for (entity, team, pos, actor, health) in &actors {
        if health.current > 0 {
            index.actors.push(ActorInfo {
                entity,
                team: team.0,
                pos: (pos.x, pos.y),
                actor: *actor,
            });
        }
    }
}

fn equipment_weapon(actor: Actor, team: u8, factions: &Factions) -> Option<WeaponSpec> {
    match actor {
        Actor::Unit(kind) => kind.weapon(),
        Actor::Building(kind) => {
            if kind == BuildingKind::CommandCenter
                && factions.team[team as usize] == Faction::RedForge
            {
                weapon(
                    6,
                    18,
                    10,
                    true,
                    true,
                    0,
                    WeaponKind::Cannon,
                )
            } else {
                kind.weapon()
            }
        }
    }
}

fn satellite_online(team: u8, index: &ActorIndex, economy: &Economy) -> bool {
    let has_command = index.actors.iter().any(|a| {
        a.team == team && matches!(a.actor, Actor::Building(BuildingKind::CommandCenter))
    });
    let i = team as usize;
    has_command
        && economy.power_prod[i] >= economy.power_use[i]
        && economy.compute_prod[i] >= economy.compute_use[i]
}

fn jammed_penalty(
    pos: (I32F32, I32F32),
    team: u8,
    index: &ActorIndex,
) -> bool {
    for info in &index.actors {
        if info.team == team {
            continue;
        }
        let radius = match info.actor {
            Actor::Unit(UnitKind::EwVehicle) => 9,
            Actor::Building(BuildingKind::EwStation) => 10,
            _ => 0,
        };
        if radius <= 0 {
            continue;
        }
        let dx = info.pos.0 - pos.0;
        let dy = info.pos.1 - pos.1;
        let r = fx(radius);
        if dx * dx + dy * dy <= r * r {
            return true;
        }
    }
    false
}

fn effective_range(
    base: I32F32,
    team: u8,
    pos: (I32F32, I32F32),
    index: &ActorIndex,
    factions: &Factions,
    economy: &Economy,
) -> I32F32 {
    let mut range = base;
    if factions.team[team as usize] == Faction::BlueShield && satellite_online(team, index, economy)
    {
        range = range * fx(120) / fx(100);
    }
    if jammed_penalty(pos, team, index) {
        range = range * fx(75) / fx(100);
    }
    range
}

fn weapon_color(weapon: WeaponKind, faction: Faction) -> Color {
    match weapon {
        WeaponKind::Laser => Color::srgb(0.55, 0.95, 1.0),
        WeaponKind::Cannon => tint(faction.color(), Color::WHITE, 0.35),
        WeaponKind::Missile | WeaponKind::Rocket => Color::srgb(1.0, 0.72, 0.35),
        WeaponKind::Drone | WeaponKind::Rifle => tint(faction.color(), Color::WHITE, 0.5),
    }
}

fn combat_system(
    index: Res<ActorIndex>,
    factions: Res<Factions>,
    economy: Res<Economy>,
    mut attackers: Query<(Entity, &Team, &Pos, &Actor, &mut Cooldown)>,
    mut damage: ResMut<DamageQueue>,
    mut effects: ResMut<Effects>,
    mut sfx: ResMut<SfxQueue>,
) {
    damage.hits.clear();
    for (entity, team, pos, actor, mut cooldown) in &mut attackers {
        let Some(spec) = equipment_weapon(*actor, team.0, &factions) else {
            continue;
        };
        if cooldown.0 > 0 {
            cooldown.0 -= 1;
            continue;
        }
        let range = effective_range(
            spec.range,
            team.0,
            (pos.x, pos.y),
            &index,
            &factions,
            &economy,
        );
        let r2 = range * range;
        let mut best: Option<(I32F32, ActorInfo)> = None;
        for info in &index.actors {
            if info.team == team.0 || info.entity == entity {
                continue;
            }
            let air = matches!(info.actor, Actor::Unit(k) if k.is_air());
            if air && !spec.can_hit_air {
                continue;
            }
            if !air && !spec.can_hit_ground {
                continue;
            }
            let dx = info.pos.0 - pos.x;
            let dy = info.pos.1 - pos.y;
            let d2 = dx * dx + dy * dy;
            if d2 > r2 {
                continue;
            }
            if best.map_or(true, |(bd, _)| d2 < bd) {
                best = Some((d2, *info));
            }
        }
        let Some((_, target)) = best else {
            continue;
        };
        cooldown.0 = spec.cooldown;
        let is_kamikaze = matches!(*actor, Actor::Unit(UnitKind::LoiteringMunition));
        damage.hits.push(Hit {
            target: target.entity,
            damage: spec.damage,
            splash_radius: spec.splash,
            team: team.0,
            attacker: entity,
            self_kill: if is_kamikaze { Some(entity) } else { None },
        });
        let faction = factions.team[team.0 as usize];
        effects.tracers.push(TracerFx {
            from: (pos.x.to_num::<f32>(), pos.y.to_num::<f32>()),
            to: (target.pos.0.to_num::<f32>(), target.pos.1.to_num::<f32>()),
            color: weapon_color(spec.kind, faction),
            ttl: 9,
            weapon: spec.kind,
        });
        match spec.kind {
            WeaponKind::Laser => sfx.push(Sfx::Laser),
            WeaponKind::Cannon => sfx.push(Sfx::Cannon),
            WeaponKind::Missile | WeaponKind::Rocket => sfx.push(Sfx::Missile),
            _ => {}
        }
    }
}

fn armor_percent(actor: Actor) -> i32 {
    match actor {
        Actor::Unit(UnitKind::CompositeMbt) => 65,
        Actor::Unit(UnitKind::SpLaserAa) => 80,
        _ => 100,
    }
}

fn apply_damage_system(
    index: Res<ActorIndex>,
    mut damage: ResMut<DamageQueue>,
    mut health_q: Query<&mut Health>,
) {
    let hits: Vec<Hit> = std::mem::take(&mut damage.hits);
    for hit in hits {
        let target_armor = index
            .actors
            .iter()
            .find(|a| a.entity == hit.target)
            .map(|a| armor_percent(a.actor))
            .unwrap_or(100);
        let dealt = hit.damage * target_armor / 100;
        if let Ok(mut health) = health_q.get_mut(hit.target) {
            health.current = (health.current - dealt).max(0);
        }
        if hit.splash_radius > I32F32::ZERO {
            if let Some(center) = index.actors.iter().find(|a| a.entity == hit.target) {
                let r2 = hit.splash_radius * hit.splash_radius;
                for other in &index.actors {
                    if other.entity == hit.target
                        || other.entity == hit.attacker
                        || other.team == hit.team
                    {
                        continue;
                    }
                    let dx = other.pos.0 - center.pos.0;
                    let dy = other.pos.1 - center.pos.1;
                    if dx * dx + dy * dy > r2 {
                        continue;
                    }
                    let splash_dealt = (hit.damage / 2) * armor_percent(other.actor) / 100;
                    if let Ok(mut health) = health_q.get_mut(other.entity) {
                        health.current = (health.current - splash_dealt).max(0);
                    }
                }
            }
        }
        if let Some(self_entity) = hit.self_kill {
            if let Ok(mut health) = health_q.get_mut(self_entity) {
                health.current = 0;
            }
        }
    }
}

fn cleanup_deaths(
    mut commands: Commands,
    dead: Query<(Entity, &Team, &Pos, &Actor, &Health, Option<&Building>)>,
    mut occupancy: ResMut<Occupancy>,
    factions: Res<Factions>,
    mut economy: ResMut<Economy>,
    mut effects: ResMut<Effects>,
    mut sfx: ResMut<SfxQueue>,
) {
    for (entity, team, pos, actor, health, building) in &dead {
        if health.current > 0 {
            continue;
        }
        if let Some(b) = building {
            for cell in footprint_cells(b.kind, b.cell) {
                occupancy.clear(cell);
            }
            occupancy.clear_entity(entity);
        }
        let enemy_team = 1 - team.0;
        if factions.team[enemy_team as usize] == Faction::RedForge {
            let salvage = (actor.cost() * 20 / 100).max(10);
            economy.credits[enemy_team as usize] += salvage;
        }
        let radius = if actor.is_building() {
            2.5
        } else if matches!(actor, Actor::Unit(UnitKind::LoiteringMunition)) {
            2.0
        } else {
            1.1
        };
        effects.explosions.push(ExplosionFx {
            pos: (pos.x.to_num::<f32>(), pos.y.to_num::<f32>()),
            radius,
            ttl: 22,
            max_ttl: 22,
        });
        sfx.push(Sfx::Explosion);
        if matches!(actor, Actor::Building(BuildingKind::CommandCenter)) {
            sfx.push(Sfx::Alert);
        }
        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// AI opponent
// ---------------------------------------------------------------------------

fn ai_system(
    mut commands: Commands,
    settings: Res<GameSettings>,
    clock: Res<GameClock>,
    battle: Res<Battlefield>,
    occupancy: Res<Occupancy>,
    economy: Res<Economy>,
    queues: Res<Queues>,
    mut state: ResMut<AiState>,
    mut cmd_queue: ResMut<GameCommands>,
    actors: Query<(Entity, &Team, &Actor, &Pos, Option<&MoveGoal>, &Health)>,
    buildings: Query<(Entity, &Team, &Building)>,
) {
    if settings.server_mode != ServerMode::SinglePlayer {
        return;
    }
    let difficulty: Difficulty = settings.difficulty;
    let tick = clock.0;
    let active: Vec<BuildingKind> = buildings
        .iter()
        .filter(|(_, t, b)| t.0 == ENEMY && b.under_construction == 0)
        .map(|(_, _, b)| b.kind)
        .collect();
    let all_buildings: Vec<(BuildingKind, (u16, u16))> = buildings
        .iter()
        .filter(|(_, t, _)| t.0 == ENEMY)
        .map(|(_, _, b)| (b.kind, b.cell))
        .collect();
    let cc_cell = buildings
        .iter()
        .filter(|(_, t, b)| {
            t.0 == ENEMY && b.kind == BuildingKind::CommandCenter && b.under_construction == 0
        })
        .map(|(_, _, b)| b.cell)
        .min();

    // 1. Deploy MCV.
    if !state.deployed && tick >= 30 {
        if let Some((entity, _, _, _, _, _)) = actors.iter().find(|(_, team, actor, _, _, health)| {
            team.0 == ENEMY
                && matches!(actor, Actor::Unit(UnitKind::Mcv))
                && health.current > 0
        }) {
            let _ = entity;
            cmd_queue.push(Cmd::Deploy { team: ENEMY });
            state.deployed = true;
        }
    }

    // 2. Construct buildings.
    if let Some(cc) = cc_cell {
        let build_interval = difficulty.build_interval();
        if tick % build_interval == 0 && tick > build_interval {
            let any_under_construction = buildings
                .iter()
                .any(|(_, t, b)| t.0 == ENEMY && b.under_construction > 0);
            if !any_under_construction {
                let kind = AI_BUILD_ORDER[state.build_index % AI_BUILD_ORDER.len()];
                if building_requirements_met(kind, &active)
                    && economy.credits[ENEMY as usize] >= kind.cost()
                {
                    if let Some(cell) = find_placement_cell_around(
                        &battle,
                        &occupancy,
                        kind,
                        cc,
                        &all_buildings,
                    ) {
                        cmd_queue.push(Cmd::PlaceBuilding {
                            team: ENEMY,
                            kind,
                            cell,
                        });
                        state.build_index += 1;
                    }
                }
            }
        }
    }

    // 3. Train units.
    if tick % difficulty.train_interval() == 0 && economy.credits[ENEMY as usize] > 450 {
        let total = AI_TRAIN_ORDER.len();
        for offset in 0..total {
            let unit = AI_TRAIN_ORDER[(state.prod_cursor + offset) % total];
            let Some(producer) = unit.producer() else {
                continue;
            };
            if !unit_requirements_met(unit, &active) {
                continue;
            }
            if queues.len(ENEMY, producer) >= 4 {
                continue;
            }
            let pending = queues.pending_compute(ENEMY);
            if economy.compute_use[ENEMY as usize] + pending + unit.compute_cost()
                > economy.compute_prod[ENEMY as usize]
            {
                continue;
            }
            if economy.credits[ENEMY as usize] < unit.cost() {
                continue;
            }
            cmd_queue.push(Cmd::Train {
                team: ENEMY,
                unit,
            });
            state.prod_cursor = (state.prod_cursor + offset + 1) % total;
            break;
        }
    }

    // 4. Attack waves.
    let first_wave = difficulty.first_wave_tick();
    if tick > first_wave && (tick - first_wave) % difficulty.wave_interval() == 0 {
        let attackers: Vec<Entity> = actors
            .iter()
            .filter(|(_, team, actor, _, _, health)| {
                team.0 == ENEMY
                    && health.current > 0
                    && matches!(actor, Actor::Unit(k) if k.is_combat())
            })
            .map(|(e, _, _, _, _, _)| e)
            .collect();
        if attackers.len() >= difficulty.wave_min_units() {
            let target_cell = buildings
                .iter()
                .filter(|(_, t, b)| {
                    t.0 == PLAYER && b.kind == BuildingKind::CommandCenter && b.under_construction == 0
                })
                .map(|(_, _, b)| b.cell)
                .min()
                .or_else(|| {
                    actors
                        .iter()
                        .find(|(_, team, actor, _, _, health)| {
                            team.0 == PLAYER
                                && matches!(actor, Actor::Unit(UnitKind::Mcv))
                                && health.current > 0
                        })
                        .and_then(|(_, _, _, pos, _, _)| world_to_cell(pos.x, pos.y))
                });
            if let Some(cell) = target_cell {
                let goal = nearest_open_cell(&battle.terrain, cell);
                for entity in attackers {
                    commands.entity(entity).insert(MoveGoal { cell: goal });
                }
            }
        }
    }

    // 5. Defend the base.
    if tick % 60 == 0 {
        if let Some(cc) = cc_cell {
            let ccpos = building_center_pos(BuildingKind::CommandCenter, cc);
            let intruder: Option<(u16, u16)> = actors
                .iter()
                .filter(|(_, team, _, pos, _, health)| {
                    if team.0 != PLAYER || health.current <= 0 {
                        return false;
                    }
                    let dx = pos.x - ccpos.0;
                    let dy = pos.y - ccpos.1;
                    dx * dx + dy * dy <= fx(14) * fx(14)
                })
                .find_map(|(_, _, _, pos, _, _)| world_to_cell(pos.x, pos.y));
            if let Some(cell) = intruder {
                let target_cell = nearest_open_cell(&battle.terrain, cell);
                for (entity, team, actor, _pos, current_goal, health) in &actors {
                    if team.0 == ENEMY
                        && health.current > 0
                        && matches!(actor, Actor::Unit(k) if k.is_combat())
                        && current_goal.is_none()
                    {
                        commands.entity(entity).insert(MoveGoal { cell: target_cell });
                    }
                }
            }
        }
    }
}

fn game_over_system(
    clock: Res<GameClock>,
    local_team: Res<LocalTeam>,
    actors: Query<(&Team, &Actor, &Health)>,
    mut result: ResMut<GameResult>,
    mut next: ResMut<NextState<GamePhase>>,
    mut sfx: ResMut<SfxQueue>,
) {
    if clock.0 % 30 != 0 || result.winner.is_some() {
        return;
    }
    let mut alive = [false; 2];
    for (team, actor, health) in &actors {
        if health.current <= 0 {
            continue;
        }
        if matches!(
            actor,
            Actor::Unit(UnitKind::Mcv) | Actor::Building(BuildingKind::CommandCenter)
        ) {
            alive[team.0 as usize] = true;
        }
    }
    if alive[0] && alive[1] {
        return;
    }
    let winner = if alive[0] && !alive[1] {
        PLAYER
    } else if alive[1] && !alive[0] {
        ENEMY
    } else {
        1 - local_team.0
    };
    let sound = if winner == local_team.0 {
        Sfx::Victory
    } else {
        Sfx::Defeat
    };
    result.winner = Some(winner);
    sfx.push(sound);
    next.set(GamePhase::GameOver);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_respects_base_radius_and_occupancy() {
        let battle = Battlefield::from_map(0);
        let occupancy = Occupancy::new();
        let cc = (9, 19);
        let team = vec![(BuildingKind::CommandCenter, cc)];
        assert!(placement_valid(
            &battle,
            &occupancy,
            BuildingKind::PowerPlant,
            (13, 19),
            &team
        ));
        assert!(!placement_valid(
            &battle,
            &occupancy,
            BuildingKind::PowerPlant,
            (45, 19),
            &team
        ));
        let mut blocked = Occupancy::new();
        blocked.set((13, 19), Entity::from_bits(1));
        assert!(!placement_valid(
            &battle,
            &blocked,
            BuildingKind::PowerPlant,
            (13, 19),
            &team
        ));
    }

    #[test]
    fn find_placement_cell_returns_valid_cell_near_command_center() {
        let battle = Battlefield::from_map(1);
        let occupancy = Occupancy::new();
        let cc = (11, 19);
        let team = vec![(BuildingKind::CommandCenter, cc)];
        let cell = find_placement_cell_around(
            &battle,
            &occupancy,
            BuildingKind::PowerPlant,
            cc,
            &team,
        )
        .expect("a nearby valid cell must exist");
        assert!(placement_valid(
            &battle,
            &occupancy,
            BuildingKind::PowerPlant,
            cell,
            &team
        ));
    }

    #[test]
    fn economy_spending_is_exact() {
        let mut economy = Economy::fresh();
        assert!(economy.spend(PLAYER, 300));
        assert_eq!(economy.credits[PLAYER as usize], 2700);
        assert!(!economy.spend(PLAYER, 99999));
        assert_eq!(economy.credits[PLAYER as usize], 2700);
    }

    #[test]
    fn faction_bonus_is_asymmetric() {
        let factions = Factions::from_player(Faction::BlueShield);
        assert_eq!(factions.team[0], Faction::BlueShield);
        assert_eq!(factions.team[1], Faction::RedForge);
        let index = ActorIndex {
            actors: vec![ActorInfo {
                entity: Entity::from_bits(7),
                team: PLAYER,
                pos: (fx(10), fx(10)),
                actor: Actor::Building(BuildingKind::CommandCenter),
            }],
        };
        let mut economy = Economy::fresh();
        economy.power_prod = [80, 0];
        economy.compute_prod = [20, 0];
        assert!(satellite_online(PLAYER, &index, &economy));
        let base = fx(5);
        let boosted = effective_range(base, PLAYER, (fx(10), fx(10)), &index, &factions, &economy);
        assert_eq!(boosted, fx(6));
    }

    #[test]
    fn entering_playing_spawns_two_mcvs_and_ticks() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.add_plugins(GamePlugin);
        app.world_mut()
            .resource_mut::<NextState<GamePhase>>()
            .set(GamePhase::Playing);
        app.update();
        let world = app.world_mut();
        let mut query = world.query::<&Actor>();
        let mcvs = query
            .iter(world)
            .filter(|actor| matches!(actor, Actor::Unit(UnitKind::Mcv)))
            .count();
        assert_eq!(mcvs, 2, "both teams should start with an MCV");
        for _ in 0..10 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert!(app.world().resource::<GameClock>().0 >= 10);
    }

    fn run_fixed(app: &mut App, ticks: usize) {
        for _ in 0..ticks {
            app.world_mut().run_schedule(FixedUpdate);
        }
    }

    #[test]
    fn deploy_build_and_train_end_to_end() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.add_plugins(GamePlugin);
        app.world_mut()
            .resource_mut::<NextState<GamePhase>>()
            .set(GamePhase::Playing);
        app.update();

        let has_mcv = {
            let world = app.world_mut();
            let mut q = world.query::<(&Actor, &Team)>();
            q.iter(world).any(|(actor, team)| {
                team.0 == PLAYER && matches!(actor, Actor::Unit(UnitKind::Mcv))
            })
        };
        assert!(has_mcv, "player MCV");
        app.world_mut()
            .resource_mut::<GameCommands>()
            .push(Cmd::Deploy { team: PLAYER });
        run_fixed(&mut app, 2);

        let (cc_cell, cc_entity) = {
            let world = app.world_mut();
            let mut q = world.query::<(Entity, &Building, &Team)>();
            q.iter(world)
                .find(|(_, b, t)| t.0 == PLAYER && b.kind == BuildingKind::CommandCenter)
                .map(|(e, b, _)| (b.cell, e))
                .expect("command center after deploy")
        };
        let _ = cc_entity;
        let credits_before = app.world().resource::<Economy>().credits[PLAYER as usize];

        let power_cell = {
            let battle = app.world().resource::<Battlefield>();
            let occ = app.world().resource::<Occupancy>();
            find_placement_cell_around(
                battle,
                occ,
                BuildingKind::PowerPlant,
                cc_cell,
                &[(BuildingKind::CommandCenter, cc_cell)],
            )
            .expect("power plant cell")
        };
        app.world_mut()
            .resource_mut::<GameCommands>()
            .push(Cmd::PlaceBuilding {
                team: PLAYER,
                kind: BuildingKind::PowerPlant,
                cell: power_cell,
            });
        run_fixed(&mut app, 2);
        let credits_after_power = app.world().resource::<Economy>().credits[PLAYER as usize];
        assert_eq!(credits_after_power, credits_before - BuildingKind::PowerPlant.cost());
        run_fixed(&mut app, BuildingKind::PowerPlant.build_ticks() as usize + 3);

        let arms_cell = {
            let battle = app.world().resource::<Battlefield>();
            let occ = app.world().resource::<Occupancy>();
            find_placement_cell_around(
                battle,
                occ,
                BuildingKind::ArmsFactory,
                cc_cell,
                &[
                    (BuildingKind::CommandCenter, cc_cell),
                    (BuildingKind::PowerPlant, power_cell),
                ],
            )
            .expect("arms factory cell")
        };
        app.world_mut()
            .resource_mut::<GameCommands>()
            .push(Cmd::PlaceBuilding {
                team: PLAYER,
                kind: BuildingKind::ArmsFactory,
                cell: arms_cell,
            });
        run_fixed(&mut app, BuildingKind::ArmsFactory.build_ticks() as usize + 5);

        app.world_mut().resource_mut::<GameCommands>().push(Cmd::Train {
            team: PLAYER,
            unit: UnitKind::ExoSquad,
        });
        run_fixed(&mut app, UnitKind::ExoSquad.build_ticks() as usize + 10);
        let exo_count = {
            let world = app.world_mut();
            let mut q = world.query::<(&Actor, &Team)>();
            q.iter(world)
                .filter(|(actor, team)| {
                    team.0 == PLAYER && matches!(actor, Actor::Unit(UnitKind::ExoSquad))
                })
                .count()
        };
        assert!(exo_count >= 1, "trained Exo Squad should be spawned");
    }

    #[test]
    fn move_command_uses_unit_ids() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.add_plugins(GamePlugin);
        app.world_mut()
            .resource_mut::<NextState<GamePhase>>()
            .set(GamePhase::Playing);
        app.update();
        let mcv_id = {
            let world = app.world_mut();
            let mut q = world.query::<(&Actor, &Team, &UnitId)>();
            q.iter(world)
                .find(|(actor, team, _)| {
                    team.0 == PLAYER && matches!(actor, Actor::Unit(UnitKind::Mcv))
                })
                .map(|(_, _, id)| id.0)
                .expect("player MCV id")
        };
        app.world_mut()
            .resource_mut::<GameCommands>()
            .push(Cmd::Move {
                team: PLAYER,
                units: vec![mcv_id],
                cell: (20, 20),
            });
        run_fixed(&mut app, 2);
        let has_goal = {
            let world = app.world_mut();
            let mut q = world.query::<(&Team, &UnitId, Option<&MoveGoal>)>();
            q.iter(world)
                .any(|(team, id, goal)| team.0 == PLAYER && id.0 == mcv_id && goal.is_some())
        };
        assert!(has_goal, "MCV should receive a move goal from Cmd::Move");
    }

    #[test]
    fn difficulty_and_speed_apply_on_setup() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.add_plugins(GamePlugin);
        {
            let mut settings = app.world_mut().resource_mut::<GameSettings>();
            settings.difficulty = Difficulty::Hard;
            settings.game_speed = crate::settings::GameSpeed::Fast;
        }
        app.world_mut()
            .resource_mut::<NextState<GamePhase>>()
            .set(GamePhase::Playing);
        app.update();
        assert_eq!(
            app.world().resource::<Economy>().credits[ENEMY as usize],
            Difficulty::Hard.ai_credits()
        );
        let timestep = app.world().resource::<Time<Fixed>>().timestep();
        let expected = 1.0 / (64.0 * 1.5);
        assert!((timestep.as_secs_f64() - expected).abs() < 1e-6);
    }

    #[test]
    fn production_queue_compute_is_counted() {
        let mut queues = Queues::default();
        queues.queues[PLAYER as usize][ProducerKind::Drone.index()].push(QueueItem {
            unit: UnitKind::StealthDrone,
            remaining: 10,
            total: 10,
        });
        assert_eq!(queues.pending_compute(PLAYER), 2);
        assert_eq!(queues.pending_compute(ENEMY), 0);
    }
}
