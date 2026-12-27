//! 基于 BFS 的地形流场：每个网格保存离目标最近的邻格方向向量（定点数）。

use std::collections::VecDeque;

use fixed::types::I32F32;

use crate::shared::{GridCell, PositionFixed, TerrainGrid};

/// 流场模式：地面单位受阻挡地形约束，空中单位忽略阻挡。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowMode {
    Ground,
    Air,
}

impl FlowMode {
    pub fn for_unit(is_air: bool) -> Self {
        if is_air {
            FlowMode::Air
        } else {
            FlowMode::Ground
        }
    }
}

/// 8 邻域偏移，正交在前、对角在后，保证 BFS 与梯度下降的遍历顺序确定。
const OFFSETS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// 不可达格的流场距离。
pub const UNREACHABLE: u32 = u32::MAX;

/// 单个目标格的流场缓存。
#[derive(Clone, Debug)]
pub struct FlowField {
    pub cols: u32,
    pub rows: u32,
    pub goal: GridCell,
    pub mode: FlowMode,
    distance: Vec<u32>,
    dirs: Vec<PositionFixed>,
}

impl FlowField {
    /// 从目标格做 BFS，得到每格的步数距离与朝目标的单位方向。
    pub fn compute(terrain: &TerrainGrid, goal: GridCell, mode: FlowMode) -> Self {
        let cols = terrain.cols;
        let rows = terrain.rows;
        let len = (cols * rows) as usize;
        let mut distance = vec![UNREACHABLE; len];
        let mut dirs = vec![PositionFixed::ZERO; len];

        if terrain.in_bounds(goal) {
            let mut queue = VecDeque::new();
            distance[cell_index(cols, goal)] = 0;
            queue.push_back(goal);

            while let Some(cell) = queue.pop_front() {
                let d = distance[cell_index(cols, cell)];
                for &(dx, dy) in &OFFSETS {
                    let Some(next) = neighbor(cell, dx, dy) else {
                        continue;
                    };
                    if !can_step(terrain, cell, next, dx, dy, mode) {
                        continue;
                    }
                    let ni = cell_index(cols, next);
                    if distance[ni] == UNREACHABLE {
                        distance[ni] = d + 1;
                        queue.push_back(next);
                    }
                }
            }
        }

        for i in 0..len {
            let d = distance[i];
            if d == UNREACHABLE || d == 0 {
                continue;
            }
            let cell = GridCell::new((i as u32 % cols) as u16, (i as u32 / cols) as u16);
            let mut best: Option<(u32, i32, i32)> = None;
            for &(dx, dy) in &OFFSETS {
                let Some(next) = neighbor(cell, dx, dy) else {
                    continue;
                };
                if !can_step(terrain, cell, next, dx, dy, mode) {
                    continue;
                }
                let nd = distance[cell_index(cols, next)];
                if nd == UNREACHABLE {
                    continue;
                }
                if best.map_or(true, |(bd, _, _)| nd < bd) {
                    best = Some((nd, dx, dy));
                }
            }
            if let Some((nd, dx, dy)) = best {
                if nd < d {
                    dirs[i] = PositionFixed {
                        x: I32F32::from_num(dx),
                        y: I32F32::from_num(dy),
                    }
                    .normalized_or_zero();
                }
            }
        }

        Self {
            cols,
            rows,
            goal,
            mode,
            distance,
            dirs,
        }
    }

    /// 该格指向目标的单位方向；越界、到达目标或不可达时为零向量。
    pub fn direction_at(&self, cell: GridCell) -> PositionFixed {
        let i = self.index_or_none(cell);
        i.map(|i| self.dirs[i]).unwrap_or(PositionFixed::ZERO)
    }

    /// 该格到目标格的流场步数距离；越界或不可达为 `UNREACHABLE`。
    pub fn distance_at(&self, cell: GridCell) -> u32 {
        self.index_or_none(cell)
            .map(|i| self.distance[i])
            .unwrap_or(UNREACHABLE)
    }

    /// 该格是否可达目标格（目标格自身视为可达）。
    pub fn is_reachable(&self, cell: GridCell) -> bool {
        self.distance_at(cell) != UNREACHABLE
    }

    fn index_or_none(&self, cell: GridCell) -> Option<usize> {
        if (cell.x as u32) < self.cols && (cell.y as u32) < self.rows {
            Some(cell_index(self.cols, cell))
        } else {
            None
        }
    }
}

fn cell_index(cols: u32, cell: GridCell) -> usize {
    (cell.y as u32 * cols + cell.x as u32) as usize
}

/// 格子加偏移，越出 u16 范围返回 `None`。
fn neighbor(cell: GridCell, dx: i32, dy: i32) -> Option<GridCell> {
    let x = cell.x as i32 + dx;
    let y = cell.y as i32 + dy;
    if !(0..=u16::MAX as i32).contains(&x) || !(0..=u16::MAX as i32).contains(&y) {
        return None;
    }
    Some(GridCell::new(x as u16, y as u16))
}

