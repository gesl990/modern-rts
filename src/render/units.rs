//! 单位视觉：GPU 网格符号、与 `PositionFixed` 的同步，以及战术覆盖层
//! （雷达/无人机扫描波纹、干扰环、巡飞弹尾迹、血条、选中环）。
//!
//! 渲染层只读取模拟 / 战斗组件；附加到源实体上的只有 `UnitVisual`、`Mesh2d`、
//! `MeshMaterial2d`、`Transform`、`Visibility` 这些纯显示组件，源实体被销毁时
//! 视觉随之自动消失。

use bevy::prelude::*;
use bevy::render::mesh::{Indices, Mesh2d, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

use crate::render::theme;
use crate::shared::{Health, PositionFixed, Selected, TeamId, UnitKind, VelocityFixed};

/// 附着在源实体上的纯渲染标记，记录当前已应用的符号种类与阵营。
#[derive(Component, Clone, Copy, Debug)]
pub struct UnitVisual {
    pub kind: UnitKind,
    pub team: u8,
}

/// 单位符号网格与阵营材质的共享句柄。
#[derive(Resource)]
pub struct RenderAssets {
    pub unit_meshes: [Handle<Mesh>; 7],
    pub team_materials: [Handle<ColorMaterial>; 2],
}

/// `UnitKind` -> `RenderAssets::unit_meshes` 下标。
pub fn kind_index(kind: UnitKind) -> usize {
    match kind {
        UnitKind::ReconDrone => 0,
        UnitKind::LoiteringMunition => 1,
        UnitKind::CuasTurret => 2,
        UnitKind::SamSite => 3,
        UnitKind::Jammer => 4,
        UnitKind::Radar => 5,
        UnitKind::CommandPost => 6,
    }
}

fn team_slot(team: TeamId) -> usize {
    if team.is_blue() {
        0
    } else {
        1
    }
}

fn unit_z(kind: UnitKind) -> f32 {
    if kind.is_air() {
        theme::UNIT_Z_AIR
    } else {
        theme::UNIT_Z_GROUND
    }
}

/// 选中环与血条使用的视觉半径（世界单位）。
pub fn unit_radius(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::ReconDrone => 0.70,
        UnitKind::LoiteringMunition => 0.58,
        UnitKind::CuasTurret => 0.70,
        UnitKind::SamSite => 0.78,
        UnitKind::Jammer => 0.76,
        UnitKind::Radar => 0.70,
        UnitKind::CommandPost => 0.90,
    }
}

/// 启动时创建 7 种单位符号网格与蓝/红两种阵营材质（GPU 共享资源）。
pub fn setup_unit_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let unit_meshes = UnitKind::ALL.map(|kind| meshes.add(unit_symbol_mesh(kind)));
    let team_materials = [
        materials.add(ColorMaterial::from_color(theme::TEAM_BLUE_ACCENT)),
        materials.add(ColorMaterial::from_color(theme::TEAM_RED_ACCENT)),
    ];
    commands.insert_resource(RenderAssets {
        unit_meshes,
        team_materials,
    });
}

/// 由凸/星形多边形顶点（逆时针）生成三角扇网格。原点在局部中心，单位：世界单位格。
fn polygon_mesh(points: &[Vec2]) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let centroid = points.iter().copied().fold(Vec2::ZERO, |acc, p| acc + p) / points.len() as f32;

    let mut positions = Vec::with_capacity(points.len() + 1);
    positions.push([centroid.x, centroid.y, 0.0]);
    for point in points {
        positions.push([point.x, point.y, 0.0]);
    }

    let mut indices = Vec::with_capacity(points.len() * 3);
    for i in 0..points.len() {
        indices.push(0);
        indices.push(1 + i as u32);
        indices.push(1 + ((i + 1) % points.len()) as u32);
    }

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn regular_polygon(radius: f32, sides: u32, start_angle: f32) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let angle = start_angle + std::f32::consts::TAU * i as f32 / sides as f32;
            Vec2::new(angle.cos(), angle.sin()) * radius
        })
        .collect()
}

