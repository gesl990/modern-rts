//! Original near-future unit/building/weapon tables for the two factions:
//!  - 重装合成旅 (Heavy Combined Arms Brigade) — steel-blue heavy armor & BVR fire.
//!  - 无人化分布式集群 (Unmanned Distributed Swarm) — amber swarm drones & EW.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Faction {
    HeavyBrigade = 0,
    Swarm = 1,
}

impl Faction {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::HeavyBrigade => "重装合成旅",
            Self::Swarm => "无人化分布式集群",
        }
    }
    pub fn doctrine_zh(self) -> &'static str {
        match self {
            Self::HeavyBrigade => "重甲突击 · 远程火力压制 · 激光近防分层反导",
            Self::Swarm => "巡飞弹蜂群 · FPV饱和消耗 · 空中电磁致盲",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum BuildingKind {
    BrigadeHq = 0,
    EnergyPlant,
    ComputeCenter,
    ArmorFactory,
    ArtilleryYard,
    RadarStation,
    LaserSite,
    CiwsSite,
    EwStation,
    SwarmHive = 9,
    FusionCell,
    EdgeCompute,
    DroneAssembly,
    AeroHive,
    RelayMast,
    LaserNest,
    MicroCiws,
    JammerNode,
    SolarStation,
    NuclearStation,
    OreProcessing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum UnitKind {
    BrigadeMcv = 0,
    BrigadeRecon,
    BrigadeIfv,
    BrigadeMbt,
    BrigadeHowitzer,
    BrigadeMlrs,
    BrigadeLaserAd,
    BrigadeCiws,
    BrigadeLmr,
    BrigadeEw,
    SwarmMcv = 10,
    SwarmRecon,
    SwarmUgv,
    SwarmFpv,
    SwarmLmr,
    SwarmBomber,
    SwarmCiws,
    SwarmJammer,
    SwarmRocket,
    SwarmHeavy,
}

pub const HEAVY_UNITS: [UnitKind; 10] = [
    UnitKind::BrigadeMcv, UnitKind::BrigadeRecon, UnitKind::BrigadeIfv, UnitKind::BrigadeMbt,
    UnitKind::BrigadeHowitzer, UnitKind::BrigadeMlrs, UnitKind::BrigadeLaserAd, UnitKind::BrigadeCiws,
    UnitKind::BrigadeLmr, UnitKind::BrigadeEw,
];
pub const SWARM_UNITS: [UnitKind; 10] = [
    UnitKind::SwarmMcv, UnitKind::SwarmRecon, UnitKind::SwarmUgv, UnitKind::SwarmFpv,
    UnitKind::SwarmLmr, UnitKind::SwarmBomber, UnitKind::SwarmCiws, UnitKind::SwarmJammer,
    UnitKind::SwarmRocket, UnitKind::SwarmHeavy,
];
pub const HEAVY_BLDGS: [BuildingKind; 12] = [
    BuildingKind::BrigadeHq, BuildingKind::EnergyPlant, BuildingKind::ComputeCenter,
    BuildingKind::ArmorFactory, BuildingKind::ArtilleryYard, BuildingKind::RadarStation,
    BuildingKind::LaserSite, BuildingKind::CiwsSite, BuildingKind::EwStation,
    BuildingKind::SolarStation, BuildingKind::NuclearStation, BuildingKind::OreProcessing,
];
pub const SWARM_BLDGS: [BuildingKind; 12] = [
    BuildingKind::SwarmHive, BuildingKind::FusionCell, BuildingKind::EdgeCompute,
    BuildingKind::DroneAssembly, BuildingKind::AeroHive, BuildingKind::RelayMast,
    BuildingKind::LaserNest, BuildingKind::MicroCiws, BuildingKind::JammerNode,
    BuildingKind::SolarStation, BuildingKind::NuclearStation, BuildingKind::OreProcessing,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum WeaponKind {
    None,
    Cannon,
    Autocannon,
    Artillery,
    RocketSalvo,
    AtMissile,
    Laser,
    Ciws,
    Suicide,
    LmrSwarm,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponDef {
    pub kind: WeaponKind,
    pub range: u32,
    pub damage: i32,
    pub splash_tenths: u32, // splash radius in 1/10 cell (25 = 2.5 cells)
    pub cooldown: u32,
    pub salvo: u32,
    pub min_range: u32,
    pub vs_ground: bool,
    pub vs_air: bool,
    pub intercepts: bool,          // can shoot down missiles / loitering munitions
    pub missile_hp: i32,           // per-missile airframe HP (for CIWS/Laser target durability)
    pub suicide: bool,
}

const fn w_none() -> WeaponDef {
    WeaponDef { kind: WeaponKind::None, range: 0, damage: 0, splash_tenths: 0, cooldown: 0, salvo: 0, min_range: 0, vs_ground: false, vs_air: false, intercepts: false, missile_hp: 0, suicide: false }
}
const fn w_cannon(range: u32, dmg: i32, cd: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::Cannon, range, damage: dmg, splash_tenths: 12, cooldown: cd, salvo: 1, min_range: 0, vs_ground: true, vs_air: false, intercepts: false, missile_hp: 0, suicide: false }
}
const fn w_autocannon(range: u32, dmg: i32, cd: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::Autocannon, range, damage: dmg, splash_tenths: 0, cooldown: cd, salvo: 1, min_range: 0, vs_ground: true, vs_air: true, intercepts: false, missile_hp: 0, suicide: false }
}
const fn w_artillery(range: u32, dmg: i32, splash: u32, cd: u32, minr: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::Artillery, range, damage: dmg, splash_tenths: splash, cooldown: cd, salvo: 1, min_range: minr, vs_ground: true, vs_air: false, intercepts: false, missile_hp: 0, suicide: false }
}
const fn w_rockets(range: u32, dmg: i32, splash: u32, cd: u32, salvo: u32, minr: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::RocketSalvo, range, damage: dmg, splash_tenths: splash, cooldown: cd, salvo, min_range: minr, vs_ground: true, vs_air: false, intercepts: false, missile_hp: 55, suicide: false }
}
const fn w_at_missile(range: u32, dmg: i32, cd: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::AtMissile, range, damage: dmg, splash_tenths: 10, cooldown: cd, salvo: 1, min_range: 0, vs_ground: true, vs_air: false, intercepts: false, missile_hp: 60, suicide: false }
}
const fn w_laser(range: u32, dmg: i32, cd: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::Laser, range, damage: dmg, splash_tenths: 0, cooldown: cd, salvo: 1, min_range: 0, vs_ground: true, vs_air: true, intercepts: true, missile_hp: 0, suicide: false }
}
const fn w_ciws(range: u32, dmg: i32, cd: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::Ciws, range, damage: dmg, splash_tenths: 0, cooldown: cd, salvo: 1, min_range: 0, vs_ground: true, vs_air: true, intercepts: true, missile_hp: 0, suicide: false }
}
const fn w_suicide(dmg: i32, splash: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::Suicide, range: 1, damage: dmg, splash_tenths: splash, cooldown: 20, salvo: 1, min_range: 0, vs_ground: true, vs_air: false, intercepts: false, missile_hp: 0, suicide: true }
}
const fn w_lmr(range: u32, dmg: i32, salvo: u32, cd: u32) -> WeaponDef {
    WeaponDef { kind: WeaponKind::LmrSwarm, range, damage: dmg, splash_tenths: 25, cooldown: cd, salvo, min_range: 4, vs_ground: true, vs_air: false, intercepts: false, missile_hp: 90, suicide: false }
}

