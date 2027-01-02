//! Deterministic AI commander for skirmish mode. Runs INSIDE `SimWorld::step` and
//! issues the exact same `Cmd`/`apply_cmd` rules as human players, so every lockstep
//! machine computes identical AI behavior without transmitting AI orders.

use crate::core::{cell_from_sub, dist_sq, range_sq, sub_from_cell};
use crate::rules::defs::{is_mcv, BuildingKind, Faction, UnitKind, WeaponKind};
use crate::rules::orders::{Order, Cmd};

use super::SimWorld;

impl SimWorld {
    pub(crate) fn run_ai_commander(&mut self, team: usize) {
        let difficulty = self.ai_difficulties[team].unwrap_or(1);
        let interval = match difficulty {
            0 => 30,
            2 => 14,
            _ => 20,
        };
        if (self.tick + team as u32 * 11) % interval != 0 { return; }
        let t = team as u8;
        let faction = self.players[team].faction;
        let diff = difficulty;

        // 1. Base building plan (counts include under-construction so we never double-place).
        let e_plant = match faction { Faction::IronPact => BuildingKind::EnergyPlant, Faction::AutoSwarm => BuildingKind::FusionCell, Faction::ProxyForce => BuildingKind::ProxyGenerator };
        let c_plant = match faction { Faction::IronPact => BuildingKind::ComputeCenter, Faction::AutoSwarm => BuildingKind::EdgeCompute, Faction::ProxyForce => BuildingKind::ProxyCachePit };
        let f1 = match faction { Faction::IronPact => BuildingKind::ArmorFactory, Faction::AutoSwarm => BuildingKind::DroneAssembly, Faction::ProxyForce => BuildingKind::ProxyGarage };
        let radar = match faction { Faction::IronPact => BuildingKind::RadarStation, Faction::AutoSwarm => BuildingKind::RelayMast, Faction::ProxyForce => BuildingKind::ProxyScanner };
        let f2 = match faction { Faction::IronPact => BuildingKind::ArtilleryYard, Faction::AutoSwarm => BuildingKind::AeroHive, Faction::ProxyForce => BuildingKind::ProxyDroneShop };
        let ciws = match faction { Faction::IronPact => BuildingKind::CiwsSite, Faction::AutoSwarm => BuildingKind::MicroCiws, Faction::ProxyForce => BuildingKind::ProxyManpad };
        let laser = match faction { Faction::IronPact => BuildingKind::LaserSite, Faction::AutoSwarm => BuildingKind::LaserNest, Faction::ProxyForce => BuildingKind::ProxySniperNest };
        let ew = match faction { Faction::IronPact => BuildingKind::EwStation, Faction::AutoSwarm => BuildingKind::JammerNode, Faction::ProxyForce => BuildingKind::ProxyIedField };

        let mins = (self.tick as u32 / 3600) as usize; // +1 desired tier every 3 minutes
        let wants: Vec<(BuildingKind, usize)> = if faction == Faction::ProxyForce {
            // ProxyForce build order: generators → garage → drone shop → tunnel → IED → MANPADS → radar.
            vec![
                (BuildingKind::ProxyGenerator, 2 + mins / 2),
                (BuildingKind::ProxyGarage, 1 + mins / 3),
                (BuildingKind::ProxyDroneShop, 1 + mins / 3),
                (BuildingKind::ProxyTunnel, 1),
                (BuildingKind::ProxyIedField, 2),
                (BuildingKind::ProxyManpad, 1 + mins / 4),
                (BuildingKind::ProxyCachePit, 1),
                (BuildingKind::ProxyScanner, 1),
            ]
        } else {
            vec![
                (e_plant, (2 + mins / 2).min(5)),
                (c_plant, (1 + mins / 2).min(4)),
                (f1, (1 + (self.tick as usize / 5200)).min(3)),
                (radar, 1),
                (ciws, (1 + mins / 3).min(3)),
                (f2, 1 + (self.tick as usize / 7000).min(1)),
                (laser, (1 + mins / 4).min(2)),
                (ew, 1),
            ]
        };
        for &(kind, want) in &wants {
            if self.count_buildings(t, kind, true) >= want { continue; }
            let d = kind.def();
            // Keep a small reserve so construction never starves unit queues.
            if self.players[team].energy < d.cost_e as i64 + 260 || self.players[team].compute < d.cost_c as i64 + 120 {
                continue;
            }
            if let Some((x, z)) = self.find_ai_build_spot(t, kind) {
                self.apply_cmd(t, &Cmd::PlaceBuilding { kind, x, z });
                break; // one new placement per AI decision tick
            }
        }

        // 2. Unit production mix.
        let recon_kind = match faction { Faction::IronPact => UnitKind::BrigadeRecon, Faction::AutoSwarm => UnitKind::SwarmRecon, Faction::ProxyForce => UnitKind::ProxyMotorbike };
        let mcv_kind = match faction { Faction::IronPact => UnitKind::BrigadeMcv, Faction::AutoSwarm => UnitKind::SwarmMcv, Faction::ProxyForce => UnitKind::ProxyCommandTruck };
        if self.count_units(t, recon_kind) < (3 + diff.min(1) as usize) {
            self.apply_cmd(t, &Cmd::QueueUnit { unit: recon_kind });
        }
        if self.count_units(t, mcv_kind) == 0 && self.tick > 900 {
            self.apply_cmd(t, &Cmd::QueueUnit { unit: mcv_kind });
        }
        let pools: Vec<(BuildingKind, &[UnitKind])> = match faction {
            Faction::IronPact => vec![
                (BuildingKind::ArmorFactory, &[UnitKind::BrigadeMbt, UnitKind::BrigadeMbt, UnitKind::BrigadeIfv, UnitKind::BrigadeLaserAd, UnitKind::BrigadeCiws, UnitKind::BrigadeMbt, UnitKind::BrigadeEw] as &[UnitKind]),
                (BuildingKind::ArtilleryYard, &[UnitKind::BrigadeLmr, UnitKind::BrigadeHowitzer, UnitKind::BrigadeMlrs, UnitKind::BrigadeLmr]),
            ],
            Faction::AutoSwarm => vec![
                (BuildingKind::DroneAssembly, &[UnitKind::SwarmUgv, UnitKind::SwarmLmr, UnitKind::SwarmUgv, UnitKind::SwarmCiws, UnitKind::SwarmRocket, UnitKind::SwarmHeavy, UnitKind::SwarmLmr] as &[UnitKind]),
                (BuildingKind::AeroHive, &[UnitKind::SwarmFpv, UnitKind::SwarmBomber, UnitKind::SwarmFpv, UnitKind::SwarmJammer, UnitKind::SwarmFpv]),
            ],
            Faction::ProxyForce => Vec::new(),
        };
        for (bkind, pool) in pools {
            // Find producers of this kind with open queue slots; queue one unit each.
            let blds: Vec<u32> = self.buildings.iter().flatten()
                .filter(|b| b.team == t && b.kind == bkind && b.completed() && b.emp_ticks == 0 && b.queue.len() < 3)
                .map(|b| b.id).collect();
            for bid in blds {
                if self.players[team].energy < 600 || self.players[team].compute < 180 {
                    // Economy first: allow cheaper frontline unit when rich enough for it.
                    let cheap = pool[0];
                    if self.players[team].energy >= cheap.def().cost_e as i64 + 300 {
                        self.apply_cmd(t, &Cmd::QueueUnit { unit: cheap });
                    }
                    continue;
                }
                let idx = ((self.tick / 20) as usize + bid as usize) % pool.len();
                self.apply_cmd(t, &Cmd::QueueUnit { unit: pool[idx] });
            }
        }
        if faction == Faction::ProxyForce {
            // Deterministic 10-slot mix: 60% gun/rocket trucks, 30% suicide drones, 10% motorbikes.
            let cycle = [
                UnitKind::ProxyGunTruck, UnitKind::ProxyRocketTruck, UnitKind::ProxySuicideDrone,
                UnitKind::ProxyGunTruck, UnitKind::ProxyRocketTruck, UnitKind::ProxyGunTruck,
                UnitKind::ProxySuicideDrone, UnitKind::ProxyRocketTruck, UnitKind::ProxySuicideDrone,
                UnitKind::ProxyMotorbike,
            ];
            let idx = ((self.tick / 20) as usize + team * 3) % cycle.len();
            for offset in 0..2 {
                let want = cycle[(idx + offset) % cycle.len()];
                let producer_ready = self.buildings.iter().flatten().any(|b| {
                    b.team == t && b.completed() && b.emp_ticks == 0
                        && want.def().producers.contains(&b.kind) && b.queue.len() < 3
                });
                if producer_ready && self.players[team].energy >= want.def().cost_e as i64 + 80 {
                    self.apply_cmd(t, &Cmd::QueueUnit { unit: want });
                }
            }
        }

        // 3. Tactical commands every second.
        if self.tick % 20 != 0 { return; }
        let my_spawn = self.spawn_positions[team];
        let enemy_spawn = self.spawn_positions.iter().enumerate()
            .filter(|(i, _)| !self.allied(*i as u8, team as u8) && !self.players[*i].defeated)
            .min_by_key(|(_, (x, z))| (x - my_spawn.0).pow(2) + (z - my_spawn.1).pow(2))
            .map(|(_, p)| *p).unwrap_or(my_spawn);
        let hq_pos = self.buildings.iter().flatten()
            .find(|b| b.team == t && matches!(b.kind, BuildingKind::BrigadeHq | BuildingKind::SwarmHive | BuildingKind::ProxyCave))
            .map(|b| b.center_sub())
            .unwrap_or((sub_from_cell(my_spawn.0), sub_from_cell(my_spawn.1)));

        // Detect intruders near our base.
        let mut intruders: Vec<u32> = Vec::new();
        for u in self.units.iter().flatten() {
            if !self.allied(u.team, t) && u.hp > 0
                && self.fog.cell_visible(team, cell_from_sub(u.x), cell_from_sub(u.z))
                && dist_sq(u.x, u.z, hq_pos.0, hq_pos.1) <= range_sq(19)
            {
                intruders.push(u.id);
            }
        }

        // Recon drones: keep 1 hovering in midfield to spot, send others toward enemy perimeter.
        let mut idle_recon = Vec::new();
        let mut idle_fighters = Vec::new();
        let mut idle_artillery = Vec::new();
        let mut idle_fpv = Vec::new();
        let mut idle_mcv = Vec::new();

        for u in self.units.iter().flatten() {
            if u.team != t || u.hp <= 0 { continue; }
            if is_mcv(u.kind) {
                if matches!(u.order, Order::Idle) { idle_mcv.push(u.id); }
                continue;
            }
            if u.kind == recon_kind {
                if matches!(u.order, Order::Idle | Order::Hold) { idle_recon.push(u.id); }
            } else if matches!(u.order, Order::Idle) {
                match u.kind.def().weapon.kind {
                    WeaponKind::Artillery | WeaponKind::RocketSalvo | WeaponKind::LmrSwarm => idle_artillery.push(u.id),
                    WeaponKind::Suicide => idle_fpv.push(u.id),
                    WeaponKind::None => {}
                    _ => idle_fighters.push(u.id),
                }
            }
        }

        // Send idle spare MCV to expand away from base.
        for mid in idle_mcv {
            let dir = if my_spawn.0 < 48 { 13 } else { -13 };  // 36→48中线，10→13偏移
            self.apply_cmd(t, &Cmd::Move { units: vec![mid], x: (my_spawn.0 + dir).clamp(5, 90), z: (my_spawn.1 + 8).clamp(5, 90), attack_move: false });
        }

        // Capture strategic resource nodes with small early detachments when not under threat.
        if intruders.is_empty() && !idle_fighters.is_empty() && self.tick % 100 == 0 {
            for n in &self.nodes {
                if n.owner != team as i8 {
                    // Move 2 idle fighters to secure node; they auto-defend there.
                    let two: Vec<u32> = idle_fighters.iter().take(2).copied().collect();
                    if two.len() == 2 {
                        self.apply_cmd(t, &Cmd::Move { units: two, x: n.x, z: n.z, attack_move: true });
                    }
                    break;
                }
            }
        }

        if !intruders.is_empty() {
            let target = intruders[0];
            let all: Vec<u32> = idle_fighters.iter().chain(idle_artillery.iter()).chain(idle_fpv.iter()).copied().collect();
            if !all.is_empty() {
                self.apply_cmd(t, &Cmd::Attack { units: all, target });
            }
            return;
        }

        // ProxyForce tunnel network: dig a forward link and push idle raiders through it.
        if faction == Faction::ProxyForce {
            let tunnel = self.buildings.iter().flatten()
                .find(|b| b.team == t && b.kind == BuildingKind::ProxyTunnel && b.completed())
                .map(|b| (b.x, b.z));
            if let Some((tx, tz)) = tunnel {
                let existing = self.tunnel_links.iter().find(|l| l.team == t).copied();
                if existing.is_none() && self.tick % 200 == 0 && self.players[team].energy >= super::TUNNEL_COST_E + 300 {
                    let dx = (enemy_spawn.0 - tx).signum();
                    let dz = (enemy_spawn.1 - tz).signum();
                    let (mut gx, mut gz) = (tx + dx * 12, tz + dz * 12);
                    if let Some((nx, nz)) = self.grid.nearest_ground_cell(gx, gz, 6) { gx = nx; gz = nz; }
                    self.apply_cmd(t, &Cmd::BuildTunnel { from_x: tx, from_z: tz, to_x: gx, to_z: gz });
                }
                if let Some(link) = self.tunnel_links.iter().find(|l| l.team == t).copied() {
                    let raiders: Vec<u32> = self.units.iter().flatten()
                        .filter(|u| u.team == t && u.kind == UnitKind::ProxyTunnelRaiders && matches!(u.order, Order::Idle))
                        .map(|u| u.id).collect();
                    for rid in raiders {
                        if let Some(slot) = self.units.get_mut(rid as usize).and_then(|s| s.as_mut()) {
                            slot.order = Order::UseTunnel { exit_x: link.to_x, exit_z: link.to_z };
                        }
                    }
                }
            }
        }

        // Keep recon drones forward of enemy positions (feeds BVR kill chain & spots stealth).
        for rid in idle_recon {
            let side = ((rid % 3) as i32 - 1) * 6;
            let dx = (enemy_spawn.0 - my_spawn.0).signum();
            let dz = (enemy_spawn.1 - my_spawn.1).signum();
            let rx = (enemy_spawn.0 + side - dx * 5).clamp(3, 68);
            let rz = (enemy_spawn.1 - dz * 6).clamp(3, 68);
            self.apply_cmd(t, &Cmd::Move { units: vec![rid], x: rx, z: rz, attack_move: false });
        }

        let wave_size = match diff { 0 => 16, 2 => 7, _ => 11 };
        let ready_count = idle_fighters.len() + idle_artillery.len() + idle_fpv.len();
        let pressure_attack = self.tick > 2400 && ready_count >= 6;
        if ready_count >= wave_size || pressure_attack {
            // Pick target: enemy AA building priority for FPV saturation, main HQ for armor.
            // Enemy entities are targetable only while their footprint center is currently
            // visible to this team. Explored-but-hidden cells must not leak live state.
            let enemy_aa = self.buildings.iter().flatten()
                .filter(|b| {
                    let cx = b.x + b.kind.def().w as i32 / 2;
                    let cz = b.z + b.kind.def().h as i32 / 2;
                    !self.allied(b.team, t) && b.hp > 0
                        && b.kind.def().weapon.intercepts
                        && self.fog.cell_visible(team, cx, cz)
                })
                .map(|b| (b.id, b.x, b.z)).next();
            let enemy_hq = self.buildings.iter().flatten()
                .filter(|b| {
                    let cx = b.x + b.kind.def().w as i32 / 2;
                    let cz = b.z + b.kind.def().h as i32 / 2;
                    !self.allied(b.team, t) && b.hp > 0 && self.fog.cell_visible(team, cx, cz)
                })
                .min_by_key(|b| {
                    let (bx, bz) = b.center_sub();
                    dist_sq(bx, bz, hq_pos.0, hq_pos.1)
                })
                .map(|b| (b.id, b.x + b.kind.def().w as i32 / 2, b.z + b.kind.def().h as i32 / 2));

            if let Some((_, tx, tz)) = enemy_hq {
                // Pre-attack electromagnetic suppression & recon sweep on target cluster.
                if self.players[team].emp_cd == 0 && self.players[team].energy >= 800 && self.players[team].compute >= 700 {
                    self.apply_cmd(t, &Cmd::SupportPower { power: 0, x: tx, z: tz });
                }
                if self.players[team].recon_cd == 0 && self.players[team].energy >= 400 && self.players[team].compute >= 300 {
                    self.apply_cmd(t, &Cmd::SupportPower { power: 1, x: tx, z: tz });
                }
                // Mixed assault group pushes on AttackMove; artillery & LMR launchers bombard BVR.
                self.apply_cmd(t, &Cmd::Move { units: idle_fighters, x: tx, z: tz, attack_move: true });
                self.apply_cmd(t, &Cmd::AttackGround { units: idle_artillery, x: tx, z: tz });
                if let Some((aid, ax, az)) = enemy_aa {
                    self.apply_cmd(t, &Cmd::Attack { units: idle_fpv, target: aid });
                    let _ = (ax, az);
                } else if let Some((hid, _, _)) = enemy_hq {
                    self.apply_cmd(t, &Cmd::Attack { units: idle_fpv, target: hid });
                }
            }
        }
        let _ = cell_from_sub(hq_pos.0);
    }

