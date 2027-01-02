//! Combat state machines: BVR target designation links, missile/artillery projectiles,
//! laser & CIWS interception, tank APS, loitering munition swarms, EW blinding and damage.

use crate::core::pathfind::find_path;
use crate::core::{cell_from_sub, dist_sq, range_sq, sub_from_cell, MAP_H, MAP_W, SUB};
use crate::rules::defs::{armor_mult, BuildingKind, UnitKind, WeaponDef, WeaponKind};
use crate::rules::orders::{pack_cell, unpack_cell, Order};

use super::{step_towards, Lmr, LmrStage, Projectile, SimEvent, SimWorld};

const ORBIT_12: [(i64, i64); 12] = [
    (2, 0), (2, 1), (1, 2), (0, 2), (-1, 2), (-2, 1),
    (-2, 0), (-2, -1), (-1, -2), (0, -2), (1, -2), (2, -1),
];

#[derive(Clone, Copy, Debug)]
pub struct FireSolution {
    pub spot_x: i64,
    pub spot_z: i64,
    pub precise: bool,
    pub bvr: bool,
}

impl SimWorld {
    pub fn effective_sight(&self, u: &super::Unit) -> u32 {
        let base = u.kind.def().sight;
        if u.emp_ticks > 0 { (base / 5).max(2) }
        else if u.jam_ticks > 0 { (base * 3 / 10).max(3) }
        else { base }
    }

    /// Locate a friendly, non-jammed sensor providing target coordinates for `team`.
    /// Returns spotter position and whether it is a precision designator (drone/radar).
    pub fn fire_solution(&self, team: u8, sx: i64, sz: i64, tx: i64, tz: i64, weapon_range: u32, own_sight: u32) -> Option<FireSolution> {
        let d2 = dist_sq(sx, sz, tx, tz);
        if d2 <= range_sq(own_sight) {
            return Some(FireSolution { spot_x: sx, spot_z: sz, precise: false, bvr: false });
        }
        // Beyond own sight: require active BVR spotter link and stay within weapon range.
        // Precision designators give +25% max range and +25% damage.
        if d2 > ((weapon_range as i64 * 5 / 4) * SUB) * ((weapon_range as i64 * 5 / 4) * SUB) {
            return None;
        }
        // 1. Precision designators (recon drones or powered radar towers) near target.
        for u in self.units.iter().flatten() {
            if u.team == team && u.kind.def().bvr_spotter && u.jam_ticks == 0 && u.emp_ticks == 0 {
                if dist_sq(u.x, u.z, tx, tz) <= range_sq(u.kind.def().sight) {
                    return Some(FireSolution { spot_x: u.x, spot_z: u.z, precise: true, bvr: true });
                }
            }
        }
        for b in self.buildings.iter().flatten() {
            let d = b.kind.def();
            if b.team == team && matches!(b.kind, BuildingKind::RadarStation | BuildingKind::RelayMast) && b.completed() && b.emp_ticks == 0 && !self.players[b.team as usize].brownout {
                let (bx, bz) = b.center_sub();
                if dist_sq(bx, bz, tx, tz) <= range_sq(d.sight) {
                    return Some(FireSolution { spot_x: bx, spot_z: bz, precise: true, bvr: true });
                }
            }
        }
        // 2. General frontline spotters (any non-jammed friendly unit or building seeing target).
        for u in self.units.iter().flatten() {
            if u.team == team && u.jam_ticks == 0 && u.emp_ticks == 0 && u.kind.def().weapon.kind != WeaponKind::LmrSwarm {
                let r = u.kind.def().sight.min(10);
                if dist_sq(u.x, u.z, tx, tz) <= range_sq(r) {
                    return Some(FireSolution { spot_x: u.x, spot_z: u.z, precise: false, bvr: true });
                }
            }
        }
        // 3. Temporary satellite/recon-pulse illumination (fog already marked VISIBLE).
        if self.fog.cell_visible(team as usize, cell_from_sub(tx), cell_from_sub(tz)) {
            return Some(FireSolution { spot_x: tx - 3 * SUB, spot_z: tz - 3 * SUB, precise: false, bvr: true });
        }
        None
    }

    pub fn is_pos_jammed(&self, victim_team: u8, x: i64, z: i64) -> bool {
        for u in self.units.iter().flatten() {
            let r = u.kind.def().jammer_radius;
            if r > 0 && !self.allied(u.team, victim_team) && u.emp_ticks == 0 && dist_sq(x, z, u.x, u.z) <= range_sq(r) {
                return true;
            }
        }
        for b in self.buildings.iter().flatten() {
            let r = b.kind.def().jammer_radius;
            if r > 0 && !self.allied(b.team, victim_team) && b.completed() && b.emp_ticks == 0 && !self.players[b.team as usize].brownout {
                let (bx, bz) = b.center_sub();
                if dist_sq(x, z, bx, bz) <= range_sq(r) { return true; }
            }
        }
        false
    }