/// Damage multiplier in permille against armor classes: 0=light, 1=heavy, 2=structure, 3=air.
pub fn armor_mult(kind: WeaponKind, armor_class: u8) -> i32 {
    match kind {
        WeaponKind::Cannon => match armor_class { 1 => 105, 2 => 60, 0 => 85, _ => 0 },
        WeaponKind::Autocannon => match armor_class { 0 => 125, 3 => 95, 1 => 45, _ => 38 },
        WeaponKind::Artillery => match armor_class { 2 => 135, 1 => 105, _ => 115 },
        WeaponKind::RocketSalvo => match armor_class { 1 => 110, 2 => 90, _ => 100 },
        WeaponKind::AtMissile => match armor_class { 1 => 150, 2 => 75, _ => 65 },
        WeaponKind::Laser => match armor_class { 3 => 120, _ => 40 },
        WeaponKind::Ciws => match armor_class { 3 => 110, _ => 55 },
        WeaponKind::Suicide => match armor_class { 2 => 130, 1 => 120, _ => 100 },
        WeaponKind::LmrSwarm => match armor_class { 2 => 125, 1 => 120, _ => 100 },
        WeaponKind::None => 0,
    }
}

pub struct UnitDef {
    pub kind: UnitKind,
    pub faction: Faction,
    pub name_zh: &'static str,
    pub short_zh: &'static str,
    pub name_en: &'static str,
    pub icon: &'static str,
    pub air: bool,
    pub heavy_armor: bool,
    pub stealth: u32,
    pub max_hp: i32,
    pub speed_sub: u32, // sub-cell steps per tick (SUB=1024, 20 ticks/sec)
    pub sight: u32,
    pub detect: u32,
    pub bvr_spotter: bool, // precision data-link designator (recon drones)
    pub cost_e: u32,
    pub cost_c: u32,
    pub build_ticks: u32,
    pub producers: &'static [BuildingKind],
    pub jammer_radius: u32,
    pub weapon: WeaponDef,
}