/// 各兵种的矢量战术符号（默认朝向 +Y）：
/// - ReconDrone 细长菱形/飞镖
/// - LoiteringMunition 尖锐小三角
/// - CuasTurret 方块
/// - SamSite 六边形
/// - Jammer 菱形
/// - Radar 圆形
/// - CommandPost 大切角大方块
pub fn unit_symbol_mesh(kind: UnitKind) -> Mesh {
    match kind {
        UnitKind::ReconDrone => polygon_mesh(&[
            Vec2::new(0.0, 0.66),
            Vec2::new(-0.46, -0.40),
            Vec2::new(0.0, -0.16),
            Vec2::new(0.46, -0.40),
        ]),
        UnitKind::LoiteringMunition => polygon_mesh(&[
            Vec2::new(0.0, 0.62),
            Vec2::new(-0.36, -0.42),
            Vec2::new(0.36, -0.42),
        ]),
        UnitKind::CuasTurret => polygon_mesh(&[
            Vec2::new(-0.44, -0.44),
            Vec2::new(0.44, -0.44),
            Vec2::new(0.44, 0.44),
            Vec2::new(-0.44, 0.44),
        ]),
        UnitKind::SamSite => polygon_mesh(&regular_polygon(0.60, 6, std::f32::consts::FRAC_PI_6)),
        UnitKind::Jammer => polygon_mesh(&[
            Vec2::new(0.0, 0.64),
            Vec2::new(-0.50, 0.0),
            Vec2::new(0.0, -0.64),
            Vec2::new(0.50, 0.0),
        ]),
        UnitKind::Radar => polygon_mesh(&regular_polygon(0.52, 20, 0.0)),
        UnitKind::CommandPost => polygon_mesh(&[
            Vec2::new(-0.42, -0.62),
            Vec2::new(0.42, -0.62),
            Vec2::new(0.62, -0.42),
            Vec2::new(0.62, 0.42),
            Vec2::new(0.42, 0.62),
            Vec2::new(-0.42, 0.62),
            Vec2::new(-0.62, 0.42),
            Vec2::new(-0.62, -0.42),
        ]),
    }
}

/// 空中单位按 `VelocityFixed` 方向旋转符号（仅显示）；地面单位保持 0 旋转。
fn facing_rotation(kind: UnitKind, velocity: Option<&VelocityFixed>) -> Quat {
    if !kind.is_air() {
        return Quat::IDENTITY;
    }
    let Some(velocity) = velocity else {
        return Quat::IDENTITY;
    };
    let v = theme::fixed_vec(velocity.x, velocity.y);
    if v.length_squared() < 1.0e-6 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_z(v.y.atan2(v.x) - std::f32::consts::FRAC_PI_2)
}

/// 为每个带 `PositionFixed + UnitKind + TeamId` 的实体挂上 GPU 视觉并同步位置。
///
/// 首次出现时插入渲染组件；之后每帧把 `PositionFixed` 换算为 `Transform`。
/// `UnitKind` / `TeamId` 若被替换，也会同步刷新网格与材质。
pub fn sync_unit_visuals(
    mut commands: Commands,
    assets: Res<RenderAssets>,
    mut sources: Query<(
        Entity,
        &PositionFixed,
        &UnitKind,
        &TeamId,
        Option<&VelocityFixed>,
        Option<&UnitVisual>,
        Option<&mut Transform>,
        Option<&mut Mesh2d>,
        Option<&mut MeshMaterial2d<ColorMaterial>>,
    )>,
) {
    for (entity, position, kind, team, velocity, visual, transform, mesh, material) in &mut sources {
        let render_pos = theme::render_position(*position);
        let rotation = facing_rotation(*kind, velocity);
        let z = unit_z(*kind);

        let Some(visual) = visual else {
            commands.entity(entity).insert((
                UnitVisual {
                    kind: *kind,
                    team: team.0,
                },
                Mesh2d(assets.unit_meshes[kind_index(*kind)].clone()),
                MeshMaterial2d(assets.team_materials[team_slot(*team)].clone()),
                Transform::from_translation(render_pos.extend(z)).with_rotation(rotation),
                Visibility::default(),
            ));
            continue;
        };

        if let Some(mut transform) = transform {
            transform.translation.x = render_pos.x;
            transform.translation.y = render_pos.y;
            transform.translation.z = z;
            transform.rotation = rotation;
        }

        let kind_changed = visual.kind != *kind;
        let team_changed = visual.team != team.0;

        if kind_changed {
            if let Some(mut mesh) = mesh {
                mesh.0 = assets.unit_meshes[kind_index(*kind)].clone();
            }
        }
        if team_changed {
            if let Some(mut material) = material {
                material.0 = assets.team_materials[team_slot(*team)].clone();
            }
        }
        if kind_changed || team_changed {
            commands.entity(entity).insert(UnitVisual {
                kind: *kind,
                team: team.0,
            });
        }
    }
}