    pub fn deal_damage_to_entity(&mut self, target_id: u32, raw_damage: i32, wkind: WeaponKind) {
        let mult = armor_mult(wkind, self.armor_class_of(target_id).unwrap_or(0)).max(10);
        let dmg = ((raw_damage * mult) / 100).max(1);
        if let Some(u) = self.units.get_mut(target_id as usize).and_then(|u| u.as_mut()) {
            u.hp -= dmg;
        } else if let Some(b) = self.buildings.get_mut(target_id as usize).and_then(|b| b.as_mut()) {
            b.hp -= dmg;
            b.under_attack_ticks = 90;
            let team = b.team;
            self.events.push(SimEvent::UnderAttack { team });
        }
    }

    pub fn armor_class_of(&self, id: u32) -> Option<u8> {
        if let Some(u) = self.unit(id) {
            return Some(if u.air { 3 } else if u.kind.def().heavy_armor { 1 } else { 0 });
        }
        if self.building(id).is_some() { return Some(2); }
        None
    }

    pub fn apply_area_damage(&mut self, attacker_team: u8, x: i64, z: i64, damage: i32, radius_sub: i64, wkind: WeaponKind, skip_id: u32) {
        if radius_sub <= 0 { return; }
        let r2 = radius_sub * radius_sub;
        let inner2 = (radius_sub / 2) * (radius_sub / 2);
        let mut victims: Vec<(u32, i64)> = Vec::new();
        for u in self.units.iter().flatten() {
            if !self.allied(u.team, attacker_team) && u.hp > 0 && u.id != skip_id && !u.air {
                let d2 = dist_sq(u.x, u.z, x, z);
                if d2 <= r2 { victims.push((u.id, d2)); }
            }
        }
        for b in self.buildings.iter().flatten() {
            if !self.allied(b.team, attacker_team) && b.hp > 0 && b.id != skip_id {
                let d = b.kind.def();
                let d2 = super::dist_sq_to_rect(x, z, b.x as i64 * SUB, b.z as i64 * SUB, d.w, d.h);
                if d2 <= r2 { victims.push((b.id, d2)); }
            }
        }
        for (vid, d2) in victims {
            let factor = if d2 <= inner2 { 100 } else { 65 };
            self.deal_damage_to_entity(vid, damage * factor / 100, wkind);
        }
    }

    pub(super) fn can_engage_target(&self, shooter_team: u8, w: &WeaponDef, target_id: u32) -> Option<(i64, i64, bool)> {
        let team = self.entity_team(target_id)?;
        if self.allied(team, shooter_team) { return None; }
        if let Some(u) = self.unit(target_id) {
            if u.hp <= 0 || !self.unit_visible_to(u, shooter_team) { return None; }
            if (u.air && !w.vs_air) || (!u.air && !w.vs_ground) { return None; }
            return Some((u.x, u.z, u.air));
        }
        if let Some(b) = self.building(target_id) {
            if b.hp <= 0 || w.vs_ground == false { return None; }
            let (cx, cz) = (b.x as i64 * SUB + b.kind.def().w as i64 * SUB / 2, b.z as i64 * SUB + b.kind.def().h as i64 * SUB / 2);
            // A building is a live target only while currently visible. EXPLORED cells
            // retain terrain knowledge, not the enemy building's current state/position.
            if !self.building_visible_to(b, shooter_team) { return None; }
            return Some((cx, cz, false));
        }
        None
    }

    fn distance_to_target(&self, target_id: u32, px: i64, pz: i64) -> Option<i64> {
        if let Some(u) = self.unit(target_id) { return Some(dist_sq(px, pz, u.x, u.z)); }
        if let Some(b) = self.building(target_id) {
            let d = b.kind.def();
            return Some(super::dist_sq_to_rect(px, pz, b.x as i64 * SUB, b.z as i64 * SUB, d.w, d.h));
        }
        None
    }

    fn step_unit_with_path(&mut self, u: &mut super::Unit, tx: i64, tz: i64, step: u32, tick_seed: u32) -> bool {
        if u.air {
            let (nx, nz) = step_towards(u.x, u.z, tx, tz, step);
            u.x = nx; u.z = nz;
            return dist_sq(u.x, u.z, tx, tz) <= (SUB * SUB / 4);
        }
        // 1. Prefer direct unobstructed movement toward target.
        let (nx, nz) = step_towards(u.x, u.z, tx, tz, step);
        let tcx = cell_from_sub(nx);
        let tcz = cell_from_sub(nz);
        let cur_cx = cell_from_sub(u.x);
        let cur_cz = cell_from_sub(u.z);
        if self.grid.ground_passable(tcx, tcz) && !(tcx != cur_cx && tcz != cur_cz && (!self.grid.ground_passable(tcx, cur_cz) || !self.grid.ground_passable(cur_cx, tcz))) {
            u.x = nx; u.z = nz;
            u.path_cache.clear();
            return dist_sq(u.x, u.z, tx, tz) <= (SUB * SUB / 3);
        }
        // 2. Cached A* path following; recompute periodically or when empty.
        if u.path_cache.is_empty() || tick_seed % 30 == 0 {
            let dest = (cell_from_sub(tx).clamp(1, MAP_W as i32 - 2), cell_from_sub(tz).clamp(1, MAP_H as i32 - 2));
            let start = (cur_cx, cur_cz);
            u.path_cache = find_path(&self.grid, start, dest, false, 1400).into_iter().map(|(x, z)| pack_cell(x, z)).collect();
        }
        if let Some(&wp) = u.path_cache.first() {
            let (wx, wz) = unpack_cell(wp);
            let wtx = sub_from_cell(wx);
            let wtz = sub_from_cell(wz);
            let (nx, nz) = step_towards(u.x, u.z, wtx, wtz, step);
            u.x = nx; u.z = nz;
            if dist_sq(u.x, u.z, wtx, wtz) <= (SUB / 2) * (SUB / 2) {
                u.path_cache.remove(0);
            }
        }
        dist_sq(u.x, u.z, tx, tz) <= (SUB * SUB)
    }

