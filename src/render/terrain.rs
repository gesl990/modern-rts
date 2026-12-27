//! 静态地形瓦片（GPU 批量 Sprite）与预计算的网格 / 等高线线段。
//!
//! 地形只在 `Startup` 生成一次：3600 个 `Sprite` 共用同一张白色贴图由 Bevy 2D
//! 批处理绘制；网格线与地形轮廓边界在此处一次性预计算成线段列表，`Update`
//! 只回放这些线段，不再逐格遍历地形。

use bevy::prelude::*;

use crate::render::theme;
use crate::shared::{BattlefieldConfig, GridCell, TerrainGrid, TerrainKind};

/// 预计算好的地形覆盖层线段（只读回放，不在每帧重建）。
#[derive(Resource, Default)]
pub struct TerrainOverlay {
    /// 80x45 网格线，共 `cols + 1 + rows + 1` 条。
    pub grid_lines: Vec<(Vec2, Vec2)>,
    /// 水域 / 岩石 / 高地与相邻地形之间的轮廓线。
    pub contours: Vec<(Vec2, Vec2, Color)>,
    /// 地图外框尺寸。
    pub map_size: Vec2,
}

const GRID_LINE_COLOR: Color = Color::srgba(0.29, 0.52, 0.66, 0.085);
const MAP_BORDER_COLOR: Color = Color::srgba(0.26, 0.78, 0.96, 0.55);

/// 低饱和指挥室风地形配色；`shade` 为轻微的棋盘格明暗变化。
fn terrain_color(kind: TerrainKind, shade: f32) -> Color {
    let (r, g, b) = match kind {
        TerrainKind::Open => (0.078, 0.133, 0.169),
        TerrainKind::HighGround => (0.184, 0.235, 0.165),
        TerrainKind::Rock => (0.227, 0.267, 0.302),
        TerrainKind::Water => (0.047, 0.153, 0.243),
    };
    Color::srgb((r * shade).min(1.0), (g * shade).min(1.0), (b * shade).min(1.0))
}

fn contour_color(kind: TerrainKind) -> Color {
    match kind {
        TerrainKind::Water => Color::srgba(0.22, 0.60, 0.92, 0.55),
        TerrainKind::Rock => Color::srgba(0.62, 0.70, 0.78, 0.42),
        TerrainKind::HighGround => Color::srgba(0.55, 0.66, 0.42, 0.48),
        TerrainKind::Open => GRID_LINE_COLOR,
    }
}

/// 启动时一次性生成全部地形瓦片与覆盖层线段。
pub fn setup_terrain(
    mut commands: Commands,
    config: Option<Res<BattlefieldConfig>>,
    terrain: Option<Res<TerrainGrid>>,
) {
    let config = config.map(|c| c.clone()).unwrap_or_default();
    let fallback = TerrainGrid::generate(&config);
    let grid = terrain.as_deref().unwrap_or(&fallback);

    let cell = config.cell_size.to_num::<f32>().max(0.01);
    for (cell_pos, kind) in grid.iter() {
        let shade = if (cell_pos.x + cell_pos.y) % 2 == 0 {
            1.035
        } else {
            0.975
        };
        commands.spawn((
            Sprite::from_color(terrain_color(kind, shade), Vec2::splat(cell)),
            Transform::from_xyz(
                (cell_pos.x as f32 + 0.5) * cell,
                (cell_pos.y as f32 + 0.5) * cell,
                theme::TERRAIN_Z,
            ),
        ));
    }

    commands.insert_resource(build_terrain_overlay(grid, cell));
}

