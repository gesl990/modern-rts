//! 2D 指挥室相机初始化与投影补偿。
//!
//! `RenderPlugin` 是全项目唯一创建 `Camera2d` 的地方；启动后渲染层不再修改相机
//! `Transform`，平移与缩放交给 UI 层接管。
//!
//! # 缩放约定（与 UI 层的 `Camera Transform.scale = 每世界单位像素数` 对齐）
//!
//! Bevy 0.15 的最终投影是 `clip_from_view * inverse(相机 GlobalTransform)`，
//! 屏幕上的有效密度为 `1 / (Transform.scale * OrthographicProjection.scale)`。
//! UI 层只改 `Transform.scale` 表示缩放（初始 16.0、范围 6.0..28.0），不碰投影。
//! 因此这里在启动时把投影设为 `1 / 16²`，并在每帧根据 UI 写入的
//! `Transform.scale` 同步 `OrthographicProjection.scale = 1 / scale²`，
//! 于是任意缩放下都有 `像素 / 世界单位 = Transform.scale`：
//! - 初始 scale = 16.0 -> 1440x900 可见 90 x 56.25 世界单位，80x45 地图居中留边；
//! - UI 把 scale 调到 28.0 -> 放大到 28 px/单位；调到 6.0 -> 缩小到 6 px/单位。
//!
//! 该补偿只写 `OrthographicProjection`，绝不修改相机 `Transform`。

use bevy::prelude::*;

use crate::render::theme;

/// 与 `Transform.scale`（像素/世界单位）配套的投影 scale。
pub fn projection_scale_for(camera_scale: f32) -> f32 {
    let s = camera_scale.max(0.01);
    1.0 / (s * s)
}

/// 启动时创建主相机并设置指挥室背景色。
pub fn setup_camera(mut commands: Commands) {
    commands.insert_resource(ClearColor(theme::CLEAR_COLOR));
    let px_per_unit = theme::PIXELS_PER_WORLD_UNIT;
    commands.spawn((
        Camera2d,
        OrthographicProjection {
            scale: projection_scale_for(px_per_unit),
            ..OrthographicProjection::default_2d()
        },
        Transform::from_translation(theme::CAMERA_CENTER).with_scale(Vec3::splat(px_per_unit)),
    ));
}

/// 每帧跟随 UI 写入的相机 `Transform.scale`，同步 `OrthographicProjection.scale`，
/// 保持「像素 / 世界单位 = Transform.scale」的约定（不修改 Transform 本身）。
pub fn sync_camera_projection(
    mut cameras: Query<(&Transform, &mut OrthographicProjection), With<Camera2d>>,
) {
    for (transform, mut projection) in &mut cameras {
        let desired = projection_scale_for(transform.scale.x);
        if (projection.scale - desired).abs() > desired * 1.0e-4 {
            projection.scale = desired;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_pixels_per_world_unit_equals_camera_scale() {
        for scale in [6.0_f32, 16.0, 18.0, 28.0] {
            let projection = projection_scale_for(scale);
            // 有效密度 = 1 / (Transform.scale * Projection.scale)
            let effective = 1.0 / (scale * projection);
            assert!((effective - scale).abs() < 1.0e-3, "scale {scale}: got {effective}");
        }
        // 1440x900 下初始 16 px/单位可见 90 x 56.25 世界单位，完整容纳 80x45 地图
        let px = theme::PIXELS_PER_WORLD_UNIT;
        assert!(1440.0 / px >= 80.0 && 900.0 / px >= 45.0);
    }
}