    pub fn update_units(&mut self) {
        // Air-defense interceptors run FIRST each tick so their reload is spent
        // shooting down incoming missiles & loitering munitions before ground plinking.
        self.run_air_defense_interceptors();

        let n = self.units.len();
        for i in 0..n {
            let Some(mut u) = self.units[i].take() else { continue };
            if u.hp <= 0 { self.units[i] = Some(u); continue; }
            if u.emp_ticks > 0 {
                self.units[i] = Some(u);
                continue;
            }
            let ud = u.kind.def();
            let w = ud.weapon;
            let eff_sight = self.effective_sight(&u);
            let speed = ud.speed_sub;

            // Suicide FPV drones fly directly onto their assigned target / ground point.
            if w.kind == WeaponKind::Suicide && w.suicide {
                let goal = match &u.order {
                    Order::Attack { target, .. } => self.entity_center(*target).or(Some((u.x, u.z))),
                    Order::Move { goal_x, goal_z, .. } => Some((sub_from_cell(*goal_x), sub_from_cell(*goal_z))),
                    _ => None,
                };
                if let Some((gx, gz)) = goal {
                    let moving = matches!(u.order, Order::Attack { .. } | Order::Move { .. });
                    if moving {
                        u.aim_x = gx; u.aim_z = gz;
                        let (nx, nz) = step_towards(u.x, u.z, gx, gz, speed);
                        u.x = nx; u.z = nz;
                        let trig = (SUB * 14 / 10) * (SUB * 14 / 10);
                        if dist_sq(u.x, u.z, gx, gz) <= trig {
                            self.apply_area_damage(u.team, gx, gz, w.damage, (w.splash_tenths as i64) * SUB / 10, WeaponKind::Suicide, 0);
                            self.events.push(SimEvent::Explosion { x: gx, z: gz, big: true, air: false });
                            u.hp = 0;
                            self.units[i] = Some(u);
                            continue;
                        }
                    }
                }
                self.units[i] = Some(u);
                continue;
            }

            let mut desired_target: Option<u32> = None;
            let mut pursue = false;
            match u.order.clone() {
                Order::Idle | Order::Hold => {}
                Order::UseTunnel { exit_x, exit_z } => {
                    if u.kind == UnitKind::ProxyTunnelRaiders {
                        let ex = exit_x.clamp(1, MAP_W as i32 - 2);
                        let ez = exit_z.clamp(1, MAP_H as i32 - 2);
                        if self.grid.ground_passable(ex, ez) {
                            self.clear_unit_occ(u.id);
                            u.x = sub_from_cell(ex);
                            u.z = sub_from_cell(ez);
                            u.prev_x = u.x;
                            u.prev_z = u.z;
                            let idx = self.grid.idx(ex, ez);
                            if self.grid.ground_occ[idx] == 0 { self.grid.ground_occ[idx] = u.id; }
                        }
                    }
                    u.order = Order::Idle;
                }
                Order::Attack { target, pursue: p } => {
                    if self.can_engage_target(u.team, &w, target).is_some() {
                        desired_target = Some(target);
                        pursue = p;
                    } else if self.entity_team(target).is_none() || self.entity_team(target) == Some(u.team) {
                        u.order = Order::Idle;
                    }
                }
                Order::AttackGround { x, z } => {
                    if w.vs_ground && w.kind != WeaponKind::None {
                        u.aim_x = x; u.aim_z = z;
                        if u.reload == 0 {
                            if w.kind == WeaponKind::LmrSwarm {
                                if u.jam_ticks == 0 && dist_sq(u.x, u.z, x, z) <= range_sq(w.range) {
                                    self.fire_weapon_at(u.team, u.x, u.z, x, z, 0, w, false, true, Some((x - 2 * SUB, z)));
                                    u.reload = w.cooldown;
                                    u.reveal_ticks = 50;
                                }
                            } else if let Some(sol) = self.fire_solution(u.team, u.x, u.z, x, z, w.range, eff_sight).filter(|s| !s.bvr || u.jam_ticks == 0) {
                                let rmin2 = (w.min_range as i64 * SUB) * (w.min_range as i64 * SUB);
                                let d2 = dist_sq(u.x, u.z, x, z);
                                if d2 >= rmin2 {
                                    self.fire_weapon_at(u.team, u.x, u.z, x, z, 0, w, sol.precise, sol.bvr, Some((sol.spot_x, sol.spot_z)));
                                    u.reload = w.cooldown;
                                    u.reveal_ticks = 50;
                                }
                            }
                        }
                    }
                }
                Order::Move { waypoints, goal_x, goal_z, attack_move } => {
                    // Auto-acquire along attack-move or close self-defense while moving.
                    if w.kind != WeaponKind::None {
                        desired_target = self.acquire_nearest_in_range(&u, eff_sight, &w, true);
                        if desired_target.is_some() { pursue = false; }
                    }
                    if desired_target.is_none() {
                        if let Some(&wp) = waypoints.first() {
                            let (wx, wz) = unpack_cell(wp);
                            let wtx = sub_from_cell(wx);
                            let wtz = sub_from_cell(wz);
                            let reached = self.step_unit_with_path(&mut u, wtx, wtz, speed, self.tick);
                            if reached {
                                if let Order::Move { waypoints: ref mut list, .. } = u.order {
                                    if !list.is_empty() { list.remove(0); }
                                }
                            }
                        } else {
                            u.order = Order::Idle;
                        }
                    }
                    let _ = (goal_x, goal_z, attack_move);
                }
            }

            // If standing still (Idle/Hold/Attack) acquire nearby enemies automatically.
            if desired_target.is_none() && matches!(u.order, Order::Idle | Order::Hold) && w.kind != WeaponKind::None {
                desired_target = self.acquire_nearest_in_range(&u, eff_sight, &w, false);
            }

            if let Some(tid) = desired_target {
                if let Some((tx, tz, t_air)) = self.can_engage_target(u.team, &w, tid) {
                    u.aim_x = tx; u.aim_z = tz;
                    let d2 = self.distance_to_target(tid, u.x, u.z).unwrap_or(i64::MAX);
                    let sol = self.fire_solution(u.team, u.x, u.z, tx, tz, w.range, eff_sight).filter(|s| !s.bvr || u.jam_ticks == 0);
                    let mut range_cells = w.range;
                    let mut precise = false;
                    let mut bvr = false;
                    let mut sol_pos = (u.x, u.z);
                    if let Some(s) = sol {
                        if s.bvr {
                            range_cells = if s.precise { w.range * 5 / 4 } else { w.range };
                            precise = s.precise;
                            bvr = true;
                            sol_pos = (s.spot_x, s.spot_z);
                        }
                    }
                    let in_min = d2 >= (w.min_range as i64 * SUB) * (w.min_range as i64 * SUB);
                    let in_range = d2 <= range_sq(range_cells);
                    let has_solution = sol.is_some();
                    if in_min && in_range && has_solution {
                        if u.reload == 0 {
                            self.fire_weapon_at(u.team, u.x, u.z, tx, tz, if t_air || w.intercepts { tid } else { tid }, w, precise, bvr, Some(sol_pos));
                            u.reload = w.cooldown;
                            u.reveal_ticks = 50;
                        }
                        // Stationary engagement when already inside weapon envelope.
                    } else if pursue {
                        // Move into firing envelope.
                        let goal_d = if in_range && !has_solution { 0 } else { 0 };
                        let _ = goal_d;
                        let u_id = u.id; self.step_unit_with_path(&mut u, tx, tz, speed, self.tick.wrapping_add(u_id));
                    }
                }
            }
            self.units[i] = Some(u);
        }
    }

