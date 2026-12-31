//! 统一输入层：键鼠与触控双适配（桌面鼠标键盘 + 移动端单指/双指手势），所有动作只产生确定性 `Cmd`。

use bevy::prelude::*;
use bevy::ui::BorderColor;

use crate::rules::defs::{is_mcv, BuildingKind, WeaponKind};
use crate::rules::orders::Cmd;
use crate::session::{
    issue_group_move, AppPhase, BuildPlacement, CameraRig, GameSim, LocalSelection,
    OrderMode, PendingCmds, SelectionMode, SupportAim, ControlGroups, MatchControls,
};

pub mod layout {
    use bevy::math::Vec2;
    use bevy::prelude::{px, Val};

    pub const TOP_H: f32 = 52.0;
    pub const LEFT_W: f32 = 232.0;
    pub const RIGHT_W: f32 = 284.0;
    pub const BOTTOM_H: f32 = 126.0;
    pub const MAP_BOX: f32 = 190.0;

    pub fn left_panel_h(win_h: f32) -> f32 { (win_h - TOP_H - BOTTOM_H - 16.0).max(180.0) }
    pub fn pxv(v: f32) -> Val { px(v) }

    /// HUD 面板遮挡判断（UI 与输入共用，避免点击穿透到战场）。
    pub fn ui_blocks_point(pos: Vec2, win_w: f32, win_h: f32) -> bool {
        if pos.y < TOP_H { return true; }
        if pos.y > win_h - BOTTOM_H { return true; }
        // Support panel at upper left and minimap at lower left.
        if pos.x < LEFT_W && pos.y < TOP_H + 160.0 { return true; }
        if pos.x < LEFT_W && pos.y > win_h - 184.0 { return true; }
        if pos.x > win_w - RIGHT_W { return true; }
        false
    }
}

#[derive(Resource, Default, Clone, Copy)]
pub struct HoverCell(pub Option<(i32, i32)>);

#[derive(Resource, Default)]
pub struct DragBox {
    pub start: Vec2,
    pub current: Vec2,
    pub active: bool,
}

#[derive(Resource, Default)]
struct GroupTapTracker {
    last: Option<(usize, f64)>,
}

#[derive(Component)]
pub struct DragBoxUi;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HoverCell>()
            .init_resource::<GroupTapTracker>()
            .init_resource::<DragBox>()
            .add_systems(Startup, setup_drag_box_ui)
            .add_systems(Update, (keyboard_camera_and_shortcuts, pointer_and_touch_input, double_click_same_kind, update_drag_box_visual)
                .chain()
                .run_if(in_state(AppPhase::Match))
                .run_if(|controls: Res<crate::session::MatchControls>| !controls.open));
    }
}

fn setup_drag_box_ui(mut commands: Commands) {
    commands.spawn((
        DragBoxUi,
        Node {
            position_type: PositionType::Absolute,
            left: px(0.0), top: px(0.0), width: px(0.0), height: px(0.0),
            border: UiRect::all(px(1.5)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.15, 0.85, 1.0, 0.14)),
        BorderColor::all(Color::srgba(0.25, 0.9, 1.0, 0.95)),
        ZIndex(50),
    ));
}

fn update_drag_box_visual(drag: Res<DragBox>, mut q: Query<(&mut Node, &mut Visibility), With<DragBoxUi>>) {
    if let Ok((mut node, mut vis)) = q.single_mut() {
        if drag.active && (drag.current - drag.start).length() > 6.0 {
            let min_x = drag.start.x.min(drag.current.x);
            let min_y = drag.start.y.min(drag.current.y);
            node.left = px(min_x);
            node.top = px(min_y);
            node.display = Display::Flex;
            node.width = px((drag.start.x - drag.current.x).abs());
            node.height = px((drag.start.y - drag.current.y).abs());
            *vis = Visibility::Visible;
        } else {
            node.display = Display::None;
            *vis = Visibility::Hidden;
        }
    }
}

