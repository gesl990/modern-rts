//! 全局资源契约。

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::shared::components::{GridCell, PositionFixed, TeamId};

/// 单枚巡飞弹的能源消耗。
pub const MUNITION_ENERGY_COST: i32 = 25;
/// 单枚巡飞弹的算力消耗。
pub const MUNITION_COMPUTE_COST: i32 = 10;

/// 固定时间步长计数器，每帧 FixedUpdate 递增一次。
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct GameTick(pub u64);

/// 战场尺寸配置（默认 80 x 45 格，每格 1 个世界单位）。
#[derive(Resource, Clone, Debug)]
pub struct BattlefieldConfig {
    pub cols: u32,
    pub rows: u32,
    pub cell_size: I32F32,
}

impl Default for BattlefieldConfig {
    fn default() -> Self {
        Self {
            cols: 80,
            rows: 45,
            cell_size: I32F32::from_num(1),
        }
    }
}

impl BattlefieldConfig {
    pub fn new(cols: u32, rows: u32, cell_size: I32F32) -> Self {
        Self {
            cols,
            rows,
            cell_size,
        }
    }

    pub fn world_width(&self) -> I32F32 {
        self.cell_size * I32F32::from_num(self.cols)
    }

    pub fn world_height(&self) -> I32F32 {
        self.cell_size * I32F32::from_num(self.rows)
    }

    pub fn contains_cell(&self, cell: GridCell) -> bool {
        (cell.x as u32) < self.cols && (cell.y as u32) < self.rows
    }

    /// 网格中心对应的世界坐标。
    pub fn cell_center(&self, cell: GridCell) -> PositionFixed {
        PositionFixed {
            x: (I32F32::from_num(cell.x) + I32F32::from_num(5) / I32F32::from_num(10))
                * self.cell_size,
            y: (I32F32::from_num(cell.y) + I32F32::from_num(5) / I32F32::from_num(10))
                * self.cell_size,
        }
    }

    /// 世界坐标所在网格；超出边界返回 `None`。
    pub fn world_to_cell(&self, pos: PositionFixed) -> Option<GridCell> {
        if pos.x < I32F32::ZERO || pos.y < I32F32::ZERO {
            return None;
        }
        let cell_size = self.cell_size;
        if cell_size <= I32F32::ZERO {
            return None;
        }
        let fx = pos.x / cell_size;
        let fy = pos.y / cell_size;
        if fx >= I32F32::from_num(self.cols) || fy >= I32F32::from_num(self.rows) {
            return None;
        }
        Some(GridCell::new(
            fx.to_num::<u16>(),
            fy.to_num::<u16>(),
        ))
    }

    /// 将世界坐标限制在战场范围内。
    pub fn clamp_world(&self, pos: PositionFixed) -> PositionFixed {
        let w = self.world_width();
        let h = self.world_height();
        PositionFixed {
            x: pos.x.clamp(I32F32::ZERO, w),
            y: pos.y.clamp(I32F32::ZERO, h),
        }
    }
}

/// 地形种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TerrainKind {
    #[default]
    Open,
    HighGround,
    Rock,
    Water,
}

impl TerrainKind {
    pub fn is_blocked(self) -> bool {
        matches!(self, TerrainKind::Rock | TerrainKind::Water)
    }

    /// 地面单位通过该地形时的速度倍率。
    pub fn speed_multiplier(self) -> I32F32 {
        match self {
            TerrainKind::HighGround => I32F32::from_num(7) / I32F32::from_num(10),
            _ => I32F32::from_num(1),
        }
    }
}

/// 全局地形网格；由模拟层生成，渲染层与 UI 层只读。
#[derive(Resource, Clone, Debug)]
pub struct TerrainGrid {
    pub cols: u32,
    pub rows: u32,
    pub cells: Vec<TerrainKind>,
}

