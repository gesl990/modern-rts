//! 单位移动、到达判定与确定性分离避障（纯函数，全部定点运算）。

use fixed::types::I32F32;

use crate::shared::{
    BattlefieldConfig, GridCell, PositionFixed, TerrainGrid, VelocityFixed,
};

use super::flowfield::FlowField;

/// 到达判定半径：0.35 世界单位（定点位表示）。
pub const ARRIVE_RADIUS: I32F32 = I32F32::from_bits(1_503_238_554);

/// 单位间最小分离距离：0.55 世界单位（定点位表示）。
pub const MIN_SEPARATION: I32F32 = I32F32::from_bits(2_362_232_012);

/// 单个移动单位在 tick 内的纯状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveAgent {
    pub pos: PositionFixed,
    pub speed: I32F32,
    pub goal: GridCell,
    pub air: bool,
}

/// 单个单位一次移动计算的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepOutcome {
    /// 已到达目标附近 / 目标格，或无法继续推进：调用方应移除 `MoveGoal` 并归零速度。
    Arrived,
    /// 继续移动；`velocity` 为本 tick 位移（世界单位 / tick）。
    Moved {
        pos: PositionFixed,
        velocity: VelocityFixed,
    },
}

/// 计算单位朝向目标的一步移动，不包含单位间分离。
pub fn step_agent(
    pos: PositionFixed,
    speed: I32F32,
    goal: GridCell,
    air: bool,
    field: &FlowField,
    terrain: &TerrainGrid,
    config: &BattlefieldConfig,
) -> StepOutcome {
    let target = config.cell_center(goal);
    if pos.distance(target) <= ARRIVE_RADIUS {
        return StepOutcome::Arrived;
    }
    let current_cell = config.world_to_cell(pos);
    if current_cell == Some(goal) {
        return StepOutcome::Arrived;
    }
    if speed <= I32F32::ZERO {
        return StepOutcome::Moved {
            pos,
            velocity: VelocityFixed::ZERO,
        };
    }

    let dir = match current_cell {
        Some(cell) => field.direction_at(cell),
        None => PositionFixed::ZERO,
    };
    if dir == PositionFixed::ZERO {
        // 不可达或已处于流场零向量格：停止推进并按到达处理。
        return StepOutcome::Arrived;
    }

    let multiplier = if air {
        I32F32::from_num(1)
    } else {
        current_cell
            .map(|cell| terrain.get(cell).speed_multiplier())
            .unwrap_or(I32F32::from_num(1))
    };
    let max_step = speed * multiplier;
    let to_target = PositionFixed {
        x: target.x - pos.x,
        y: target.y - pos.y,
    };
    let remaining = to_target.length();
    let step = max_step.min(remaining);
    let next = config.clamp_world(PositionFixed {
        x: pos.x + dir.x * step,
        y: pos.y + dir.y * step,
    });
    let velocity = VelocityFixed::new(next.x - pos.x, next.y - pos.y);
    StepOutcome::Moved {
        pos: next,
        velocity,
    }
}

/// 对一组已移动的单位做确定性两两分离，避免重叠；结果写回各自的 `pos`。
///
/// 顺序敏感：调用方必须按实体编号升序传入，保证跨平台结果一致。
/// 地面单位被推开时若落入阻挡格或越界，则保留推开前的位置。
pub fn resolve_separation(
    agents: &mut [MoveAgent],
    terrain: &TerrainGrid,
    config: &BattlefieldConfig,
) {
    let half = I32F32::from_num(1) / I32F32::from_num(2);
    for i in 0..agents.len() {
        for j in (i + 1)..agents.len() {
            let a = agents[i];
            let b = agents[j];
            let dx = b.pos.x - a.pos.x;
            let dy = b.pos.y - a.pos.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist >= MIN_SEPARATION {
                continue;
            }
            let (ux, uy) = if dist > I32F32::ZERO {
                (dx / dist, dy / dist)
            } else {
                // 完全重合时按索引顺序给出确定性方向。
                (I32F32::from_num(1), I32F32::ZERO)
            };
            let push = (MIN_SEPARATION - dist) * half;
            let a_new = config.clamp_world(PositionFixed {
                x: a.pos.x - ux * push,
                y: a.pos.y - uy * push,
            });
            let b_new = config.clamp_world(PositionFixed {
                x: b.pos.x + ux * push,
                y: b.pos.y + uy * push,
            });
            if is_valid_position(a_new, a.air, terrain, config) {
                agents[i].pos = a_new;
            }
            if is_valid_position(b_new, b.air, terrain, config) {
                agents[j].pos = b_new;
            }
        }
    }
}