pub fn screen_to_ground(cam: &Camera, gt: &GlobalTransform, pos: Vec2, plane_y: f32) -> Option<Vec3> {
    let Ok(ray) = cam.viewport_to_world(gt, pos) else { return None };
    let dy = ray.direction.y;
    if dy.abs() < 1e-6 { return None; }
    let t = (plane_y - ray.origin.y) / dy;
    if t <= 0.0 { return None; }
    Some(Vec3::new(ray.origin.x + ray.direction.x * t, plane_y, ray.origin.z + ray.direction.z * t))
}

fn find_entity_near(sim: &GameSim, x: f32, z: f32, own_only: bool) -> Option<u32> {
    // Units take precedence over buildings; air units included with generous radius for touch.
    let mut best: Option<(u32, f32)> = None;
    for u in sim.world.units.iter().flatten().filter(|u| u.hp > 0) {
        if own_only && u.team != sim.local_team { continue; }
        if !sim.world.unit_visible_to(u, sim.local_team) { continue; }
        let ux = u.x as f32 / crate::core::SUB as f32;
        let uz = u.z as f32 / crate::core::SUB as f32;
        let r = if u.air { 1.6 } else { 1.15 };
        let d = ((ux - x).powi(2) + (uz - z).powi(2)).sqrt();
        if d < r && best.map_or(true, |(_, bd)| d < bd) { best = Some((u.id, d)); }
    }
    if best.is_some() { return best.map(|(id, _)| id); }
    for b in sim.world.buildings.iter().flatten().filter(|b| b.hp > 0) {
        if own_only && b.team != sim.local_team { continue; }
        if b.team != sim.local_team && !sim.world.building_visible_to(b, sim.local_team) { continue; }
        let d = b.kind.def();
        if (x - (b.x as f32 + d.w as f32 * 0.5)).abs() <= d.w as f32 * 0.55 && (z - (b.z as f32 + d.h as f32 * 0.5)).abs() <= d.h as f32 * 0.55 {
            return Some(b.id);
        }
    }
    None
}

/// Rally points belong to completed production buildings owned by the player.
pub fn rally_commands(sim: &GameSim, selection: &LocalSelection, gx: f32, gz: f32) -> Vec<Cmd> {
    let faction = sim.world.players[sim.local_team as usize].faction;
    let x = (gx as i32).clamp(1, crate::core::MAP_W as i32 - 2);
    let z = (gz as i32).clamp(1, crate::core::MAP_H as i32 - 2);
    selection.0.iter().copied().filter(|&id| {
        sim.world.building(id).is_some_and(|b| b.team == sim.local_team && b.completed()
            && crate::rules::defs::UnitKind::for_faction(faction).iter().any(|k| k.def().producers.contains(&b.kind)))
    }).map(|building_id| Cmd::SetRally { building_id, x, z }).collect()
}

fn issue_context_command(sim: &GameSim, local_sel: &LocalSelection, gx: f32, gz: f32, pending: &mut PendingCmds, force_attack: bool) {
    let cx = gx.clamp(0.5, 71.5) as i32;
    let cz = gz.clamp(0.5, 71.5) as i32;
    let own_units: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).map_or(false, |u| u.team == sim.local_team)).collect();
    let own_buildings: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.building(id).map_or(false, |b| b.team == sim.local_team)).collect();
    let enemy_target = find_entity_near(sim, gx, gz, false).filter(|&id| sim.world.entity_team(id).map_or(false, |t| !sim.world.allied(t, sim.local_team)));

    if !own_units.is_empty() {
        if let Some(tid) = enemy_target {
            if sim.world.unit(tid).map_or(true, |u| sim.world.unit_visible_to(u, sim.local_team)) {
                pending.0.push(Cmd::Attack { units: own_units.clone(), target: tid });
                return;
            }
        }
        if force_attack {
            pending.0.push(Cmd::AttackGround { units: own_units.clone(), x: cx, z: cz });
            // Ground attack for non-artillery still behaves sensibly via sim (units without ground attack simply hold fire / move).
            let mut non_arty: Vec<u32> = Vec::new();
            for &id in &own_units {
                if let Some(u) = sim.world.unit(id) {
                    if u.kind.def().weapon.kind == WeaponKind::LmrSwarm {
                        // Already handled by sim AttackGround LMR branch.
                    } else {
                        non_arty.push(id);
                    }
                }
            }
            if !non_arty.is_empty() {
                pending.0.retain(|c| !matches!(c, Cmd::AttackGround { .. }));
                issue_group_move(pending, &own_units, cx, cz, true);
            }
            return;
        }
        issue_group_move(pending, &own_units, cx, cz, false);
        return;
    }

    if !own_buildings.is_empty() {
        pending.0.extend(rally_commands(sim, local_sel, gx, gz));
    }
}