impl TerrainGrid {
    /// 生成确定性的默认地形：一条带两座桥的南北向河流、少量岩石与高地。
    pub fn generate(config: &BattlefieldConfig) -> Self {
        let cols = config.cols;
        let rows = config.rows;
        let mut cells = vec![TerrainKind::Open; (cols * rows) as usize];

        for y in 0..rows {
            for x in 0..cols {
                let mut kind = TerrainKind::Open;

                let bridge = (10..=12).contains(&y) || (30..=32).contains(&y);
                let drift = (y / 7) % 2;
                if !bridge && (x == 38 + drift || x == 39 + drift) && y > 1 && y + 1 < rows {
                    kind = TerrainKind::Water;
                }

                if matches!(kind, TerrainKind::Open) {
                    let h = hash2(x, y);
                    if h % 53 == 0 && x > 4 && x + 4 < cols && y > 4 && y + 4 < rows {
                        kind = TerrainKind::Rock;
                    } else if h % 11 == 0 {
                        kind = TerrainKind::HighGround;
                    }
                }

                cells[(y * cols + x) as usize] = kind;
            }
        }

        Self { cols, rows, cells }
    }

    pub fn in_bounds(&self, cell: GridCell) -> bool {
        (cell.x as u32) < self.cols && (cell.y as u32) < self.rows
    }

    pub fn get(&self, cell: GridCell) -> TerrainKind {
        if self.in_bounds(cell) {
            self.cells[(cell.y as u32 * self.cols + cell.x as u32) as usize]
        } else {
            TerrainKind::Rock
        }
    }

    pub fn is_blocked(&self, cell: GridCell) -> bool {
        self.get(cell).is_blocked()
    }

    pub fn set(&mut self, cell: GridCell, kind: TerrainKind) {
        if self.in_bounds(cell) {
            self.cells[(cell.y as u32 * self.cols + cell.x as u32) as usize] = kind;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (GridCell, TerrainKind)> + '_ {
        self.cells.iter().enumerate().map(|(i, kind)| {
            let x = (i as u32 % self.cols) as u16;
            let y = (i as u32 / self.cols) as u16;
            (GridCell::new(x, y), *kind)
        })
    }
}

/// 确定性整数哈希，保证跨平台地形一致。
fn hash2(x: u32, y: u32) -> u32 {
    let mut h = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// 阵营能源与算力池。
#[derive(Resource, Clone, Debug)]
pub struct FactionResources {
    pub energy: [i32; 2],
    pub compute: [i32; 2],
    pub max_energy: [i32; 2],
    pub max_compute: [i32; 2],
}

impl Default for FactionResources {
    fn default() -> Self {
        Self {
            energy: [600, 420],
            compute: [240, 180],
            max_energy: [600, 420],
            max_compute: [240, 180],
        }
    }
}

impl FactionResources {
    pub fn energy_of(&self, team: TeamId) -> i32 {
        self.energy[team.index()]
    }

    pub fn compute_of(&self, team: TeamId) -> i32 {
        self.compute[team.index()]
    }

    pub fn can_afford(&self, team: TeamId, energy_cost: i32, compute_cost: i32) -> bool {
        let i = team.index();
        self.energy[i] >= energy_cost && self.compute[i] >= compute_cost
    }

    /// 尝试扣除能源与算力，余额不足返回 false。
    pub fn try_spend(&mut self, team: TeamId, energy_cost: i32, compute_cost: i32) -> bool {
        if !self.can_afford(team, energy_cost, compute_cost) {
            return false;
        }
        let i = team.index();
        self.energy[i] -= energy_cost;
        self.compute[i] -= compute_cost;
        true
    }

    /// 随时间恢复能源与算力（每 20 tick 恢复 1 能源，每 45 tick 恢复 1 算力）。
    pub fn regenerate(&mut self, tick: u64) {
        if tick == 0 {
            return;
        }
        if tick % 20 == 0 {
            for i in 0..2 {
                self.energy[i] = (self.energy[i] + 1).min(self.max_energy[i]);
            }
        }
        if tick % 45 == 0 {
            for i in 0..2 {
                self.compute[i] = (self.compute[i] + 1).min(self.max_compute[i]);
            }
        }
    }
}