/// 预计算网格线、地图外框与地形轮廓。
pub fn build_terrain_overlay(grid: &TerrainGrid, cell: f32) -> TerrainOverlay {
    let cols = grid.cols;
    let rows = grid.rows;

    let mut grid_lines = Vec::with_capacity((cols + rows + 2) as usize);
    let bottom = 0.0_f32;
    let top = rows as f32 * cell;
    let left = 0.0_f32;
    let right = cols as f32 * cell;
    for x in 0..=cols {
        let xf = x as f32 * cell;
        grid_lines.push((Vec2::new(xf, bottom), Vec2::new(xf, top)));
    }
    for y in 0..=rows {
        let yf = y as f32 * cell;
        grid_lines.push((Vec2::new(left, yf), Vec2::new(right, yf)));
    }

    let mut contours = Vec::new();
    for y in 0..rows {
        for x in 0..cols {
            let kind = grid.cells[(y * cols + x) as usize];
            let here = GridCell::new(x as u16, y as u16);

            if x == 0 && kind != TerrainKind::Open {
                push_contour(
                    grid,
                    &mut contours,
                    TerrainKind::Open,
                    kind,
                    here,
                    here,
                    (
                        Vec2::new(0.0, y as f32 * cell),
                        Vec2::new(0.0, (y + 1) as f32 * cell),
                    ),
                );
            }
            if y == 0 && kind != TerrainKind::Open {
                push_contour(
                    grid,
                    &mut contours,
                    TerrainKind::Open,
                    kind,
                    here,
                    here,
                    (
                        Vec2::new(x as f32 * cell, 0.0),
                        Vec2::new((x + 1) as f32 * cell, 0.0),
                    ),
                );
            }

            let (right_kind, rx, ry) = if x + 1 < cols {
                (grid.cells[(y * cols + x + 1) as usize], x + 1, y)
            } else {
                (TerrainKind::Open, x, y)
            };
            if kind != right_kind {
                let edge_x = (x + 1) as f32 * cell;
                push_contour(
                    grid,
                    &mut contours,
                    kind,
                    right_kind,
                    GridCell::new(x as u16, y as u16),
                    GridCell::new(rx as u16, ry as u16),
                    (
                        Vec2::new(edge_x, y as f32 * cell),
                        Vec2::new(edge_x, (y + 1) as f32 * cell),
                    ),
                );
            }

            let (top_kind, tx, ty) = if y + 1 < rows {
                (grid.cells[((y + 1) * cols + x) as usize], x, y + 1)
            } else {
                (TerrainKind::Open, x, y)
            };
            if kind != top_kind {
                let edge_y = (y + 1) as f32 * cell;
                push_contour(
                    grid,
                    &mut contours,
                    kind,
                    top_kind,
                    GridCell::new(x as u16, y as u16),
                    GridCell::new(tx as u16, ty as u16),
                    (
                        Vec2::new(x as f32 * cell, edge_y),
                        Vec2::new((x + 1) as f32 * cell, edge_y),
                    ),
                );
            }
        }
    }

    TerrainOverlay {
        grid_lines,
        contours,
        map_size: Vec2::new(right, top),
    }
}

/// 判定相邻两种地形之间轮廓线应使用哪一种地形的高亮色（水域优先于岩石，岩石优先于高地）。
fn contour_kind(a: TerrainKind, b: TerrainKind) -> Option<TerrainKind> {
    if a == b {
        return None;
    }
    match (a, b) {
        (TerrainKind::Water, _) | (_, TerrainKind::Water) => Some(TerrainKind::Water),
        (TerrainKind::Rock, _) | (_, TerrainKind::Rock) => Some(TerrainKind::Rock),
        (TerrainKind::HighGround, _) | (_, TerrainKind::HighGround) => Some(TerrainKind::HighGround),
        _ => None,
    }
}

/// 高地零散分布时会形成大量一格小方块，只有成片高地才绘制轮廓以免画面噪点。
fn part_of_high_ground_cluster(grid: &TerrainGrid, cell: GridCell) -> bool {
    let x = cell.x as i32;
    let y = cell.y as i32;
    [(1_i32, 0_i32), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|&(dx, dy)| {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx as u32 >= grid.cols || ny as u32 >= grid.rows {
                return false;
            }
            grid.cells[(ny as u32 * grid.cols + nx as u32) as usize] == TerrainKind::HighGround
        })
}

