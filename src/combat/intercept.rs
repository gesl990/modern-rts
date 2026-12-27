//! 近防炮 (CIWS) 与防空导弹 (SAM) 的定点数提前量拦截。

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::combat::math::{
    deterministic_hit, engagement_range, fixed_ratio, is_within_jammer, lead_point,
    tick_matches_phase,
};
use crate::combat::{
    CUAS_FIRE_INTERVAL_TICKS, CUAS_HIT_CHANCE_PERCENT, CUAS_PROJECTILE_SPEED_DEN,
    CUAS_PROJECTILE_SPEED_NUM, CUAS_RANGE, INTERCEPT_EXPLOSION_RADIUS_DEN,
    INTERCEPT_EXPLOSION_RADIUS_NUM, SAM_FIRE_INTERVAL_TICKS, SAM_HIT_CHANCE_PERCENT,
    SAM_PROJECTILE_SPEED_DEN, SAM_PROJECTILE_SPEED_NUM, SAM_RANGE,
};
use crate::shared::components::{
    Health, PositionFixed, TeamId, UnitKind, VelocityFixed,
};
use crate::shared::events::{ExplosionEvent, InterceptionEvent};
use crate::shared::resources::GameTick;

#[derive(Clone, Copy)]
struct UnitSnap {
    entity: Entity,
    position: PositionFixed,
    velocity: VelocityFixed,
    team: TeamId,
    kind: UnitKind,
    hp: i32,
}

fn fire_interval(kind: UnitKind) -> u64 {
    match kind {
        UnitKind::CuasTurret => CUAS_FIRE_INTERVAL_TICKS,
        UnitKind::SamSite => SAM_FIRE_INTERVAL_TICKS,
        _ => 0,
    }
}

fn base_range(kind: UnitKind) -> I32F32 {
    match kind {
        UnitKind::CuasTurret => fixed_ratio(CUAS_RANGE, 1),
        UnitKind::SamSite => fixed_ratio(SAM_RANGE, 1),
        _ => I32F32::ZERO,
    }
}

fn projectile_speed(kind: UnitKind) -> I32F32 {
    match kind {
        UnitKind::CuasTurret => fixed_ratio(CUAS_PROJECTILE_SPEED_NUM, CUAS_PROJECTILE_SPEED_DEN),
        UnitKind::SamSite => fixed_ratio(SAM_PROJECTILE_SPEED_NUM, SAM_PROJECTILE_SPEED_DEN),
        _ => I32F32::ZERO,
    }
}

fn hit_chance(kind: UnitKind) -> u64 {
    match kind {
        UnitKind::CuasTurret => CUAS_HIT_CHANCE_PERCENT,
        UnitKind::SamSite => SAM_HIT_CHANCE_PERCENT,
        _ => 0,
    }
}

/// 近防炮与防空导弹对敌方巡飞弹 / 侦察无人机开火。
pub fn interception_system(
    tick: Res<GameTick>,
    mut interceptions: EventWriter<InterceptionEvent>,
    mut explosions: EventWriter<ExplosionEvent>,
    mut units: Query<(
        Entity,
        &PositionFixed,
        Option<&VelocityFixed>,
        &TeamId,
        &UnitKind,
        &mut Health,
    )>,
) {
    let t = tick.0;
    let snapshot: Vec<UnitSnap> = units
        .iter_mut()
        .filter(|(_, _, _, _, _, health)| health.is_alive())
        .map(|(entity, pos, vel, team, kind, health)| UnitSnap {
            entity,
            position: *pos,
            velocity: vel.copied().unwrap_or(VelocityFixed::ZERO),
            team: *team,
            kind: *kind,
            hp: health.current,
        })
        .collect();

    let jammers: Vec<(TeamId, PositionFixed, I32F32)> = snapshot
        .iter()
        .filter(|unit| unit.kind.jamming_radius() > I32F32::ZERO)
        .map(|unit| (unit.team, unit.position, unit.kind.jamming_radius()))
        .collect();

    let mut killed: Vec<Entity> = Vec::new();
    let mut kill_reports: Vec<(PositionFixed, TeamId, Entity)> = Vec::new();

    for shooter in snapshot.iter() {
        if !matches!(shooter.kind, UnitKind::CuasTurret | UnitKind::SamSite) {
            continue;
        }
        let interval = fire_interval(shooter.kind);
        if interval == 0 || !tick_matches_phase(t, shooter.entity, interval) {
            continue;
        }
        let jammed = is_within_jammer(shooter.position, shooter.team, &jammers);
        let range = engagement_range(shooter.kind, base_range(shooter.kind), jammed);
        if range <= I32F32::ZERO {
            continue;
        }
        let range_sq = range * range;

        let mut best: Option<(I32F32, u64, &UnitSnap)> = None;
        for candidate in snapshot.iter() {
            if candidate.team == shooter.team || candidate.hp <= 0 {
                continue;
            }
            if !matches!(
                candidate.kind,
                UnitKind::LoiteringMunition | UnitKind::ReconDrone
            ) {
                continue;
            }
            if killed.contains(&candidate.entity) {
                continue;
            }
            let d2 = shooter.position.distance_squared(candidate.position);
            if d2 > range_sq {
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
        let Some((_, _, target)) = best else {
            continue;
        };

        let aim = lead_point(
            shooter.position,
            target.position,
            target.velocity,
            projectile_speed(shooter.kind),
        );
        let successful = deterministic_hit(t, shooter.entity, target.entity, hit_chance(shooter.kind));
        if successful {
            killed.push(target.entity);
            kill_reports.push((target.position, shooter.team, target.entity));
        }
        interceptions.send(InterceptionEvent {
            origin: shooter.position,
            target: aim,
            team: shooter.team,
            successful,
        });
    }

    if !killed.is_empty() {
        for (entity, _pos, _vel, _team, _kind, mut health) in units.iter_mut() {
            if killed.contains(&entity) {
                health.current = 0;
            }
        }
        let radius = fixed_ratio(
            INTERCEPT_EXPLOSION_RADIUS_NUM,
            INTERCEPT_EXPLOSION_RADIUS_DEN,
        );
        for (position, team, victim) in kill_reports {
            explosions.send(ExplosionEvent {
                position,
                team,
                radius,
                victim_entity: Some(victim),
            });
        }
    }
}
