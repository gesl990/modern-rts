//! Original game data: factions, maps, buildings, units, weapons and terrain.

use bevy::prelude::*;
use fixed::types::I32F32;

pub const PLAYER: u8 = 0;
pub const ENEMY: u8 = 1;

pub const MAP_W: u16 = 72;
pub const MAP_H: u16 = 40;
/// Cells around a Command Center where buildings may be placed.
pub const BUILD_RADIUS: i32 = 10;

/// Convert cells to fixed-point world coordinates.
pub fn fx(v: i32) -> I32F32 {
    I32F32::from_num(v)
}

pub fn cell_center(cell: (u16, u16)) -> (I32F32, I32F32) {
    (
        I32F32::from_num(cell.0) + I32F32::from_num(5) / I32F32::from_num(10),
        I32F32::from_num(cell.1) + I32F32::from_num(5) / I32F32::from_num(10),
    )
}

pub fn world_to_cell(x: I32F32, y: I32F32) -> Option<(u16, u16)> {
    if x < I32F32::ZERO || y < I32F32::ZERO {
        return None;
    }
    let cx = x.to_num::<u32>();
    let cy = y.to_num::<u32>();
    if cx >= MAP_W as u32 || cy >= MAP_H as u32 {
        None
    } else {
        Some((cx as u16, cy as u16))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Faction {
    BlueShield,
    RedForge,
}

impl Faction {
    pub const ALL: [Faction; 2] = [Faction::BlueShield, Faction::RedForge];

    pub fn name(self) -> &'static str {
        match self {
            Faction::BlueShield => "BLUE SHIELD DEFENSE",
            Faction::RedForge => "RED FORGE SYNDICATE",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Faction::BlueShield => "BLUE SHIELD",
            Faction::RedForge => "RED FORGE",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Faction::BlueShield => {
                "Networked precision warfare. Orbital uplink grants +20% weapon range while the command post, power and compute are online. Fast modular base deployment."
            }
            Faction::RedForge => {
                "Heavy saturation and disposable swarms. Battlefield salvage converts destroyed enemies into credits. Command posts carry a defensive autocannon and all structures are reinforced."
            }
        }
    }

    pub fn other(self) -> Faction {
        match self {
            Faction::BlueShield => Faction::RedForge,
            Faction::RedForge => Faction::BlueShield,
        }
    }

    pub fn color(self) -> Color {
        match self {
            Faction::BlueShield => Color::srgb(0.20, 0.82, 1.0),
            Faction::RedForge => Color::srgb(1.0, 0.40, 0.28),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TerrainKind {
    #[default]
    Open,
    HighGround,
    Forest,
    Rock,
    Water,
}

impl TerrainKind {
    pub fn is_blocked(self) -> bool {
        matches!(self, TerrainKind::Rock | TerrainKind::Water)
    }

    pub fn is_buildable(self) -> bool {
        matches!(self, TerrainKind::Open | TerrainKind::HighGround)
    }

    pub fn speed_percent(self) -> i32 {
        match self {
            TerrainKind::HighGround => 85,
            TerrainKind::Forest => 70,
            _ => 100,
        }
    }

    pub fn color(self) -> Color {
        match self {
            TerrainKind::Open => Color::srgb(0.06, 0.11, 0.15),
            TerrainKind::HighGround => Color::srgb(0.14, 0.19, 0.14),
            TerrainKind::Forest => Color::srgb(0.08, 0.18, 0.12),
            TerrainKind::Rock => Color::srgb(0.22, 0.25, 0.29),
            TerrainKind::Water => Color::srgb(0.03, 0.15, 0.25),
        }
    }
}

#[derive(Clone, Copy)]
pub struct MapInfo {
    pub name: &'static str,
    pub subtitle: &'static str,
    pub description: &'static str,
}

pub const MAPS: [MapInfo; 4] = [
    MapInfo {
        name: "TWIN STRAITS",
        subtitle: "Naval chokepoint",
        description: "A deep channel splits the continent with only two northern and southern bridges. Fight for the bridges and the island ore.",
    },
    MapInfo {
        name: "IRON STEPPE",
        subtitle: "Open armored plain",
        description: "Wide plains cut by a winding river and three crossings. Forests and high ground reward combined arms.",
    },
    MapInfo {
        name: "ASHEN BASIN",
        subtitle: "Mountain corridors",
        description: "Two rock ridges funnel ground forces through a few passes. Hold the gaps and control the central plateau.",
    },
    MapInfo {
        name: "CORAL CHAIN",
        subtitle: "Archipelago campaign",
        description: "An island chain in open water. Expand across stepping-stone islands and seize the ore-rich bases.",
    },
];

pub struct GeneratedMap {
    pub terrain: Vec<TerrainKind>,
    pub ore: Vec<u32>,
    pub spawns: [(u16, u16); 2],
}

fn hash2(x: u32, y: u32) -> u32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn idx(x: u16, y: u16) -> usize {
    y as usize * MAP_W as usize + x as usize
}

fn fill_circle(
    terrain: &mut [TerrainKind],
    cx: i32,
    cy: i32,
    r: i32,
    kind: TerrainKind,
    overwrite: bool,
) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
                continue;
            }
            let i = idx(x as u16, y as u16);
            if overwrite || terrain[i] == TerrainKind::Open {
                terrain[i] = kind;
            }
        }
    }
}

