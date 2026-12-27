//! 战斗核心纯逻辑单元测试（不启动完整 Bevy App）。

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::combat::detection::DetectionMemory;
use crate::combat::math::{
    cell_for_position, deterministic_hit, deterministic_spawn_offset, effective_sensor_radius,
    engagement_range, fixed_ratio, is_within_jammer, lead_point, nearest_cell, tick_matches_phase,
};
use crate::combat::{MUNITION_DIRECT_DAMAGE, MUNITION_SPLASH_DAMAGE};
use crate::shared::components::{GridCell, Health, PositionFixed, TeamId, UnitKind, VelocityFixed};
use crate::shared::resources::{
    BattlefieldConfig, FactionResources, MUNITION_COMPUTE_COST, MUNITION_ENERGY_COST,
};

#[test]
fn lead_point_aims_at_stationary_target() {
    let aim = lead_point(
        PositionFixed::from_ints(0, 0),
        PositionFixed::from_ints(10, 0),
        VelocityFixed::ZERO,
        fixed_ratio(2, 1),
    );
    assert_eq!(aim, PositionFixed::from_ints(10, 0));
}

#[test]
fn lead_point_leads_moving_target() {
    let aim = lead_point(
        PositionFixed::from_ints(0, 0),
        PositionFixed::from_ints(10, 0),
        VelocityFixed::new(I32F32::ZERO, fixed_ratio(1, 1)),
        fixed_ratio(2, 1),
    );
    assert_eq!(aim, PositionFixed::from_ints(10, 5));
}

#[test]
fn lead_point_handles_zero_projectile_speed() {
    let target = PositionFixed::from_ints(4, 7);
    let aim = lead_point(
        PositionFixed::ZERO,
        target,
        VelocityFixed::new(fixed_ratio(5, 1), fixed_ratio(5, 1)),
        I32F32::ZERO,
    );
    assert_eq!(aim, target);
}

#[test]
fn effective_sensor_radius_applies_stealth_and_jamming() {
    let base = fixed_ratio(18, 1);
    assert_eq!(effective_sensor_radius(base, fixed_ratio(1, 1), false), base);
    let stealth_reduced = effective_sensor_radius(base, fixed_ratio(12, 10), false);
    assert!((stealth_reduced - fixed_ratio(15, 1)).abs() < fixed_ratio(1, 100));
    let jammed = effective_sensor_radius(base, fixed_ratio(1, 1), true);
    assert_eq!(jammed, base * fixed_ratio(45, 100));
    assert!((jammed - fixed_ratio(81, 10)).abs() < fixed_ratio(1, 100));
    assert_eq!(
        effective_sensor_radius(base, I32F32::ZERO, false),
        I32F32::ZERO
    );
    assert_eq!(effective_sensor_radius(I32F32::ZERO, fixed_ratio(1, 1), false), I32F32::ZERO);
}

#[test]
fn jammer_suppression_respects_team_and_radius() {
    let jammer = [(TeamId::RED, PositionFixed::from_ints(5, 5), fixed_ratio(9, 1))];
    assert!(is_within_jammer(PositionFixed::from_ints(5, 5), TeamId::BLUE, &jammer));
    assert!(is_within_jammer(PositionFixed::from_ints(14, 5), TeamId::BLUE, &jammer));
    assert!(!is_within_jammer(PositionFixed::from_ints(15, 5), TeamId::BLUE, &jammer));
    assert!(!is_within_jammer(PositionFixed::from_ints(5, 5), TeamId::RED, &jammer));
    assert!(!is_within_jammer(PositionFixed::from_ints(0, 0), TeamId::BLUE, &[]));
}

#[test]
fn engagement_range_halves_ciws_and_silences_sam() {
    assert_eq!(
        engagement_range(UnitKind::CuasTurret, fixed_ratio(7, 1), false),
        fixed_ratio(7, 1)
    );
    assert_eq!(
        engagement_range(UnitKind::CuasTurret, fixed_ratio(7, 1), true),
        fixed_ratio(7, 2)
    );
    assert_eq!(
        engagement_range(UnitKind::SamSite, fixed_ratio(15, 1), false),
        fixed_ratio(15, 1)
    );
    assert_eq!(
        engagement_range(UnitKind::SamSite, fixed_ratio(15, 1), true),
        I32F32::ZERO
    );
    assert_eq!(
        engagement_range(UnitKind::Radar, fixed_ratio(15, 1), false),
        I32F32::ZERO
    );
}

