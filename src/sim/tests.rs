use crate::core::fog::{EXPLORED, UNSEEN, VISIBLE};
use crate::core::grid::Terrain;
use crate::core::pathfind::find_path;
use crate::core::{sub_from_cell, SUB};
use crate::rules::defs::{BuildingKind, Faction, UnitKind};
use crate::rules::orders::{Cmd, Order};

use super::{SimEvent, SimWorld};

fn bare_sim(factions: [Faction; 2]) -> SimWorld {
    let cfg = super::MatchConfig {
        map_id: 0,
        factions,
        ai_enabled: [false, false],
        difficulty: 1,
        seed: 42,
    };
    let mut sim = SimWorld::new(cfg);
    sim.units = vec![None];
    sim.buildings = vec![None];
    sim.grid = crate::core::grid::Grid::new(0);
    sim.players[0].energy = 100_000;
    sim.players[1].energy = 100_000;
    sim.players[0].compute = 100_000;
    sim.players[1].compute = 100_000;
    // Far corner outposts keep both sides alive without interfering with test geometry.
    sim.spawn_building(BuildingKind::BrigadeHq, 0, 2, 2, true);
    sim.spawn_building(BuildingKind::SwarmHive, 1, 66, 66, true);
    sim.recompute_power_and_fog();
    sim
}

fn run_ticks(sim: &mut SimWorld, n: u32, local_cmds: &[(u32, u8, Cmd)]) -> Vec<SimEvent> {
    let mut all_events = Vec::new();
    for _ in 0..n {
        let t = sim.tick;
        let mut inputs = [Vec::new(), Vec::new()];
        for &(at, team, ref c) in local_cmds {
            if at == t { inputs[team as usize].push(c.clone()); }
        }
        sim.step(&inputs);
        all_events.extend(sim.drain_events());
    }
    all_events
}

#[test]
fn pathfinding_crosses_river_only_on_bridges_and_best_effort() {
    let grid = crate::core::grid::Grid::new(0);
    // Pick row y=30 (not bridge): crossing river x≈36 is impossible on a single straight row,
    // full path from west bank to east bank MUST cross water only via Bridge terrain.
    let path = find_path(&grid, (20, 30), (52, 30), false, 6000);
    assert!(!path.is_empty(), "should find path around bridges");
    for &(x, y) in &path {
        assert!(grid.get_terrain(x, y).ground_passable(), "path stepped on impassable ({x},{y})");
        if grid.get_terrain(x, y) == Terrain::Water {
            panic!("path stepped into water!");
        }
    }
    // Destination inside water -> best_effort still returns a non-empty approach path.
    let water_row = (0..40i32).find(|&y| grid.get_terrain(36, y) == Terrain::Water).unwrap_or(25);
    let p2 = find_path(&grid, (20, 30), (36, water_row), false, 6000);
    assert!(!p2.is_empty(), "best_effort should return approach path toward unreachable water goal");
}

#[test]
fn fog_states_and_temporary_reveal_decay() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let rid = sim.spawn_unit(UnitKind::BrigadeRecon, 0, sub_from_cell(18), sub_from_cell(18));
    sim.recompute_power_and_fog();
    assert_eq!(sim.fog.vis_at(0, 18, 18), VISIBLE);
    // Far enemy base is unseen by player 0 (except nothing there).
    assert_eq!(sim.fog.vis_at(0, 66, 66), UNSEEN);
    // Move recon far away -> previously seen area becomes EXPLORED (memory remains).
    if let Some(u) = sim.units[rid as usize].as_mut() {
        u.x = sub_from_cell(58); u.z = sub_from_cell(58);
    }
    sim.recompute_power_and_fog();
    assert_eq!(sim.fog.vis_at(0, 18, 18), EXPLORED);
    // Temporary recon power reveals a dark area then decays back to EXPLORED.
    let inputs = [vec![Cmd::SupportPower { power: 1, x: 30, z: 30 }], Vec::new()];
    sim.step(&inputs);
    assert_eq!(sim.fog.vis_at(0, 30, 30), VISIBLE);
    run_ticks(&mut sim, 210, &[]);
    assert_eq!(sim.fog.vis_at(0, 30, 30), EXPLORED);
}

