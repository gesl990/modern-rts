//! 底层模拟与流场寻路模块。
//!
//! 负责地形资源初始化、默认战场生成、基于 BFS 的流场寻路、
//! 单位移动/减速/分离避障，以及固定时间步计数器 `GameTick`。
//! 所有玩法计算只使用 `I32F32` 定点数与整数。

mod flowfield;
mod movement;

use std::collections::HashMap;

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::shared::{
    BattlefieldConfig, GameTick, GridCell, MoveGoal, MoveSpeed, PositionFixed, TeamId,
    TerrainGrid, UnitBundle, UnitKind, VelocityFixed,
};

pub use flowfield::{FlowField, FlowMode, UNREACHABLE};
pub use movement::{
    resolve_separation, step_agent, MoveAgent, StepOutcome, ARRIVE_RADIUS, MIN_SEPARATION,
};

/// 底层模拟插件：注入 `TerrainGrid`，生成默认战场，并在 `FixedUpdate` 驱动寻路移动。
pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        let config = app.world().resource::<BattlefieldConfig>().clone();
        let terrain = TerrainGrid::generate(&config);
        app.insert_resource(terrain)
            .init_resource::<FlowFieldCache>()
            .init_resource::<GameTick>()
            .add_systems(Startup, spawn_default_units)
            .add_systems(FixedUpdate, (advance_game_tick, move_units).chain());
    }
}

/// 按目标格缓存的流场表：同一目标格只做一次 BFS。
#[derive(Resource, Default)]
pub struct FlowFieldCache {
    ground: HashMap<GridCell, FlowField>,
    air: HashMap<GridCell, FlowField>,
}

impl FlowFieldCache {
    /// 取得目标格流场；命中缓存直接复用，否则计算并缓存。
    pub fn field(&mut self, terrain: &TerrainGrid, goal: GridCell, mode: FlowMode) -> &FlowField {
        let map = match mode {
            FlowMode::Ground => &mut self.ground,
            FlowMode::Air => &mut self.air,
        };
        map.entry(goal)
            .or_insert_with(|| FlowField::compute(terrain, goal, mode))
    }

    pub fn cached_field_count(&self) -> usize {
        self.ground.len() + self.air.len()
    }
}

/// 默认战场单位出生配置。
struct SpawnSpec {
    kind: UnitKind,
    team: TeamId,
    x: i32,
    y: i32,
    goal: Option<GridCell>,
}

/// 蓝方与红方的默认初始部署。
const DEFAULT_SPAWNS: &[SpawnSpec] = &[
    // 蓝方
    SpawnSpec { kind: UnitKind::CommandPost, team: TeamId::BLUE, x: 6, y: 6, goal: None },
    SpawnSpec { kind: UnitKind::ReconDrone, team: TeamId::BLUE, x: 16, y: 10, goal: Some(GridCell::new(40, 20)) },
    SpawnSpec { kind: UnitKind::ReconDrone, team: TeamId::BLUE, x: 16, y: 14, goal: Some(GridCell::new(43, 25)) },
    SpawnSpec { kind: UnitKind::Jammer, team: TeamId::BLUE, x: 42, y: 23, goal: None },
    SpawnSpec { kind: UnitKind::SamSite, team: TeamId::BLUE, x: 10, y: 8, goal: None },
    SpawnSpec { kind: UnitKind::CuasTurret, team: TeamId::BLUE, x: 14, y: 6, goal: None },
    // 红方
    SpawnSpec { kind: UnitKind::CommandPost, team: TeamId::RED, x: 72, y: 38, goal: None },
    SpawnSpec { kind: UnitKind::Radar, team: TeamId::RED, x: 56, y: 30, goal: None },
    SpawnSpec { kind: UnitKind::SamSite, team: TeamId::RED, x: 50, y: 22, goal: None },
    SpawnSpec { kind: UnitKind::SamSite, team: TeamId::RED, x: 56, y: 18, goal: None },
    SpawnSpec { kind: UnitKind::CuasTurret, team: TeamId::RED, x: 48, y: 28, goal: None },
    SpawnSpec { kind: UnitKind::CuasTurret, team: TeamId::RED, x: 52, y: 24, goal: None },
    SpawnSpec { kind: UnitKind::Jammer, team: TeamId::RED, x: 62, y: 34, goal: None },
    SpawnSpec { kind: UnitKind::ReconDrone, team: TeamId::RED, x: 50, y: 34, goal: Some(GridCell::new(26, 20)) },
];

