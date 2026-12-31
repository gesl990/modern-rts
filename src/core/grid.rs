//! Grid terrain and ground/air occupancy layers (original design; architecture
//! patterns studied from RTS grid managers such as dual-layer occupancy).

use serde::{Deserialize, Serialize};

use super::{MAP_H, MAP_W};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Terrain {
    Plain = 0,
    Grass = 1,
    Road = 2,
    Rough = 3,
    Water = 4,
    Ridge = 5,
    Bridge = 6,
    Urban = 7,
}

impl Terrain {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Plain,
            1 => Self::Grass,
            2 => Self::Road,
            3 => Self::Rough,
            4 => Self::Water,
            5 => Self::Ridge,
            6 => Self::Bridge,
            _ => Self::Urban,
        }
    }
    pub fn ground_passable(self) -> bool {
        !matches!(self, Self::Water | Self::Ridge)
    }
}

/// Map identifiers are stable in saved matches and LAN messages.
pub const MAP_CATALOG: [(usize, &str, &str); 8] = [
    (0, "北岭走廊", "河道贯穿战区，侧翼山地分布"),
    (1, "高地隘口", "山脊靠近两岸，通道较窄"),
    (2, "中央枢纽", "城区节点分布在河流两侧"),
    (3, "松林河湾", "分散高地与林地环绕河谷"),
    (4, "赤岩台地", "岩质高地分布在外侧边缘"),
    (5, "南岸工区", "沿岸工业区与支路连接主干道"),
    (6, "湖畔矿区", "湖泊、矿区场坪与围墙围合的工业设施"),
    (7, "海湾边缘", "沿岸海湾、狭长陆地与工业围墙"),
];

pub fn river_center_x(y: usize) -> i32 {
    let wave = ((y * 7 + 5) % 23) as i32 - 11;
    48 + wave / 6  // 中心从 36 → 48（96/2）
}

pub fn is_bridge_row(y: usize) -> bool {
    // 72格下桥位 14-16, 35-37, 56-58 → 96格按比例 ×4/3: 19-21, 47-49, 75-77
    (19..=21).contains(&y) || (47..=49).contains(&y) || (75..=77).contains(&y)
}

// Map-specific river courses keep the crossing geography legible while
// retaining deterministic integer coordinates on every platform.
fn map_river_x(map_id: usize, z: usize) -> i32 {
    let z = z as i32;
    let triangle = |period: i32| {
        let phase = z.rem_euclid(period);
        phase.min(period - phase) - period / 4
    };
    match map_id {
        0 => river_center_x(z as usize),
        1 => 45 + triangle(64) / 3,   // 34→45, 48→64
        2 => 48 + triangle(90) / 5,   // 36→48, 68→90
        3 => 48 + triangle(48) / 2,   // 36→48, 36→48
        4 => 40 + z / 6 + triangle(53) / 5,  // 30→40, 40→53
        5 => 49 + triangle(80) / 8,   // 37→49, 60→80
        6 => 53 + triangle(59) / 4,   // 40→53, 44→59
        7 => 43 + triangle(69) / 3,   // 32→43, 52→69
        _ => river_center_x(z as usize),
    }
}

fn map_bridge_row(map_id: usize, z: usize) -> bool {
    let rows: &[usize] = match map_id {
        0 => return is_bridge_row(z),
        1 => &[16, 47, 75],   // 12→16, 35→47, 56→75
        2 => &[24, 47, 65, 81],  // 18→24, 35→47, 49→65, 61→81
        3 => &[13, 45, 73],   // 10→13, 34→45, 55→73
        4 => &[20, 48, 80],   // 15→20, 36→48, 60→80
        5 => &[17, 37, 48, 72],  // 13→17, 28→37, 36→48, 54→72
        6 => &[23, 48, 76],   // 17→23, 36→48, 57→76
        7 => &[15, 47, 71],   // 11→15, 35→47, 53→71
        _ => return is_bridge_row(z),
    };
    rows.iter().any(|&start| z >= start && z < start + 3)
}

fn terrain_hash(x: i32, z: i32, map: usize) -> i32 {
    let mut v = (x as u32).wrapping_mul(0x45d9f3b)
        ^ (z as u32).wrapping_mul(0x119de1f3)
        ^ (map as u32).wrapping_mul(0x27d4eb2d);
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    (v & 255) as i32
}