#[test]
fn dual_resource_economy_and_power_brownout() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let e0 = sim.players[0].energy;
    let c0 = sim.players[0].compute;
    run_ticks(&mut sim, 20, &[]); // 1 second
    assert!(sim.players[0].energy > e0, "energy must increase over time");
    assert!(sim.players[0].compute > c0, "compute must increase over time");
    // Build enough high-load structures (laser 36, EW 38) to exceed HQ gen 80 -> brownout.
    sim.spawn_building(BuildingKind::LaserSite, 0, 10, 10, true);
    sim.spawn_building(BuildingKind::LaserSite, 0, 10, 13, true);
    sim.spawn_building(BuildingKind::EwStation, 0, 13, 10, true);
    sim.step(&[Vec::new(), Vec::new()]);
    assert!(sim.players[0].brownout, "heavy load must trigger brownout");
    assert!(sim.players[0].power_load > sim.players[0].power_gen);
    // Add an energy plant -> brownout resolves.
    sim.spawn_building(BuildingKind::EnergyPlant, 0, 13, 13, true);
    sim.step(&[Vec::new(), Vec::new()]);
    assert!(!sim.players[0].brownout);
}

#[test]
fn bvr_fire_requires_spotter_and_ew_cuts_link() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    // Howitzer at (15,30); target EnergyPlant at (31,30) — 16 cells away (outside sight 9, inside range 20).
    sim.spawn_unit(UnitKind::BrigadeHowitzer, 0, sub_from_cell(15), sub_from_cell(30));
    let target = sim.spawn_building(BuildingKind::EnergyPlant, 1, 30, 29, true).unwrap();
    sim.recompute_power_and_fog();
    let hp_full = sim.building(target).unwrap().hp;
    run_ticks(&mut sim, 40, &[]);
    assert_eq!(sim.building(target).unwrap().hp, hp_full, "no spotter -> cannot BVR shell distant target");

    // Add precision recon drone near target -> BVR fire solutions + damage.
    sim.spawn_unit(UnitKind::BrigadeRecon, 0, sub_from_cell(26), sub_from_cell(30));
    let ev = run_ticks(&mut sim, 140, &[]);
    let hp_spotted = sim.building(target).unwrap().hp;
    assert!(hp_spotted < hp_full, "recon spotter must enable BVR artillery damage ({hp_spotted} vs {hp_full})");
    assert!(ev.iter().any(|e| matches!(e, SimEvent::DataLink { .. })), "BVR shot must emit tactical data link event");

    // Now jam the howitzer directly with an enemy EW station nearby -> BVR data-link breaks.
    sim.spawn_building(BuildingKind::JammerNode, 1, 18, 30, true);
    run_ticks(&mut sim, 30, &[]); // let jam aura settle and in-flight shells land
    let hp_jam_start = sim.building(target).unwrap().hp;
    run_ticks(&mut sim, 100, &[]);
    assert_eq!(sim.building(target).unwrap().hp, hp_jam_start, "EW jamming must break BVR fire control link");
}

#[test]
fn laser_and_ciws_intercept_missiles_reducing_damage() {
    fn scenario(defend: bool) -> i32 {
        let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
        let hq = sim.spawn_building(BuildingKind::BrigadeHq, 0, 19, 19, true).unwrap();
        if defend {
            sim.spawn_building(BuildingKind::LaserSite, 0, 17, 24, true);
            sim.spawn_building(BuildingKind::LaserSite, 0, 22, 24, true);
            sim.spawn_building(BuildingKind::CiwsSite, 0, 19, 24, true);
            sim.spawn_building(BuildingKind::CiwsSite, 0, 17, 19, true);
        }
        sim.recompute_power_and_fog();
        let hp_before = sim.building(hq).unwrap().hp;
        // Spawn three waves of 6 AT missiles flying from west (range ~12 cells) toward HQ.
        for wave in 0..3u32 {
            let start_tick = sim.tick + wave * 12;
            for k in 0..6 {
                let z = 19 + (k % 3) as i32;
                sim.test_spawn_missile(1, sub_from_cell(8), sub_from_cell(z), sub_from_cell(20), sub_from_cell(20), hq);
            }
            let _ = start_tick;
            run_ticks(&mut sim, 12, &[]);
        }
        run_ticks(&mut sim, 120, &[]);
        hp_before - sim.building(hq).unwrap().hp
    }
    let open_dmg = scenario(false);
    let defended_dmg = scenario(true);
    assert!(open_dmg > 2000, "undefended HQ should take heavy missile damage, got {open_dmg}");
    assert!(defended_dmg * 3 < open_dmg, "laser+CIWS must intercept most missiles: defended {defended_dmg} vs open {open_dmg}");
}

