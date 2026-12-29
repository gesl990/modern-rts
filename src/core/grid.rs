//! Grid terrain and ground/air occupancy layers (original design; architecture
//! patterns studied from RTS grid managers such as dual-layer occupancy).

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
    36 + wave / 6
}

pub fn is_bridge_row(y: usize) -> bool {
    (14..=16).contains(&y) || (35..=37).contains(&y) || (56..=58).contains(&y)
}

/// Fixed perimeter cells for industrial compounds. Roads crossing them remain open.
pub fn compound_perimeter(map_id: usize, x: i32, z: i32) -> bool {
    let (x0, z0, x1, z1) = match map_id {
        6 => (19, 19, 28, 28),
        7 => (46, 43, 55, 52),
        _ => return false,
    };
    ((x == x0 || x == x1) && (z0..=z1).contains(&z))
        || ((z == z0 || z == z1) && (x0..=x1).contains(&x))
}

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
                let t = match h % 16 {
                    0..=5 => Terrain::Grass,
                    6..=12 => Terrain::Plain,
                    _ => Terrain::Rough,
                };
                g.set_terrain(x as i32, y as i32, t);
            }
        }
        // Meandering north-south river (4 cells wide) with 3 concrete bridges.
        for y in 0..MAP_H {
            let rc = river_center_x(y);
            for dx in -2..=1 {
                g.set_terrain(rc + dx, y as i32, Terrain::Water);
            }
            if is_bridge_row(y) {
                for dx in -3..=2 {
                    g.set_terrain(rc + dx, y as i32, Terrain::Bridge);
                }
            }
        }
        // Highland ridges (impassable to ground, flyable for air) placed away from lanes.
        let ridges: &[(i32, i32, i32, i32)] = match map_id {
            0 => &[(22, 7, 27, 11), (45, 60, 50, 64), (8, 30, 12, 35), (59, 37, 63, 42)],
            1 => &[(18, 12, 23, 17), (49, 54, 54, 59), (14, 48, 18, 52), (53, 20, 57, 24)],
            2 => &[(24, 24, 28, 29), (43, 42, 47, 47), (13, 21, 17, 26), (54, 45, 58, 50)],
            3 => &[(5, 20, 10, 27), (19, 43, 24, 47), (48, 12, 53, 16), (62, 44, 66, 50)],
            4 => &[(4, 36, 10, 44), (20, 53, 25, 58), (47, 6, 54, 11), (62, 25, 67, 33)],
            6 => &[(7, 24, 10, 29), (48, 10, 52, 14), (45, 59, 49, 64)],
            7 => &[(15, 47, 19, 51), (44, 28, 47, 32), (57, 35, 61, 38)],
            5 => &[(17, 5, 22, 9), (8, 45, 12, 50), (48, 58, 53, 63), (60, 12, 64, 17)],
            _ => &[(22, 7, 27, 11), (45, 60, 50, 64), (8, 30, 12, 35), (59, 37, 63, 42)],
        };
        for &(x0, y0, x1, y1) in ridges {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    // Keep roads and bridge approaches clear.
                    if (x >= 30 && x <= 42) || (y >= 34 && y <= 38) {
                        continue;
                    }
                    g.set_terrain(x, y, Terrain::Ridge);
                }
            }
        }
        // Urban ruins clusters (passable, cover flavor).
        let urbans: &[(i32, i32)] = match map_id {
            3 => &[(14, 18), (56, 53)],
            4 => &[(25, 18), (45, 52), (12, 56)],
            5 => &[(25, 18), (27, 25), (44, 46), (49, 51), (55, 39), (19, 39)],
            _ => &[(18, 21), (53, 49), (18, 50), (53, 21)],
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
        // Additional natural waterways stay clear of the main river and its bridges.
        if map_id == 6 || map_id == 7 {
            for z in 0..MAP_H as i32 {
                for x in 0..MAP_W as i32 {
                    let water = if map_id == 6 {
                        let dx = (x - 14) as f32 / 8.0;
                        let dz = (z - 39) as f32 / 10.0;
                        dx * dx + dz * dz < 1.0
                    } else {
                        let coast = 65.0 - 16.0 * (1.0 - ((z as f32 - 13.0) / 17.0).abs()).max(0.0);
                        x as f32 > coast
                    };
                    if water && (x - river_center_x(z as usize)).abs() > 6 {
                        g.set_terrain(x, z, Terrain::Water);
                    }
                }
            }
        }
        // Diagonal main roads linking spawns to the central bridge.
        for i in 0..40i32 {
            g.paint_road(10 + i, 12 + i * 23 / 39);
            g.paint_road(61 - i, 59 - i * 23 / 39);
        }
        // Secondary roads follow the terrain and preserve impassable cells.
        if map_id == 5 {
            for i in 0..20 {
                g.paint_road(17 + i, 23 + i / 5);
                g.paint_road(42 + i, 47 - i / 5);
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
        // Clear spawn plateaus (10,11), (11,10), (60,60), (61,60) etc.
        for (sx, sy) in [(11, 11), (60, 60)] {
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
                if self.in_bounds(x + dx, y + dy) && self.get_terrain(x + dx, y + dy).ground_passable() {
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
