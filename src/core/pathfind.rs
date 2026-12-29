//! Binary-heap A* with expansion budget, `best_effort` nearest-goal fallback and
//! squad formation slot spreading. Deterministic tie-breaking by cell index.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::grid::Grid;
use super::{MAP_H, MAP_W};

#[inline]
fn octile(ax: i32, az: i32, bx: i32, bz: i32) -> i64 {
    let dx = (ax - bx).abs() as i64;
    let dz = (az - bz).abs() as i64;
    100 * (dx.max(dz)) + 41 * (dx.min(dz))
}

pub fn find_path(grid: &Grid, start: (i32, i32), goal: (i32, i32), air: bool, max_expanded: usize) -> Vec<(i32, i32)> {
    let (sx, sz) = (start.0.clamp(0, MAP_W as i32 - 1), start.1.clamp(0, MAP_H as i32 - 1));
    let (gx, gz) = (goal.0.clamp(0, MAP_W as i32 - 1), goal.1.clamp(0, MAP_H as i32 - 1));
    if (sx, sz) == (gx, gz) {
        return Vec::new();
    }
    let pass = |x: i32, y: i32| {
        if !grid.in_bounds(x, y) {
            return false;
        }
        if air {
            true
        } else {
            grid.ground_passable(x, y)
        }
    };
    let total = MAP_W * MAP_H;
    let start_i = grid.idx(sx, sz);
    let goal_i = grid.idx(gx, gz);
    let mut g_score = vec![i64::MAX; total];
    let mut parent = vec![u32::MAX; total];
    let mut closed = vec![false; total];
    let mut open: BinaryHeap<Reverse<(i64, i64, u32)>> = BinaryHeap::new(); // (f, h, idx)

    g_score[start_i] = 0;
    let h0 = octile(sx, sz, gx, gz);
    open.push(Reverse((h0, h0, start_i as u32)));

    let mut best_i = start_i;
    let mut best_h = h0;
    let mut expanded = 0usize;

    while let Some(Reverse((_f, _h, ci_u))) = open.pop() {
        let ci = ci_u as usize;
        if closed[ci] {
            continue;
        }
        closed[ci] = true;
        if ci == goal_i {
            best_i = ci;
            best_h = 0;
            break;
        }
        expanded += 1;
        if expanded > max_expanded {
            break;
        }
        let cx = (ci % MAP_W) as i32;
        let cz = (ci / MAP_W) as i32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = cx + dx;
                let nz = cz + dz;
                if !pass(nx, nz) {
                    continue;
                }
                // Prevent diagonal corner cutting past impassable tiles.
                if dx != 0 && dz != 0 && (!pass(cx + dx, cz) || !pass(cx, cz + dz)) {
                    continue;
                }
                let ni = grid.idx(nx, nz);
                if closed[ni] {
                    continue;
                }
                let mut step_cost = if dx != 0 && dz != 0 { 141 } else { 100 };
                if !air {
                    if grid.ground_occ[ni] != 0 {
                        step_cost += 90; // soft crowd avoidance penalty
                    }
                    let t = grid.get_terrain(nx, nz);
                    if matches!(t, super::grid::Terrain::Urban | super::grid::Terrain::Rough) {
                        step_cost += 15;
                    }
                }
                let ng = g_score[ci] + step_cost;
                if ng < g_score[ni] {
                    g_score[ni] = ng;
                    parent[ni] = ci as u32;
                    let nh = octile(nx, nz, gx, gz);
                    if nh < best_h || (nh == best_h && ng < g_score[best_i]) {
                        best_h = nh;
                        best_i = ni;
                    }
                    open.push(Reverse((ng + nh, nh, ni as u32)));
                }
            }
        }
    }

    let end_i = if best_h == 0 { goal_i } else { best_i };
    if end_i == start_i {
        return Vec::new();
    }
    let mut rev = Vec::new();
    let mut cur = end_i;
    while cur != start_i {
        let cx = (cur % MAP_W) as i32;
        let cz = (cur / MAP_W) as i32;
        rev.push((cx, cz));
        cur = parent[cur] as usize;
        if cur == usize::MAX || rev.len() > total {
            break;
        }
    }
    rev.reverse();
    rev
}

/// Square-spiral formation slots centered at `(gx,gz)`, ordered from closest outwards.
pub fn formation_offsets(count: usize) -> Vec<(i32, i32)> {
    if count == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(count);
    out.push((0, 0));
    let mut r = 1i32;
    while out.len() < count && r < 30 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                out.push((dx, dz));
                if out.len() >= count {
                    break;
                }
            }
            if out.len() >= count {
                break;
            }
        }
        r += 1;
    }
    // Sort deterministically by squared radius then coordinate for tighter formations.
    out.sort_by_key(|&(dx, dz)| (dx * dx + dz * dz, dz.abs(), dx.abs(), dx));
    out
}