#[test]
fn tank_aps_blocks_initial_missiles_but_can_be_saturated() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let mbt = sim.spawn_unit(UnitKind::BrigadeMbt, 0, sub_from_cell(24), sub_from_cell(24));
    sim.recompute_power_and_fog();
    // Two incoming missiles -> APS absorbs both.
    for k in 0..2 {
        sim.test_spawn_missile(1, sub_from_cell(16 + k), sub_from_cell(24), sub_from_cell(24), sub_from_cell(24), mbt);
        run_ticks(&mut sim, 10, &[]);
    }
    assert_eq!(sim.unit(mbt).unwrap().hp, sim.unit(mbt).unwrap().kind.def().max_hp, "APS must block first two missiles");
    // Big simultaneous volley of 12 -> exhausts APS charges and leaks hits.
    for k in 0..8 {
        sim.test_spawn_missile(1, sub_from_cell(14 + (k % 4) as i32), sub_from_cell(20 + (k % 7) as i32), sub_from_cell(24), sub_from_cell(24), mbt);
    }
    run_ticks(&mut sim, 40, &[]);
    assert!(sim.unit(mbt).unwrap().hp < sim.unit(mbt).unwrap().kind.def().max_hp, "saturated APS should leak hits to tank hull");
}

#[test]
fn loitering_munition_swarm_loiters_then_dives_on_target() {
    let mut sim = bare_sim([Faction::AutoSwarm, Faction::IronPact]);
    let launcher = sim.spawn_unit(UnitKind::SwarmLmr, 0, sub_from_cell(16), sub_from_cell(24));
    sim.recompute_power_and_fog();
    // Command AttackGround to launch loitering swarm toward point (30,24) with NO target there yet.
    let cmds = [(sim.tick, 0, Cmd::AttackGround { units: vec![launcher], x: 30, z: 24 })];
    run_ticks(&mut sim, 5, &cmds);
    assert!(sim.lmrs.len() >= 8, "swarm launcher must release a multi-munition salvo (got {})", sim.lmrs.len());
    run_ticks(&mut sim, 70, &[]); // let swarm reach & orbit target area
    assert!(sim.lmrs.iter().flatten().any(|l| l.stage == super::LmrStage::Loiter), "munitions must enter loiter orbit stage");

    // Now place an enemy target right inside the loiter patrol zone -> seeker locks and dives.
    let tgt = sim.spawn_building(BuildingKind::EnergyPlant, 1, 29, 23, true).unwrap();
    sim.recompute_power_and_fog();
    let hp0 = sim.building(tgt).unwrap().hp;
    run_ticks(&mut sim, 200, &[]);
    let alive_hp = sim.building(tgt).map(|b| b.hp).unwrap_or(0);
    assert!(alive_hp < hp0, "loitering munitions must dive and damage target ({alive_hp} vs {hp0})");
}

