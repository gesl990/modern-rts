//! 纯定点数战斗数学：提前量、探测/干扰半径、确定性相位与命中去哈希。

use bevy::prelude::Entity;
use fixed::types::I32F32;

use crate::shared::components::{GridCell, PositionFixed, TeamId, UnitKind, VelocityFixed};
use crate::shared::resources::BattlefieldConfig;

use crate::combat::{JAMMING_FACTOR_PERCENT_NUM, JAMMING_FACTOR_PERCENT_DEN};

/// 定点数比值构造（仅整数运算）。
pub fn fixed_ratio(numerator: i32, denominator: i32) -> I32F32 {
    I32F32::from_num(numerator) / I32F32::from_num(denominator)
}

/// SplitMix64 确定性混合函数。
pub fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// 由实体 id 推出的确定性相位（`0..interval`）。
pub fn entity_phase(entity: Entity, interval: u64) -> u64 {
    if interval == 0 {
        0
    } else {
        mix64(entity.to_bits()) % interval
    }
}

/// 当前 tick 是否命中该实体的固定相位。
pub fn tick_matches_phase(tick: u64, entity: Entity, interval: u64) -> bool {
    interval > 0 && tick % interval == entity_phase(entity, interval)
}

/// 确定性 0..100 掷骰；相同输入永远得到相同结果。
pub fn deterministic_roll_percent(tick: u64, salt_a: u64, salt_b: u64) -> u64 {
    let h = mix64(tick)
        ^ mix64(salt_a.rotate_left(17))
        ^ mix64(salt_b.rotate_left(41));
    mix64(h) % 100
}

/// 确定性命中判定：掷骰小于命中率（百分比）即命中。
pub fn deterministic_hit(
    tick: u64,
    shooter: Entity,
    target: Entity,
    chance_percent: u64,
) -> bool {
    if chance_percent == 0 {
        return false;
    }
    if chance_percent >= 100 {
        return true;
    }
    deterministic_roll_percent(tick, shooter.to_bits(), target.to_bits()) < chance_percent
}

/// 线性提前量瞄准点：`t = 距离 / 弹速`，`瞄准点 = 目标位置 + 目标速度 * t`。
pub fn lead_point(
    shooter: PositionFixed,
    target_position: PositionFixed,
    target_velocity: VelocityFixed,
    projectile_speed: I32F32,
) -> PositionFixed {
    if projectile_speed <= I32F32::ZERO {
        return target_position;
    }
    let time = shooter.distance(target_position) / projectile_speed;
    PositionFixed {
        x: target_position.x + target_velocity.x * time,
        y: target_position.y + target_velocity.y * time,
    }
}

/// 有效探测半径：`传感器基础半径 / 目标隐身特征值`，被干扰时再乘 0.45。
pub fn effective_sensor_radius(sensor_range: I32F32, stealth: I32F32, jammed: bool) -> I32F32 {
    if sensor_range <= I32F32::ZERO || stealth <= I32F32::ZERO {
        return I32F32::ZERO;
    }
    let base = sensor_range / stealth;
    if jammed {
        base * fixed_ratio(JAMMING_FACTOR_PERCENT_NUM, JAMMING_FACTOR_PERCENT_DEN)
    } else {
        base
    }
}

/// 单位是否处于任意敌方干扰机的干扰半径内。
pub fn is_within_jammer(
    position: PositionFixed,
    team: TeamId,
    jammers: &[(TeamId, PositionFixed, I32F32)],
) -> bool {
    jammers.iter().any(|(jammer_team, jammer_pos, radius)| {
        *jammer_team != team
            && *radius > I32F32::ZERO
            && position.distance_squared(*jammer_pos) <= *radius * *radius
    })
}

/// 会被电子干扰压制的传感器类单位。
pub fn is_jammable_sensor(kind: UnitKind) -> bool {
    matches!(
        kind,
        UnitKind::ReconDrone
            | UnitKind::Radar
            | UnitKind::SamSite
            | UnitKind::CuasTurret
            | UnitKind::CommandPost
    )
}

/// 被压制后的交战射程：近防炮射程减半，防空导弹不能开火，其余为 0。
pub fn engagement_range(kind: UnitKind, base_range: I32F32, jammed: bool) -> I32F32 {
    match kind {
        UnitKind::CuasTurret => {
            if jammed {
                base_range / I32F32::from_num(2)
            } else {
                base_range
            }
        }
        UnitKind::SamSite => {
            if jammed {
                I32F32::ZERO
            } else {
                base_range
            }
        }
        _ => I32F32::ZERO,
    }
}

/// 战场内最近合法格；越界坐标会被夹回边缘。
pub fn nearest_cell(config: &BattlefieldConfig, pos: PositionFixed) -> GridCell {
    if config.cols == 0 || config.rows == 0 {
        return GridCell::new(0, 0);
    }
    let cell_size = if config.cell_size > I32F32::ZERO {
        config.cell_size
    } else {
        I32F32::from_num(1)
    };
    let max_x = I32F32::from_num(config.cols.saturating_sub(1) as i32);
    let max_y = I32F32::from_num(config.rows.saturating_sub(1) as i32);
    let fx = (pos.x / cell_size).clamp(I32F32::ZERO, max_x);
    let fy = (pos.y / cell_size).clamp(I32F32::ZERO, max_y);
    GridCell::new(fx.to_num::<u16>(), fy.to_num::<u16>())
}

/// 世界坐标所在格；越界时退化到最近合法格。
pub fn cell_for_position(config: &BattlefieldConfig, pos: PositionFixed) -> GridCell {
    config
        .world_to_cell(pos)
        .unwrap_or_else(|| nearest_cell(config, pos))
}

/// 巡飞弹生成位置的确定性小偏移，范围约 ±0.75 世界单位。
pub fn deterministic_spawn_offset(tick: u64, sequence: u64, team: TeamId) -> PositionFixed {
    let h = mix64(
        tick.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ mix64(sequence.wrapping_mul(0xD1B5_4A32_D192_ED03) ^ team.0 as u64),
    );
    let ox = (h % 13) as i32 - 6;
    let oy = ((h >> 32) % 13) as i32 - 6;
    PositionFixed {
        x: fixed_ratio(ox, 8),
        y: fixed_ratio(oy, 8),
    }
}