// Bilinear value noise produces contiguous soil and vegetation regions.
fn terrain_noise(x: i32, z: i32, scale: i32, map: usize) -> i32 {
    let (ix, iz) = (x.div_euclid(scale), z.div_euclid(scale));
    let (fx, fz) = (x.rem_euclid(scale), z.rem_euclid(scale));
    let mix = |a: i32, b: i32, t: i32| (a * (scale - t) + b * t) / scale;
    mix(mix(terrain_hash(ix, iz, map), terrain_hash(ix + 1, iz, map), fx),
        mix(terrain_hash(ix, iz + 1, map), terrain_hash(ix + 1, iz + 1, map), fx), fz)
}

/// Fixed perimeter cells for industrial compounds. Roads crossing them remain open.
pub fn compound_perimeter(map_id: usize, x: i32, z: i32) -> bool {
    let (x0, z0, x1, z1) = match map_id {
        6 => (25, 25, 37, 37),  // 19→25, 28→37
        7 => (61, 57, 73, 69),  // 46→61, 43→57, 55→73, 52→69
        _ => return false,
    };
    ((x == x0 || x == x1) && (z0..=z1).contains(&z))
        || ((z == z0 || z == z1) && (x0..=x1).contains(&x))
}

#[derive(Serialize, Deserialize)]
pub struct Grid {
    pub map_id: usize,
    pub terrain: Vec<u8>,
    /// Ground unit object ID occupying cell (0 = free).
    pub ground_occ: Vec<u32>,
    /// Air unit object ID occupying cell (informational; air stacks softly).
    pub air_occ: Vec<u32>,
    /// Building object ID occupying cell footprint (0 = free).
    pub building_at: Vec<u32>,
}

