//! Per-player three-state shroud + decaying temporary recon reveals.

use super::{MAP_H, MAP_W};

pub const UNSEEN: u8 = 0;
pub const EXPLORED: u8 = 1;
pub const VISIBLE: u8 = 2;

pub struct FogOfWar {
    maps: [Vec<u8>; 2],
    temp_until: [Vec<u32>; 2],
    scratch: Vec<bool>,
}

impl FogOfWar {
    pub fn new() -> Self {
        Self {
            maps: [vec![UNSEEN; MAP_W * MAP_H], vec![UNSEEN; MAP_W * MAP_H]],
            temp_until: [vec![0; MAP_W * MAP_H], vec![0; MAP_W * MAP_H]],
            scratch: vec![false; MAP_W * MAP_H],
        }
    }

    pub fn add_temp_reveal(&mut self, team: usize, cx: i32, cz: i32, radius: i32, until: u32) {
        if team >= 2 {
            return;
        }
        let r2 = radius * radius;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy > r2 {
                    continue;
                }
                let x = cx + dx;
                let y = cz + dy;
                if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
                    continue;
                }
                let i = x as usize + y as usize * MAP_W;
                if self.temp_until[team][i] < until {
                    self.temp_until[team][i] = until;
                }
            }
        }
    }

    /// Recompute visibility from `(cell_x, cell_z, effective_radius_cells)` sources.
    pub fn update(&mut self, team: usize, tick: u32, sources: &[(i32, i32, i32)]) {
        if team >= 2 {
            return;
        }
        self.scratch.fill(false);
        for &(cx, cz, r) in sources {
            let r = r.max(1);
            let r2 = r * r;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy > r2 {
                        continue;
                    }
                    let x = cx + dx;
                    let y = cz + dy;
                    if x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
                        continue;
                    }
                    self.scratch[x as usize + y as usize * MAP_W] = true;
                }
            }
        }
        let map = &mut self.maps[team];
        for i in 0..map.len() {
            if self.scratch[i] || self.temp_until[team][i] > tick {
                map[i] = VISIBLE;
            } else if map[i] == VISIBLE {
                map[i] = EXPLORED;
            }
        }
    }

    #[inline]
    pub fn vis_at(&self, team: usize, x: i32, y: i32) -> u8 {
        if team >= 2 || x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return UNSEEN;
        }
        self.maps[team][x as usize + y as usize * MAP_W]
    }

    #[inline]
    pub fn cell_visible(&self, team: usize, x: i32, y: i32) -> bool {
        self.vis_at(team, x, y) == VISIBLE
    }

    pub fn map(&self, team: usize) -> &[u8] {
        &self.maps[team.min(1)]
    }
}