fn keyboard_camera_and_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut rig: ResMut<CameraRig>,
    sim: Option<Res<GameSim>>,
    mut pending: ResMut<PendingCmds>,
    mut local_sel: ResMut<LocalSelection>,
    mut groups: ResMut<ControlGroups>,
    mut group_taps: ResMut<GroupTapTracker>,
    mut build: ResMut<BuildPlacement>,
    mut aim: ResMut<SupportAim>,
    mut mode: ResMut<OrderMode>,
    mut controls: ResMut<MatchControls>,
) {
    let selected_has_units = sim.as_ref().map_or(false, |s| {
        local_sel.0.iter().any(|&id| s.world.unit(id).map_or(false, |u| u.team == s.local_team && u.hp > 0))
    });
    let selected_has_mcv = sim.as_ref().map_or(false, |s| {
        local_sel.0.iter().any(|&id| s.world.unit(id).map_or(false, |u| u.team == s.local_team && is_mcv(u.kind)))
    });
    if mode.0 == SelectionMode::Normal {
        let dt = time.delta_secs();
        let speed = (rig.zoom * 0.75).clamp(12.0, 40.0) * dt;
        let forward = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
        let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
        let mut mv = Vec3::ZERO;
        if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) { mv += forward; }
        if keys.pressed(KeyCode::KeyS) && !selected_has_units { mv -= forward; }
        if keys.pressed(KeyCode::ArrowDown) { mv -= forward; }
        if (keys.pressed(KeyCode::KeyD) && !selected_has_mcv) || keys.pressed(KeyCode::ArrowRight) { mv += right; }
        if keys.pressed(KeyCode::KeyA) && !selected_has_units { mv -= right; }
        if keys.pressed(KeyCode::ArrowLeft) { mv -= right; }
        rig.target += mv.normalize_or_zero() * speed;
        if keys.pressed(KeyCode::KeyQ) { rig.yaw += dt * 1.4; }
        if keys.pressed(KeyCode::KeyE) { rig.yaw -= dt * 1.4; }
        rig.target.x = rig.target.x.clamp(2.0, 70.0);
        rig.target.z = rig.target.z.clamp(2.0, 70.0);
    }

    let Some(sim) = sim else { return };
    // Digit control groups (0..9)
    let digit_keys = [
        KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5,
        KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9,
    ];
    for (i, k) in digit_keys.iter().enumerate() {
        if keys.just_pressed(*k) {
            if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) {
                groups.groups[i] = local_sel.0.clone();
                group_taps.last = None;
            } else {
                let alive: Vec<u32> = groups.groups[i].iter().copied().filter(|&id| {
                    sim.world.unit(id).map_or(false, |u| u.team == sim.local_team)
                        || sim.world.building(id).map_or(false, |b| b.team == sim.local_team)
                }).collect();
                let now = time.elapsed_secs_f64();
                let focus = group_taps.last.is_some_and(|(slot, t)| slot == i && now - t < 0.35);
                if focus {
                    let mut sum = Vec3::ZERO;
                    let mut count = 0.0;
                    for &id in &alive {
                        if let Some((x, z)) = sim.world.entity_center(id) {
                            sum += Vec3::new(x as f32 / crate::core::SUB as f32, 0.0, z as f32 / crate::core::SUB as f32);
                            count += 1.0;
                        }
                    }
                    if count > 0.0 { rig.target = sum / count; }
                    group_taps.last = None;
                } else {
                    group_taps.last = Some((i, now));
                }
                local_sel.0 = alive;
            }
        }
    }

    if keys.just_pressed(KeyCode::KeyA) && selected_has_units {
        mode.0 = SelectionMode::AttackMove;
    }
    if keys.just_pressed(KeyCode::KeyS) {
        let units: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).is_some()).collect();
        if !units.is_empty() { pending.0.push(Cmd::Stop { units }); }
    }
    if keys.just_pressed(KeyCode::KeyH) {
        let units: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).is_some()).collect();
        if !units.is_empty() { pending.0.push(Cmd::Hold { units }); }
    }
    if keys.just_pressed(KeyCode::KeyD) {
        let mcvs: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).map_or(false, |u| is_mcv(u.kind))).collect();
        if !mcvs.is_empty() { pending.0.push(Cmd::DeployMcv { units: mcvs }); }
    }

    // Space: focus the camera on the local headquarters.
    if keys.just_pressed(KeyCode::Space) {
        let hq = crate::rules::defs::hq_for_faction(sim.world.players[sim.local_team as usize].faction);
        let hq_id = sim.world.buildings.iter().flatten()
            .find(|b| b.team == sim.local_team && b.hp > 0 && b.kind == hq)
            .map(|b| b.id);
        if let Some((x, z)) = hq_id.and_then(|id| sim.world.entity_center(id)) {
            rig.target = Vec3::new(x as f32 / crate::core::SUB as f32, 0.0, z as f32 / crate::core::SUB as f32);
        }
    }

    // Escape: cancel placement / targeting / order mode first, otherwise toggle the pause menu.
    if keys.just_pressed(KeyCode::Escape) {
        if build.0.is_some() || aim.0.is_some() || mode.0 != SelectionMode::Normal {
            build.0 = None;
            aim.0 = None;
            mode.0 = SelectionMode::Normal;
        } else {
            controls.open = !controls.open;
        }
    }
}

