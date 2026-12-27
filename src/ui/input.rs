//! 世界指针输入：点击 / 框选蓝方单位、标记红方目标、右键下达移动指令、触屏点选。

use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fixed::types::I32F32;

use crate::shared::{
    BattlefieldConfig, GridCell, MoveGoal, PositionFixed, Selected, TeamId, TerrainGrid,
};
use crate::ui::layout;
use crate::ui::state::{PointerState, DRAG_THRESHOLD_PX, PICK_RADIUS_PX};
use crate::ui::MarkedTarget;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScreenUnit {
    pub entity: Entity,
    pub team: TeamId,
    pub screen: Vec2,
    pub selected: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn pointer_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    unit_q: Query<(Entity, &PositionFixed, &TeamId, Option<&Selected>)>,
    config: Option<Res<BattlefieldConfig>>,
    terrain: Option<Res<TerrainGrid>>,
    mut marked: ResMut<MarkedTarget>,
    mut pointer: ResMut<PointerState>,
    mut commands: Commands,
) {
    let Some(window) = windows.iter().next() else {
        return;
    };
    let win = Vec2::new(window.width(), window.height());
    let Some((camera, cam_tf)) = camera_q.iter().next() else {
        return;
    };

    let mut units: Vec<(Entity, PositionFixed, TeamId, bool)> = unit_q
        .iter()
        .map(|(entity, pos, team, selected)| (entity, *pos, *team, selected.is_some()))
        .collect();
    units.sort_by_key(|(entity, ..)| entity.to_bits());

    let screen_units: Vec<ScreenUnit> = units
        .iter()
        .filter_map(|(entity, pos, team, selected)| {
            let world = Vec3::new(pos.x.to_num::<f32>(), pos.y.to_num::<f32>(), 0.0);
            camera
                .world_to_viewport(cam_tf, world)
                .ok()
                .map(|screen| ScreenUnit {
                    entity: *entity,
                    team: *team,
                    screen,
                    selected: *selected,
                })
        })
        .collect();

    let cursor = window.cursor_position();
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);

    // ---- 鼠标左键：点选 / 框选 ----
    if mouse.just_pressed(MouseButton::Left) {
        let origin = cursor.filter(|c| !layout::point_over_ui(*c, win));
        pointer.mouse_drag_origin = origin;
        if let Some(o) = origin {
            pointer.box_origin = Some(o);
            pointer.box_current = Some(o);
        } else if pointer.touch_id.is_none() {
            pointer.clear_box();
        }
    }
    if mouse.pressed(MouseButton::Left) && pointer.mouse_drag_origin.is_some() {
        if let Some(c) = cursor {
            pointer.box_current = Some(c);
        }
    }
    if mouse.just_released(MouseButton::Left) {
        if let Some(origin) = pointer.mouse_drag_origin.take() {
            let end = cursor.unwrap_or(origin);
            pointer.clear_box();
            finish_pointer_gesture(
                origin,
                end,
                shift,
                &screen_units,
                &mut marked,
                &mut commands,
            );
        }
    }

    // ---- 触屏：单指点选 / 框选，双指期间禁用点选 ----
    let active_touch_count = touches.iter().count();

    if let Some(id) = pointer.touch_id {
        if let Some(origin) = pointer.touch_origin {
            if let Some(active) = touches.get_pressed(id) {
                pointer.box_current = Some(active.position());
            }
            if touches.just_released(id) {
                let end = touches
                    .get_released(id)
                    .map(|t| t.position())
                    .unwrap_or(origin);
                pointer.touch_id = None;
                pointer.touch_origin = None;
                pointer.clear_box();
                finish_pointer_gesture(
                    origin,
                    end,
                    false,
                    &screen_units,
                    &mut marked,
                    &mut commands,
                );
            } else if touches.just_canceled(id) {
                pointer.touch_id = None;
                pointer.touch_origin = None;
                pointer.clear_box();
            }
        }
    }

    if pointer.touch_id.is_none() && !pointer.pinch_active && active_touch_count == 1 {
        if let Some(touch) = touches.iter_just_pressed().next() {
            let p = touch.position();
            if !layout::point_over_ui(p, win) {
                pointer.touch_id = Some(touch.id());
                pointer.touch_origin = Some(p);
                pointer.box_origin = Some(p);
                pointer.box_current = Some(p);
            }
        }
    }

    if active_touch_count >= 2 {
        if !pointer.pinch_active {
            pointer.pinch_active = true;
            pointer.touch_id = None;
            pointer.touch_origin = None;
            pointer.clear_box();
        }
    } else if active_touch_count == 0 {
        pointer.pinch_active = false;
    }

    // ---- 鼠标右键：移动指令 ----
    if mouse.just_pressed(MouseButton::Right) {
        if let Some(c) = cursor {
            if !layout::point_over_ui(c, win) {
                if let Some(cfg) = config.as_deref() {
                    if let Ok(world) = camera.viewport_to_world_2d(cam_tf, c) {
                        issue_move_order(
                            world,
                            cfg,
                            terrain.as_deref(),
                            &units,
                            &mut commands,
                        );
                    }
                }
            }
        }
    }
}