#[test]
fn deterministic_hit_is_reproducible_and_rate_is_sane() {
    let shooter = Entity::from_raw(1);
    let target = Entity::from_raw(2);
    assert_eq!(
        deterministic_hit(42, shooter, target, 60),
        deterministic_hit(42, shooter, target, 60)
    );
    assert!(!deterministic_hit(1, shooter, target, 0));
    assert!(deterministic_hit(1, shooter, target, 100));

    let hits = (0..1000)
        .filter(|tick| deterministic_hit(*tick, shooter, target, 70))
        .count();
    assert!((600..=800).contains(&hits), "unexpected hit count: {hits}");
}

#[test]
fn phase_schedule_fires_once_per_interval() {
    let entity = Entity::from_raw(7);
    let matches: Vec<u64> = (0..20)
        .filter(|tick| tick_matches_phase(*tick, entity, 20))
        .collect();
    assert_eq!(matches.len(), 1);
    assert!(tick_matches_phase(matches[0] + 20, entity, 20));
    assert!(!tick_matches_phase(1, entity, 0));
}

#[test]
fn cell_lookup_clamps_out_of_bounds_positions() {
    let config = BattlefieldConfig::default();
    assert_eq!(
        cell_for_position(&config, PositionFixed::from_ints(-5, 100)),
        GridCell::new(0, 44)
    );
    assert_eq!(
        cell_for_position(&config, PositionFixed::from_ints(12, 3)),
        GridCell::new(12, 3)
    );
    assert_eq!(
        cell_for_position(&config, PositionFixed::from_ints(120, 3)),
        GridCell::new(79, 3)
    );
    assert_eq!(
        nearest_cell(&config, PositionFixed::from_ints(0, 0)),
        GridCell::new(0, 0)
    );
}

#[test]
fn spawn_offset_is_deterministic_and_small() {
    let first = deterministic_spawn_offset(100, 1, TeamId::BLUE);
    let second = deterministic_spawn_offset(100, 1, TeamId::BLUE);
    assert_eq!(first, second);
    assert!(first.x.abs() <= fixed_ratio(3, 4));
    assert!(first.y.abs() <= fixed_ratio(3, 4));
}

#[test]
fn resources_are_spent_and_health_takes_damage() {
    let mut resources = FactionResources::default();
    let energy_before = resources.energy_of(TeamId::BLUE);
    let compute_before = resources.compute_of(TeamId::BLUE);
    assert!(resources.try_spend(TeamId::BLUE, MUNITION_ENERGY_COST, MUNITION_COMPUTE_COST));
    assert_eq!(resources.energy_of(TeamId::BLUE), energy_before - MUNITION_ENERGY_COST);
    assert_eq!(resources.compute_of(TeamId::BLUE), compute_before - MUNITION_COMPUTE_COST);

    resources.energy[TeamId::BLUE.index()] = 0;
    assert!(!resources.try_spend(TeamId::BLUE, MUNITION_ENERGY_COST, MUNITION_COMPUTE_COST));
    assert_eq!(resources.compute_of(TeamId::BLUE), compute_before - MUNITION_COMPUTE_COST);

    let mut drone = Health::new(UnitKind::ReconDrone.max_health());
    drone.apply_damage(MUNITION_SPLASH_DAMAGE);
    assert_eq!(drone.current, 0);
    assert!(!drone.is_alive());

    let mut sam = Health::new(UnitKind::SamSite.max_health());
    sam.apply_damage(MUNITION_SPLASH_DAMAGE);
    assert_eq!(sam.current, 115);
    sam.apply_damage(MUNITION_DIRECT_DAMAGE);
    assert_eq!(sam.current, 35);
    assert!(sam.is_alive());
}

#[test]
fn detection_memory_dedupes_and_expires() {
    let mut memory = DetectionMemory::default();
    let target = Entity::from_raw(5);
    memory.record(TeamId::BLUE, target, PositionFixed::from_ints(1, 1), 100);
    memory.record(TeamId::BLUE, target, PositionFixed::from_ints(2, 1), 110);
    assert_eq!(memory.recent_for(TeamId::BLUE).len(), 1);
    assert_eq!(memory.recent_for(TeamId::BLUE)[0].tick, 110);
    assert_eq!(memory.recent_for(TeamId::BLUE)[0].position, PositionFixed::from_ints(2, 1));

    memory.record(TeamId::BLUE, Entity::from_raw(6), PositionFixed::from_ints(3, 3), 160);
    assert_eq!(memory.recent_for(TeamId::BLUE).len(), 1);
    assert_eq!(memory.recent_for(TeamId::BLUE)[0].target, Entity::from_raw(6));
}