#[test]
fn ew_emp_paralyzes_drones_and_units_then_recovers() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let enemy = sim.spawn_unit(UnitKind::BrigadeIfv, 1, sub_from_cell(30), sub_from_cell(30));
    sim.recompute_power_and_fog();
    let mv = [Cmd::Move { units: vec![enemy], x: 42, z: 30, attack_move: false }];
    let cur_tick = sim.tick; run_ticks(&mut sim, 15, &[(cur_tick, 1, mv[0].clone())]);
    let pos_before_emp = (sim.unit(enemy).unwrap().x, sim.unit(enemy).unwrap().z);
    // Fire EMP support power centered on enemy vehicle (player 0).
    sim.step(&[vec![Cmd::SupportPower { power: 0, x: 30, z: 30 }], Vec::new()]);
    assert!(sim.unit(enemy).unwrap().emp_ticks > 0);
    run_ticks(&mut sim, 20, &[]);
    let pos_during_emp = (sim.unit(enemy).unwrap().x, sim.unit(enemy).unwrap().z);
    assert!((pos_during_emp.0 - pos_before_emp.0).abs() < 400, "EMP must paralyze movement");
    run_ticks(&mut sim, 220, &[]);
    let pos_after = (sim.unit(enemy).unwrap().x, sim.unit(enemy).unwrap().z);
    assert!(sim.unit(enemy).unwrap().emp_ticks == 0, "EMP must expire after timer");
    assert!(pos_after.0 > pos_during_emp.0 + SUB, "unit must resume moving after EMP wears off");
}

#[test]
fn mcv_deploy_building_placement_and_production_queue() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let mcv = sim.spawn_unit(UnitKind::BrigadeMcv, 0, sub_from_cell(26), sub_from_cell(20));
    sim.step(&[vec![Cmd::DeployMcv { units: vec![mcv] }], Vec::new()]);
    assert!(sim.has_completed_building(0, BuildingKind::BrigadeHq));
    // Place EnergyPlant and ArmorFactory via real commands near new HQ.
    sim.step(&[vec![Cmd::PlaceBuilding { kind: BuildingKind::EnergyPlant, x: 21, z: 18 }], Vec::new()]);
    assert_eq!(sim.count_buildings(0, BuildingKind::EnergyPlant, true), 1, "energy plant must be placed first");
    run_ticks(&mut sim, BuildingKind::EnergyPlant.def().build_ticks + 5, &[]);
    sim.step(&[vec![Cmd::PlaceBuilding { kind: BuildingKind::ArmorFactory, x: 27, z: 23 }], Vec::new()]);
    assert_eq!(sim.count_buildings(0, BuildingKind::ArmorFactory, true), 1, "factory must be placed after prereq complete");
    let build_wait = BuildingKind::EnergyPlant.def().build_ticks.max(BuildingKind::ArmorFactory.def().build_ticks) + 20;
    run_ticks(&mut sim, build_wait, &[]);
    assert!(sim.has_completed_building(0, BuildingKind::ArmorFactory));
    let e_before = sim.players[0].energy;
    sim.step(&[vec![Cmd::QueueUnit { unit: UnitKind::BrigadeMbt }], Vec::new()]);
    assert!(sim.players[0].energy < e_before, "queuing MBT must spend energy upfront");
    run_ticks(&mut sim, UnitKind::BrigadeMbt.def().build_ticks + 10, &[]);
    assert!(sim.count_units(0, UnitKind::BrigadeMbt) >= 1, "completed MBT must spawn from factory");
}

#[test]
fn determinism_identical_inputs_produce_identical_hashes() {
    let cfg = super::MatchConfig { map_id: 1, factions: [Faction::IronPact, Faction::AutoSwarm], ai_enabled: [false, true], difficulty: 2, seed: 777 };
    let mut a = SimWorld::new(cfg);
    let mut b = SimWorld::new(cfg);
    for t in 0..600u32 {
        let mut in0 = Vec::new();
        if t == 10 {
            in0.push(Cmd::PlaceBuilding { kind: BuildingKind::EnergyPlant, x: 14, z: 10 });
        }
        if t == 200 {
            in0.push(Cmd::SupportPower { power: 1, x: 35, z: 35 });
        }
        a.step(&[in0.clone(), Vec::new()]);
        b.step(&[in0, Vec::new()]);
        a.drain_events();
        b.drain_events();
        if t % 50 == 0 {
            assert_eq!(a.state_hash(), b.state_hash(), "desync at tick {t}");
        }
    }
}