    fn acquire_nearest_in_range(&self, u: &super::Unit, eff_sight: u32, w: &WeaponDef, _attack_move_mode: bool) -> Option<u32> {
        let max_r = if w.kind == WeaponKind::LmrSwarm { w.range } else { w.range.max(1) };
        let _ = eff_sight;
        let max2 = range_sq(max_r.max(1));
        let mut best: Option<(i64, u32)> = None;
        for other in self.units.iter().flatten() {
            if self.allied(other.team, u.team) || other.hp <= 0 { continue; }
            if (other.air && !w.vs_air) || (!other.air && !w.vs_ground) { continue; }
            if !self.unit_visible_to(other, u.team) { continue; }
            let d2 = dist_sq(u.x, u.z, other.x, other.z);
            if d2 <= max2 && best.map_or(true, |(bd, _)| d2 < bd) {
                best = Some((d2, other.id));
            }
        }
        for b in self.buildings.iter().flatten() {
            if self.allied(b.team, u.team) || b.hp <= 0 || !w.vs_ground { continue; }
            let d = b.kind.def();
            if !self.building_visible_to(b, u.team) { continue; }
            let d2 = super::dist_sq_to_rect(u.x, u.z, b.x as i64 * SUB, b.z as i64 * SUB, d.w, d.h);
            if d2 <= max2 && best.map_or(true, |(bd, _)| d2 < bd) {
                best = Some((d2, b.id));
            }
        }
        best.map(|(_, id)| id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fire_weapon_at(&mut self, team: u8, sx: i64, sz: i64, tx: i64, tz: i64, target_id: u32, w: WeaponDef, precise: bool, bvr: bool, spot: Option<(i64, i64)>) {
        let bonus_dmg = if precise { w.damage + w.damage / 4 } else { w.damage };
        match w.kind {
            WeaponKind::Laser => {
                if target_id != 0 { self.deal_damage_to_entity(target_id, bonus_dmg, WeaponKind::Laser); }
                else { self.apply_area_damage(team, tx, tz, bonus_dmg, SUB, WeaponKind::Laser, 0); }
                self.events.push(SimEvent::Shot { sx, sz, tx, tz, salt: 26, talt: 14, team, kind: WeaponKind::Laser });
            }
            WeaponKind::Autocannon | WeaponKind::Ciws => {
                if target_id != 0 { self.deal_damage_to_entity(target_id, bonus_dmg, w.kind); }
                self.events.push(SimEvent::Shot { sx, sz, tx, tz, salt: 20, talt: 10, team, kind: w.kind });
            }
            WeaponKind::Cannon | WeaponKind::Artillery | WeaponKind::RocketSalvo | WeaponKind::AtMissile => {
                let count = w.salvo.max(1);
                for _k in 0..count {
                    let (jx, jz) = if count > 1 {
                        (self.rng.range_i64(-SUB, SUB), self.rng.range_i64(-SUB, SUB))
                    } else { (0, 0) };
                    let (dx, dz) = if w.kind == WeaponKind::RocketSalvo && target_id == 0 { (tx + jx, tz + jz) } else { (tx, tz) };
                    let d = crate::core::isqrt((dist_sq(sx, sz, dx, dz).max(1)) as u64) as i64;
                    let speed_sub: u32 = match w.kind {
                        WeaponKind::Cannon => SUB as u32,             // 20 cells/s
                        WeaponKind::Artillery => (SUB * 16 / 20) as u32, // 16 cells/s lobbed shell
                        WeaponKind::RocketSalvo => (SUB / 2) as u32,   // 10 cells/s rockets (intercept window)
                        _ => (SUB * 11 / 20) as u32,                   // ATGM ~11 cells/s
                    };
                    let total_f = ((d as u32).max(speed_sub) + speed_sub - 1) / speed_sub;
                    let interceptable = matches!(w.kind, WeaponKind::RocketSalvo | WeaponKind::AtMissile);
                    let proj = Projectile {
                        id: self.alloc_id(),
                        team,
                        kind: w.kind,
                        x: sx, z: sz, prev_x: sx, prev_z: sz, sx, sz, dx, dz,
                        target_unit: if w.kind == WeaponKind::AtMissile || w.kind == WeaponKind::RocketSalvo { target_id } else { target_id },
                        speed_sub,
                        damage: bonus_dmg,
                        splash_sub: (w.splash_tenths as i64) * SUB / 10,
                        flight: 0,
                        total_flight: total_f.max(2),
                        interceptable,
                        hp: w.missile_hp.max(40),
                    };
                    self.projectiles.push(proj);
                }
                if bvr {
                    if let Some((px, pz)) = spot {
                        self.events.push(SimEvent::DataLink { sx, sz, px, pz, tx, tz, team });
                    }
                }
                self.events.push(SimEvent::Shot { sx, sz, tx, tz, salt: 22, talt: 8, team, kind: w.kind });
            }
            WeaponKind::LmrSwarm => {
                let count = w.salvo.max(1);
                for k in 0..count {
                    let jx = self.rng.range_i64(-SUB, SUB);
                    let jz = self.rng.range_i64(-SUB, SUB);
                    let sx0 = sx + (k as i64 - count as i64 / 2) * 180;
                    let lmr = Lmr {
                        id: self.alloc_id(),
                        team,
                        x: sx0, z: sz, prev_x: sx0, prev_z: sz,
                        alt: 40 + (k as i32 % 4) * 8,
                        dest_x: (tx + jx).clamp(SUB, (MAP_W as i64 - 2) * SUB),
                        dest_z: (tz + jz).clamp(SUB, (MAP_H as i64 - 2) * SUB),
                        stage: LmrStage::Approach,
                        timer: 240, // 12s loiter window
                        orbit_step: ((k as usize * 2) % 12) as u8,
                        dive_target: 0,
                        hp: w.missile_hp.max(80),
                        damage: w.damage,
                        splash_tenths: w.splash_tenths,
                    };
                    self.lmrs.push(Some(lmr));
                }
                if bvr {
                    if let Some((px, pz)) = spot {
                        self.events.push(SimEvent::DataLink { sx, sz, px, pz, tx, tz, team });
                    }
                }
                self.events.push(SimEvent::Shot { sx, sz, tx, tz, salt: 20, talt: 30, team, kind: WeaponKind::LmrSwarm });
            }
            _ => {}
        }
    }

    /// ProxyForce roadside IED fields: every 40 ticks each completed field damages hostile
    /// ground units within 3 cells for 10% of their max HP. APS cannot intercept it.
    pub fn update_ied_fields(&mut self) {
        if self.tick % super::IED_PERIOD != 0 { return; }
        let fields: Vec<(u8, i64, i64)> = self.buildings.iter().flatten()
            .filter(|b| b.kind == BuildingKind::ProxyIedField && b.completed() && b.hp > 0 && b.emp_ticks == 0)
            .map(|b| { let (x, z) = b.center_sub(); (b.team, x, z) })
            .collect();
        if fields.is_empty() { return; }
        let r2 = range_sq(super::IED_RADIUS);
        let teams = self.teams.clone();
        let mut hits: Vec<(u32, i32)> = Vec::new();
        for (team, fx, fz) in fields {
            for u in self.units.iter().flatten() {
                if u.air || u.hp <= 0 || u.team == team { continue; }
                if teams.get(u.team as usize) == teams.get(team as usize) { continue; }
                if dist_sq(u.x, u.z, fx, fz) > r2 { continue; }
                let dmg = (u.kind.def().max_hp / 10).max(1);
                hits.push((u.id, dmg));
            }
        }
        for (id, dmg) in hits {
            if let Some(u) = self.units.get_mut(id as usize).and_then(|s| s.as_mut()) {
                u.hp -= dmg;
            }
        }
    }

    pub fn update_lmrs(&mut self) {
        let n = self.lmrs.len();
        for i in 0..n {
            let Some(mut l) = self.lmrs[i].take() else { continue };
            if l.hp <= 0 { continue; }
            let jammed = self.is_pos_jammed(l.team, l.x, l.z);
            match l.stage {
                LmrStage::Approach => {
                    let (nx, nz) = step_towards(l.x, l.z, l.dest_x, l.dest_z, (SUB / 2) as u32);
                    l.x = nx; l.z = nz;
                    if l.alt < 70 { l.alt += 2; }
                    if dist_sq(l.x, l.z, l.dest_x, l.dest_z) <= (SUB * 2) * (SUB * 2) {
                        l.stage = LmrStage::Loiter;
                        l.timer = 240;
                    }
                }
                LmrStage::Loiter => {
                    // Onboard seeker searches for ground targets within 9 cells unless jammed by EW.
                    if !jammed {
                        let sr2 = range_sq(9);
                        let mut best: Option<(i64, u32)> = None;
                        for u in self.units.iter().flatten() {
                            if !self.allied(u.team, l.team) && !u.air && u.hp > 0 {
                                let d2 = dist_sq(u.x, u.z, l.x, l.z);
                                if d2 <= sr2 && best.map_or(true, |(bd, _)| d2 < bd) { best = Some((d2, u.id)); }
                            }
                        }
                        for b in self.buildings.iter().flatten() {
                            if !self.allied(b.team, l.team) && b.hp > 0 {
                                let (bx, bz) = b.center_sub();
                                let d2 = dist_sq(bx, bz, l.x, l.z);
                                if d2 <= sr2 && best.map_or(true, |(bd, _)| d2 < bd) { best = Some((d2, b.id)); }
                            }
                        }
                        if let Some((_, tid)) = best {
                            l.stage = LmrStage::Dive;
                            l.dive_target = tid;
                            l.timer = 180;
                        }
                    }
                    if l.stage == LmrStage::Loiter {
                        // Orbit clockwise around assigned patrol point (12-point polygon, integer math).
                        if self.tick % 12 == 0 { l.orbit_step = (l.orbit_step + 1) % 12; }
                        let (ox, oz) = ORBIT_12[l.orbit_step as usize % 12];
                        let tx = l.dest_x + ox * (SUB / 2);
                        let tz = l.dest_z + oz * (SUB / 2);
                        let (nx, nz) = step_towards(l.x, l.z, tx, tz, (SUB * 3 / 10) as u32);
                        l.x = nx; l.z = nz;
                        l.timer = l.timer.saturating_sub(1);
                        if l.timer == 0 {
                            // Fuel exhausted: harmless ground self-destruct (small pop, no area damage).
                            self.events.push(SimEvent::Explosion { x: l.x, z: l.z, big: false, air: true });
                            l.hp = 0;
                        }
                    }
                }
                LmrStage::Dive => {
                    let target_pos = if l.dive_target != 0 {
                        if let Some(p) = self.entity_center(l.dive_target) { Some(p) } else { None }
                    } else { None };
                    let (gx, gz) = target_pos.unwrap_or((l.dest_x, l.dest_z));
                    let (nx, nz) = step_towards(l.x, l.z, gx, gz, (SUB * 16 / 20) as u32);
                    l.x = nx; l.z = nz;
                    if l.alt > 10 { l.alt = (l.alt - 4).max(10); }
                    l.timer = l.timer.saturating_sub(1);
                    if dist_sq(l.x, l.z, gx, gz) <= (SUB) * (SUB) || l.timer == 0 {
                        self.apply_area_damage(l.team, gx, gz, l.damage, (l.splash_tenths as i64) * SUB / 10, WeaponKind::LmrSwarm, 0);
                        self.events.push(SimEvent::Explosion { x: gx, z: gz, big: true, air: false });
                        l.hp = 0;
                    }
                }
            }
            self.lmrs[i] = Some(l);
        }
    }

    fn run_air_defense_interceptors(&mut self) {
        // Units with intercept capability (Laser AD / CIWS vehicles).
        for i in 0..self.units.len() {
            let Some(u_ref) = self.unit(i as u32) else { continue };
            let w = u_ref.kind.def().weapon;
            if !w.intercepts { continue; }
            let team = u_ref.team;
            let ux = u_ref.x; let uz = u_ref.z;
            if u_ref.reload > 0 || u_ref.emp_ticks > 0 { continue; }
            self.interceptor_fire_one(team, ux, uz, true, i, w);
        }
        // Fixed air-defense buildings (laser batteries offline in brownout or EMP; CIWS keeps running).
        let brownout_flags: Vec<bool> = self.players.iter().map(|p| p.brownout).collect();
        for i in 0..self.buildings.len() {
            let Some(b_ref) = self.building(i as u32) else { continue };
            let w = b_ref.kind.def().weapon;
            if !w.intercepts || !b_ref.completed() || b_ref.reload > 0 || b_ref.emp_ticks > 0 { continue; }
            if w.kind == WeaponKind::Laser && brownout_flags[b_ref.team as usize] { continue; }
            let team = b_ref.team;
            let (bx, bz) = b_ref.center_sub();
            let bidx = i;
            // Wrap index via sentinel u32 offset: pass through helper with is_unit=false.
            self.interceptor_fire_one_building(team, bx, bz, bidx, w);
        }
    }

    fn interceptor_fire_one(&mut self, team: u8, ix: i64, iz: i64, is_unit: bool, idx: usize, w: WeaponDef) {
        let r2 = range_sq(w.range);
        let mut best_proj: Option<(i64, usize)> = None;
        for (pi, p) in self.projectiles.iter().enumerate() {
            if p.hp <= 0 || self.allied(p.team, team) || !p.interceptable { continue; }
            let d2 = dist_sq(ix, iz, p.x, p.z);
            if d2 <= r2 && best_proj.map_or(true, |(bd, _)| d2 < bd) { best_proj = Some((d2, pi)); }
        }
        let mut best_lmr: Option<(i64, usize)> = None;
        for (li, l) in self.lmrs.iter().enumerate() {
            let Some(l) = l else { continue };
            if l.hp <= 0 || self.allied(l.team, team) { continue; }
            let d2 = dist_sq(ix, iz, l.x, l.z);
            if d2 <= r2 && best_lmr.map_or(true, |(bd, _)| d2 < bd) { best_lmr = Some((d2, li)); }
        }
        // Choose nearest incoming missile or LMR; tie prefers projectile.
        let pick_proj = match (best_proj, best_lmr) {
            (Some((pd, pi)), Some((ld, li))) => {
                if pd <= ld { Some((true, pi)) } else { Some((false, li)) }
            }
            (Some((_, pi)), None) => Some((true, pi)),
            (None, Some((_, li))) => Some((false, li)),
            (None, None) => None,
        };
        if let Some((is_proj, idx_t)) = pick_proj {
            if is_proj {
                let (tx, tz) = (self.projectiles[idx_t].x, self.projectiles[idx_t].z);
                let hit = if w.kind == WeaponKind::Laser { true } else { self.rng.chance_pct(72) };
                if hit {
                    let aa_dmg = if w.kind == WeaponKind::Laser { w.damage } else { 38 };
                    self.projectiles[idx_t].hp -= aa_dmg;
                    if self.projectiles[idx_t].hp <= 0 {
                        self.events.push(SimEvent::Explosion { x: tx, z: tz, big: false, air: true });
                    }
                }
                self.events.push(SimEvent::Shot { sx: ix, sz: iz, tx, tz, salt: 24, talt: 65, team, kind: w.kind });
            } else {
                let (tx, tz, alt) = (self.lmrs[idx_t].as_ref().unwrap().x, self.lmrs[idx_t].as_ref().unwrap().z, self.lmrs[idx_t].as_ref().unwrap().alt);
                let hit = if w.kind == WeaponKind::Laser { true } else { self.rng.chance_pct(72) };
                if hit {
                    let aa_dmg = if w.kind == WeaponKind::Laser { w.damage } else { 36 };
                    if let Some(l) = self.lmrs[idx_t].as_mut() {
                        l.hp -= aa_dmg;
                        if l.hp <= 0 { self.events.push(SimEvent::Explosion { x: tx, z: tz, big: false, air: true }); }
                    }
                }
                self.events.push(SimEvent::Shot { sx: ix, sz: iz, tx, tz, salt: 24, talt: alt + 20, team, kind: w.kind });
            }
            self.set_interceptor_reload(is_unit, idx, w.cooldown);
            return;
        }
        // Otherwise engage nearby enemy air units with AA guns/lasers.
        if w.vs_air {
            let mut best_air: Option<(i64, u32, i64, i64)> = None;
            for u in self.units.iter().flatten() {
                if !self.allied(u.team, team) && u.air && u.hp > 0 {
                    let d2 = dist_sq(ix, iz, u.x, u.z);
                    if d2 <= r2 && best_air.map_or(true, |(bd, ..)| d2 < bd) { best_air = Some((d2, u.id, u.x, u.z)); }
                }
            }
            if let Some((_, uid, tx, tz)) = best_air {
                self.deal_damage_to_entity(uid, w.damage, w.kind);
                self.events.push(SimEvent::Shot { sx: ix, sz: iz, tx, tz, salt: 24, talt: 90, team, kind: w.kind });
                self.set_interceptor_reload(is_unit, idx, w.cooldown);
            }
        }
    }

    fn interceptor_fire_one_building(&mut self, team: u8, ix: i64, iz: i64, idx: usize, w: WeaponDef) {
        self.interceptor_fire_one(team, ix, iz, false, idx, w);
    }

    fn set_interceptor_reload(&mut self, is_unit: bool, idx: usize, ticks: u32) {
        if is_unit {
            if let Some(Some(u)) = self.units.get_mut(idx) { u.reload = ticks; }
        } else if let Some(Some(b)) = self.buildings.get_mut(idx) {
            b.reload = ticks;
        }
    }

    pub fn update_projectiles_and_air_defense(&mut self) {
        // Tank Active Protection Systems (APS): destroy incoming missiles near MBT.
        let n = self.units.len();
        for i in 0..n {
            let aps_info = self.units[i].as_ref().and_then(|u| {
                if u.kind == UnitKind::BrigadeMbt && u.aps > 0 && u.emp_ticks == 0 { Some((u.x, u.z, u.aps)) } else { None }
            });
            if let Some((mx, mz, _)) = aps_info {
                let r2 = (SUB * 32 / 10) * (SUB * 32 / 10);
                if let Some(pi) = self.projectiles.iter().position(|p| p.hp > 0 && !self.allied(p.team, self.units[i].as_ref().unwrap().team) && p.interceptable && dist_sq(p.x, p.z, mx, mz) <= r2) {
                    let (px, pz) = (self.projectiles[pi].x, self.projectiles[pi].z);
                    self.projectiles[pi].hp = 0;
                    if let Some(u) = self.units[i].as_mut() { u.aps = u.aps.saturating_sub(1); }
                    self.events.push(SimEvent::Explosion { x: px, z: pz, big: false, air: true });
                }
            }
        }

        // Advance surviving projectiles; interceptors already fired above so destroyed
        // missiles never reach their destination.
        let mut idx = 0;
        while idx < self.projectiles.len() {
            if self.projectiles[idx].hp <= 0 {
                self.projectiles.swap_remove(idx);
                continue;
            }
            let (tid, team, kind, dmg, splash) = {
                let p = &self.projectiles[idx];
                (p.target_unit, p.team, p.kind, p.damage, p.splash_sub)
            };
            if tid != 0 {
                if let Some((tx, tz)) = self.entity_center(tid) {
                    self.projectiles[idx].dx = tx;
                    self.projectiles[idx].dz = tz;
                }
            }
            let (x, z, dx, dz, step) = {
                let p = &self.projectiles[idx];
                (p.x, p.z, p.dx, p.dz, p.speed_sub as i64)
            };
            let dist_now = crate::core::isqrt((dist_sq(x, z, dx, dz).max(0)) as u64) as i64;
            self.projectiles[idx].flight += 1;
            let arrived = dist_now <= step;
            if !arrived {
                let (nx, nz) = step_towards(x, z, dx, dz, step as u32);
                self.projectiles[idx].x = nx;
                self.projectiles[idx].z = nz;
                idx += 1;
            } else {
                // Impact!
                if tid != 0 && self.entity_team(tid).map_or(false, |t| t != team) {
                    self.deal_damage_to_entity(tid, dmg, kind);
                }
                if splash > 0 {
                    self.apply_area_damage(team, dx, dz, dmg * 62 / 100, splash, kind, tid);
                }
                self.events.push(SimEvent::Explosion { x: dx, z: dz, big: matches!(kind, WeaponKind::Artillery | WeaponKind::RocketSalvo), air: false });
                self.projectiles.swap_remove(idx);
            }
        }
    }

    /// External helper used by unit tests to spawn a raw missile projectile directly.
    pub fn test_spawn_missile(&mut self, team: u8, sx: i64, sz: i64, tx: i64, tz: i64, target_id: u32) -> u32 {
        let w = crate::rules::defs::unit_def(UnitKind::BrigadeMbt).weapon;
        let _ = w;
        let id = self.alloc_id();
        let speed = SUB / 2;
        let d = crate::core::isqrt(dist_sq(sx, sz, tx, tz).max(1) as u64) as i64;
        self.projectiles.push(Projectile {
            id, team, kind: WeaponKind::AtMissile, x: sx, z: sz, prev_x: sx, prev_z: sz, sx, sz, dx: tx, dz: tz,
            target_unit: target_id, speed_sub: speed as u32, damage: 200, splash_sub: 0, flight: 0,
            total_flight: ((d as u32) / speed as u32).max(2), interceptable: true, hp: 60,
        });
        id
    }
}
