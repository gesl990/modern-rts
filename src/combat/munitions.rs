//! 巡飞弹发射队列与蜂群自主索敌 / 俯冲攻击。

use std::collections::HashMap;

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::combat::math::{
    cell_for_position, deterministic_spawn_offset, fixed_ratio,
};
use crate::combat::{
    Munition, MunitionTarget, MUNITION_ACQUIRE_RADIUS, MUNITION_BLAST_RADIUS_DEN,
    MUNITION_BLAST_RADIUS_NUM, MUNITION_DETONATION_RADIUS_DEN, MUNITION_DETONATION_RADIUS_NUM,
    MUNITION_DIRECT_DAMAGE, MUNITION_SPLASH_DAMAGE,
};
use crate::shared::components::{
    GridCell, Health, MoveGoal, PositionFixed, TeamId, UnitBundle, UnitKind,
};
use crate::shared::events::{ExplosionEvent, FireLoiteringMunitionEvent};
use crate::shared::resources::{
    BattlefieldConfig, FactionResources, GameTick, MUNITION_COMPUTE_COST, MUNITION_ENERGY_COST,
};

type WorldQuery<'w, 's> = Query<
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

/// 找到指定阵营存活的指挥所位置（多个时取实体 id 最小者，保证确定性）。
fn command_post_position(units: &WorldQuery, team: TeamId) -> Option<PositionFixed> {
    let mut best: Option<(u64, PositionFixed)> = None;
    for (entity, pos, unit_team, kind, health) in units.iter() {
        if *unit_team == team && *kind == UnitKind::CommandPost && health.is_alive() {
            let bits = entity.to_bits();
            if best.map_or(true, |(best_bits, _)| bits < best_bits) {
                best = Some((bits, *pos));
            }
        }
    }
    best.map(|(_, pos)| pos)
}

/// 处理全部发射请求（UI 手动发射与蓝方自动发射统一走这里）。
pub fn fire_requests_system(
    mut commands: Commands,
    tick: Res<GameTick>,
    config: Res<BattlefieldConfig>,
    mut resources: ResMut<FactionResources>,
    mut requests: EventReader<FireLoiteringMunitionEvent>,
    units: WorldQuery,
    mut sequence: Local<u64>,
) {
    let t = tick.0;
    for request in requests.read() {
        let origin = if config.world_to_cell(request.origin).is_some() {
            Some(request.origin)
        } else {
            command_post_position(&units, request.team)
        };
        let Some(origin) = origin else {
            continue;
        };
        let goal = cell_for_position(&config, request.target);

        for _ in 0..request.count {
            if !resources.try_spend(
                request.team,
                MUNITION_ENERGY_COST,
                MUNITION_COMPUTE_COST,
            ) {
                break;
            }
            let offset = deterministic_spawn_offset(t, *sequence, request.team);
            *sequence = sequence.wrapping_add(1);
            let spawn_pos = config.clamp_world(PositionFixed {
                x: origin.x + offset.x,
                y: origin.y + offset.y,
            });
            commands.spawn((
                UnitBundle::new(UnitKind::LoiteringMunition, request.team, spawn_pos),
                MoveGoal { cell: goal },
                Munition,
                MunitionTarget(request.target_entity),
            ));
        }
    }
}

#[derive(Clone, Copy)]
struct MunitionSnapshot {
    entity: Entity,
    position: PositionFixed,
    team: TeamId,
    is_munition: bool,
    target: Option<Entity>,
}