fn is_valid_position(
    pos: PositionFixed,
    air: bool,
    terrain: &TerrainGrid,
    config: &BattlefieldConfig,
) -> bool {
    match config.world_to_cell(pos) {
        Some(cell) => air || !terrain.is_blocked(cell),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{GridCell, TerrainKind};
    use crate::sim::flowfield::FlowMode;

    fn config() -> BattlefieldConfig {
        BattlefieldConfig::new(40, 30, I32F32::from_num(1))
    }

    fn flat_terrain(cols: u32, rows: u32) -> TerrainGrid {
        TerrainGrid {
            cols,
            rows,
            cells: vec![TerrainKind::Open; (cols * rows) as usize],
        }
    }

    fn drone_speed() -> I32F32 {
        I32F32::from_num(12) / I32F32::from_num(64)
    }

    /// 单位在若干 tick 后位置变化：返回 (新位置, 是否到达)。
    fn run_ticks(
        start: PositionFixed,
        goal: GridCell,
        air: bool,
        field: &FlowField,
        terrain: &TerrainGrid,
        config: &BattlefieldConfig,
        ticks: u32,
    ) -> (PositionFixed, bool) {
        let mut pos = start;
        for _ in 0..ticks {
            match step_agent(pos, drone_speed(), goal, air, field, terrain, config) {
                StepOutcome::Arrived => return (pos, true),
                StepOutcome::Moved { pos: next, .. } => pos = next,
            }
        }
        (pos, false)
    }

    #[test]
    fn movement_brings_unit_closer_to_goal_and_arrives() {
        let config = config();
        let terrain = flat_terrain(config.cols, config.rows);
        let goal = GridCell::new(30, 12);
        let field = FlowField::compute(&terrain, goal, FlowMode::Air);
        let start = PositionFixed::from_ints(5, 5);
        let target = config.cell_center(goal);

        let before = start.distance(target);
        let (after, arrived) = run_ticks(start, goal, true, &field, &terrain, &config, 1);
        assert!(!arrived);
        assert!(after.distance(target) < before, "移动后应更靠近目标");

        let (final_pos, arrived) = run_ticks(start, goal, true, &field, &terrain, &config, 600);
        assert!(arrived, "足够多 tick 后应抵达目标");
        let end_cell = config.world_to_cell(final_pos).unwrap();
        assert_eq!(end_cell, goal);
    }

    #[test]
    fn ground_unit_cannot_enter_blocked_cells() {
        let config = config();
        let mut terrain = flat_terrain(config.cols, config.rows);
        for y in 0..config.rows as u16 {
            if y != 29 {
                terrain.set(GridCell::new(20, y), TerrainKind::Rock);
            }
        }
        let goal = GridCell::new(28, 5);
        let field = FlowField::compute(&terrain, goal, FlowMode::Ground);
        let start = PositionFixed::from_ints(5, 5);

        let mut pos = start;
        let mut arrived = false;
        for _ in 0..2000 {
            match step_agent(pos, drone_speed(), goal, false, &field, &terrain, &config) {
                StepOutcome::Arrived => {
                    arrived = true;
                    break;
                }
                StepOutcome::Moved { pos: next, .. } => {
                    pos = next;
                    let cell = config.world_to_cell(pos).expect("位置应在战场内");
                    assert!(
                        !terrain.is_blocked(cell),
                        "地面单位不得进入阻挡格 {:?}",
                        cell
                    );
                }
            }
        }
        assert!(arrived, "绕行后应抵达目标");
    }

    #[test]
    fn high_ground_slows_ground_unit_but_not_air_unit() {
        let config = config();
        let mut terrain = flat_terrain(config.cols, config.rows);
        for x in 0..config.cols as u16 {
            terrain.set(GridCell::new(x, 5), TerrainKind::HighGround);
        }
        let goal = GridCell::new(20, 5);
        let start = config.cell_center(GridCell::new(5, 5));
        let ground_field = FlowField::compute(&terrain, goal, FlowMode::Ground);
        let air_field = FlowField::compute(&terrain, goal, FlowMode::Air);

        let ground = step_agent(
            start,
            drone_speed(),
            goal,
            false,
            &ground_field,
            &terrain,
            &config,
        );
        let air = step_agent(
            start,
            drone_speed(),
            goal,
            true,
            &air_field,
            &terrain,
            &config,
        );
        let ground_speed = match ground {
            StepOutcome::Moved { velocity, .. } => velocity.speed(),
            StepOutcome::Arrived => panic!("不应立即到达"),
        };
        let air_speed = match air {
            StepOutcome::Moved { velocity, .. } => velocity.speed(),
            StepOutcome::Arrived => panic!("不应立即到达"),
        };
        assert!(ground_speed < air_speed);
        assert!(ground_speed <= drone_speed());
    }

    #[test]
    fn stationary_unit_without_speed_does_not_move() {
        let config = config();
        let terrain = flat_terrain(config.cols, config.rows);
        let goal = GridCell::new(10, 10);
        let field = FlowField::compute(&terrain, goal, FlowMode::Ground);
        let start = PositionFixed::from_ints(2, 2);
        let outcome = step_agent(
            start,
            I32F32::ZERO,
            goal,
            false,
            &field,
            &terrain,
            &config,
        );
        match outcome {
            StepOutcome::Moved { pos, velocity } => {
                assert_eq!(pos, start);
                assert_eq!(velocity, VelocityFixed::ZERO);
            }
            StepOutcome::Arrived => panic!("速度为零但有目标时不应移除目标"),
        }
    }

    #[test]
    fn separation_pushes_overlapping_units_apart() {
        let config = config();
        let terrain = flat_terrain(config.cols, config.rows);
        let base = PositionFixed::from_ints(10, 10);
        let mut agents = vec![
            MoveAgent {
                pos: base,
                speed: drone_speed(),
                goal: GridCell::new(15, 10),
                air: true,
            },
            MoveAgent {
                pos: PositionFixed {
                    x: base.x + I32F32::from_num(1) / I32F32::from_num(10),
                    y: base.y,
                },
                speed: drone_speed(),
                goal: GridCell::new(15, 10),
                air: true,
            },
        ];
        resolve_separation(&mut agents, &terrain, &config);
        let dist = agents[0].pos.distance(agents[1].pos);
        assert!(dist >= MIN_SEPARATION, "分离后距离应不小于最小间距");
        // 按实体顺序：索引小者被推向 -x，索引大者被推向 +x。
        assert!(agents[0].pos.x < base.x);
        assert!(agents[1].pos.x > base.x);
    }
}