const SPEED_DIV: u32 = 20; // TICKS_PER_SEC = 20
const fn sp(cps_tenths: u32) -> u32 {
    // sub-cell units per tick: (cps_tenths / 10) * 1024 / 20
    (cps_tenths * 1024) / (10 * SPEED_DIV)
}

pub fn unit_def(k: UnitKind) -> &'static UnitDef {
    static DEFS: std::sync::OnceLock<Vec<UnitDef>> = std::sync::OnceLock::new();
    let all = DEFS.get_or_init(|| vec![
        UnitDef { kind: UnitKind::BrigadeMcv, faction: Faction::HeavyBrigade, name_zh: "机动指挥车", short_zh: "指挥车", name_en: "MCV", icon: "u_mcv_b", air: false, heavy_armor: true, stealth: 0, max_hp: 2200, speed_sub: sp(28), sight: 11, detect: 0, bvr_spotter: false, cost_e: 900, cost_c: 100, build_ticks: 220, producers: &[BuildingKind::BrigadeHq], jammer_radius: 0, weapon: w_none() },
        UnitDef { kind: UnitKind::BrigadeRecon, faction: Faction::HeavyBrigade, name_zh: "侦察无人机", short_zh: "侦察机", name_en: "Recon UAV", icon: "u_recon_b", air: true, heavy_armor: false, stealth: 0, max_hp: 260, speed_sub: sp(85), sight: 17, detect: 14, bvr_spotter: true, cost_e: 110, cost_c: 90, build_ticks: 85, producers: &[BuildingKind::BrigadeHq, BuildingKind::RadarStation], jammer_radius: 0, weapon: w_none() },
        UnitDef { kind: UnitKind::BrigadeIfv, faction: Faction::HeavyBrigade, name_zh: "步兵战车", short_zh: "步战车", name_en: "IFV", icon: "u_ifv_b", air: false, heavy_armor: false, stealth: 0, max_hp: 980, speed_sub: sp(52), sight: 10, detect: 6, bvr_spotter: false, cost_e: 260, cost_c: 30, build_ticks: 105, producers: &[BuildingKind::ArmorFactory], jammer_radius: 0, weapon: w_autocannon(8, 26, 5) },
        UnitDef { kind: UnitKind::BrigadeMbt, faction: Faction::HeavyBrigade, name_zh: "主战坦克", short_zh: "主战坦克", name_en: "MBT (APS)", icon: "u_mbt_b", air: false, heavy_armor: true, stealth: 0, max_hp: 2400, speed_sub: sp(38), sight: 10, detect: 0, bvr_spotter: false, cost_e: 520, cost_c: 40, build_ticks: 155, producers: &[BuildingKind::ArmorFactory], jammer_radius: 0, weapon: w_cannon(10, 95, 24) },
        UnitDef { kind: UnitKind::BrigadeHowitzer, faction: Faction::HeavyBrigade, name_zh: "自行榴弹炮", short_zh: "榴弹炮", name_en: "Howitzer", icon: "u_how_b", air: false, heavy_armor: false, stealth: 0, max_hp: 900, speed_sub: sp(30), sight: 9, detect: 0, bvr_spotter: false, cost_e: 600, cost_c: 90, build_ticks: 165, producers: &[BuildingKind::ArtilleryYard], jammer_radius: 0, weapon: w_artillery(20, 135, 25, 62, 4) },
        UnitDef { kind: UnitKind::BrigadeMlrs, faction: Faction::HeavyBrigade, name_zh: "远程火箭炮", short_zh: "火箭炮", name_en: "MLRS", icon: "u_mlrs_b", air: false, heavy_armor: false, stealth: 0, max_hp: 1050, speed_sub: sp(32), sight: 9, detect: 0, bvr_spotter: false, cost_e: 850, cost_c: 140, build_ticks: 205, producers: &[BuildingKind::ArtilleryYard], jammer_radius: 0, weapon: w_rockets(26, 48, 20, 150, 6, 6) },
        UnitDef { kind: UnitKind::BrigadeLaserAd, faction: Faction::HeavyBrigade, name_zh: "激光防空车", short_zh: "激光防空", name_en: "Laser AD", icon: "u_laser_b", air: false, heavy_armor: false, stealth: 0, max_hp: 1250, speed_sub: sp(42), sight: 11, detect: 8, bvr_spotter: false, cost_e: 550, cost_c: 120, build_ticks: 145, producers: &[BuildingKind::ArmorFactory], jammer_radius: 0, weapon: w_laser(12, 85, 10) },
        UnitDef { kind: UnitKind::BrigadeCiws, faction: Faction::HeavyBrigade, name_zh: "近防炮车", short_zh: "近防炮", name_en: "CIWS Gun", icon: "u_ciws_b", air: false, heavy_armor: false, stealth: 0, max_hp: 1200, speed_sub: sp(44), sight: 10, detect: 6, bvr_spotter: false, cost_e: 450, cost_c: 60, build_ticks: 130, producers: &[BuildingKind::ArmorFactory], jammer_radius: 0, weapon: w_ciws(8, 26, 4) },
        UnitDef { kind: UnitKind::BrigadeLmr, faction: Faction::HeavyBrigade, name_zh: "巡飞弹发射车", short_zh: "巡飞弹车", name_en: "LMR TEL", icon: "u_lmr_b", air: false, heavy_armor: false, stealth: 0, max_hp: 1050, speed_sub: sp(34), sight: 10, detect: 0, bvr_spotter: false, cost_e: 700, cost_c: 180, build_ticks: 195, producers: &[BuildingKind::ArtilleryYard], jammer_radius: 0, weapon: w_lmr(21, 380, 6, 320) },
        UnitDef { kind: UnitKind::BrigadeEw, faction: Faction::HeavyBrigade, name_zh: "电子战装甲车", short_zh: "电子战车", name_en: "EW Vehicle", icon: "u_ew_b", air: false, heavy_armor: false, stealth: 0, max_hp: 1150, speed_sub: sp(44), sight: 12, detect: 8, bvr_spotter: false, cost_e: 380, cost_c: 220, build_ticks: 140, producers: &[BuildingKind::ArmorFactory], jammer_radius: 9, weapon: w_autocannon(6, 18, 8) },
        // Swarm
        UnitDef { kind: UnitKind::SwarmMcv, faction: Faction::Swarm, name_zh: "母巢核心车", short_zh: "母巢车", name_en: "Hive MCV", icon: "u_mcv_s", air: false, heavy_armor: true, stealth: 0, max_hp: 2000, speed_sub: sp(30), sight: 11, detect: 0, bvr_spotter: false, cost_e: 850, cost_c: 80, build_ticks: 210, producers: &[BuildingKind::SwarmHive], jammer_radius: 0, weapon: w_none() },
        UnitDef { kind: UnitKind::SwarmRecon, faction: Faction::Swarm, name_zh: "侦察中继无人机", short_zh: "侦察机", name_en: "Relay UAV", icon: "u_recon_s", air: true, heavy_armor: false, stealth: 0, max_hp: 210, speed_sub: sp(95), sight: 18, detect: 15, bvr_spotter: true, cost_e: 80, cost_c: 70, build_ticks: 62, producers: &[BuildingKind::SwarmHive, BuildingKind::RelayMast, BuildingKind::AeroHive], jammer_radius: 0, weapon: w_none() },
        UnitDef { kind: UnitKind::SwarmUgv, faction: Faction::Swarm, name_zh: "无人战斗车", short_zh: "无人战车", name_en: "UGV Bot", icon: "u_ugv_s", air: false, heavy_armor: false, stealth: 0, max_hp: 640, speed_sub: sp(58), sight: 10, detect: 0, bvr_spotter: false, cost_e: 160, cost_c: 45, build_ticks: 68, producers: &[BuildingKind::DroneAssembly], jammer_radius: 0, weapon: w_autocannon(8, 22, 6) },
        UnitDef { kind: UnitKind::SwarmFpv, faction: Faction::Swarm, name_zh: "FPV穿越机", short_zh: "FPV突击", name_en: "FPV Drone", icon: "u_fpv_s", air: true, heavy_armor: false, stealth: 0, max_hp: 80, speed_sub: sp(120), sight: 12, detect: 0, bvr_spotter: false, cost_e: 85, cost_c: 50, build_ticks: 52, producers: &[BuildingKind::AeroHive], jammer_radius: 0, weapon: w_suicide(360, 25) },
        UnitDef { kind: UnitKind::SwarmLmr, faction: Faction::Swarm, name_zh: "巡飞弹蜂群车", short_zh: "巡飞弹车", name_en: "Swarm LMR", icon: "u_lmr_s", air: false, heavy_armor: false, stealth: 0, max_hp: 820, speed_sub: sp(42), sight: 10, detect: 0, bvr_spotter: false, cost_e: 460, cost_c: 150, build_ticks: 145, producers: &[BuildingKind::DroneAssembly], jammer_radius: 0, weapon: w_lmr(23, 360, 8, 290) },
        UnitDef { kind: UnitKind::SwarmBomber, faction: Faction::Swarm, name_zh: "察打一体无人机", short_zh: "察打机", name_en: "Strike UAV", icon: "u_bomber_s", air: true, heavy_armor: false, stealth: 0, max_hp: 480, speed_sub: sp(75), sight: 13, detect: 4, bvr_spotter: false, cost_e: 300, cost_c: 130, build_ticks: 125, producers: &[BuildingKind::AeroHive], jammer_radius: 0, weapon: w_at_missile(10, 150, 58) },
        UnitDef { kind: UnitKind::SwarmCiws, faction: Faction::Swarm, name_zh: "弹幕防空车", short_zh: "防空车", name_en: "Swarm AD", icon: "u_ciws_s", air: false, heavy_armor: false, stealth: 0, max_hp: 760, speed_sub: sp(50), sight: 11, detect: 4, bvr_spotter: false, cost_e: 280, cost_c: 70, build_ticks: 96, producers: &[BuildingKind::DroneAssembly], jammer_radius: 0, weapon: w_ciws(8, 22, 4) },
        UnitDef { kind: UnitKind::SwarmJammer, faction: Faction::Swarm, name_zh: "电子战无人机", short_zh: "电战无人机", name_en: "EW UAV", icon: "u_jam_s", air: true, heavy_armor: false, stealth: 0, max_hp: 270, speed_sub: sp(72), sight: 13, detect: 0, bvr_spotter: false, cost_e: 200, cost_c: 180, build_ticks: 115, producers: &[BuildingKind::AeroHive], jammer_radius: 9, weapon: w_none() },
        UnitDef { kind: UnitKind::SwarmRocket, faction: Faction::Swarm, name_zh: "蜂群火箭车", short_zh: "火箭车", name_en: "Swarm MLRS", icon: "u_rocket_s", air: false, heavy_armor: false, stealth: 0, max_hp: 740, speed_sub: sp(40), sight: 9, detect: 0, bvr_spotter: false, cost_e: 450, cost_c: 100, build_ticks: 138, producers: &[BuildingKind::DroneAssembly], jammer_radius: 0, weapon: w_rockets(22, 42, 20, 118, 4, 5) },
        UnitDef { kind: UnitKind::SwarmHeavy, faction: Faction::Swarm, name_zh: "重型无人机甲", short_zh: "无人机甲", name_en: "Heavy Mech", icon: "u_mech_s", air: false, heavy_armor: true, stealth: 0, max_hp: 1950, speed_sub: sp(36), sight: 11, detect: 0, bvr_spotter: false, cost_e: 420, cost_c: 130, build_ticks: 175, producers: &[BuildingKind::DroneAssembly], jammer_radius: 0, weapon: w_cannon(9, 78, 18) },
    ]);
    &all[k as usize]
}