fn pointer_and_touch_input(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    touches: Res<Touches>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    mut rig: ResMut<CameraRig>,
    sim: Option<Res<GameSim>>,
    mut pending: ResMut<PendingCmds>,
    mut local_sel: ResMut<LocalSelection>,
    mut build: ResMut<BuildPlacement>,
    mut aim: ResMut<SupportAim>,
    mut mode: ResMut<OrderMode>,
    mut hover: ResMut<HoverCell>,
    mut drag: ResMut<DragBox>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let Ok(window) = windows.single() else { return };
    let (ww, wh) = (window.width(), window.height());
    let Ok((cam, gt)) = cam_q.single() else { return };
    let Some(sim) = sim else { return };

    // Zoom wheel (desktop)
    for ev in wheel.read() {
        if !layout::ui_blocks_point(ev_pos_or_center(window, ev), ww, wh) {
            rig.zoom = (rig.zoom - ev.y * rig.zoom * 0.08).clamp(11.0, 44.0);
        }
    }
    // Middle mouse drag pan
    if mouse.pressed(MouseButton::Middle) {
        let d = motion.delta;
        let factor = rig.zoom / 900.0;
        let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
        let forward = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
        rig.target += (-right * d.x + forward * d.y) * factor * 1.8;
        rig.target.x = rig.target.x.clamp(2.0, 70.0);
        rig.target.z = rig.target.z.clamp(2.0, 70.0);
    }

    // Touch handling: single finger tap = context order / select, drag = pan, two fingers = pinch zoom & pan.
    if touches.iter_just_pressed().next().is_some() && touches.iter().count() == 1 {
        // Track single-finger start implicitly via DragBox inactive flag reset
        drag.active = false;
    }
    let active_touches: Vec<bevy::input::touch::Touch> = touches.iter().cloned().collect();
    if active_touches.len() >= 2 {
        let a = active_touches[0].position();
        let b = active_touches[1].position();
        let prev_a = active_touches[0].previous_position();
        let prev_b = active_touches[1].previous_position();
        let prev_dist = (prev_a - prev_b).length().max(1.0);
        let dist = (a - b).length().max(1.0);
        rig.zoom = (rig.zoom * (prev_dist / dist)).clamp(11.0, 44.0);
        let center_delta = ((a + b) - (prev_a + prev_b)) * 0.5;
        let factor = rig.zoom / 900.0;
        let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
        let forward = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
        rig.target += (-right * center_delta.x + forward * center_delta.y) * factor * 1.8;
        // Mark touch gesture consumed so releasing doesn't fire a tap order
        for ev in touches.iter_just_released() { let _ = ev; }
        drag.active = false;
        return;
    }

    // Single touch tap handling
    for t in touches.iter_just_released() {
        let p = t.position();
        if layout::ui_blocks_point(p, ww, wh) { continue; }
        let delta = (p - t.start_position()).length();
        if delta > 24.0 {
            // Swipe on ground pans camera during held phase (handled below), release just ends it.
            continue;
        }
        handle_primary_tap(p, cam, gt, &sim, &mut pending, &mut local_sel, &mut build, &mut aim, &mut mode, false);
    }
    // Single touch swipe pan while held
    if active_touches.len() == 1 {
        let t = &active_touches[0];
        if (t.position() - t.start_position()).length() > 24.0 {
            let d = t.delta();
            let factor = rig.zoom / 900.0;
            let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
            let forward = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
            rig.target += (-right * d.x + forward * d.y) * factor * 1.8;
        }
    }

    // Mouse hover cell update
    if let Some(cur) = window.cursor_position() {
        if !layout::ui_blocks_point(cur, ww, wh) {
            if let Some(g) = screen_to_ground(cam, gt, cur, 0.0) {
                hover.0 = Some((g.x as i32, g.z as i32));
            } else { hover.0 = None; }
        } else { hover.0 = None; }
    } else { hover.0 = None; }

    // Left button box selection
    if let Some(cur) = window.cursor_position() {
        if mouse.just_pressed(MouseButton::Left) {
            if !layout::ui_blocks_point(cur, ww, wh) {
                if build.0.is_some() || aim.0.is_some() {
                    // Desktop build / support-skill placement happens on left click on the map.
                    if let Some(g) = screen_to_ground(cam, gt, cur, 0.0) {
                        if let Some((cmd, keep_build)) = plan_build_or_power_command(&sim.world, sim.local_team, build.0, aim.0, g.x, g.z, shift) {
                            pending.0.push(cmd);
                            if !keep_build { build.0 = None; }
                            aim.0 = None;
                        }
                    }
                    drag.active = false;
                } else {
                    drag.start = cur;
                    drag.current = cur;
                    drag.active = true;
                }
            }
        }
        if drag.active {
            drag.current = cur;
            if mouse.just_released(MouseButton::Left) {
                drag.active = false;
                if (drag.current - drag.start).length() < 6.0 {
                    // Click select
                    if let Some(g) = screen_to_ground(cam, gt, cur, 0.0) {
                        
                        if mode.0 == SelectionMode::Rally {
                            pending.0.extend(rally_commands(&sim, &local_sel, g.x, g.z));
                            mode.0 = SelectionMode::Normal;
                        } else if mode.0 == SelectionMode::AttackMove {
                            issue_context_command(&sim, &local_sel, g.x, g.z, &mut pending, true); mode.0 = SelectionMode::Normal;
                        } else { handle_select_at(g.x, g.z, shift, &sim, &mut local_sel); }
                    }
                } else {
                    let (minx, maxx) = (drag.start.x.min(drag.current.x), drag.start.x.max(drag.current.x));
                    let (miny, maxy) = (drag.start.y.min(drag.current.y), drag.start.y.max(drag.current.y));
                    let mut picked: Vec<u32> = Vec::new();
                    for u in sim.world.units.iter().flatten().filter(|u| u.hp > 0 && u.team == sim.local_team) {
                        if !sim.world.unit_visible_to(u, sim.local_team) { continue; }
                        let wp = Vec3::new(u.x as f32 / crate::core::SUB as f32, if u.air { 2.5 } else { 0.5 }, u.z as f32 / crate::core::SUB as f32);
                        if let Ok(vp) = cam.world_to_viewport(gt, wp) {
                            if vp.x >= minx && vp.x <= maxx && vp.y >= miny && vp.y <= maxy { picked.push(u.id); }
                        }
                    }
                    if picked.is_empty() {
                        for b in sim.world.buildings.iter().flatten().filter(|b| b.hp > 0 && b.team == sim.local_team) {
                            let d = b.kind.def();
                            let wp = Vec3::new(b.x as f32 + d.w as f32 * 0.5, 1.0, b.z as f32 + d.h as f32 * 0.5);
                            if let Ok(vp) = cam.world_to_viewport(gt, wp) {
                                if vp.x >= minx && vp.x <= maxx && vp.y >= miny && vp.y <= maxy { picked.push(b.id); }
                            }
                        }
                    }
                    if !picked.is_empty() {
                        if shift { for id in picked { if !local_sel.0.contains(&id) { local_sel.0.push(id); } } }
                        else { local_sel.0 = picked; }
                    } else if !shift { local_sel.0.clear(); }
                }
            }
        }

        // Right click context order / cancel placement
        if mouse.just_pressed(MouseButton::Right) && !layout::ui_blocks_point(cur, ww, wh) {
            if build.0.is_some() { build.0 = None; }
            else if aim.0.is_some() { aim.0 = None; }
            else if mode.0 != SelectionMode::Normal { mode.0 = SelectionMode::Normal; }
            else if let Some(g) = screen_to_ground(cam, gt, cur, 0.0) {
                issue_context_command(&sim, &local_sel, g.x, g.z, &mut pending, false);
            }
        }
    }
}