/// 在目标格周围按环形搜索最近的非阻挡格（确定顺序）。
pub fn find_nearest_open_cell(terrain: &TerrainGrid, target: GridCell) -> Option<GridCell> {
    if terrain.in_bounds(target) && !terrain.is_blocked(target) {
        return Some(target);
    }
    let max_radius = terrain.cols.max(terrain.rows) as i32 + 1;
    for radius in 1..=max_radius {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let x = target.x as i32 + dx;
                let y = target.y as i32 + dy;
                if x < 0 || y < 0 {
                    continue;
                }
                let x = x as u32;
                let y = y as u32;
                if x >= terrain.cols || y >= terrain.rows {
                    continue;
                }
                let cell = GridCell::new(x as u16, y as u16);
                if !terrain.is_blocked(cell) {
                    return Some(cell);
                }
            }
        }
    }
    None
}

/// 出生位置解析：出生格被阻挡时改用最近非阻挡格中心。
pub fn resolve_spawn_position(
    pos: PositionFixed,
    config: &BattlefieldConfig,
    terrain: &TerrainGrid,
) -> PositionFixed {
    let Some(cell) = config.world_to_cell(pos) else {
        return config.clamp_world(pos);
    };
    if !terrain.is_blocked(cell) {
        return pos;
    }
    match find_nearest_open_cell(terrain, cell) {
        Some(open) => config.cell_center(open),
        None => config.clamp_world(pos),
    }
}

fn spawn_default_units(
    mut commands: Commands,
    config: Res<BattlefieldConfig>,
    terrain: Res<TerrainGrid>,
) {
    for spec in DEFAULT_SPAWNS {
        let raw = PositionFixed::from_ints(spec.x, spec.y);
        let pos = resolve_spawn_position(raw, &config, &terrain);
        let mut entity = commands.spawn(UnitBundle::new(spec.kind, spec.team, pos));
        if let Some(cell) = spec.goal {
            entity.insert(MoveGoal { cell });
        }
    }
}

fn advance_game_tick(mut tick: ResMut<GameTick>) {
    tick.0 = tick.0.wrapping_add(1);
}

struct UnitSnapshot {
    entity: Entity,
    air: bool,
    speed: I32F32,
    goal: Option<GridCell>,
    old_pos: PositionFixed,
}