fn set_cell(terrain: &mut [TerrainKind], x: i32, y: i32, kind: TerrainKind) {
    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
        return;
    }
    terrain[idx(x as u16, y as u16)] = kind;
}

fn scatter_rocks(terrain: &mut [TerrainKind], modulus: u32, keep_clear: &[(u16, u16, i32)]) {
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            let i = idx(x, y);
            if terrain[i] != TerrainKind::Open {
                continue;
            }
            if hash2(x as u32, y as u32) % modulus != 0 {
                continue;
            }
            let blocked = keep_clear.iter().any(|&(cx, cy, r)| {
                let dx = x as i32 - cx as i32;
                let dy = y as i32 - cy as i32;
                dx * dx + dy * dy <= r * r
            });
            if !blocked {
                terrain[i] = TerrainKind::Rock;
            }
        }
    }
}

pub fn generate_map(index: usize) -> GeneratedMap {
    let mut terrain = vec![TerrainKind::Open; MAP_W as usize * MAP_H as usize];
    let spawns = [(10, 20), (62, 20)];
    let ore_fields: Vec<(u16, u16, i32)>;

    match index % 4 {
        0 => {
            // Twin Straits
            for y in 0..MAP_H as i32 {
                let bridge = (8..=11).contains(&y) || (28..=31).contains(&y);
                for x in 33..=37 {
                    set_cell(
                        &mut terrain,
                        x,
                        y,
                        if bridge {
                            TerrainKind::Open
                        } else {
                            TerrainKind::Water
                        },
                    );
                }
            }
            fill_circle(&mut terrain, 21, 10, 4, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 51, 30, 4, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 18, 31, 4, TerrainKind::Forest, false);
            fill_circle(&mut terrain, 54, 9, 4, TerrainKind::Forest, false);
            fill_circle(&mut terrain, 36, 20, 2, TerrainKind::HighGround, false);
            ore_fields = vec![
                (16, 20, 2),
                (56, 20, 2),
                (26, 5, 2),
                (46, 35, 2),
                (12, 33, 2),
                (60, 7, 2),
            ];
        }
        1 => {
            // Iron Steppe
            for y in 0..MAP_H as i32 {
                let bridge = (8..=10).contains(&y) || (29..=31).contains(&y);
                let center = 36 + ((y / 5) % 3) - 1;
                for dx in -1..=1 {
                    set_cell(
                        &mut terrain,
                        center + dx,
                        y,
                        if bridge {
                            TerrainKind::Open
                        } else {
                            TerrainKind::Water
                        },
                    );
                }
            }
            fill_circle(&mut terrain, 22, 12, 5, TerrainKind::Forest, false);
            fill_circle(&mut terrain, 50, 28, 5, TerrainKind::Forest, false);
            fill_circle(&mut terrain, 18, 30, 4, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 54, 10, 4, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 36, 20, 3, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 26, 20, 3, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 46, 20, 3, TerrainKind::HighGround, false);
            ore_fields = vec![
                (16, 20, 2),
                (56, 20, 2),
                (24, 34, 2),
                (48, 6, 2),
                (12, 8, 2),
                (60, 32, 2),
            ];
        }
        2 => {
            // Ashen Basin
            for y in 0..MAP_H as i32 {
                let gap_left = (5..=9).contains(&y) || (17..=21).contains(&y) || (30..=34).contains(&y);
                let gap_right = (7..=11).contains(&y) || (19..=23).contains(&y) || (28..=32).contains(&y);
                if !gap_left {
                    for x in 22..=24 {
                        set_cell(&mut terrain, x, y, TerrainKind::Rock);
                    }
                }
                if !gap_right {
                    for x in 47..=49 {
                        set_cell(&mut terrain, x, y, TerrainKind::Rock);
                    }
                }
            }
            fill_circle(&mut terrain, 36, 20, 5, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 15, 10, 4, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 57, 30, 4, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 16, 30, 4, TerrainKind::Forest, false);
            fill_circle(&mut terrain, 56, 10, 4, TerrainKind::Forest, false);
            ore_fields = vec![
                (15, 20, 2),
                (57, 20, 2),
                (33, 12, 2),
                (39, 28, 2),
                (11, 32, 2),
                (61, 8, 2),
            ];
        }
        _ => {
            // Coral Chain
            terrain.fill(TerrainKind::Water);
            let islands: &[(i32, i32, i32)] = &[
                (10, 20, 8),
                (22, 16, 7),
                (34, 22, 7),
                (46, 16, 7),
                (58, 22, 7),
                (62, 20, 8),
            ];
            for &(cx, cy, r) in islands {
                fill_circle(&mut terrain, cx, cy, r, TerrainKind::Open, true);
            }
            for &(cx, cy, r) in islands {
                fill_circle(&mut terrain, cx, cy, (r - 3).max(1), TerrainKind::Forest, false);
            }
            fill_circle(&mut terrain, 34, 22, 3, TerrainKind::HighGround, false);
            fill_circle(&mut terrain, 46, 16, 3, TerrainKind::HighGround, false);
            ore_fields = vec![
                (15, 19, 2),
                (27, 19, 2),
                (39, 20, 2),
                (51, 17, 2),
                (58, 21, 2),
                (22, 12, 1),
                (46, 11, 1),
            ];
        }
    }

    // Clear spawn areas and buildable ring around them.
    for &(sx, sy) in &spawns {
        fill_circle(&mut terrain, sx as i32, sy as i32, 7, TerrainKind::Open, true);
    }

    let keep: Vec<(u16, u16, i32)> = spawns
        .iter()
        .map(|&(x, y)| (x, y, 7))
        .chain(ore_fields.iter().map(|&(x, y, r)| (x, y, r + 2)))
        .collect();
    scatter_rocks(&mut terrain, 71, &keep);

    // Make sure both spawn areas are surrounded by open buildable ground.
    for &(sx, sy) in &spawns {
        fill_circle(&mut terrain, sx as i32, sy as i32, 5, TerrainKind::Open, true);
    }

    let mut ore = vec![0u32; MAP_W as usize * MAP_H as usize];
    for &(cx, cy, r) in &ore_fields {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let x = cx as i32 + dx;
                let y = cy as i32 + dy;
                if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
                    continue;
                }
                let (xu, yu) = (x as u16, y as u16);
                let near_spawn = spawns.iter().any(|&(sx, sy)| {
                    let ddx = sx as i32 - x;
                    let ddy = sy as i32 - y;
                    ddx * ddx + ddy * ddy <= 16
                });
                if near_spawn {
                    continue;
                }
                if !terrain[idx(xu, yu)].is_buildable() {
                    continue;
                }
                ore[idx(xu, yu)] = 600 + hash2(x as u32, y as u32) % 300;
            }
        }
    }

    GeneratedMap {
        terrain,
        ore,
        spawns,
    }
}