fn ev_pos_or_center(window: &Window, _ev: &bevy::input::mouse::MouseWheel) -> Vec2 {
    window.cursor_position().unwrap_or(Vec2::new(window.width() * 0.5, window.height() * 0.5))
}

/// Double-click on a friendly entity selects every alive friendly entity of the same kind.
/// Runs right after the pointer system so it can cancel the box-select drag the second
/// press would otherwise start, which also suppresses that release's single click-select.
fn double_click_same_kind(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cam_q: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    time: Res<Time>,
    sim: Option<Res<GameSim>>,
    mut local_sel: ResMut<LocalSelection>,
    mut build: ResMut<BuildPlacement>,
    mut aim: ResMut<SupportAim>,
    mut mode: ResMut<OrderMode>,
    mut drag: ResMut<DragBox>,
    mut last_click: Local<Option<(Vec2, f64)>>,
) {
    if !mouse.just_pressed(MouseButton::Left) { return; }
    let Some(sim) = sim else { return };
    let Ok(window) = windows.single() else { return };
    let Some(cur) = window.cursor_position() else { return };
    if layout::ui_blocks_point(cur, window.width(), window.height()) { *last_click = None; return; }
    let now = time.elapsed_secs_f64();
    let plain = build.0.is_none() && aim.0.is_none() && mode.0 == SelectionMode::Normal;
    let is_double = plain && last_click.is_some_and(|(p, t)| now - t < 0.35 && (cur - p).length() < 8.0);
    *last_click = if !plain || is_double { None } else { Some((cur, now)) };
    if !is_double { return; }
    if let Ok((cam, gt)) = cam_q.single() {
        if let Some(g) = screen_to_ground(cam, gt, cur, 0.0) {
            if let Some(id) = find_entity_near(&sim, g.x, g.z, false) {
                let picked = same_kind_selection(&sim.world, sim.local_team, id);
                if !picked.is_empty() { local_sel.0 = picked; }
            }
        }
    }
    drag.active = false;
}