fn move_units(
    mut commands: Commands,
    config: Res<BattlefieldConfig>,
    terrain: Res<TerrainGrid>,
    mut cache: ResMut<FlowFieldCache>,
    mut query: Query<(
        Entity,
        &UnitKind,
        &mut PositionFixed,
        &mut VelocityFixed,
        &MoveSpeed,
        Option<&MoveGoal>,
    )>,
) {
    let mut snapshots: Vec<UnitSnapshot> = query
        .iter()
        .map(|(entity, kind, pos, _velocity, speed, goal)| UnitSnapshot {
            entity,
            air: kind.is_air(),
            speed: speed.0,
            goal: goal.map(|goal| goal.cell),
            old_pos: *pos,
        })
        .collect();
    snapshots.sort_by_key(|snap| snap.entity.to_bits());

    let mut arrived: Vec<Entity> = Vec::new();
    let mut idle: Vec<Entity> = Vec::new();
    let mut moved: Vec<(Entity, PositionFixed, MoveAgent)> = Vec::new();

    for snap in &snapshots {
        let Some(goal) = snap.goal else {
            idle.push(snap.entity);
            continue;
        };
        let mode = FlowMode::for_unit(snap.air);
        let outcome = {
            let field = cache.field(&terrain, goal, mode);
            step_agent(
                snap.old_pos,
                snap.speed,
                goal,
                snap.air,
                field,
                &terrain,
                &config,
            )
        };
        match outcome {
            StepOutcome::Arrived => arrived.push(snap.entity),
            StepOutcome::Moved { pos, .. } => moved.push((
                snap.entity,
                snap.old_pos,
                MoveAgent {
                    pos,
                    speed: snap.speed,
                    goal,
                    air: snap.air,
                },
            )),
        }
    }

    for entity in idle {
        if let Ok((_, _, _, mut velocity, _, _)) = query.get_mut(entity) {
            if *velocity != VelocityFixed::ZERO {
                *velocity = VelocityFixed::ZERO;
            }
        }
    }

    for entity in arrived {
        if let Ok((_, _, _, mut velocity, _, _)) = query.get_mut(entity) {
            *velocity = VelocityFixed::ZERO;
        }
        commands.entity(entity).remove::<MoveGoal>();
    }

    let mut agents: Vec<MoveAgent> = moved.iter().map(|(_, _, agent)| *agent).collect();
    resolve_separation(&mut agents, &terrain, &config);
    for ((entity, old_pos, _), agent) in moved.iter().zip(agents.iter()) {
        if let Ok((_, _, mut pos, mut velocity, _, _)) = query.get_mut(*entity) {
            *pos = agent.pos;
            *velocity = VelocityFixed::new(agent.pos.x - old_pos.x, agent.pos.y - old_pos.y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{TerrainKind, VelocityFixed};

    fn terrain_of(cols: u32, rows: u32) -> TerrainGrid {
        TerrainGrid {
            cols,
            rows,
            cells: vec![TerrainKind::Open; (cols * rows) as usize],
        }
    }

    #[test]
    fn nearest_open_cell_skips_blocked_area() {
        let mut terrain = terrain_of(10, 10);
        for y in 3..=5 {
            for x in 3..=5 {
                terrain.set(GridCell::new(x, y), TerrainKind::Rock);
            }
        }
        let found = find_nearest_open_cell(&terrain, GridCell::new(4, 4)).unwrap();
        assert!(!terrain.is_blocked(found));
        assert_eq!(found, GridCell::new(2, 2));

        // 本身开放时直接返回原格。
        assert_eq!(
            find_nearest_open_cell(&terrain, GridCell::new(8, 8)),
            Some(GridCell::new(8, 8))
        );
    }

    #[test]
    fn spawn_position_falls_back_to_open_cell_center() {
        let config = BattlefieldConfig::new(12, 12, I32F32::from_num(1));
        let mut terrain = terrain_of(12, 12);
        terrain.set(GridCell::new(6, 6), TerrainKind::Water);
        let raw = PositionFixed::from_ints(6, 6);
        let pos = resolve_spawn_position(raw, &config, &terrain);
        assert_eq!(pos, config.cell_center(GridCell::new(5, 5)));

        // 未阻挡时保持原始坐标。
        let open = PositionFixed::from_ints(2, 2);
        assert_eq!(resolve_spawn_position(open, &config, &terrain), open);
    }

    #[test]
    fn flow_field_cache_reuses_field_per_goal_and_mode() {
        let mut terrain = terrain_of(20, 20);
        let mut cache = FlowFieldCache::default();
        let goal = GridCell::new(10, 10);
        let first_ptr = cache.field(&terrain, goal, FlowMode::Ground) as *const FlowField;
        let second_ptr = cache.field(&terrain, goal, FlowMode::Ground) as *const FlowField;
        assert_eq!(first_ptr, second_ptr);
        let air_ptr = cache.field(&terrain, goal, FlowMode::Air) as *const FlowField;
        assert_ne!(first_ptr, air_ptr);
        cache.field(&terrain, GridCell::new(5, 5), FlowMode::Ground);
        assert_eq!(cache.cached_field_count(), 3);

        terrain.set(GridCell::new(6, 6), TerrainKind::Rock);
        let _ = cache.field(&terrain, goal, FlowMode::Ground);
        assert_eq!(cache.cached_field_count(), 3);
    }

    #[test]
    fn plugin_startup_spawns_units_and_fixed_update_moves_drones() {
        let mut app = App::new();
        app.init_resource::<BattlefieldConfig>();
        app.add_plugins(SimPlugin);
        app.world_mut().run_schedule(Startup);

        let world = app.world_mut();
        let drone_count = world
            .query::<(&UnitKind, &MoveGoal)>()
            .iter(world)
            .filter(|(kind, _)| **kind == UnitKind::ReconDrone)
            .count();
        assert_eq!(drone_count, 3, "应有 3 架带 MoveGoal 的侦察无人机");
        let total = world.query::<&UnitKind>().iter(world).count();
        assert_eq!(total, DEFAULT_SPAWNS.len());

        let blue_drone_start = world
            .query::<(&UnitKind, &TeamId, &PositionFixed)>()
            .iter(world)
            .find(|(kind, team, pos)| {
                **kind == UnitKind::ReconDrone && **team == TeamId::BLUE && pos.x == I32F32::from_num(16)
            })
            .map(|(_, _, pos)| *pos)
            .expect("蓝方侦察无人机应存在");

        for _ in 0..20 {
            app.world_mut().run_schedule(FixedUpdate);
        }

        let world = app.world_mut();
        assert_eq!(world.resource::<GameTick>().0, 20);

        let blue_drone_now = world
            .query::<(&UnitKind, &TeamId, &PositionFixed, &VelocityFixed)>()
            .iter(world)
            .find(|(kind, team, pos, _)| {
                **kind == UnitKind::ReconDrone
                    && **team == TeamId::BLUE
                    && (pos.x - blue_drone_start.x).abs() > I32F32::ZERO
            })
            .map(|(_, _, pos, vel)| (*pos, *vel))
            .expect("蓝方侦察无人机应在 20 tick 内移动");
        assert!(blue_drone_now.0.x > blue_drone_start.x, "应向目标（右侧）推进");
        assert!(blue_drone_now.1 != VelocityFixed::ZERO, "移动单位应写入非零速度");
    }
}
