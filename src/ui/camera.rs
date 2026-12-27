//! 相机控制：键盘平移、鼠标滚轮缩放、触屏双指捏合缩放。

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::Touches;
use bevy::prelude::*;
use fixed::types::I32F32;

use crate::shared::BattlefieldConfig;
use crate::ui::state::{
    CameraFraming, PinchState, CAMERA_Z, DEFAULT_CAMERA_SCALE, MAX_CAMERA_SCALE, MIN_CAMERA_SCALE,
};

/// 键盘平移速度（逻辑像素 / 秒，换算为世界单位时除以相机 scale）。
const PAN_PIXELS_PER_SEC: f32 = 560.0;
/// 滚轮每“行”的缩放指数系数。
const WHEEL_LINE_FACTOR: f32 = 0.12;
/// 触控板像素滚动换算为行的除数。
const WHEEL_PIXEL_PER_LINE: f32 = 15.0;

pub fn clamp_scale(scale: f32) -> f32 {
    scale.clamp(MIN_CAMERA_SCALE, MAX_CAMERA_SCALE)
}

pub fn camera_controls(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<MouseWheel>,
    touches: Res<Touches>,
    config: Option<Res<BattlefieldConfig>>,
    mut cam_q: Query<&mut Transform, With<Camera2d>>,
    mut framing: ResMut<CameraFraming>,
    mut pinch: ResMut<PinchState>,
) {
    let Some(mut tf) = cam_q.iter_mut().next() else {
        return;
    };

    if !framing.initialized {
        framing.initialized = true;
        let untouched = tf.translation.truncate().length_squared() < 1e-6
            && (tf.scale.x - 1.0).abs() < 1e-4;
        if untouched {
            let center = config
                .as_ref()
                .map(|cfg| {
                    let half = I32F32::from_num(1) / I32F32::from_num(2);
                    (
                        (cfg.world_width() * half).to_num::<f32>(),
                        (cfg.world_height() * half).to_num::<f32>(),
                    )
                })
                .unwrap_or((0.0, 0.0));
            tf.translation = Vec3::new(center.0, center.1, CAMERA_Z);
            tf.scale = Vec3::splat(DEFAULT_CAMERA_SCALE);
        }
    }

    let mut scale = clamp_scale(tf.scale.x);

    let mut pan_dir = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        pan_dir.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        pan_dir.y -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        pan_dir.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        pan_dir.x += 1.0;
    }
    if pan_dir != Vec2::ZERO {
        let world_per_sec = PAN_PIXELS_PER_SEC / scale;
        let step = pan_dir * world_per_sec * time.delta_secs();
        tf.translation.x += step.x;
        tf.translation.y += step.y;
    }

    let mut scroll_lines = 0.0;
    for ev in wheel.read() {
        scroll_lines += match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y / WHEEL_PIXEL_PER_LINE,
        };
    }
    if scroll_lines != 0.0 && scroll_lines.is_finite() {
        scale = clamp_scale(scale * (-scroll_lines * WHEEL_LINE_FACTOR).exp());
    }

    let mut fingers: Vec<Vec2> = touches.iter().map(|t| t.position()).collect();
    if fingers.len() >= 2 {
        fingers.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let distance = fingers[0].distance(fingers[1]);
        if let Some(previous) = pinch.last_distance {
            if previous > 1.0 && distance > 1.0 && distance.is_finite() {
                scale = clamp_scale(scale * (previous / distance));
            }
        }
        pinch.last_distance = Some(distance);
    } else {
        pinch.last_distance = None;
    }

    tf.scale = Vec3::splat(scale);
    tf.translation.z = CAMERA_Z;

    if let Some(cfg) = config.as_deref() {
        let w = cfg.world_width().to_num::<f32>();
        let h = cfg.world_height().to_num::<f32>();
        tf.translation.x = tf.translation.x.clamp(0.0, w);
        tf.translation.y = tf.translation.y.clamp(0.0, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_is_clamped_to_operational_range() {
        assert_eq!(clamp_scale(1.0), MIN_CAMERA_SCALE);
        assert_eq!(clamp_scale(100.0), MAX_CAMERA_SCALE);
        assert_eq!(clamp_scale(15.0), 15.0);
    }
}