fn finish_pointer_gesture(
    origin: Vec2,
    end: Vec2,
    additive: bool,
    screen_units: &[ScreenUnit],
    marked: &mut MarkedTarget,
    commands: &mut Commands,
) {
    if origin.distance(end) >= DRAG_THRESHOLD_PX {
        let min = origin.min(end);
        let max = origin.max(end);
        let inside = blue_entities_in_rect(screen_units, min, max);
        if additive {
            for entity in inside {
                commands.entity(entity).insert(Selected);
            }
        } else {
            replace_selection(screen_units, &inside, commands);
        }
        return;
    }

    match nearest_unit_in_radius(screen_units, origin, PICK_RADIUS_PX) {
        Some((entity, team)) if team.is_blue() => {
            if additive {
                commands.entity(entity).insert(Selected);
            } else {
                replace_selection(screen_units, &[entity], commands);
            }
        }
        Some((entity, _)) => {
            marked.0 = Some(entity);
        }
        None => {
            if !additive {
                replace_selection(screen_units, &[], commands);
            }
        }
    }
}

fn replace_selection(screen_units: &[ScreenUnit], keep: &[Entity], commands: &mut Commands) {
    for unit in screen_units {
        let should_select = unit.team.is_blue() && keep.contains(&unit.entity);
        if should_select {
            commands.entity(unit.entity).insert(Selected);
        } else if unit.selected {
            commands.entity(unit.entity).remove::<Selected>();
        }
    }
}

/// 距离点击点最近且在半径内的单位（屏幕像素距离）。
pub(crate) fn nearest_unit_in_radius(
    screen_units: &[ScreenUnit],
    point: Vec2,
    radius: f32,
) -> Option<(Entity, TeamId)> {
    let radius_sq = radius * radius;
    let mut best: Option<(f32, Entity, TeamId)> = None;
    for unit in screen_units {
        let dist_sq = unit.screen.distance_squared(point);
        if dist_sq <= radius_sq && best.map_or(true, |(best_d, _, _)| dist_sq < best_d) {
            best = Some((dist_sq, unit.entity, unit.team));
        }
    }
    best.map(|(_, entity, team)| (entity, team))
}

/// 框选矩形内的所有蓝方单位。
pub(crate) fn blue_entities_in_rect(
    screen_units: &[ScreenUnit],
    min: Vec2,
    max: Vec2,
) -> Vec<Entity> {
    screen_units
        .iter()
        .filter(|unit| {
            unit.team.is_blue()
                && unit.screen.x >= min.x
                && unit.screen.x <= max.x
                && unit.screen.y >= min.y
                && unit.screen.y <= max.y
        })
        .map(|unit| unit.entity)
        .collect()
}

/// 被阻挡目标格时，按确定性顺序寻找最近开放格（切比雪夫半径逐层扩展，欧氏距离决胜）。
pub(crate) fn nearest_open_cell(
    config: &BattlefieldConfig,
    terrain: &TerrainGrid,
    cell: GridCell,
) -> Option<GridCell> {
    if !config.contains_cell(cell) {
        return None;
    }
    if !terrain.is_blocked(cell) {
        return Some(cell);
    }
    let cols = config.cols as i32;
    let rows = config.rows as i32;
    let max_radius = cols.max(rows);
    for radius in 1..=max_radius {
        let mut best: Option<(i64, GridCell)> = None;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() != radius && dy.abs() != radius {
                    continue;
                }
                let x = cell.x as i32 + dx;
                let y = cell.y as i32 + dy;
                if x < 0 || y < 0 || x >= cols || y >= rows {
                    continue;
                }
                let candidate = GridCell::new(x as u16, y as u16);
                if terrain.is_blocked(candidate) {
                    continue;
                }
                let dist_sq = (dx as i64) * (dx as i64) + (dy as i64) * (dy as i64);
                if best.map_or(true, |(best_d, _)| dist_sq < best_d) {
                    best = Some((dist_sq, candidate));
                }
            }
        }
        if let Some((_, found)) = best {
            return Some(found);
        }
    }
    None
}