#[test]
fn ai_commander_does_not_target_enemy_buildings_hidden_by_fog() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    // Keep the enemy HQ outside every friendly vision source and assemble a full attack wave.
    let mut attackers = Vec::new();
    for i in 0..11 {
        attackers.push(sim.spawn_unit_near(
            UnitKind::BrigadeMbt,
            0,
            15 + (i % 4) as i32,
            15 + (i / 4) as i32,
        ));
    }
    sim.tick = 20; // deterministic commander decision tick for team 0
    assert!(!sim.fog.cell_visible(0, 66, 66), "enemy HQ must remain hidden in this scenario");

    sim.run_ai_commander(0);

    for id in attackers {
        let unit = sim.unit(id).expect("attacking unit must remain alive");
        assert!(
            matches!(unit.order, Order::Idle),
            "AI issued an order against a hidden enemy building (unit {id}: {:?})",
            unit.order
        );
    }
}

#[test]
fn direct_fire_cannot_track_buildings_in_explored_but_hidden_cells() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let enemy_hq = sim.buildings.iter().flatten()
        .find(|building| building.team == 1)
        .expect("enemy HQ");
    let (x, z) = enemy_hq.center_sub();
    let cx = crate::core::cell_from_sub(x);
    let cz = crate::core::cell_from_sub(z);

    // Reveal the outpost once, then move vision away: its cell remains explored,
    // but the building's live state must no longer be targetable.
    sim.fog.update(0, sim.tick, &[(cx, cz, 1)]);
    sim.fog.update(0, sim.tick + 1, &[(2, 2, 1)]);
    assert_eq!(sim.fog.vis_at(0, cx, cz), EXPLORED);

    let weapon = UnitKind::BrigadeMbt.def().weapon;
    assert!(
        sim.can_engage_target(0, &weapon, enemy_hq.id).is_none(),
        "direct fire must not resolve a live building target through stale explored fog"
    );

    sim.fog.update(0, sim.tick + 2, &[(cx, cz, 1)]);
    assert!(
        sim.can_engage_target(0, &weapon, enemy_hq.id).is_some(),
        "a currently visible building should remain targetable"
    );
}

#[test]
fn firing_enemy_in_dark_shroud_is_not_globally_revealed() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let enemy = sim.spawn_unit(UnitKind::BrigadeIfv, 1, sub_from_cell(55), sub_from_cell(20));
    sim.recompute_power_and_fog();
    assert!(!sim.fog.cell_visible(0, 55, 20), "enemy position must start in shroud");
    if let Some(u) = sim.units[enemy as usize].as_mut() { u.reveal_ticks = 50; }
    assert!(!sim.unit_visible_to(sim.unit(enemy).unwrap(), 0), "firing flash must not reveal unit through dark shroud");

    // Once a friendly scout brings the cell under direct vision it becomes visible.
    sim.spawn_unit(UnitKind::BrigadeRecon, 0, sub_from_cell(53), sub_from_cell(20));
    sim.recompute_power_and_fog();
    assert!(sim.fog.cell_visible(0, 55, 20), "scout must illuminate target cell");
    assert!(sim.unit_visible_to(sim.unit(enemy).unwrap(), 0), "visible cell enemy should be targetable/visible");

    // Enemy building in EXPLORED fog is not reported as live-visible.
    let b = sim.spawn_building(BuildingKind::EnergyPlant, 1, 24, 22, true).unwrap();
    let bobj = sim.building(b).unwrap().clone();
    let (bx, bz) = bobj.center_sub();
    let (bcx, bcz) = (crate::core::cell_from_sub(bx), crate::core::cell_from_sub(bz));
    sim.fog.update(0, sim.tick, &[(bcx, bcz, 1)]);
    assert!(sim.building_visible_to(&bobj, 0));
    sim.fog.update(0, sim.tick + 1, &[(2, 2, 1)]);
    assert_eq!(sim.fog.vis_at(0, bcx, bcz), EXPLORED);
    assert!(!sim.building_visible_to(&bobj, 0), "explored-only cell must not expose live building visibility");
}