impl Grid {
    pub fn new(map_id: usize) -> Self {
        let n = MAP_W * MAP_H;
        let mut g = Self {
            map_id,
            terrain: vec![Terrain::Plain as u8; n],
            ground_occ: vec![0; n],
            air_occ: vec![0; n],
            building_at: vec![0; n],
        };
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let h = (x as u32).wrapping_mul(73_856_093)
                    ^ (y as u32).wrapping_mul(19_349_663)
                    ^ (map_id as u32).wrapping_mul(83_492_791);
                let t = if map_id == 0 {
                    match h % 16 {
                        0..=5 => Terrain::Grass,
                        6..=12 => Terrain::Plain,
                        _ => Terrain::Rough,
                    }
                } else {
                    let region = (terrain_noise(x as i32, y as i32, 15, map_id) * 3
                        + terrain_noise(x as i32, y as i32, 5, map_id + 9)) / 4;
                    let (grass, rough) = match map_id {
                        1 => (86, 165), 2 => (92, 185), 3 => (145, 195),
                        4 => (58, 145), 5 => (75, 180), 6 => (120, 180),
                        _ => (112, 188),
                    };
                    if region < grass { Terrain::Grass }
                    else if region > rough { Terrain::Rough }
                    else { Terrain::Plain }
                };
                g.set_terrain(x as i32, y as i32, t);
            }
        }
        // Meandering north-south river (4 cells wide) with 3 concrete bridges.
        for y in 0..MAP_H {
            let rc = map_river_x(map_id, y);
            let half_width = match map_id {
                2 | 7 => 3,
                3 | 6 => if y % 24 < 9 { 3 } else { 2 },
                _ => 2,
            };
            for dx in -half_width..half_width {
                g.set_terrain(rc + dx, y as i32, Terrain::Water);
            }
            if map_bridge_row(map_id, y) {
                for dx in -half_width - 1..=half_width {
                    g.set_terrain(rc + dx, y as i32, Terrain::Bridge);
                }
            }
        }
        // Highland ridges — 坐标按 ×4/3 缩放（72→96）
        let ridges: &[(i32, i32, i32, i32)] = match map_id {
            0 => &[(29, 9, 36, 15), (60, 80, 67, 85), (11, 40, 16, 47), (79, 49, 84, 56)],
            1 => &[(24, 16, 31, 23), (65, 72, 72, 79), (19, 64, 24, 69), (71, 27, 76, 32)],
            2 => &[(32, 32, 37, 39), (57, 56, 63, 63), (17, 28, 23, 35), (72, 60, 77, 67)],
            3 => &[(7, 27, 13, 36), (25, 57, 32, 63), (64, 16, 71, 21), (83, 59, 88, 67)],
            4 => &[(5, 48, 13, 59), (27, 71, 33, 77), (63, 8, 72, 15), (83, 33, 89, 44)],
            6 => &[(9, 32, 13, 39), (64, 13, 69, 19), (60, 79, 65, 85)],
            7 => &[(20, 63, 25, 68), (59, 37, 63, 43), (76, 47, 81, 51)],
            5 => &[(23, 7, 29, 12), (11, 60, 16, 67), (64, 77, 71, 84), (80, 16, 85, 23)],
            _ => &[(29, 9, 36, 15), (60, 80, 67, 85), (11, 40, 16, 47), (79, 49, 84, 56)],
        };
        for &(x0, y0, x1, y1) in ridges {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    // Keep roads and bridge approaches clear (96格下中心带约 40-56).
                    if (x >= 40 && x <= 56) || (y >= 46 && y <= 50) {
                        continue;
                    }
                    if map_id != 0 {
                        let rx = 2 * x - x0 - x1;
                        let rz = 2 * y - y0 - y1;
                        let w = x1 - x0 + 2;
                        let h = y1 - y0 + 2;
                        let edge = rx * rx * h * h + rz * rz * w * w;
                        if edge > w * w * h * h * (85 + terrain_hash(x, y, map_id) % 25) / 100
                            || matches!(g.get_terrain(x, y), Terrain::Water | Terrain::Bridge) { continue; }
                    }
                    g.set_terrain(x, y, Terrain::Ridge);
                }
            }
        }
        // Urban ruins clusters — 坐标 ×4/3
        let urbans: &[(i32, i32)] = match map_id {
            3 => &[(19, 24), (75, 71)],
            4 => &[(33, 24), (60, 69), (16, 75)],
            5 => &[(33, 24), (36, 33), (59, 61), (65, 68), (73, 52), (25, 52)],
            _ => &[(24, 28), (71, 65), (24, 67), (71, 28)],
        };
        for &(ux, uy) in urbans {
            for dy in -2..=2 {
                for dx in -2..=2 {
                    if (dx * dx + dy * dy) <= 5 {
                        let x = ux + dx;
                        let y = uy + dy;
                        if g.get_terrain(x, y).ground_passable() {
                            g.set_terrain(x, y, Terrain::Urban);
                        }
                    }
                }
            }
        }
        // Additional natural waterways — 96格比例
        if map_id == 6 || map_id == 7 {
            for z in 0..MAP_H as i32 {
                for x in 0..MAP_W as i32 {
                    let water = if map_id == 6 {
                        let dx = (x - 19) as f32 / 11.0;  // 14→19, 8→11
                        let dz = (z - 52) as f32 / 13.0;  // 39→52, 10→13
                        dx * dx + dz * dz < 1.0
                    } else {
                        let coast = 87.0 - 21.0 * (1.0 - ((z as f32 - 17.0) / 23.0).abs()).max(0.0); // 65→87, 16→21, 13→17, 17→23
                        x as f32 > coast
                    };
                    if water && (x - map_river_x(map_id, z as usize)).abs() > 9 { // 7→9
                        g.set_terrain(x, z, Terrain::Water);
                    }
                }
            }
        }
        // Diagonal main roads linking spawns to the central bridge — 96格
        if map_id == 0 {
            for i in 0..53i32 {  // 40→53
                g.paint_road(13 + i, 16 + i * 31 / 52);   // 10→13, 12→16
                g.paint_road(82 - i, 79 - i * 31 / 52);   // 61→82, 59→79
            }
        } else {
            let bridge_x = map_river_x(map_id, 49);  // 37→49
            let bend = match map_id { 1 => -7, 3 => 9, 4 => -8, 5 => 4, _ => 0 };
            for i in 0..=64i32 {  // 48→64
                let x0 = 15 + (bridge_x - 15) * i / 64;  // 11→15
                let z0 = 15 + 35 * i / 64 + bend * i * (64 - i) / 1024;  // 11→15, 26→35
                let x1 = 80 + (bridge_x - 80) * i / 64;  // 60→80
                let z1 = 80 + (49 - 80) * i / 64 - bend * i * (64 - i) / 1024;  // 60→80, 37→49
                g.paint_road(x0, z0);
                g.paint_road(x1, z1);
            }
            // A riverside service road links the secondary crossings.
            for z in 11..85i32 {  // 8→11, 64→85
                let rx = map_river_x(map_id, z as usize);
                g.paint_road(rx - 8, z);  // -6→-8
                g.paint_road(rx + 7, z);  // +5→+7
                if map_bridge_row(map_id, z as usize) {
                    for x in rx - 8..=rx + 7 { g.paint_road(x, z); }
                }
            }
        }
        // Secondary roads — 96格
        if map_id == 5 {
            for i in 0..27 {  // 20→27
                g.paint_road(23 + i, 31 + i / 5);  // 17→23, 23→31
                g.paint_road(56 + i, 63 - i / 5);  // 42→56, 47→63
            }
        }
        // Solid industrial perimeter. Road cells form gates and stay traversable.
        for z in 0..MAP_H as i32 {
            for x in 0..MAP_W as i32 {
                if compound_perimeter(map_id, x, z)
                    && !matches!(g.get_terrain(x, z), Terrain::Road | Terrain::Water | Terrain::Bridge)
                {
                    g.set_terrain(x, z, Terrain::Ridge);
                }
            }
        }
        // Clear spawn plateaus — 96格出生点：(14,14) 和 (80,80)
        for (sx, sy) in [(15i32, 15i32), (80i32, 80i32)] {
            for dy in -4..=4 {
                for dx in -4..=4 {
                    if (dx * dx + dy * dy) <= 18 {
                        g.set_terrain(sx + dx, sy + dy, Terrain::Plain);
                    }
                }
            }
        }
        g
    }

    fn paint_road(&mut self, x: i32, y: i32) {
        for dy in 0..2 {
            for dx in 0..2 {
                if self.in_bounds(x + dx, y + dy) && self.get_terrain(x + dx, y + dy).ground_passable()
                    && (self.map_id == 0 || self.get_terrain(x + dx, y + dy) != Terrain::Bridge) {
                    self.set_terrain(x + dx, y + dy, Terrain::Road);
                }
            }
        }
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < MAP_W && (y as usize) < MAP_H
    }

    #[inline]
    pub fn idx(&self, x: i32, y: i32) -> usize {
        (x as usize) + (y as usize) * MAP_W
    }

    pub fn get_terrain(&self, x: i32, y: i32) -> Terrain {
        if !self.in_bounds(x, y) {
            return Terrain::Water;
        }
        Terrain::from_u8(self.terrain[self.idx(x, y)])
    }

    pub fn set_terrain(&mut self, x: i32, y: i32, t: Terrain) {
        if self.in_bounds(x, y) {
            let i = self.idx(x, y);
            self.terrain[i] = t as u8;
        }
    }

    pub fn ground_passable(&self, x: i32, y: i32) -> bool {
        self.in_bounds(x, y) && self.get_terrain(x, y).ground_passable() && self.building_at[self.idx(x, y)] == 0
    }

    pub fn footprint_free(&self, cx: i32, cz: i32, w: u32, h: u32) -> bool {
        for dy in 0..h as i32 {
            for dx in 0..w as i32 {
                let x = cx + dx;
                let z = cz + dy;
                if !self.ground_passable(x, z) || self.ground_occ[self.idx(x, z)] != 0 {
                    return false;
                }
            }
        }
        true
    }

    /// Nearest passable ground cell to `(x,z)` within radius `max_r` (deterministic spiral).
    pub fn nearest_ground_cell(&self, x: i32, z: i32, max_r: i32) -> Option<(i32, i32)> {
        if self.ground_passable(x, z) {
            return Some((x, z));
        }
        for r in 1..=max_r {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    if self.ground_passable(x + dx, z + dz) {
                        return Some((x + dx, z + dz));
                    }
                }
            }
        }
        None
    }
}