/// 源实体失去 `PositionFixed` 或 `UnitKind` 时移除纯渲染组件，避免残留幽灵视觉。
pub fn cleanup_orphan_visuals(
    mut commands: Commands,
    orphans: Query<Entity, (With<UnitVisual>, Or<(Without<PositionFixed>, Without<UnitKind>)>)>,
) {
    for entity in &orphans {
        commands
            .entity(entity)
            .remove::<(UnitVisual, Mesh2d, MeshMaterial2d<ColorMaterial>)>();
    }
}

/// 每帧绘制单位相关的战术覆盖层（不逐格遍历地形）。
pub fn draw_unit_overlays(
    time: Res<Time>,
    units: Query<(
        Entity,
        &PositionFixed,
        &UnitKind,
        &TeamId,
        Option<&VelocityFixed>,
        Option<&Health>,
        Option<&Selected>,
    )>,
    mut gizmos: Gizmos,
) {
    let now = time.elapsed_secs();
    for (entity, position, kind, team, velocity, health, selected) in &units {
        let pos = theme::render_position(*position);
        let is_selected = selected.is_some();

        match kind {
            UnitKind::Radar => {
                draw_radar_scan(&mut gizmos, pos, kind.sensor_range().to_num::<f32>(), now);
            }
            UnitKind::ReconDrone => {
                // 由实体编号得到稳定的相位偏移，使蜂群波纹错开
                let phase = (entity.index() as f32 * 0.37) % 1.8;
                draw_drone_scan(&mut gizmos, pos, kind.sensor_range().to_num::<f32>(), now, phase);
            }
            UnitKind::Jammer => {
                let radius = kind.jamming_radius().to_num::<f32>();
                let fallback = kind.sensor_range().to_num::<f32>();
                draw_jammer_ring(&mut gizmos, pos, radius.max(fallback), now);
            }
            _ => {}
        }

        if *kind == UnitKind::LoiteringMunition {
            if let Some(velocity) = velocity {
                draw_munition_trail(
                    &mut gizmos,
                    pos,
                    theme::fixed_vec(velocity.x, velocity.y),
                    *team,
                );
            }
        }

        if let Some(health) = health {
            draw_health_bar(&mut gizmos, pos, *kind, health, is_selected);
        }

        if is_selected {
            draw_selection_ring(&mut gizmos, pos, *kind, now);
        }
    }
}

fn draw_radar_scan(gizmos: &mut Gizmos, pos: Vec2, range: f32, now: f32) {
    let radius = range.max(2.0);
    let iso = Isometry2d::from_translation(pos);
    gizmos
        .circle_2d(iso, radius, theme::cyan_alpha(0.15))
        .resolution(theme::ring_resolution(radius));
    gizmos
        .circle_2d(iso, radius * 0.55, theme::cyan_alpha(0.06))
        .resolution(theme::ring_resolution(radius * 0.55));

    let sweep = now * 1.3;
    let dir = Vec2::new(sweep.cos(), sweep.sin());
    gizmos.line_2d(pos, pos + dir * radius, theme::cyan_alpha(0.70));

    for step in 0..3 {
        let lead = sweep - (step as f32 + 1.0) * 0.15;
        let alpha = 0.32 - step as f32 * 0.09;
        gizmos
            .arc_2d(
                Isometry2d::new(pos, Rot2::radians(lead)),
                0.15,
                radius,
                theme::cyan_alpha(alpha),
            )
            .resolution(8);
    }

    let arm = 0.35;
    gizmos.line_2d(pos - Vec2::X * arm, pos + Vec2::X * arm, theme::cyan_alpha(0.55));
    gizmos.line_2d(pos - Vec2::Y * arm, pos + Vec2::Y * arm, theme::cyan_alpha(0.55));
}