    fn find_ai_build_spot(&self, team: u8, kind: BuildingKind) -> Option<(i32, i32)> {
        // Anchor around main base centroid or HQ position.
        let anchor = self.buildings.iter().flatten()
            .find(|b| b.team == team && matches!(b.kind, BuildingKind::BrigadeHq | BuildingKind::SwarmHive | BuildingKind::ProxyCave) && b.completed())
            .or_else(|| self.buildings.iter().flatten().find(|b| b.team == team && b.completed()));
        let (ax, az) = anchor.map(|b| (b.x + b.kind.def().w as i32 / 2, b.z + b.kind.def().h as i32 / 2))?;
        for r in 2..20i32 {
            let mut best: Option<(i32, i32, i32)> = None; // (score, x, z)
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r { continue; }
                    let x = ax + dx - (kind.def().w as i32 / 2);
                    let z = az + dz - (kind.def().h as i32 / 2);
                    if self.placement_valid_for(team, kind, x, z, true) {
                        // Prefer spots away from other buildings so base does not become a solid maze.
                        let score = dx.abs() + dz.abs();
                        if best.map_or(true, |(bs, _, _)| score < bs) { best = Some((score, x, z)); }
                    }
                }
            }
            if let Some((_, x, z)) = best { return Some((x, z)); }
        }
        None
    }
}