#[allow(clippy::too_many_arguments)]
fn push_contour(
    grid: &TerrainGrid,
    contours: &mut Vec<(Vec2, Vec2, Color)>,
    kind_a: TerrainKind,
    kind_b: TerrainKind,
    cell_a: GridCell,
    cell_b: GridCell,
    segment: (Vec2, Vec2),
) {
    let Some(priority) = contour_kind(kind_a, kind_b) else {
        return;
    };
    if priority == TerrainKind::HighGround {
        let cluster_a = kind_a == TerrainKind::HighGround && part_of_high_ground_cluster(grid, cell_a);
        let cluster_b = kind_b == TerrainKind::HighGround && part_of_high_ground_cluster(grid, cell_b);
        if !(cluster_a || cluster_b) {
            return;
        }
    }
    contours.push((segment.0, segment.1, contour_color(priority)));
}

/// 每帧仅回放预计算的线段：网格线 + 地形轮廓 + 地图外框。
pub fn draw_terrain_overlay(overlay: Res<TerrainOverlay>, mut gizmos: Gizmos) {
    if overlay.grid_lines.is_empty() {
        return;
    }
    for (a, b) in &overlay.grid_lines {
        gizmos.line_2d(*a, *b, GRID_LINE_COLOR);
    }
    for (a, b, color) in &overlay.contours {
        gizmos.line_2d(*a, *b, *color);
    }
    let w = overlay.map_size.x;
    let h = overlay.map_size.y;
    gizmos.linestrip_2d(
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
            Vec2::new(0.0, 0.0),
        ],
        MAP_BORDER_COLOR,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(cols: u32, rows: u32, cells: Vec<TerrainKind>) -> TerrainGrid {
        TerrainGrid { cols, rows, cells }
    }

    #[test]
    fn overlay_has_grid_lines_and_border() {
        let g = grid(3, 2, vec![TerrainKind::Open; 6]);
        let overlay = build_terrain_overlay(&g, 1.0);
        // (3 + 1) 条竖线 + (2 + 1) 条横线
        assert_eq!(overlay.grid_lines.len(), 7);
        assert!(overlay.contours.is_empty());
        assert_eq!(overlay.map_size, Vec2::new(3.0, 2.0));
    }

    #[test]
    fn single_water_cell_yields_four_contour_edges() {
        let mut cells = vec![TerrainKind::Open; 9];
        cells[4] = TerrainKind::Water;
        let g = grid(3, 3, cells);
        let overlay = build_terrain_overlay(&g, 1.0);
        assert_eq!(overlay.contours.len(), 4);
        assert!(overlay
            .contours
            .iter()
            .all(|(_, _, c)| *c == contour_color(TerrainKind::Water)));
    }

    #[test]
    fn adjacent_water_cells_do_not_draw_internal_edge() {
        let mut cells = vec![TerrainKind::Open; 9];
        cells[3] = TerrainKind::Water;
        cells[4] = TerrainKind::Water;
        let g = grid(3, 3, cells);
        let overlay = build_terrain_overlay(&g, 1.0);
        // 两个连通水格的外边界是 6 条边
        assert_eq!(overlay.contours.len(), 6);
    }

    #[test]
    fn isolated_high_ground_has_no_outline_but_cluster_does() {
        let mut cells = vec![TerrainKind::Open; 9];
        cells[4] = TerrainKind::HighGround;
        let single = build_terrain_overlay(&grid(3, 3, cells), 1.0);
        assert!(single.contours.is_empty());

        let mut cells = vec![TerrainKind::Open; 9];
        cells[3] = TerrainKind::HighGround;
        cells[4] = TerrainKind::HighGround;
        let cluster = build_terrain_overlay(&grid(3, 3, cells), 1.0);
        assert_eq!(cluster.contours.len(), 6);
    }
}