#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn catalog_main_bases_have_ground_routes() {
        use std::collections::VecDeque;
        for id in 0..MAP_CATALOG.len() {
            let grid = Grid::new(id);
            let offset = (id % 3) as i32;
            let start = (11 + offset, 11);
            let goal = (60 - offset, 60);
            let mut seen = vec![false; MAP_W * MAP_H];
            let mut queue = VecDeque::from([start]);
            seen[grid.idx(start.0, start.1)] = true;
            while let Some((x, z)) = queue.pop_front() {
                for (nx, nz) in [(x-1,z), (x+1,z), (x,z-1), (x,z+1)] {
                    if !grid.ground_passable(nx, nz) { continue; }
                    let i = grid.idx(nx, nz);
                    if !seen[i] { seen[i] = true; queue.push_back((nx, nz)); }
                }
            }
            assert!(seen[grid.idx(goal.0, goal.1)], "map {id} has no ground route");
        }
    }

    #[test]
    fn catalog_maps_have_unique_terrain_and_clear_spawns() {
        let mut previous: Vec<Vec<u8>> = Vec::new();
        for (expected, &(id, _, _)) in MAP_CATALOG.iter().enumerate() {
            assert_eq!(id, expected);
            let grid = Grid::new(id);
            assert!(grid.get_terrain(11, 11).ground_passable());
            assert!(grid.get_terrain(60, 60).ground_passable());
            assert!(!previous.contains(&grid.terrain));
            assert_eq!(grid.terrain, Grid::new(id).terrain);
            previous.push(grid.terrain);
        }
    }
}