fn handle_select_at(x: f32, z: f32, additive: bool, sim: &GameSim, local_sel: &mut LocalSelection) {
    if let Some(id) = find_entity_near(sim, x, z, false) {
        if additive {
            if let Some(pos) = local_sel.0.iter().position(|&i| i == id) { local_sel.0.remove(pos); }
            else { local_sel.0.push(id); }
        } else { local_sel.0 = vec![id]; }
    } else if !additive { local_sel.0.clear(); }
}

/// Double-click same-kind selection: units match units, buildings match buildings,
/// only alive friendly entities; an enemy or unknown id selects nothing.
pub fn same_kind_selection(world: &crate::sim::SimWorld, local_team: u8, id: u32) -> Vec<u32> {
    if let Some(u) = world.unit(id).filter(|u| u.team == local_team && u.hp > 0) {
        let kind = u.kind;
        return world.units.iter().flatten()
            .filter(|o| o.team == local_team && o.hp > 0 && o.kind == kind)
            .map(|o| o.id).collect();
    }
    if let Some(b) = world.building(id).filter(|b| b.team == local_team && b.hp > 0) {
        let kind = b.kind;
        return world.buildings.iter().flatten()
            .filter(|o| o.team == local_team && o.hp > 0 && o.kind == kind)
            .map(|o| o.id).collect();
    }
    Vec::new()
}

