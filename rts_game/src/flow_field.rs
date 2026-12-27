//! Deterministic BFS flow-field pathing for large numbers of units.
//!
//! One BFS per target cell produces a distance field and an 8-direction
//! gradient. Every unit then only samples the direction of the cell it stands
//! on, so a 100-unit move order costs one search, not 100.

use std::collections::{HashMap, VecDeque};

use bevy::prelude::Resource;
use fixed::types::I32F32;

use crate::model::{TerrainKind, world_to_cell, MAP_H, MAP_W};

#[derive(Clone, Debug)]
pub struct FlowField {
    pub width: usize,
    pub height: usize,
    pub goal: (u16, u16),
    pub air: bool,
    dist: Vec<u32>,
    dir_x: Vec<I32F32>,
    dir_y: Vec<I32F32>,
}

impl FlowField {
    pub fn compute(terrain: &[TerrainKind], goal: (u16, u16), air: bool) -> Self {
        let width = MAP_W as usize;
        let height = MAP_H as usize;
        let len = width * height;
        let mut dist = vec![u32::MAX; len];
        let mut dir_x = vec![I32F32::ZERO; len];
        let mut dir_y = vec![I32F32::ZERO; len];
        let gx = goal.0 as usize;
        let gy = goal.1 as usize;
        if gx >= width || gy >= height {
            return Self {
                width,
                height,
                goal,
                air,
                dist,
                dir_x,
                dir_y,
            };
        }
        if !air && terrain[gy * width + gx].is_blocked() {
            return Self {
                width,
                height,
                goal,
                air,
                dist,
                dir_x,
                dir_y,
            };
        }

        let goal_idx = gy * width + gx;
        dist[goal_idx] = 0;
        let mut queue = VecDeque::new();
        queue.push_back((gx, gy));
        while let Some((cx, cy)) = queue.pop_front() {
            let current = dist[cy * width + cx];
            for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let nx = cx as isize + dx;
                let ny = cy as isize + dy;
                if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
                    continue;
                }
                let (nx, ny) = (nx as usize, ny as usize);
                let n_idx = ny * width + nx;
                if !air && terrain[n_idx].is_blocked() {
                    continue;
                }
                if dist[n_idx] == u32::MAX {
                    dist[n_idx] = current.saturating_add(1);
                    queue.push_back((nx, ny));
                }
            }
        }

        let dirs: [(isize, isize); 8] = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ];
        let sqrt2 = I32F32::from_num(2).sqrt();
        for y in 0..height {
            for x in 0..width {
                let i = y * width + x;
                if !air && terrain[i].is_blocked() {
                    continue;
                }
                if dist[i] == u32::MAX {
                    continue;
                }
                let mut best = dist[i];
                let mut best_dx = 0isize;
                let mut best_dy = 0isize;
                for (dx, dy) in dirs {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
                        continue;
                    }
                    let (ux, uy) = (nx as usize, ny as usize);
                    if !air {
                        if terrain[uy * width + ux].is_blocked() {
                            continue;
                        }
                        if dx != 0 && dy != 0 {
                            if terrain[y * width + ux].is_blocked()
                                || terrain[uy * width + x].is_blocked()
                            {
                                continue;
                            }
                        }
                    }
                    let nd = dist[uy * width + ux];
                    if nd < best {
                        best = nd;
                        best_dx = dx;
                        best_dy = dy;
                    }
                }
                if best_dx != 0 || best_dy != 0 {
                    let len = if best_dx != 0 && best_dy != 0 {
                        sqrt2
                    } else {
                        I32F32::from_num(1)
                    };
                    dir_x[i] = I32F32::from_num(best_dx) / len;
                    dir_y[i] = I32F32::from_num(best_dy) / len;
                }
            }
        }

        Self {
            width,
            height,
            goal,
            air,
            dist,
            dir_x,
            dir_y,
        }
    }

    pub fn direction_at(&self, x: I32F32, y: I32F32) -> Option<(I32F32, I32F32)> {
        let (cx, cy) = world_to_cell(x, y)?;
        let i = cy as usize * self.width + cx as usize;
        let dx = self.dir_x[i];
        let dy = self.dir_y[i];
        if dx == I32F32::ZERO && dy == I32F32::ZERO {
            None
        } else {
            Some((dx, dy))
        }
    }

    pub fn distance_at(&self, cell: (u16, u16)) -> Option<u32> {
        if cell.0 as usize >= self.width || cell.1 as usize >= self.height {
            return None;
        }
        let d = self.dist[cell.1 as usize * self.width + cell.0 as usize];
        if d == u32::MAX { None } else { Some(d) }
    }
}

#[derive(Resource, Default)]
pub struct FlowCache {
    fields: HashMap<((u16, u16), bool), FlowField>,
}

impl FlowCache {
    pub fn clear(&mut self) {
        self.fields.clear();
    }

    pub fn field_mut(
        &mut self,
        terrain: &[TerrainKind],
        goal: (u16, u16),
        air: bool,
    ) -> &FlowField {
        if self.fields.len() >= 64 {
            self.fields.clear();
        }
        self.fields
            .entry((goal, air))
            .or_insert_with(|| FlowField::compute(terrain, goal, air))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_field() -> Vec<TerrainKind> {
        vec![TerrainKind::Open; MAP_W as usize * MAP_H as usize]
    }

    #[test]
    fn direct_neighbor_direction_points_at_goal() {
        let terrain = open_field();
        let field = FlowField::compute(&terrain, (5, 5), false);
        let (dx, dy) = field.direction_at(I32F32::from_num(5), I32F32::from_num(6)).unwrap();
        assert_eq!(dx, I32F32::ZERO);
        assert_eq!(dy, I32F32::from_num(-1));
        assert_eq!(field.distance_at((5, 5)), Some(0));
    }

    #[test]
    fn ground_field_routes_around_wall() {
        let mut terrain = open_field();
        // Vertical wall column between start and goal, open at row 10.
        for y in 0..18 {
            if y != 10 && y != 11 {
                terrain[y * MAP_W as usize + 6] = TerrainKind::Rock;
            }
        }
        let goal = (8, 14);
        let field = FlowField::compute(&terrain, goal, false);
        let start = (4, 14);
        let mut x = I32F32::from_num(start.0) + I32F32::from_num(5) / I32F32::from_num(10);
        let mut y = I32F32::from_num(start.1) + I32F32::from_num(5) / I32F32::from_num(10);
        let mut crossed_wall_low = false;
        for _ in 0..400 {
            let (dx, dy) = field.direction_at(x, y).unwrap();
            x += dx / I32F32::from_num(2);
            y += dy / I32F32::from_num(2);
            let cell = world_to_cell(x, y).unwrap();
            assert!(!terrain[cell.1 as usize * MAP_W as usize + cell.0 as usize].is_blocked());
            if cell.0 == 6 && cell.1 <= 11 {
                crossed_wall_low = true;
            }
            if cell == goal {
                break;
            }
        }
        assert!(crossed_wall_low, "unit should use the wall gap");
        assert_eq!(
            world_to_cell(x, y),
            Some(goal),
            "unit should reach the goal cell"
        );
    }

    #[test]
    fn air_units_ignore_blocked_terrain() {
        let mut terrain = open_field();
        for y in 0..MAP_H {
            terrain[y as usize * MAP_W as usize + 10] = TerrainKind::Water;
        }
        let ground = FlowField::compute(&terrain, (12, 10), false);
        assert!(ground.distance_at((5, 10)).is_none());
        let air = FlowField::compute(&terrain, (12, 10), true);
        assert!(air.distance_at((5, 10)).is_some());
    }
}