/// 将世界坐标解析为可通行目标格，并为所有选中蓝方单位写入 `MoveGoal`。
pub(crate) fn issue_move_order(
    world: Vec2,
    config: &BattlefieldConfig,
    terrain: Option<&TerrainGrid>,
    units: &[(Entity, PositionFixed, TeamId, bool)],
    commands: &mut Commands,
) -> Option<GridCell> {
    let target = PositionFixed {
        x: I32F32::from_num(world.x),
        y: I32F32::from_num(world.y),
    };
    let cell = config.world_to_cell(target)?;
    let cell = match terrain {
        Some(grid) => nearest_open_cell(config, grid, cell)?,
        None => cell,
    };
    for (entity, _, team, selected) in units {
        if *selected && team.is_blue() {
            commands.entity(*entity).insert(MoveGoal { cell });
        }
    }
    Some(cell)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{TerrainGrid, TerrainKind};
    use bevy::ecs::world::World;

    fn world_entities(n: usize) -> Vec<Entity> {
        let mut world = World::new();
        (0..n).map(|_| world.spawn_empty().id()).collect()
    }

    fn screen_unit(entity: Entity, team: TeamId, x: f32, y: f32, selected: bool) -> ScreenUnit {
        ScreenUnit {
            entity,
            team,
            screen: Vec2::new(x, y),
            selected,
        }
    }

    #[test]
    fn point_pick_returns_nearest_unit_within_radius() {
        let e = world_entities(3);
        let units = vec![
            screen_unit(e[0], TeamId::BLUE, 100.0, 100.0, false),
            screen_unit(e[1], TeamId::BLUE, 112.0, 100.0, false),
            screen_unit(e[2], TeamId::RED, 300.0, 300.0, false),
        ];
        let (picked, team) = nearest_unit_in_radius(&units, Vec2::new(108.0, 100.0), 10.0).unwrap();
        assert_eq!(picked, e[1]);
        assert!(team.is_blue());
        assert!(nearest_unit_in_radius(&units, Vec2::new(500.0, 500.0), 24.0).is_none());
        let (red, _) = nearest_unit_in_radius(&units, Vec2::new(305.0, 300.0), 24.0).unwrap();
        assert_eq!(red, e[2]);
    }

    #[test]
    fn box_select_only_returns_blue_units_inside_rect() {
        let e = world_entities(4);
        let units = vec![
            screen_unit(e[0], TeamId::BLUE, 10.0, 10.0, false),
            screen_unit(e[1], TeamId::RED, 20.0, 20.0, false),
            screen_unit(e[2], TeamId::BLUE, 50.0, 50.0, false),
            screen_unit(e[3], TeamId::BLUE, 200.0, 200.0, false),
        ];
        let picked = blue_entities_in_rect(&units, Vec2::new(5.0, 5.0), Vec2::new(60.0, 60.0));
        assert_eq!(picked, vec![e[0], e[2]]);
    }

    #[test]
    fn nearest_open_cell_skips_blocked_target() {
        let config = BattlefieldConfig::new(8, 6, I32F32::from_num(1));
        let mut cells = vec![TerrainKind::Open; (config.cols * config.rows) as usize];
        let idx = |x: u32, y: u32| (y * config.cols + x) as usize;
        cells[idx(3, 2)] = TerrainKind::Water;
        cells[idx(2, 2)] = TerrainKind::Rock;
        cells[idx(3, 1)] = TerrainKind::Rock;
        let terrain = TerrainGrid {
            cols: config.cols,
            rows: config.rows,
            cells,
        };
        let resolved = nearest_open_cell(&config, &terrain, GridCell::new(3, 2)).unwrap();
        // (4,2) 与 (3,3) 同为距离 1，按扫描顺序取 (4,2)（dy 先递增，行序在前）。
        assert_eq!(resolved, GridCell::new(4, 2));
        assert_eq!(
            nearest_open_cell(&config, &terrain, GridCell::new(0, 0)),
            Some(GridCell::new(0, 0))
        );
        assert!(nearest_open_cell(&config, &terrain, GridCell::new(9, 9)).is_none());
    }

    #[test]
    fn move_order_rejects_out_of_bounds_and_updates_selected_blue() {
        let config = BattlefieldConfig::default();
        let mut app = App::new();
        let e: Vec<Entity> = (0..4)
            .map(|_| app.world_mut().spawn_empty().id())
            .collect();
        let units = vec![
            (e[0], PositionFixed::from_ints(10, 10), TeamId::BLUE, true),
            (e[1], PositionFixed::from_ints(12, 12), TeamId::BLUE, false),
            (e[2], PositionFixed::from_ints(14, 14), TeamId::RED, true),
            (e[3], PositionFixed::from_ints(16, 16), TeamId::BLUE, true),
        ];

        let cell = issue_move_order(
            Vec2::new(20.5, 10.5),
            &config,
            None,
            &units,
            &mut app.world_mut().commands(),
        );
        assert_eq!(cell, Some(GridCell::new(20, 10)));
        app.update();

        let mut state = app.world_mut().query::<(Entity, &MoveGoal)>();
        let moved: Vec<Entity> = state
            .iter(app.world())
            .map(|(entity, goal)| {
                assert_eq!(goal.cell, GridCell::new(20, 10));
                entity
            })
            .collect();
        assert_eq!(moved.len(), 2);
        assert!(moved.contains(&e[0]));
        assert!(moved.contains(&e[3]));
        assert!(!moved.contains(&e[1]));
        assert!(!moved.contains(&e[2]));

        let outside = issue_move_order(
            Vec2::new(-5.0, 10.0),
            &config,
            None,
            &units,
            &mut app.world_mut().commands(),
        );
        assert!(outside.is_none());
    }
}