#[test]
fn auto_acquire_does_not_stall_unit_beside_explored_hidden_building() {
    let mut sim = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    // Place both on the open west bank so no river lies between the move endpoints.
    let b = sim.spawn_building(BuildingKind::EnergyPlant, 1, 24, 18, true).unwrap();
    let bobj = sim.building(b).unwrap().clone();
    let (bx, bz) = bobj.center_sub();
    let (cx, cz) = (crate::core::cell_from_sub(bx), crate::core::cell_from_sub(bz));
    sim.fog.update(0, sim.tick, &[(cx, cz, 1)]);
    sim.fog.update(0, sim.tick + 1, &[(2, 2, 1)]);
    assert_eq!(sim.fog.vis_at(0, cx, cz), EXPLORED);

    // Howitzer has range 20 and sight 9 -> place 11 cells west so building is in range but NOT in sight.
    let hx = cx - 11;
    let how = sim.spawn_unit(UnitKind::BrigadeHowitzer, 0, sub_from_cell(hx), sub_from_cell(cz));
    sim.recompute_power_and_fog();
    assert!(!sim.fog.cell_visible(0, cx, cz), "target building center must not be currently visible");

    // Order howitzer to move further west on clear ground, away from the unseen building.
    let x0 = sim.unit(how).unwrap().x;
    let cmd = Cmd::Move { units: vec![how], x: hx - 5, z: cz, attack_move: false };
    let t0 = sim.tick;
    run_ticks(&mut sim, 40, &[(t0, 0, cmd)]);
    let x1 = sim.unit(how).unwrap().x;
    assert!(x1 < x0 - SUB, "howitzer must keep moving west instead of freezing on hidden remembered building ({x1} vs {x0})");
}

#[test]
fn state_hash_covers_tank_aps_cooldown_difference() {
    let mut a = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let mut b = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let tank_a = a.spawn_unit(UnitKind::BrigadeMbt, 0, sub_from_cell(20), sub_from_cell(20));
    let tank_b = b.spawn_unit(UnitKind::BrigadeMbt, 0, sub_from_cell(20), sub_from_cell(20));
    a.recompute_power_and_fog();
    b.recompute_power_and_fog();
    assert_eq!(tank_a, tank_b, "deterministic spawn IDs match");
    assert_eq!(a.state_hash(), b.state_hash(), "identical fresh worlds share state_hash");
    b.units[tank_b as usize].as_mut().unwrap().aps_cd = 17;
    assert_ne!(a.state_hash(), b.state_hash(), "aps_cd difference must change state_hash");
}

#[test]
fn local_opponents_spawn_and_step_deterministically() {
    use super::seats::LocalOpponent;
    let extra = [
        LocalOpponent { faction: Faction::IronPact, difficulty: 0 },
        LocalOpponent { faction: Faction::AutoSwarm, difficulty: 1 },
        LocalOpponent { faction: Faction::IronPact, difficulty: 2 },
        LocalOpponent { faction: Faction::AutoSwarm, difficulty: 1 },
    ];
    for map_id in 0..8 {
        let cfg = super::MatchConfig { map_id, ..Default::default() };
        let mut a = SimWorld::new_with_opponents(cfg, &extra);
        let mut b = SimWorld::new_with_opponents(cfg, &extra);
        assert_eq!(a.players.len(), 6);
        assert_eq!(a.ai_difficulties, vec![None, Some(1), Some(0), Some(1), Some(2), Some(1)]);
        for seat in 0..6 {
            assert!(a.buildings.iter().flatten().any(|building| building.team == seat));
            let (x, z) = a.spawn_positions[seat as usize];
            assert!(a.grid.get_terrain(x, z).ground_passable());
        }
        for _ in 0..40 {
            a.step(&[]);
            b.step(&[]);
            assert_eq!(a.state_hash(), b.state_hash());
        }
    }
}

#[test]
fn local_match_ends_when_one_seat_remains() {
    use super::seats::LocalOpponent;
    let mut sim = SimWorld::new_with_opponents(
        super::MatchConfig::default(),
        &[LocalOpponent { faction: Faction::AutoSwarm, difficulty: 1 }],
    );
    sim.players[0].defeated = true;
    sim.players[1].defeated = true;
    sim.check_victory();
    assert!(sim.game_over);
    assert_eq!(sim.winner, Some(2));
}

