//! Per-player three-state shroud + decaying temporary recon reveals.

use serde::{Deserialize, Serialize};

use super::{MAP_H, MAP_W};

pub const UNSEEN: u8 = 0;
pub const EXPLORED: u8 = 1;
pub const VISIBLE: u8 = 2;
/// Capacity reserved for the planned 2–6 seat match runtime.
/// Simulation orchestration still currently activates only teams 0 and 1.
pub const MAX_FOG_TEAMS: usize = 6;

#[derive(Serialize, Deserialize)]
pub struct FogOfWar {
    maps: [Vec<u8>; MAX_FOG_TEAMS],
    temp_until: [Vec<u32>; MAX_FOG_TEAMS],
    #[serde(skip)]
    scratch: Vec<bool>,
}

impl FogOfWar {
    pub fn restore_buffers(&mut self) -> bool {
        if self.maps.iter().any(|m| m.len() != MAP_W * MAP_H)
            || self.temp_until.iter().any(|m| m.len() != MAP_W * MAP_H) { return false; }
        self.scratch = vec![false; MAP_W * MAP_H];
        true
    }

    pub fn new() -> Self {
        Self {
            maps: std::array::from_fn(|_| vec![UNSEEN; MAP_W * MAP_H]),
            temp_until: std::array::from_fn(|_| vec![0; MAP_W * MAP_H]),
            scratch: vec![false; MAP_W * MAP_H],
        }
    }

    pub fn add_temp_reveal(&mut self, team: usize, cx: i32, cz: i32, radius: i32, until: u32) {
        if team >= MAX_FOG_TEAMS {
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
        if team >= MAX_FOG_TEAMS {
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
        if team >= MAX_FOG_TEAMS || x < 0 || y < 0 || x >= MAP_W as i32 || y >= MAP_H as i32 {
            return UNSEEN;
        }
        self.maps[team][x as usize + y as usize * MAP_W]
    }

    #[inline]
    pub fn cell_visible(&self, team: usize, x: i32, y: i32) -> bool {
        self.vis_at(team, x, y) == VISIBLE
    }

    pub fn map(&self, team: usize) -> &[u8] {
        &self.maps[team.min(MAX_FOG_TEAMS - 1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_storage_is_independent_for_all_six_team_slots() {
        let mut fog = FogOfWar::new();
        let source = [(20, 20, 2)];

        for team in 0..MAX_FOG_TEAMS {
            fog.update(team, 1, &source);
            assert_eq!(fog.vis_at(team, 20, 20), VISIBLE);
        }

        fog.update(5, 2, &[]);
        assert_eq!(fog.vis_at(5, 20, 20), EXPLORED);
        for team in 0..5 {
            assert_eq!(fog.vis_at(team, 20, 20), VISIBLE);
        }
        assert_eq!(fog.vis_at(MAX_FOG_TEAMS, 20, 20), UNSEEN);
    }

    #[test]
    fn temporary_reveals_are_isolated_between_team_slots() {
        let mut fog = FogOfWar::new();
        fog.add_temp_reveal(4, 32, 32, 3, 10);
        fog.update(4, 1, &[]);
        fog.update(3, 1, &[]);
        assert_eq!(fog.vis_at(4, 32, 32), VISIBLE);
        assert_eq!(fog.vis_at(3, 32, 32), UNSEEN);
    }
}
