//! 探测 / 战争迷雾、电子干扰与蓝方自动发射。

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::combat::math::{
    effective_sensor_radius, is_jammable_sensor, is_within_jammer, tick_matches_phase,
};
use crate::combat::{
    AUTO_LAUNCH_BATCH, AUTO_LAUNCH_INTERVAL_TICKS, DETECTION_INTERVAL_TICKS, DETECTION_MEMORY_TICKS,
    JAMMING_INTERVAL_TICKS,
};
use crate::shared::components::{
    Health, PositionFixed, StealthSignature, TeamId, UnitKind,
};
use crate::shared::events::{
    FireLoiteringMunitionEvent, JammingActiveEvent, RadarDetectedEvent,
};
use crate::shared::resources::{
    FactionResources, GameTick, MUNITION_COMPUTE_COST, MUNITION_ENERGY_COST,
};

/// 一条最近探测记录。
#[derive(Clone, Copy, Debug)]
pub struct DetectionRecord {
    pub target: Entity,
    pub position: PositionFixed,
    pub tick: u64,
}

/// 每个阵营最近探测到的敌方目标集合。
#[derive(Resource, Debug, Default)]
pub struct DetectionMemory {
    pub recent: [Vec<DetectionRecord>; 2],
}

impl DetectionMemory {
    pub fn record(
        &mut self,
        observer_team: TeamId,
        target: Entity,
        position: PositionFixed,
        tick: u64,
    ) {
        let list = &mut self.recent[observer_team.index()];
        if let Some(existing) = list.iter_mut().find(|r| r.target == target) {
            existing.position = position;
            existing.tick = tick;
        } else {
            list.push(DetectionRecord {
                target,
                position,
                tick,
            });
        }
        list.retain(|r| tick.saturating_sub(r.tick) <= DETECTION_MEMORY_TICKS);
    }

    pub fn recent_for(&self, team: TeamId) -> &[DetectionRecord] {
        &self.recent[team.index()]
    }

    pub fn clear(&mut self) {
        for list in &mut self.recent {
            list.clear();
        }
    }
}

/// 蓝方自动发射冷却状态。
#[derive(Resource, Debug, Default)]
pub struct AutoLaunchState {
    pub last_launch_tick: Option<u64>,
}

type UnitSnapshotQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PositionFixed,
        &'static TeamId,
        &'static UnitKind,
        &'static StealthSignature,
        &'static Health,
    ),
>;

/// 传感器探测：每 20 tick（按实体相位错峰）对有效半径内的敌方目标发事件。
pub fn detection_system(
    tick: Res<GameTick>,
    mut memory: ResMut<DetectionMemory>,
    mut events: EventWriter<RadarDetectedEvent>,
    units: UnitSnapshotQuery,
) {
    let t = tick.0;
    let jammers: Vec<(TeamId, PositionFixed, I32F32)> = units
        .iter()
        .filter(|(_, _, _, kind, _, health)| {
            health.is_alive() && kind.jamming_radius() > I32F32::ZERO
        })
        .map(|(_, pos, team, kind, _, _)| (*team, *pos, kind.jamming_radius()))
        .collect();

    let sensors: Vec<(Entity, PositionFixed, TeamId, I32F32)> = units
        .iter()
        .filter(|(entity, _, _, kind, _, health)| {
            health.is_alive()
                && **kind != UnitKind::LoiteringMunition
                && kind.sensor_range() > I32F32::ZERO
                && tick_matches_phase(t, *entity, DETECTION_INTERVAL_TICKS)
        })
        .map(|(entity, pos, team, kind, _, _)| (entity, *pos, *team, kind.sensor_range()))
        .collect();

    for (observer, observer_pos, observer_team, sensor_range) in sensors {
        let jammed = is_within_jammer(observer_pos, observer_team, &jammers);
        for (target, target_pos, target_team, target_kind, stealth, target_health) in units.iter() {
            if *target_team == observer_team || !target_health.is_alive() {
                continue;
            }
            let _ = target_kind;
            let radius = effective_sensor_radius(sensor_range, stealth.0, jammed);
            if radius <= I32F32::ZERO {
                continue;
            }
            if observer_pos.distance_squared(*target_pos) <= radius * radius {
                events.send(RadarDetectedEvent {
                    observer,
                    observer_team,
                    target,
                    target_team: *target_team,
                    position: *target_pos,
                });
                memory.record(observer_team, target, *target_pos, t);
            }
        }
    }
}

type JammerQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static PositionFixed,
        &'static TeamId,
        &'static UnitKind,
        &'static Health,
    ),
>;

/// 电子干扰：干扰机半径内存在敌方传感器时，每 10 tick 广播一次干扰事件。
pub fn jamming_system(
    tick: Res<GameTick>,
    mut events: EventWriter<JammingActiveEvent>,
    units: JammerQuery,
) {
    let t = tick.0;
    let sensors: Vec<(PositionFixed, TeamId, UnitKind)> = units
        .iter()
        .filter(|(_, _, _, kind, health)| health.is_alive() && is_jammable_sensor(**kind))
        .map(|(_, pos, team, kind, _)| (*pos, *team, *kind))
        .collect();

    for (jammer, jammer_pos, jammer_team, kind, health) in units.iter() {
        if !health.is_alive() {
            continue;
        }
        let radius = kind.jamming_radius();
        if radius <= I32F32::ZERO {
            continue;
        }
        if !tick_matches_phase(t, jammer, JAMMING_INTERVAL_TICKS) {
            continue;
        }
        let has_enemy_sensor = sensors.iter().any(|(pos, team, _)| {
            *team != *jammer_team && pos.distance_squared(*jammer_pos) <= radius * radius
        });
        if has_enemy_sensor {
            events.send(JammingActiveEvent {
                jammer,
                team: *jammer_team,
                center: *jammer_pos,
                radius,
            });
        }
    }
}

/// 蓝方自动发射：冷却 90 tick，最近 40 tick 有红方探测记录且资源足够时
/// 以蓝方指挥所为原点向最近的目标发射 2 枚巡飞弹。
pub fn auto_launch_system(
    tick: Res<GameTick>,
    resources: Res<FactionResources>,
    mut state: ResMut<AutoLaunchState>,
    memory: Res<DetectionMemory>,
    mut fire: EventWriter<FireLoiteringMunitionEvent>,
    units: JammerQuery,
) {
    let t = tick.0;
    if let Some(last) = state.last_launch_tick {
        if t < last.saturating_add(AUTO_LAUNCH_INTERVAL_TICKS) {
            return;
        }
    }

    let mut command_post: Option<(u64, PositionFixed)> = None;
    for (entity, pos, team, kind, health) in units.iter() {
        if health.is_alive() && *kind == UnitKind::CommandPost && *team == TeamId::BLUE {
            let bits = entity.to_bits();
            if command_post.map_or(true, |(best_bits, _)| bits < best_bits) {
                command_post = Some((bits, *pos));
            }
        }
    }
    let Some((_, origin)) = command_post else {
        return;
    };

    let total_energy = MUNITION_ENERGY_COST * AUTO_LAUNCH_BATCH as i32;
    let total_compute = MUNITION_COMPUTE_COST * AUTO_LAUNCH_BATCH as i32;
    if !resources.can_afford(TeamId::BLUE, total_energy, total_compute) {
        return;
    }

    let mut best: Option<(I32F32, u64, Entity, PositionFixed)> = None;
    for record in memory.recent_for(TeamId::BLUE) {
        if t.saturating_sub(record.tick) > DETECTION_MEMORY_TICKS {
            continue;
        }
        let Ok((_, pos, team, _kind, health)) = units.get(record.target) else {
            continue;
        };
        if !health.is_alive() || *team != TeamId::RED {
            continue;
        }
        let d2 = origin.distance_squared(*pos);
        let bits = record.target.to_bits();
        let better = match best {
            None => true,
            Some((best_d2, best_bits, _, _)) => {
                d2 < best_d2 || (d2 == best_d2 && bits < best_bits)
            }
        };
        if better {
            best = Some((d2, bits, record.target, *pos));
        }
    }
    let Some((_, _, target_entity, target_pos)) = best else {
        return;
    };

    fire.send(FireLoiteringMunitionEvent {
        team: TeamId::BLUE,
        origin,
        target: target_pos,
        target_entity: Some(target_entity),
        count: AUTO_LAUNCH_BATCH,
    });
    state.last_launch_tick = Some(t);
}