pub fn ore_color() -> Color {
    Color::srgb(1.0, 0.78, 0.25)
}

/// Producer categories (four independent production queues per team).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum ProducerKind {
    Arms,
    War,
    Drone,
    Robot,
}

impl ProducerKind {
    pub const ALL: [ProducerKind; 4] = [
        ProducerKind::Arms,
        ProducerKind::War,
        ProducerKind::Drone,
        ProducerKind::Robot,
    ];

    pub fn index(self) -> usize {
        match self {
            ProducerKind::Arms => 0,
            ProducerKind::War => 1,
            ProducerKind::Drone => 2,
            ProducerKind::Robot => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ProducerKind::Arms => "ARMS FACTORY",
            ProducerKind::War => "WAR FACTORY",
            ProducerKind::Drone => "DRONE WORKS",
            ProducerKind::Robot => "ROBOTICS LAB",
        }
    }

    pub fn building(self) -> BuildingKind {
        match self {
            ProducerKind::Arms => BuildingKind::ArmsFactory,
            ProducerKind::War => BuildingKind::WarFactory,
            ProducerKind::Drone => BuildingKind::DroneFactory,
            ProducerKind::Robot => BuildingKind::RobotFactory,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponKind {
    Rifle,
    Cannon,
    Laser,
    Missile,
    Rocket,
    Drone,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponSpec {
    pub range: I32F32,
    pub damage: i32,
    pub cooldown: u32,
    pub can_hit_air: bool,
    pub can_hit_ground: bool,
    pub splash: I32F32,
    pub kind: WeaponKind,
}

pub fn weapon(
    range: i32,
    damage: i32,
    cooldown: u32,
    can_hit_air: bool,
    can_hit_ground: bool,
    splash: i32,
    kind: WeaponKind,
) -> Option<WeaponSpec> {
    Some(WeaponSpec {
        range: fx(range),
        damage,
        cooldown,
        can_hit_air,
        can_hit_ground,
        splash: fx(splash),
        kind,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum UnitKind {
    Mcv,
    ExoSquad,
    FpvTeam,
    CompositeMbt,
    SpLaserAa,
    BoxRocket,
    StealthDrone,
    EwVehicle,
    ReconDrone,
    SwarmDrone,
    LoiteringMunition,
    RobotDog,
    Humanoid,
    MiningDrone,
}

impl UnitKind {
    pub const ALL: [UnitKind; 14] = [
        UnitKind::Mcv,
        UnitKind::ExoSquad,
        UnitKind::FpvTeam,
        UnitKind::CompositeMbt,
        UnitKind::SpLaserAa,
        UnitKind::BoxRocket,
        UnitKind::StealthDrone,
        UnitKind::EwVehicle,
        UnitKind::ReconDrone,
        UnitKind::SwarmDrone,
        UnitKind::LoiteringMunition,
        UnitKind::RobotDog,
        UnitKind::Humanoid,
        UnitKind::MiningDrone,
    ];

    pub fn name(self) -> &'static str {
        match self {
            UnitKind::Mcv => "Base Vehicle",
            UnitKind::ExoSquad => "Exo Squad",
            UnitKind::FpvTeam => "FPV Cell",
            UnitKind::CompositeMbt => "Composite MBT",
            UnitKind::SpLaserAa => "Laser AA",
            UnitKind::BoxRocket => "Box Rocket Arty",
            UnitKind::StealthDrone => "Stealth Strike UAV",
            UnitKind::EwVehicle => "EW Vehicle",
            UnitKind::ReconDrone => "Recon Drone",
            UnitKind::SwarmDrone => "Swarm Drone",
            UnitKind::LoiteringMunition => "Loitering Munition",
            UnitKind::RobotDog => "Robot Dog",
            UnitKind::Humanoid => "Humanoid",
            UnitKind::MiningDrone => "Mining Drone",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            UnitKind::Mcv => "Deploys into a Command Center",
            UnitKind::ExoSquad => "Powered infantry, cheap general-purpose line",
            UnitKind::FpvTeam => "Fiber-optic FPV cell, anti-armor strike",
            UnitKind::CompositeMbt => "Composite armor and active protection",
            UnitKind::SpLaserAa => "Laser and gun combined anti-air system",
            UnitKind::BoxRocket => "Long-range box rocket artillery",
            UnitKind::StealthDrone => "Stealth strike UAV, ATGM armed",
            UnitKind::EwVehicle => "Full-spectrum jammer, suppresses enemy range",
            UnitKind::ReconDrone => "Long-range reconnaissance UAV",
            UnitKind::SwarmDrone => "Low-cost expendable drone swarm",
            UnitKind::LoiteringMunition => "Autonomous loitering munition",
            UnitKind::RobotDog => "Quadruped scout and assault robot",
            UnitKind::Humanoid => "Humanoid combat robot",
            UnitKind::MiningDrone => "Autonomous ore harvester",
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            UnitKind::Mcv => 1500,
            UnitKind::ExoSquad => 200,
            UnitKind::FpvTeam => 250,
            UnitKind::CompositeMbt => 650,
            UnitKind::SpLaserAa => 500,
            UnitKind::BoxRocket => 600,
            UnitKind::StealthDrone => 500,
            UnitKind::EwVehicle => 550,
            UnitKind::ReconDrone => 200,
            UnitKind::SwarmDrone => 90,
            UnitKind::LoiteringMunition => 140,
            UnitKind::RobotDog => 160,
            UnitKind::Humanoid => 280,
            UnitKind::MiningDrone => 0,
        }
    }

    pub fn build_ticks(self) -> u32 {
        match self {
            UnitKind::Mcv => 600,
            UnitKind::ExoSquad => 90,
            UnitKind::FpvTeam => 100,
            UnitKind::CompositeMbt => 200,
            UnitKind::SpLaserAa => 170,
            UnitKind::BoxRocket => 190,
            UnitKind::StealthDrone => 170,
            UnitKind::EwVehicle => 160,
            UnitKind::ReconDrone => 80,
            UnitKind::SwarmDrone => 45,
            UnitKind::LoiteringMunition => 70,
            UnitKind::RobotDog => 70,
            UnitKind::Humanoid => 100,
            UnitKind::MiningDrone => 90,
        }
    }

    pub fn hp(self) -> i32 {
        match self {
            UnitKind::Mcv => 500,
            UnitKind::ExoSquad => 60,
            UnitKind::FpvTeam => 50,
            UnitKind::CompositeMbt => 420,
            UnitKind::SpLaserAa => 220,
            UnitKind::BoxRocket => 140,
            UnitKind::StealthDrone => 80,
            UnitKind::EwVehicle => 170,
            UnitKind::ReconDrone => 40,
            UnitKind::SwarmDrone => 14,
            UnitKind::LoiteringMunition => 13,
            UnitKind::RobotDog => 45,
            UnitKind::Humanoid => 95,
            UnitKind::MiningDrone => 80,
        }
    }

    /// Fixed-point movement speed per tick.
    pub fn speed(self) -> I32F32 {
        let v = match self {
            UnitKind::Mcv => 4,
            UnitKind::ExoSquad => 6,
            UnitKind::FpvTeam => 6,
            UnitKind::CompositeMbt => 7,
            UnitKind::SpLaserAa => 8,
            UnitKind::BoxRocket => 6,
            UnitKind::StealthDrone => 12,
            UnitKind::EwVehicle => 7,
            UnitKind::ReconDrone => 16,
            UnitKind::SwarmDrone => 17,
            UnitKind::LoiteringMunition => 18,
            UnitKind::RobotDog => 11,
            UnitKind::Humanoid => 7,
            UnitKind::MiningDrone => 9,
        };
        fx(v) / fx(100)
    }

    pub fn is_air(self) -> bool {
        matches!(
            self,
            UnitKind::StealthDrone
                | UnitKind::ReconDrone
                | UnitKind::SwarmDrone
                | UnitKind::LoiteringMunition
        )
    }

    pub fn can_deploy(self) -> bool {
        matches!(self, UnitKind::Mcv)
    }

    pub fn is_combat(self) -> bool {
        !matches!(
            self,
            UnitKind::Mcv | UnitKind::MiningDrone | UnitKind::ReconDrone | UnitKind::EwVehicle
        )
    }

    pub fn is_harvester(self) -> bool {
        matches!(self, UnitKind::MiningDrone)
    }

    pub fn compute_cost(self) -> i32 {
        match self {
            UnitKind::Mcv | UnitKind::MiningDrone => 0,
            UnitKind::ExoSquad | UnitKind::FpvTeam | UnitKind::CompositeMbt
            | UnitKind::BoxRocket | UnitKind::RobotDog => 0,
            UnitKind::SpLaserAa | UnitKind::ReconDrone | UnitKind::SwarmDrone
            | UnitKind::LoiteringMunition | UnitKind::Humanoid => 1,
            UnitKind::StealthDrone | UnitKind::EwVehicle => 2,
        }
    }

    pub fn sensor_range(self) -> i32 {
        match self {
            UnitKind::ReconDrone => 15,
            UnitKind::StealthDrone => 10,
            UnitKind::SwarmDrone => 6,
            UnitKind::EwVehicle => 9,
            UnitKind::Mcv => 7,
            _ => 7,
        }
    }

    pub fn jam_radius(self) -> i32 {
        match self {
            UnitKind::EwVehicle => 9,
            _ => 0,
        }
    }

    pub fn producer(self) -> Option<ProducerKind> {
        match self {
            UnitKind::Mcv | UnitKind::MiningDrone => None,
            UnitKind::ExoSquad | UnitKind::FpvTeam => Some(ProducerKind::Arms),
            UnitKind::CompositeMbt
            | UnitKind::SpLaserAa
            | UnitKind::BoxRocket
            | UnitKind::EwVehicle => Some(ProducerKind::War),
            UnitKind::StealthDrone
            | UnitKind::ReconDrone
            | UnitKind::SwarmDrone
            | UnitKind::LoiteringMunition => Some(ProducerKind::Drone),
            UnitKind::RobotDog | UnitKind::Humanoid => Some(ProducerKind::Robot),
        }
    }

    pub fn required_building(self) -> Option<BuildingKind> {
        match self {
            UnitKind::EwVehicle => Some(BuildingKind::ComputeCenter),
            _ => None,
        }
    }

    /// Visual half-size in world cells.
    pub fn visual_size(self) -> f32 {
        match self {
            UnitKind::Mcv => 1.25,
            UnitKind::ExoSquad | UnitKind::FpvTeam | UnitKind::RobotDog => 0.55,
            UnitKind::Humanoid | UnitKind::SwarmDrone | UnitKind::LoiteringMunition => 0.5,
            UnitKind::ReconDrone | UnitKind::StealthDrone => 0.65,
            UnitKind::CompositeMbt | UnitKind::SpLaserAa | UnitKind::BoxRocket
            | UnitKind::EwVehicle | UnitKind::MiningDrone => 0.85,
        }
    }

    pub fn weapon(self) -> Option<WeaponSpec> {
        match self {
            UnitKind::Mcv
            | UnitKind::EwVehicle
            | UnitKind::ReconDrone
            | UnitKind::MiningDrone => None,
            UnitKind::ExoSquad => weapon(3, 12, 18, false, true, 0, WeaponKind::Rifle),
            UnitKind::FpvTeam => weapon(6, 35, 60, false, true, 0, WeaponKind::Missile),
            UnitKind::CompositeMbt => weapon(6, 55, 35, false, true, 0, WeaponKind::Cannon),
            UnitKind::SpLaserAa => weapon(8, 30, 8, true, true, 0, WeaponKind::Laser),
            UnitKind::BoxRocket => weapon(13, 45, 80, false, true, 2, WeaponKind::Rocket),
            UnitKind::StealthDrone => weapon(9, 45, 50, false, true, 0, WeaponKind::Missile),
            UnitKind::SwarmDrone => weapon(3, 6, 12, true, true, 0, WeaponKind::Drone),
            UnitKind::LoiteringMunition => weapon(1, 95, 1, true, true, 2, WeaponKind::Rocket),
            UnitKind::RobotDog => weapon(2, 10, 14, false, true, 0, WeaponKind::Rifle),
            UnitKind::Humanoid => weapon(3, 16, 18, false, true, 0, WeaponKind::Rifle),
        }
    }

    /// Composite MBT active protection reduces incoming direct damage.
    pub fn armor_percent(self) -> i32 {
        match self {
            UnitKind::CompositeMbt => 65,
            UnitKind::SpLaserAa => 80,
            _ => 100,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum BuildingKind {
    CommandCenter,
    PowerPlant,
    Refinery,
    ArmsFactory,
    WarFactory,
    DroneFactory,
    ComputeCenter,
    RobotFactory,
    RadarStation,
    AirDefense,
    EwStation,
}

impl BuildingKind {
    pub const PALETTE: [BuildingKind; 10] = [
        BuildingKind::PowerPlant,
        BuildingKind::Refinery,
        BuildingKind::ArmsFactory,
        BuildingKind::WarFactory,
        BuildingKind::DroneFactory,
        BuildingKind::ComputeCenter,
        BuildingKind::RobotFactory,
        BuildingKind::RadarStation,
        BuildingKind::AirDefense,
        BuildingKind::EwStation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BuildingKind::CommandCenter => "Command Center",
            BuildingKind::PowerPlant => "Power Plant",
            BuildingKind::Refinery => "Ore Refinery",
            BuildingKind::ArmsFactory => "Arms Factory",
            BuildingKind::WarFactory => "War Factory",
            BuildingKind::DroneFactory => "Drone Works",
            BuildingKind::ComputeCenter => "Compute Center",
            BuildingKind::RobotFactory => "Robotics Lab",
            BuildingKind::RadarStation => "Radar Station",
            BuildingKind::AirDefense => "Air Defense",
            BuildingKind::EwStation => "EW Station",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            BuildingKind::CommandCenter => "Core structure. Enables building within its radius.",
            BuildingKind::PowerPlant => "+100 power",
            BuildingKind::Refinery => "Spawns a mining drone, unlocks War Factory",
            BuildingKind::ArmsFactory => "Trains Exo Squads and FPV Cells",
            BuildingKind::WarFactory => "Builds main battle tanks, artillery and EW vehicles",
            BuildingKind::DroneFactory => "Builds drones and loitering munitions",
            BuildingKind::ComputeCenter => "+35 compute. Unlocks Drone Works and EW",
            BuildingKind::RobotFactory => "Builds robot dogs and humanoid robots",
            BuildingKind::RadarStation => "Long-range sensor coverage and artillery spotting",
            BuildingKind::AirDefense => "Fixed SAM / CIWS emplacement",
            BuildingKind::EwStation => "Area jammer that weakens enemy weapon range",
        }
    }

    pub fn cost(self) -> i32 {
        match self {
            BuildingKind::CommandCenter => 0,
            BuildingKind::PowerPlant => 300,
            BuildingKind::Refinery => 500,
            BuildingKind::ArmsFactory => 350,
            BuildingKind::WarFactory => 550,
            BuildingKind::DroneFactory => 650,
            BuildingKind::ComputeCenter => 450,
            BuildingKind::RobotFactory => 600,
            BuildingKind::RadarStation => 350,
            BuildingKind::AirDefense => 450,
            BuildingKind::EwStation => 500,
        }
    }

    pub fn build_ticks(self) -> u32 {
        match self {
            BuildingKind::CommandCenter => 0,
            BuildingKind::PowerPlant => 110,
            BuildingKind::Refinery => 150,
            BuildingKind::ArmsFactory => 120,
            BuildingKind::WarFactory => 170,
            BuildingKind::DroneFactory => 190,
            BuildingKind::ComputeCenter => 140,
            BuildingKind::RobotFactory => 170,
            BuildingKind::RadarStation => 100,
            BuildingKind::AirDefense => 120,
            BuildingKind::EwStation => 140,
        }
    }

    pub fn footprint(self) -> (u16, u16) {
        match self {
            BuildingKind::CommandCenter
            | BuildingKind::Refinery
            | BuildingKind::WarFactory
            | BuildingKind::DroneFactory
            | BuildingKind::RobotFactory => (3, 3),
            _ => (2, 2),
        }
    }

    pub fn hp(self) -> i32 {
        match self {
            BuildingKind::CommandCenter => 1000,
            BuildingKind::PowerPlant => 220,
            BuildingKind::Refinery => 320,
            BuildingKind::ArmsFactory => 260,
            BuildingKind::WarFactory => 360,
            BuildingKind::DroneFactory => 300,
            BuildingKind::ComputeCenter => 230,
            BuildingKind::RobotFactory => 330,
            BuildingKind::RadarStation => 180,
            BuildingKind::AirDefense => 260,
            BuildingKind::EwStation => 200,
        }
    }

    pub fn power_out(self) -> i32 {
        match self {
            BuildingKind::CommandCenter => 80,
            BuildingKind::PowerPlant => 100,
            _ => 0,
        }
    }

    pub fn power_use(self) -> i32 {
        match self {
            BuildingKind::CommandCenter | BuildingKind::PowerPlant => 0,
            BuildingKind::Refinery => 20,
            BuildingKind::ArmsFactory => 15,
            BuildingKind::WarFactory => 25,
            BuildingKind::DroneFactory => 30,
            BuildingKind::ComputeCenter => 35,
            BuildingKind::RobotFactory => 25,
            BuildingKind::RadarStation => 15,
            BuildingKind::AirDefense => 20,
            BuildingKind::EwStation => 25,
        }
    }

    pub fn compute_out(self) -> i32 {
        match self {
            BuildingKind::CommandCenter => 20,
            BuildingKind::ComputeCenter => 35,
            _ => 0,
        }
    }

    pub fn compute_use(self) -> i32 {
        match self {
            BuildingKind::RobotFactory => 5,
            BuildingKind::EwStation => 5,
            _ => 0,
        }
    }

    pub fn prerequisite(self) -> Option<BuildingKind> {
        match self {
            BuildingKind::CommandCenter
            | BuildingKind::PowerPlant
            | BuildingKind::Refinery
            | BuildingKind::ArmsFactory => None,
            BuildingKind::WarFactory => Some(BuildingKind::Refinery),
            BuildingKind::ComputeCenter => Some(BuildingKind::PowerPlant),
            BuildingKind::DroneFactory => Some(BuildingKind::ComputeCenter),
            BuildingKind::RobotFactory => Some(BuildingKind::WarFactory),
            BuildingKind::RadarStation => Some(BuildingKind::PowerPlant),
            BuildingKind::AirDefense => Some(BuildingKind::ArmsFactory),
            BuildingKind::EwStation => Some(BuildingKind::ComputeCenter),
        }
    }

    pub fn sensor_range(self) -> i32 {
        match self {
            BuildingKind::CommandCenter => 12,
            BuildingKind::RadarStation => 20,
            BuildingKind::AirDefense => 11,
            BuildingKind::EwStation => 9,
            _ => 5,
        }
    }

    pub fn jam_radius(self) -> i32 {
        match self {
            BuildingKind::EwStation => 10,
            _ => 0,
        }
    }

    pub fn weapon(self) -> Option<WeaponSpec> {
        match self {
            BuildingKind::AirDefense => weapon(11, 55, 14, true, false, 0, WeaponKind::Missile),
            _ => None,
        }
    }

    pub fn vision_color(self) -> Color {
        match self {
            BuildingKind::CommandCenter => Color::srgb(0.18, 0.7, 0.95),
            BuildingKind::PowerPlant => Color::srgb(0.95, 0.82, 0.28),
            BuildingKind::Refinery => Color::srgb(0.85, 0.55, 0.25),
            BuildingKind::ArmsFactory => Color::srgb(0.55, 0.75, 0.45),
            BuildingKind::WarFactory => Color::srgb(0.65, 0.55, 0.45),
            BuildingKind::DroneFactory => Color::srgb(0.35, 0.7, 0.75),
            BuildingKind::ComputeCenter => Color::srgb(0.55, 0.45, 0.95),
            BuildingKind::RobotFactory => Color::srgb(0.7, 0.6, 0.8),
            BuildingKind::RadarStation => Color::srgb(0.2, 0.75, 0.55),
            BuildingKind::AirDefense => Color::srgb(0.9, 0.45, 0.35),
            BuildingKind::EwStation => Color::srgb(0.75, 0.35, 0.95),
        }
    }
}

pub fn footprint_cells(kind: BuildingKind, cell: (u16, u16)) -> Vec<(u16, u16)> {
    let (w, h) = kind.footprint();
    let mut cells = Vec::with_capacity(w as usize * h as usize);
    for dy in 0..h {
        for dx in 0..w {
            cells.push((cell.0 + dx, cell.1 + dy));
        }
    }
    cells
}

pub fn building_center_pos(kind: BuildingKind, cell: (u16, u16)) -> (I32F32, I32F32) {
    let (w, h) = kind.footprint();
    (
        I32F32::from_num(cell.0) + I32F32::from_num(w) / I32F32::from_num(2),
        I32F32::from_num(cell.1) + I32F32::from_num(h) / I32F32::from_num(2),
    )
}

/// Buildings that can be produced by each producer kind.
pub fn units_for(producer: ProducerKind) -> Vec<UnitKind> {
    UnitKind::ALL
        .iter()
        .copied()
        .filter(|u| u.producer() == Some(producer))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn reachable(map: &GeneratedMap, from: (u16, u16), to: (u16, u16)) -> bool {
        let mut seen = vec![false; MAP_W as usize * MAP_H as usize];
        let mut q = VecDeque::new();
        q.push_back(from);
        seen[from.1 as usize * MAP_W as usize + from.0 as usize] = true;
        while let Some((x, y)) = q.pop_front() {
            if (x, y) == to {
                return true;
            }
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= MAP_W as i32 || ny >= MAP_H as i32 {
                    continue;
                }
                let (nx, ny) = (nx as u16, ny as u16);
                let i = ny as usize * MAP_W as usize + nx as usize;
                if seen[i] || map.terrain[i].is_blocked() {
                    continue;
                }
                seen[i] = true;
                q.push_back((nx, ny));
            }
        }
        false
    }

    #[test]
    fn all_maps_have_connected_spawns_and_ore() {
        for index in 0..MAPS.len() {
            let map = generate_map(index);
            assert!(
                reachable(&map, map.spawns[0], map.spawns[1]),
                "map {index} spawns not connected"
            );
            for spawn in map.spawns {
                for dy in -4i32..=4 {
                    for dx in -4i32..=4 {
                        let cell = (
                            (spawn.0 as i32 + dx) as u16,
                            (spawn.1 as i32 + dy) as u16,
                        );
                        assert!(
                            map.terrain[cell.1 as usize * MAP_W as usize + cell.0 as usize]
                                .is_buildable(),
                            "map {index} spawn area blocked at {cell:?}"
                        );
                    }
                }
            }
            assert!(map.ore.iter().filter(|&&v| v > 0).count() > 20);
        }
    }

    #[test]
    fn unit_and_building_costs_and_requirements_are_sane() {
        for kind in BuildingKind::PALETTE {
            assert!(kind.cost() > 0);
            assert!(kind.build_ticks() > 0);
            assert!(kind.hp() > 0);
        }
        for unit in UnitKind::ALL {
            if unit == UnitKind::Mcv || unit == UnitKind::MiningDrone {
                continue;
            }
            let producer = unit.producer().expect("unit must have a producer");
            assert!(units_for(producer).contains(&unit));
            assert!(unit.cost() > 0);
        }
    }
}