fn draw_drone_scan(gizmos: &mut Gizmos, pos: Vec2, range: f32, now: f32, phase: f32) {
    let radius = range.max(1.5);
    let iso = Isometry2d::from_translation(pos);
    gizmos
        .circle_2d(iso, radius * 0.92, theme::cyan_alpha(0.07))
        .resolution(theme::ring_resolution(radius));

    let period = 1.8;
    for ring in 0..2 {
        let t = ((now + phase) / period + ring as f32 * 0.5).fract();
        let r = radius * (0.10 + 0.90 * t);
        gizmos
            .circle_2d(iso, r, theme::cyan_alpha((1.0 - t) * 0.42))
            .resolution(theme::ring_resolution(r));
    }
}

fn draw_jammer_ring(gizmos: &mut Gizmos, pos: Vec2, radius: f32, now: f32) {
    let base = radius.max(1.5);
    let pulse = (now * 2.4).sin() * 0.035;
    let r = base * (0.96 + pulse);
    let iso = Isometry2d::from_translation(pos);
    gizmos
        .circle_2d(iso, r, theme::purple_alpha(0.55))
        .resolution(theme::ring_resolution(r));
    gizmos
        .circle_2d(iso, r * 0.62, theme::purple_alpha(0.28))
        .resolution(theme::ring_resolution(r * 0.62));
    gizmos
        .circle_2d(iso, r * 0.30, theme::purple_alpha(0.20))
        .resolution(24);

    let spin = now * 0.9;
    for k in 0..4 {
        let angle = spin + k as f32 * std::f32::consts::FRAC_PI_2;
        let dir = Vec2::new(angle.cos(), angle.sin());
        gizmos.line_2d(pos + dir * r * 0.90, pos + dir * r * 1.05, theme::purple_alpha(0.7));

        let inner_angle = -spin * 1.4 + k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
        let inner = Vec2::new(inner_angle.cos(), inner_angle.sin());
        gizmos.line_2d(
            pos + inner * 0.35,
            pos + inner * r * 0.58,
            theme::purple_alpha(0.35),
        );
    }
}

/// 巡飞弹尾迹：沿 `VelocityFixed` 反方向绘制多层发光线条与弹体光点。
fn draw_munition_trail(gizmos: &mut Gizmos, pos: Vec2, velocity: Vec2, team: TeamId) {
    let speed = velocity.length();
    if speed < 1.0e-4 {
        return;
    }
    let dir = velocity / speed;
    let perp = Vec2::new(-dir.y, dir.x);
    let start = pos - dir * 0.16;

    // 外层光晕：两条偏移线模拟更宽的光带
    let halo_end = pos - dir * 2.10;
    gizmos.line_2d(start + perp * 0.08, halo_end + perp * 0.08, theme::team_alpha(team, 0.13));
    gizmos.line_2d(start - perp * 0.08, halo_end - perp * 0.08, theme::team_alpha(team, 0.13));

    // 中层
    let mid_end = pos - dir * 1.45;
    gizmos.line_2d(start + perp * 0.04, mid_end + perp * 0.04, theme::team_alpha(team, 0.34));
    gizmos.line_2d(start - perp * 0.04, mid_end - perp * 0.04, theme::team_alpha(team, 0.34));

    // 高温核心
    gizmos.line_2d(start, pos - dir * 0.85, Color::srgba(1.0, 0.96, 0.86, 0.9));

    // 弹体光点
    let iso = Isometry2d::from_translation(pos);
    gizmos.circle_2d(iso, 0.32, theme::team_alpha(team, 0.35)).resolution(16);
    gizmos.circle_2d(iso, 0.14, Color::srgba(1.0, 0.97, 0.90, 0.95)).resolution(12);
}