/// 判断能否从 `from` 走向 `to`：空中忽略阻挡；地面禁止进入阻挡格与贴角穿越。
fn can_step(
    terrain: &TerrainGrid,
    from: GridCell,
    to: GridCell,
    dx: i32,
    dy: i32,
    mode: FlowMode,
) -> bool {
    if !terrain.in_bounds(to) {
        return false;
    }
    if mode == FlowMode::Air {
        return true;
    }
    if terrain.is_blocked(to) {
        return false;
    }
    if dx != 0 && dy != 0 {
        let ortho_x = neighbor(from, dx, 0);
        let ortho_y = neighbor(from, 0, dy);
        match (ortho_x, ortho_y) {
            (Some(ox), Some(oy)) => {
                if terrain.is_blocked(ox) || terrain.is_blocked(oy) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::TerrainKind;

    fn flat_terrain(cols: u32, rows: u32) -> TerrainGrid {
        TerrainGrid {
            cols,
            rows,
            cells: vec![TerrainKind::Open; (cols * rows) as usize],
        }
    }

    /// 沿流场方向逐步前进，返回是否抵达目标格。
    fn follow_field(field: &FlowField, start: GridCell, max_steps: u32) -> Option<GridCell> {
        let mut cell = start;
        for _ in 0..max_steps {
            if cell == field.goal {
                return Some(cell);
            }
            let dir = field.direction_at(cell);
            assert!(dir != PositionFixed::ZERO, "可达格必须给出非零方向");
            assert!(
                field.distance_at(cell) < UNREACHABLE,
                "方向必须收敛到目标"
            );
            let dx = dir.x.round().to_num::<i32>();
            let dy = dir.y.round().to_num::<i32>();
            cell = neighbor(cell, dx, dy).expect("流场步进越界");
        }
        if cell == field.goal {
            Some(cell)
        } else {
            None
        }
    }

    #[test]
    fn flow_field_routes_around_blocked_wall_and_converges() {
        let mut terrain = flat_terrain(12, 9);
        // 竖直岩墙，仅顶部与底部留出绕行通道。
        for y in 1..8 {
            terrain.set(GridCell::new(6, y), TerrainKind::Rock);
        }
        let goal = GridCell::new(10, 4);
        let start = GridCell::new(1, 4);
        let field = FlowField::compute(&terrain, goal, FlowMode::Ground);

        assert!(field.is_reachable(start));
        let dir = field.direction_at(start);
        assert_ne!(dir, PositionFixed::ZERO);
        assert!(dir.x > I32F32::ZERO, "初始方向应朝目标一侧推进");

        // 沿流场行进的每一步都必须落在非阻挡格，且距离严格递减。
        let mut cell = start;
        let mut last_dist = field.distance_at(cell);
        for _ in 0..64 {
            if cell == goal {
                break;
            }
            let d = field.direction_at(cell);
            let dx = d.x.round().to_num::<i32>();
            let dy = d.y.round().to_num::<i32>();
            let next = neighbor(cell, dx, dy).unwrap();
            assert!(!terrain.is_blocked(next), "流场不得把地面单位引入阻挡格");
            let nd = field.distance_at(next);
            assert!(nd < last_dist, "沿流场距离必须严格递减");
            last_dist = nd;
            cell = next;
        }
        assert_eq!(cell, goal, "沿流场应到达目标格");
    }

    #[test]
    fn blocked_cells_are_impassable_for_ground_but_ignored_by_air() {
        let mut terrain = flat_terrain(10, 5);
        // 用岩石完全封闭内部区域。
        for x in 2..=4 {
            terrain.set(GridCell::new(x, 2), TerrainKind::Rock);
            terrain.set(GridCell::new(x, 4), TerrainKind::Rock);
        }
        for y in 2..=4 {
            terrain.set(GridCell::new(2, y), TerrainKind::Rock);
            terrain.set(GridCell::new(4, y), TerrainKind::Rock);
        }
        let inside = GridCell::new(3, 3);
        let goal = GridCell::new(8, 2);

        let ground = FlowField::compute(&terrain, goal, FlowMode::Ground);
        assert!(!ground.is_reachable(inside));
        assert_eq!(ground.direction_at(inside), PositionFixed::ZERO);
        assert_eq!(ground.distance_at(inside), UNREACHABLE);
        assert!(!ground.is_reachable(GridCell::new(2, 3)), "封闭墙本身不可达");

        let air = FlowField::compute(&terrain, goal, FlowMode::Air);
        assert!(air.is_reachable(inside));
        assert_eq!(follow_field(&air, inside, 16), Some(goal));
    }

    #[test]
    fn water_is_blocked_for_ground_and_goal_is_reachable_on_open_ground() {
        let mut terrain = flat_terrain(9, 6);
        // 水带在最上方留出缺口，地面单位必须绕行。
        for y in 1..6 {
            terrain.set(GridCell::new(4, y), TerrainKind::Water);
        }
        let start = GridCell::new(0, 3);
        let goal = GridCell::new(8, 3);
        let field = FlowField::compute(&terrain, goal, FlowMode::Ground);
        assert!(field.is_reachable(start));
        assert_eq!(follow_field(&field, start, 40), Some(goal));
    }

    #[test]
    fn out_of_bounds_and_goal_cell_return_zero_direction() {
        let terrain = flat_terrain(5, 5);
        let goal = GridCell::new(2, 2);
        let field = FlowField::compute(&terrain, goal, FlowMode::Ground);
        assert_eq!(field.direction_at(goal), PositionFixed::ZERO);
        assert_eq!(field.distance_at(goal), 0);
        assert_eq!(field.direction_at(GridCell::new(9, 9)), PositionFixed::ZERO);
        assert_eq!(field.distance_at(GridCell::new(9, 9)), UNREACHABLE);
    }
}