/// 巡飞弹每 tick：锁定 / 重新索敌（16 单位内最近敌方单位）、更新 MoveGoal，
/// 进入 1.7 引爆距离后自毁并造成主目标 80 / 溅射 35 伤害。
pub fn loitering_munition_system(
    config: Res<BattlefieldConfig>,
    mut explosions: EventWriter<ExplosionEvent>,
    mut units: Query<(
        Entity,
        &PositionFixed,
        &TeamId,
        &UnitKind,
        &mut Health,
        Option<&mut MoveGoal>,
        Option<&mut MunitionTarget>,
        Option<&Munition>,
    )>,
) {
    let mut snapshot: Vec<MunitionSnapshot> = Vec::new();
    for (entity, pos, team, _kind, health, _goal, target, munition) in units.iter_mut() {
        if health.is_alive() {
            snapshot.push(MunitionSnapshot {
                entity,
                position: *pos,
                team: *team,
                is_munition: munition.is_some(),
                target: target.map(|t| t.0).unwrap_or(None),
            });
        }
    }

    let acquire = fixed_ratio(MUNITION_ACQUIRE_RADIUS, 1);
    let acquire_sq = acquire * acquire;
    let detonate = fixed_ratio(
        MUNITION_DETONATION_RADIUS_NUM,
        MUNITION_DETONATION_RADIUS_DEN,
    );
    let detonate_sq = detonate * detonate;
    let blast = fixed_ratio(MUNITION_BLAST_RADIUS_NUM, MUNITION_BLAST_RADIUS_DEN);
    let blast_sq = blast * blast;

    let mut damages: HashMap<Entity, i32> = HashMap::new();
    let mut goals: HashMap<Entity, GridCell> = HashMap::new();
    let mut new_targets: HashMap<Entity, Option<Entity>> = HashMap::new();
    let mut self_destruct: Vec<Entity> = Vec::new();
    let mut blasts: Vec<(PositionFixed, TeamId, Option<Entity>)> = Vec::new();

    for munition in snapshot.iter().filter(|unit| unit.is_munition) {
        let mut chosen: Option<&MunitionSnapshot> = None;

        if let Some(remembered) = munition.target {
            if let Some(candidate) = snapshot
                .iter()
                .find(|u| u.entity == remembered && u.team != munition.team)
            {
                if munition.position.distance_squared(candidate.position) <= acquire_sq {
                    chosen = Some(candidate);
                }
            }
        }

        if chosen.is_none() {
            let mut best: Option<(I32F32, u64, &MunitionSnapshot)> = None;
            for candidate in snapshot.iter() {
                if candidate.entity == munition.entity || candidate.team == munition.team {
                    continue;
                }
                let d2 = munition.position.distance_squared(candidate.position);
                if d2 > acquire_sq {
                    continue;
                }
                let bits = candidate.entity.to_bits();
                let better = match best {
                    None => true,
                    Some((best_d2, best_bits, _)) => {
                        d2 < best_d2 || (d2 == best_d2 && bits < best_bits)
                    }
                };
                if better {
                    best = Some((d2, bits, candidate));
                }
            }
            chosen = best.map(|(_, _, candidate)| candidate);
        }

        let Some(target) = chosen else {
            new_targets.insert(munition.entity, None);
            continue;
        };

        new_targets.insert(munition.entity, Some(target.entity));
        goals.insert(munition.entity, cell_for_position(&config, target.position));

        if munition.position.distance_squared(target.position) <= detonate_sq {
            *damages.entry(target.entity).or_insert(0) += MUNITION_DIRECT_DAMAGE;
            for other in snapshot.iter() {
                if other.entity == target.entity
                    || other.entity == munition.entity
                    || other.team == munition.team
                {
                    continue;
                }
                if other.position.distance_squared(munition.position) <= blast_sq {
                    *damages.entry(other.entity).or_insert(0) += MUNITION_SPLASH_DAMAGE;
                }
            }
            self_destruct.push(munition.entity);
            blasts.push((munition.position, munition.team, Some(target.entity)));
        }
    }

    for (entity, _pos, _team, _kind, mut health, goal, target, _munition) in units.iter_mut() {
        if let Some(damage) = damages.get(&entity) {
            health.apply_damage(*damage);
        }
        if self_destruct.contains(&entity) {
            health.current = 0;
        }
        if let Some(cell) = goals.get(&entity) {
            if let Some(mut goal) = goal {
                goal.cell = *cell;
            }
        }
        if let Some(new_target) = new_targets.get(&entity) {
            if let Some(mut target) = target {
                target.0 = *new_target;
            }
        }
    }

    for (position, team, victim_entity) in blasts {
        explosions.send(ExplosionEvent {
            position,
            team,
            radius: blast,
            victim_entity,
        });
    }
}