#[test]
fn alliance_seats_share_visibility_and_victory() {
    use crate::sim::seats::LocalOpponent;
    let cfg = super::MatchConfig::default();
    let mut world = SimWorld::new_with_opponents(cfg, &[LocalOpponent {
        faction: Faction::IronPact, difficulty: 1,
    }]);
    assert!(!world.set_teams(&[0, 0, 0]));
    assert!(world.set_teams(&[0, 1, 0]));
    let ally = world.units.iter().flatten().find(|u| u.team == 2).unwrap().id;
    assert!(world.unit_visible_to(world.unit(ally).unwrap(), 0));
    let own = world.units.iter().flatten().find(|u| u.team == 0).unwrap().id;
    let old = world.unit(own).unwrap().order.clone();
    world.apply_cmd(0, &Cmd::Attack { units: vec![own], target: ally });
    assert_eq!(world.unit(own).unwrap().order, old);
    world.players[1].defeated = true;
    world.check_victory();
    assert!(world.game_over);
    assert!(world.winner.is_some_and(|w| world.allied(w, 2)));
}

#[test]
fn battle_stats_count_losses_once() {
    let mut world = SimWorld::new(super::MatchConfig::default());
    let id = world.units.iter().flatten().find(|u| u.team == 0).unwrap().id;
    world.units[id as usize].as_mut().unwrap().hp = 0;
    world.cleanup_dead();
    assert_eq!(world.players[0].stats.units_lost, 1);
    world.cleanup_dead();
    assert_eq!(world.players[0].stats.units_lost, 1);
}

#[test]
fn rally_points_require_owned_completed_producers() {
    let mut world = bare_sim([Faction::IronPact, Faction::AutoSwarm]);
    let factory = world.spawn_building(BuildingKind::ArmorFactory, 0, 15, 15, true).unwrap();
    let unfinished = world.spawn_building(BuildingKind::ArmorFactory, 0, 20, 15, false).unwrap();
    let plant = world.spawn_building(BuildingKind::EnergyPlant, 0, 25, 15, true).unwrap();
    let original = |w: &SimWorld, id| {
        let b = w.building(id).unwrap();
        (b.rally_x, b.rally_z)
    };
    let unfinished_before = original(&world, unfinished);
    let plant_before = original(&world, plant);
    let factory_before = original(&world, factory);
    world.apply_cmd(1, &Cmd::SetRally { building_id: factory, x: 30, z: 30 });
    world.apply_cmd(0, &Cmd::SetRally { building_id: factory, x: -1, z: 30 });
    assert_eq!(original(&world, factory), factory_before);
    world.apply_cmd(0, &Cmd::SetRally { building_id: unfinished, x: 30, z: 30 });
    world.apply_cmd(0, &Cmd::SetRally { building_id: plant, x: 30, z: 30 });
    assert_eq!(original(&world, unfinished), unfinished_before);
    assert_eq!(original(&world, plant), plant_before);
    world.apply_cmd(0, &Cmd::SetRally { building_id: factory, x: 30, z: 30 });
    assert_eq!(original(&world, factory), (30, 30));
}

fn proxyforce_bare_sim(enemy: Faction) -> SimWorld {
    let cfg = super::MatchConfig {
        map_id: 0,
        factions: [Faction::ProxyForce, enemy],
        ai_enabled: [false, false],
        difficulty: 1,
        seed: 7,
    };
    let mut sim = SimWorld::new(cfg);
    sim.units = vec![None];
    sim.buildings = vec![None];
    sim.grid = crate::core::grid::Grid::new(0);
    sim.players[0].energy = 100_000;
    sim.players[0].compute = 100_000;
    sim.players[1].energy = 100_000;
    sim.players[1].compute = 100_000;
    // Far-corner command posts keep both sides alive without interfering with test geometry.
    sim.spawn_building(BuildingKind::ProxyCave, 0, 2, 2, true);
    sim.spawn_building(BuildingKind::BrigadeHq, 1, 90, 90, true);
    sim.recompute_power_and_fog();
    sim
}

