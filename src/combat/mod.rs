//! 子智能体 2：现代武器与电子战系统。
//!
//! 负责侦察探测 / 战争迷雾、电子干扰压制、巡飞弹蜂群发射与俯冲、
//! 近防炮与防空导弹的定点数提前量拦截，以及统一的死亡清理。
//! 所有玩法计算只使用 `I32F32` 定点数与整数哈希。

pub mod cleanup;
pub mod detection;
pub mod intercept;
pub mod math;
pub mod munitions;

#[cfg(test)]
mod tests;

use bevy::prelude::*;

use crate::shared::events::{
    ExplosionEvent, FireLoiteringMunitionEvent, InterceptionEvent, JammingActiveEvent,
    RadarDetectedEvent, UnitDestroyedEvent,
};
use crate::shared::resources::{BattlefieldConfig, FactionResources, GameTick};

// ---- 探测 / 电子战 ----
/// 每个传感器两次探测之间的 tick 间隔。
pub const DETECTION_INTERVAL_TICKS: u64 = 20;
/// 探测记忆保留的 tick 窗口。
pub const DETECTION_MEMORY_TICKS: u64 = 40;
/// 每个干扰机两次广播之间的 tick 间隔。
pub const JAMMING_INTERVAL_TICKS: u64 = 10;
/// 被干扰时探测半径的缩放比例（45 / 100 = 0.45）。
pub const JAMMING_FACTOR_PERCENT_NUM: i32 = 45;
pub const JAMMING_FACTOR_PERCENT_DEN: i32 = 100;

// ---- 蓝方自动发射 ----
/// 自动发射冷却 tick。
pub const AUTO_LAUNCH_INTERVAL_TICKS: u64 = 90;
/// 每次自动发射的巡飞弹数量。
pub const AUTO_LAUNCH_BATCH: u32 = 2;

// ---- 巡飞弹 ----
/// 巡飞弹索敌半径（世界单位）。
pub const MUNITION_ACQUIRE_RADIUS: i32 = 16;
/// 俯冲引爆距离 1.7 = 17 / 10。
pub const MUNITION_DETONATION_RADIUS_NUM: i32 = 17;
pub const MUNITION_DETONATION_RADIUS_DEN: i32 = 10;
/// 溅射半径 2.5 = 5 / 2。
pub const MUNITION_BLAST_RADIUS_NUM: i32 = 5;
pub const MUNITION_BLAST_RADIUS_DEN: i32 = 2;
/// 主目标伤害。
pub const MUNITION_DIRECT_DAMAGE: i32 = 80;
/// 溅射伤害。
pub const MUNITION_SPLASH_DAMAGE: i32 = 35;

// ---- 近防炮 / 防空导弹 ----
/// 近防炮射程（世界单位）。
pub const CUAS_RANGE: i32 = 7;
/// 防空导弹射程（世界单位）。
pub const SAM_RANGE: i32 = 15;
/// 近防炮开火间隔 tick。
pub const CUAS_FIRE_INTERVAL_TICKS: u64 = 5;
/// 防空导弹开火间隔 tick。
pub const SAM_FIRE_INTERVAL_TICKS: u64 = 25;
/// 近防炮命中率（百分比）。
pub const CUAS_HIT_CHANCE_PERCENT: u64 = 70;
/// 防空导弹命中率（百分比）。
pub const SAM_HIT_CHANCE_PERCENT: u64 = 60;
/// 近防炮弹丸速度（世界单位 / tick）。
pub const CUAS_PROJECTILE_SPEED_NUM: i32 = 3;
pub const CUAS_PROJECTILE_SPEED_DEN: i32 = 1;
/// 防空导弹弹速（世界单位 / tick，1.2）。
pub const SAM_PROJECTILE_SPEED_NUM: i32 = 6;
pub const SAM_PROJECTILE_SPEED_DEN: i32 = 5;
/// 拦截命中后的爆炸特效半径。
pub const INTERCEPT_EXPLOSION_RADIUS_NUM: i32 = 1;
pub const INTERCEPT_EXPLOSION_RADIUS_DEN: i32 = 2;

/// 标记由本模块生成的巡飞弹实体。
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Munition;

/// 巡飞弹当前锁定的目标（每 tick 校验存活，目标死亡后重新索敌）。
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct MunitionTarget(pub Option<Entity>);

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FactionResources>()
            .init_resource::<GameTick>()
            .init_resource::<BattlefieldConfig>()
            .init_resource::<detection::DetectionMemory>()
            .init_resource::<detection::AutoLaunchState>()
            .add_event::<FireLoiteringMunitionEvent>()
            .add_event::<RadarDetectedEvent>()
            .add_event::<JammingActiveEvent>()
            .add_event::<ExplosionEvent>()
            .add_event::<InterceptionEvent>()
            .add_event::<UnitDestroyedEvent>()
            .add_systems(
                FixedUpdate,
                (
                    economy_system,
                    detection::detection_system,
                    detection::jamming_system,
                    detection::auto_launch_system,
                    munitions::fire_requests_system,
                    munitions::loitering_munition_system,
                    intercept::interception_system,
                    cleanup::cleanup_system,
                )
                    .chain(),
            );
    }
}

/// 每 tick 恢复双方能源与算力。
fn economy_system(tick: Res<GameTick>, mut resources: ResMut<FactionResources>) {
    resources.regenerate(tick.0);
}