/// Pure planner shared by desktop mouse click and touch tap for placement/support skills.
/// Returns `(cmd, keep_build_mode)`; SimWorld::apply_cmd performs authoritative validation & cost deduction.
pub fn plan_build_or_power_command(
    _world: &crate::sim::SimWorld,
    _local_team: u8,
    build: Option<BuildingKind>,
    aim: Option<u8>,
    gx: f32,
    gz: f32,
    keep_build: bool,
) -> Option<(Cmd, bool)> {
    let cx = (gx as i32).clamp(0, crate::core::MAP_W as i32 - 1);
    let cz = (gz as i32).clamp(0, crate::core::MAP_H as i32 - 1);
    if let Some(kind) = build {
        return Some((Cmd::PlaceBuilding { kind, x: cx, z: cz }, keep_build));
    }
    if let Some(power) = aim {
        return Some((Cmd::SupportPower { power, x: cx, z: cz }, false));
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchTapPlan {
    SelectAt,
    ContextOrder { gx: f32, gz: f32, force_attack: bool },
}

fn tapped_own_entity(world: &crate::sim::SimWorld, local_team: u8, x: f32, z: f32) -> bool {
    for u in world.units.iter().flatten().filter(|u| u.hp > 0 && u.team == local_team) {
        let ux = u.x as f32 / crate::core::SUB as f32;
        let uz = u.z as f32 / crate::core::SUB as f32;
        let r = if u.air { 1.6 } else { 1.15 };
        if ((ux - x).powi(2) + (uz - z).powi(2)).sqrt() <= r { return true; }
    }
    for b in world.buildings.iter().flatten().filter(|b| b.hp > 0 && b.team == local_team) {
        let d = b.kind.def();
        if (x - (b.x as f32 + d.w as f32 * 0.5)).abs() <= d.w as f32 * 0.55
            && (z - (b.z as f32 + d.h as f32 * 0.5)).abs() <= d.h as f32 * 0.55
        {
            return true;
        }
    }
    false
}

/// Touch single-tap rules: tapping own unit/building selects it; tapping ground/enemy with own
/// units selected issues a context order (move / attack). Matches AGENTS.md mobile controls.
pub fn plan_touch_tap(
    world: &crate::sim::SimWorld,
    local_team: u8,
    local_sel: &[u32],
    gx: f32,
    gz: f32,
    attack_move_mode: bool,
    force_attack: bool,
) -> TouchTapPlan {
    if attack_move_mode || force_attack {
        return TouchTapPlan::ContextOrder { gx, gz, force_attack: true };
    }
    if tapped_own_entity(world, local_team, gx, gz) {
        return TouchTapPlan::SelectAt;
    }
    let own_units_exist = local_sel.iter().any(|&id| {
        world.unit(id).map_or(false, |u| u.team == local_team && u.hp > 0)
    });
    if own_units_exist {
        TouchTapPlan::ContextOrder { gx, gz, force_attack: false }
    } else {
        TouchTapPlan::SelectAt
    }
}

fn handle_primary_tap(
    p: Vec2, cam: &Camera, gt: &GlobalTransform, sim: &GameSim,
    pending: &mut PendingCmds, local_sel: &mut LocalSelection,
    build: &mut BuildPlacement, aim: &mut SupportAim, mode: &mut OrderMode,
    attack_ground: bool,
) {
    let Some(g) = screen_to_ground(cam, gt, p, 0.0) else { return };
    if let Some((cmd, keep_build)) = plan_build_or_power_command(&sim.world, sim.local_team, build.0, aim.0, g.x, g.z, false) {
        pending.0.push(cmd);
        if !keep_build { build.0 = None; }
        aim.0 = None;
        return;
    }
    if mode.0 == SelectionMode::Rally {
        pending.0.extend(rally_commands(sim, local_sel, g.x, g.z));
        mode.0 = SelectionMode::Normal;
        return;
    }
    match plan_touch_tap(&sim.world, sim.local_team, &local_sel.0, g.x, g.z, mode.0 == SelectionMode::AttackMove, attack_ground) {
        TouchTapPlan::ContextOrder { gx, gz, force_attack } => {
            issue_context_command(sim, local_sel, gx, gz, pending, force_attack);
            if mode.0 != SelectionMode::Normal { mode.0 = SelectionMode::Normal; }
        }
        TouchTapPlan::SelectAt => handle_select_at(g.x, g.z, false, sim, local_sel),
    }
}

#[cfg(test)]
mod input_planner_tests {
    use super::*;
    use crate::sim::{MatchConfig, SimWorld};

    #[test]
    fn placement_and_support_planner_emits_commands_on_click() {
        let world = SimWorld::new(MatchConfig::default());
        let (cmd, keep) = plan_build_or_power_command(&world, 0, Some(BuildingKind::EnergyPlant), None, 20.4, 22.8, true).unwrap();
        assert!(matches!(cmd, Cmd::PlaceBuilding { kind: BuildingKind::EnergyPlant, x: 20, z: 22 }));
        assert!(keep, "shift build keeps placement mode");

        let (cmd, keep) = plan_build_or_power_command(&world, 0, None, Some(0), 30.0, 31.0, false).unwrap();
        assert!(matches!(cmd, Cmd::SupportPower { power: 0, x: 30, z: 31 }));
        assert!(!keep);

        assert!(plan_build_or_power_command(&world, 0, None, None, 20.0, 20.0, false).is_none());
    }

    #[test]
    fn touch_tap_moves_selected_units_to_ground_and_selects_own_unit() {
        let world = SimWorld::new(MatchConfig::default());
        let (uid, ux, uz) = world.units.iter().flatten()
            .find(|u| u.team == 0 && u.hp > 0)
            .map(|u| (u.id, u.x as f32 / crate::core::SUB as f32, u.z as f32 / crate::core::SUB as f32))
            .expect("initial world has team 0 units");

        assert_eq!(plan_touch_tap(&world, 0, &[uid], ux, uz, false, false), TouchTapPlan::SelectAt);
        assert_eq!(
            plan_touch_tap(&world, 0, &[uid], 41.0, 43.0, false, false),
            TouchTapPlan::ContextOrder { gx: 41.0, gz: 43.0, force_attack: false }
        );
        assert_eq!(plan_touch_tap(&world, 0, &[], 41.0, 43.0, false, false), TouchTapPlan::SelectAt);
        assert_eq!(
            plan_touch_tap(&world, 0, &[uid], 41.0, 43.0, true, false),
            TouchTapPlan::ContextOrder { gx: 41.0, gz: 43.0, force_attack: true }
        );
    }

    #[test]
    fn double_click_same_kind_selection_covers_friendly_entities_only() {
        let world = SimWorld::new(MatchConfig::default());
        let unit = world.units.iter().flatten()
            .find(|u| u.team == 0 && u.hp > 0)
            .expect("initial world has team 0 units");
        let picked = same_kind_selection(&world, 0, unit.id);
        let expected: Vec<u32> = world.units.iter().flatten()
            .filter(|u| u.team == 0 && u.hp > 0 && u.kind == unit.kind)
            .map(|u| u.id).collect();
        assert_eq!(picked, expected);
        assert!(picked.contains(&unit.id));

        if let Some(enemy) = world.units.iter().flatten().find(|u| u.team != 0) {
            assert!(same_kind_selection(&world, 0, enemy.id).is_empty());
        }
        assert!(same_kind_selection(&world, 0, 999_999).is_empty());

        if let Some(building) = world.buildings.iter().flatten().find(|b| b.team == 0 && b.hp > 0) {
            let picked = same_kind_selection(&world, 0, building.id);
            assert!(picked.contains(&building.id));
            assert!(picked.iter().all(|&id| world.building(id).is_some()));
        }
    }
}