#[test]
fn proxyforce_supply_economy() {
    let mut sim = proxyforce_bare_sim(Faction::IronPact);
    sim.players[0].energy = 0;
    let before = sim.players[0].energy;
    for _ in 0..20 { sim.step(&[Vec::new(), Vec::new()]); }
    assert!(sim.players[0].energy > before, "ProxyForce supply must accumulate from the command bunker");
    let hq_only_rate = sim.players[0].income_e_milli;
    assert!(hq_only_rate > 0, "command bunker should produce supply income");

    sim.spawn_building(BuildingKind::ProxyGenerator, 0, 14, 10, true).expect("proxy generator");
    sim.spawn_building(BuildingKind::ProxyGenerator, 0, 18, 10, true).expect("second proxy generator");
    sim.recompute_power_and_fog();
    sim.step(&[Vec::new(), Vec::new()]);
    let with_generators = sim.players[0].income_e_milli;
    assert!(with_generators > hq_only_rate, "diesel generators must raise supply income above HQ baseline");
    let energy = sim.players[0].energy;
    for _ in 0..20 { sim.step(&[Vec::new(), Vec::new()]); }
    assert!(sim.players[0].energy > energy, "supply keeps growing with generators online");
}

#[test]
fn tunnel_network_displacement() {
    let mut sim = proxyforce_bare_sim(Faction::IronPact);
    let (from, to) = ((5, 5), (25, 5));
    assert!(sim.grid.ground_passable(from.0, from.1) && sim.grid.ground_passable(to.0, to.1), "test cells must be passable");
    let energy_before = sim.players[0].energy;
    sim.apply_cmd(0, &Cmd::BuildTunnel { from_x: from.0, from_z: from.1, to_x: to.0, to_z: to.1 });
    assert_eq!(sim.tunnel_links.len(), 1, "valid tunnel link is recorded");
    assert_eq!(sim.players[0].energy, energy_before - super::TUNNEL_COST_E, "tunnel costs supply");
    // Links beyond 20 cells are rejected without charge.
    sim.apply_cmd(0, &Cmd::BuildTunnel { from_x: from.0, from_z: from.1, to_x: 30, to_z: 5 });
    assert_eq!(sim.tunnel_links.len(), 1);
    assert_eq!(sim.players[0].energy, energy_before - super::TUNNEL_COST_E);
    // At most three links per team.
    sim.apply_cmd(0, &Cmd::BuildTunnel { from_x: 10, from_z: 10, to_x: 20, to_z: 10 });
    sim.apply_cmd(0, &Cmd::BuildTunnel { from_x: 12, from_z: 12, to_x: 22, to_z: 12 });
    sim.apply_cmd(0, &Cmd::BuildTunnel { from_x: 14, from_z: 14, to_x: 24, to_z: 14 });
    assert_eq!(sim.tunnel_links.len(), super::TUNNEL_MAX_LINKS);

    let raider = sim.spawn_unit(UnitKind::ProxyTunnelRaiders, 0, sub_from_cell(from.0), sub_from_cell(from.1));
    let hp_before = sim.unit(raider).unwrap().hp;
    if let Some(u) = sim.units[raider as usize].as_mut() {
        u.order = Order::UseTunnel { exit_x: to.0, exit_z: to.1 };
    }
    for _ in 0..5 { sim.step(&[Vec::new(), Vec::new()]); }
    let u = sim.unit(raider).expect("raider survives the tunnel move");
    assert_eq!((u.x, u.z), (sub_from_cell(to.0), sub_from_cell(to.1)), "raider surfaces at the exit cell");
    assert_eq!(u.hp, hp_before, "tunnel travel preserves HP and identity");
    assert_eq!(u.order, Order::Idle);
}

#[test]
fn ied_field_passive_damage() {
    let mut sim = proxyforce_bare_sim(Faction::IronPact);
    sim.spawn_building(BuildingKind::ProxyIedField, 0, 30, 30, true).expect("ied field");
    let tank = sim.spawn_unit(UnitKind::BrigadeMbt, 1, sub_from_cell(32), sub_from_cell(32));
    let max_hp = UnitKind::BrigadeMbt.def().max_hp;
    if let Some(u) = sim.units[tank as usize].as_mut() { u.reload = 100_000; }
    let before = sim.unit(tank).unwrap().hp;
    for _ in 0..200 { sim.step(&[Vec::new(), Vec::new()]); }
    let after = sim.unit(tank).map(|u| u.hp).unwrap_or(0);
    assert!(after <= before - max_hp / 5, "IED field must deal at least 20% max HP in 200 ticks: before={before} after={after}");
    assert!(after > 0, "the tank should survive five IED strikes");
}