impl UnitKind {
    pub fn def(self) -> &'static UnitDef { unit_def(self) }
    pub fn for_faction(f: Faction) -> &'static [UnitKind] {
        match f { Faction::HeavyBrigade => &HEAVY_UNITS, Faction::Swarm => &SWARM_UNITS }
    }
}

pub struct BuildingDef {
    pub kind: BuildingKind,
    pub faction: Faction,
    pub name_zh: &'static str,
    pub short_zh: &'static str,
    pub icon: &'static str,
    pub w: u32,
    pub h: u32,
    pub max_hp: i32,
    pub cost_e: u32,
    pub cost_c: u32,
    pub build_ticks: u32,
    pub energy_per_sec: i32,
    pub compute_per_sec: i32,
    pub power_gen: i32,
    pub power_load: i32,
    pub sight: u32,
    pub detect: u32,
    pub jammer_radius: u32,
    pub weapon: WeaponDef,
    pub requires: Option<BuildingKind>,
}

pub fn bld_def(k: BuildingKind) -> &'static BuildingDef {
    static DEFS: std::sync::OnceLock<Vec<BuildingDef>> = std::sync::OnceLock::new();
    let all = DEFS.get_or_init(|| vec![
        BuildingDef { kind: BuildingKind::BrigadeHq, faction: Faction::HeavyBrigade, name_zh: "合成旅指挥所", short_zh: "指挥所", icon: "b_hq_b", w: 3, h: 3, max_hp: 6500, cost_e: 1800, cost_c: 200, build_ticks: 380, energy_per_sec: 12, compute_per_sec: 4, power_gen: 80, power_load: 0, sight: 14, detect: 8, jammer_radius: 0, weapon: w_autocannon(9, 30, 8), requires: None },
        BuildingDef { kind: BuildingKind::EnergyPlant, faction: Faction::HeavyBrigade, name_zh: "综合能源站", short_zh: "能源站", icon: "b_power_b", w: 2, h: 2, max_hp: 1900, cost_e: 320, cost_c: 30, build_ticks: 125, energy_per_sec: 24, compute_per_sec: 0, power_gen: 120, power_load: 0, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::ComputeCenter, faction: Faction::HeavyBrigade, name_zh: "超算数据站", short_zh: "超算站", icon: "b_comp_b", w: 2, h: 2, max_hp: 1600, cost_e: 360, cost_c: 60, build_ticks: 135, energy_per_sec: 0, compute_per_sec: 11, power_gen: 0, power_load: 22, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::ArmorFactory, faction: Faction::HeavyBrigade, name_zh: "重装甲装配厂", short_zh: "装甲厂", icon: "b_armor_b", w: 3, h: 3, max_hp: 3400, cost_e: 600, cost_c: 100, build_ticks: 195, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 18, sight: 8, detect: 0, jammer_radius: 0, weapon: w_none(), requires: Some(BuildingKind::EnergyPlant) },
        BuildingDef { kind: BuildingKind::ArtilleryYard, faction: Faction::HeavyBrigade, name_zh: "远程火力阵地", short_zh: "火力阵地", icon: "b_arty_b", w: 3, h: 3, max_hp: 2700, cost_e: 750, cost_c: 170, build_ticks: 225, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 24, sight: 8, detect: 0, jammer_radius: 0, weapon: w_none(), requires: Some(BuildingKind::ArmorFactory) },
        BuildingDef { kind: BuildingKind::RadarStation, faction: Faction::HeavyBrigade, name_zh: "相控阵雷达站", short_zh: "雷达站", icon: "b_radar_b", w: 2, h: 2, max_hp: 1500, cost_e: 280, cost_c: 140, build_ticks: 115, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 32, sight: 20, detect: 15, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::LaserSite, faction: Faction::HeavyBrigade, name_zh: "激光防空阵地", short_zh: "激光阵地", icon: "b_laser_b", w: 2, h: 2, max_hp: 1800, cost_e: 480, cost_c: 160, build_ticks: 145, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 36, sight: 10, detect: 10, jammer_radius: 0, weapon: w_laser(13, 90, 10), requires: None },
        BuildingDef { kind: BuildingKind::CiwsSite, faction: Faction::HeavyBrigade, name_zh: "近防炮阵地", short_zh: "近防炮阵", icon: "b_ciws_b", w: 2, h: 2, max_hp: 2000, cost_e: 360, cost_c: 70, build_ticks: 115, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 12, sight: 10, detect: 8, jammer_radius: 0, weapon: w_ciws(9, 26, 4), requires: None },
        BuildingDef { kind: BuildingKind::EwStation, faction: Faction::HeavyBrigade, name_zh: "电子对抗站", short_zh: "电战站", icon: "b_ew_b", w: 2, h: 2, max_hp: 1700, cost_e: 420, cost_c: 230, build_ticks: 155, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 38, sight: 10, detect: 6, jammer_radius: 12, weapon: w_none(), requires: None },
        // Swarm
        BuildingDef { kind: BuildingKind::SwarmHive, faction: Faction::Swarm, name_zh: "集群母巢核心", short_zh: "母巢核心", icon: "b_hive_s", w: 3, h: 3, max_hp: 5800, cost_e: 1700, cost_c: 160, build_ticks: 360, energy_per_sec: 10, compute_per_sec: 7, power_gen: 70, power_load: 0, sight: 14, detect: 8, jammer_radius: 0, weapon: w_autocannon(8, 24, 7), requires: None },
        BuildingDef { kind: BuildingKind::FusionCell, faction: Faction::Swarm, name_zh: "蜂群能源堆", short_zh: "能源堆", icon: "b_fusion_s", w: 2, h: 2, max_hp: 1500, cost_e: 260, cost_c: 20, build_ticks: 105, energy_per_sec: 21, compute_per_sec: 0, power_gen: 105, power_load: 0, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::EdgeCompute, faction: Faction::Swarm, name_zh: "边缘算力舱", short_zh: "算力舱", icon: "b_edge_s", w: 2, h: 2, max_hp: 1050, cost_e: 200, cost_c: 30, build_ticks: 95, energy_per_sec: 0, compute_per_sec: 10, power_gen: 10, power_load: 0, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::DroneAssembly, faction: Faction::Swarm, name_zh: "无人战车总装巢", short_zh: "总装巢", icon: "b_uavfac_s", w: 3, h: 3, max_hp: 2500, cost_e: 450, cost_c: 90, build_ticks: 165, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 15, sight: 8, detect: 0, jammer_radius: 0, weapon: w_none(), requires: Some(BuildingKind::FusionCell) },
        BuildingDef { kind: BuildingKind::AeroHive, faction: Faction::Swarm, name_zh: "空中机群孵化巢", short_zh: "孵化巢", icon: "b_airfac_s", w: 3, h: 3, max_hp: 2200, cost_e: 520, cost_c: 180, build_ticks: 185, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 20, sight: 9, detect: 0, jammer_radius: 0, weapon: w_none(), requires: Some(BuildingKind::DroneAssembly) },
        BuildingDef { kind: BuildingKind::RelayMast, faction: Faction::Swarm, name_zh: "中继侦察塔", short_zh: "中继塔", icon: "b_relay_s", w: 2, h: 2, max_hp: 1150, cost_e: 200, cost_c: 100, build_ticks: 95, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 24, sight: 20, detect: 15, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::LaserNest, faction: Faction::Swarm, name_zh: "激光反蜂群巢", short_zh: "激光巢", icon: "b_laser_s", w: 2, h: 2, max_hp: 1350, cost_e: 360, cost_c: 140, build_ticks: 115, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 28, sight: 10, detect: 10, jammer_radius: 0, weapon: w_laser(12, 80, 9), requires: None },
        BuildingDef { kind: BuildingKind::MicroCiws, faction: Faction::Swarm, name_zh: "弹幕拦截塔", short_zh: "拦截塔", icon: "b_ciws_s", w: 2, h: 2, max_hp: 1600, cost_e: 260, cost_c: 50, build_ticks: 90, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 10, sight: 10, detect: 8, jammer_radius: 0, weapon: w_ciws(8, 22, 4), requires: None },
        BuildingDef { kind: BuildingKind::JammerNode, faction: Faction::Swarm, name_zh: "电磁压制节点", short_zh: "电战节点", icon: "b_jam_s", w: 2, h: 2, max_hp: 1200, cost_e: 260, cost_c: 190, build_ticks: 115, energy_per_sec: 0, compute_per_sec: 0, power_gen: 0, power_load: 30, sight: 11, detect: 6, jammer_radius: 13, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::SolarStation, faction: Faction::HeavyBrigade, name_zh: "太阳能电站", short_zh: "太阳能站", icon: "b_solar", w: 3, h: 3, max_hp: 1500, cost_e: 290, cost_c: 20, build_ticks: 120, energy_per_sec: 18, compute_per_sec: 0, power_gen: 90, power_load: 0, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::NuclearStation, faction: Faction::HeavyBrigade, name_zh: "核能电站", short_zh: "核电站", icon: "b_nuclear", w: 3, h: 3, max_hp: 2600, cost_e: 550, cost_c: 60, build_ticks: 210, energy_per_sec: 32, compute_per_sec: 0, power_gen: 180, power_load: 0, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
        BuildingDef { kind: BuildingKind::OreProcessing, faction: Faction::HeavyBrigade, name_zh: "矿石加工厂", short_zh: "矿石厂", icon: "b_ore", w: 3, h: 3, max_hp: 2100, cost_e: 380, cost_c: 35, build_ticks: 150, energy_per_sec: 20, compute_per_sec: 0, power_gen: 0, power_load: 12, sight: 7, detect: 0, jammer_radius: 0, weapon: w_none(), requires: None },
    ]);
    &all[k as usize]
}

impl BuildingKind {
    pub fn shared(self) -> bool {
        matches!(self, Self::SolarStation | Self::NuclearStation | Self::OreProcessing)
    }
    pub fn def(self) -> &'static BuildingDef { bld_def(self) }
    pub fn for_faction(f: Faction) -> &'static [BuildingKind] {
        match f { Faction::HeavyBrigade => &HEAVY_BLDGS, Faction::Swarm => &SWARM_BLDGS }
    }
}

pub fn is_mcv(k: UnitKind) -> bool {
    matches!(k, UnitKind::BrigadeMcv | UnitKind::SwarmMcv)
}

pub fn hq_for_faction(f: Faction) -> BuildingKind {
    match f { Faction::HeavyBrigade => BuildingKind::BrigadeHq, Faction::Swarm => BuildingKind::SwarmHive }
}