fn draw_health_bar(gizmos: &mut Gizmos, pos: Vec2, kind: UnitKind, health: &Health, highlighted: bool) {
    if health.max <= 0 {
        return;
    }
    let ratio = (health.current as f32 / health.max as f32).clamp(0.0, 1.0);
    if ratio >= 0.999 && !highlighted {
        return;
    }
    let half_width = (unit_radius(kind) * 0.85).max(0.42);
    let y = pos.y + unit_radius(kind) + 0.28;
    let left = Vec2::new(pos.x - half_width, y);
    let right = Vec2::new(pos.x + half_width, y);
    gizmos.line_2d(left, right, Color::srgba(0.02, 0.05, 0.08, 0.85));
    if ratio > 0.0 {
        let fill = left.lerp(right, ratio);
        let color = if ratio > 0.55 {
            Color::srgb(0.35, 0.92, 0.62)
        } else if ratio > 0.28 {
            Color::srgb(1.0, 0.78, 0.28)
        } else {
            Color::srgb(1.0, 0.36, 0.30)
        };
        gizmos.line_2d(left, fill, color);
    }
}

fn draw_selection_ring(gizmos: &mut Gizmos, pos: Vec2, kind: UnitKind, now: f32) {
    let radius = unit_radius(kind) + 0.18 + (now * 5.0).sin() * 0.025;
    let iso = Isometry2d::from_translation(pos);
    gizmos.circle_2d(iso, radius, theme::SELECTED_LIME).resolution(28);
    gizmos.rect_2d(iso, Vec2::splat(radius * 2.1), Color::srgba(0.847, 1.0, 0.416, 0.42));
    for k in 0..4 {
        let angle = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
        let dir = Vec2::new(angle.cos(), angle.sin());
        gizmos.line_2d(
            pos + dir * (radius * 1.05),
            pos + dir * (radius * 1.32),
            theme::SELECTED_LIME,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_indices_are_unique_and_cover_all_kinds() {
        let mut seen = [false; 7];
        for kind in UnitKind::ALL {
            let i = kind_index(kind);
            assert!(!seen[i], "duplicate mesh slot for {kind:?}");
            seen[i] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn every_symbol_mesh_has_positions_and_indices() {
        for kind in UnitKind::ALL {
            let mesh = unit_symbol_mesh(kind);
            let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).expect("positions");
            assert!(positions.len() >= 4, "{kind:?} should have at least 3 vertices + center");
            let indices = mesh.indices().expect("indices");
            assert_eq!(indices.len() % 3, 0, "{kind:?} indices must form triangles");
            assert!(!indices.is_empty(), "{kind:?} must not be empty");
        }
    }

    #[test]
    fn facing_rotation_follows_velocity_only_for_air_units() {
        let up = VelocityFixed::new(1.into(), 0.into());
        let ground = facing_rotation(UnitKind::CuasTurret, Some(&up));
        assert_eq!(ground, Quat::IDENTITY);

        let right = facing_rotation(UnitKind::ReconDrone, Some(&up));
        let dir = right * Vec3::Y;
        assert!((dir.x - 1.0).abs() < 1.0e-4 && dir.y.abs() < 1.0e-4, "symbol should point +X: {dir:?}");

        let idle = VelocityFixed::default();
        assert_eq!(facing_rotation(UnitKind::ReconDrone, Some(&idle)), Quat::IDENTITY);
    }

    #[test]
    fn polygon_mesh_creates_triangle_fan() {
        let mesh = polygon_mesh(&[Vec2::new(0.0, 1.0), Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0)]);
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        assert_eq!(positions.len(), 4);
        assert_eq!(mesh.indices().unwrap().len(), 9);
    }
}
