//! 现代指挥室战术配色、层级与坐标转换工具。
//!
//! 本文件只提供显示用常量与 `PositionFixed -> f32` 的单向换算，
//! 渲染结果不会回写任何模拟 / 战斗组件。

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::shared::{PositionFixed, TeamId, TEAM_BLUE};

/// 1440x900 窗口下每世界单位对应的像素数（80x45 地图约 1280x720 像素）。
pub const PIXELS_PER_WORLD_UNIT: f32 = 16.0;
/// 相机初始位置：地图 (0..80, 0..45) 的中心，z = 1000 为 Bevy 2D 经典观察高度。
pub const CAMERA_CENTER: Vec3 = Vec3::new(40.0, 22.5, 1000.0);

/// 静态地形瓦片所在 z 层（Camera2d 的可见 z 范围为 0..2000，故地形放在 0）。
pub const TERRAIN_Z: f32 = 0.0;
/// 地面单位与建筑所在 z 层。
pub const UNIT_Z_GROUND: f32 = 10.0;
/// 空中单位所在 z 层。
pub const UNIT_Z_AIR: f32 = 12.0;

/// 深蓝指挥室背景色。
pub const CLEAR_COLOR: Color = rgb_u8(0x06, 0x0B, 0x12);

/// 8-bit sRGB 颜色常量构造。
pub const fn rgb_u8(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// 蓝方（玩家）标识色 `#34D8FF`。
pub const TEAM_BLUE_ACCENT: Color = rgb_u8(0x34, 0xD8, 0xFF);
/// 红方（敌方）标识色 `#FF5C4D`。
pub const TEAM_RED_ACCENT: Color = rgb_u8(0xFF, 0x5C, 0x4D);

pub const SELECTED_LIME: Color = rgb_u8(0xD8, 0xFF, 0x6A);

/// 阵营主色 + 显示透明度。
pub const fn team_alpha(team: TeamId, alpha: f32) -> Color {
    if team.0 == TEAM_BLUE {
        Color::srgba(0.2039, 0.8471, 1.0, alpha)
    } else {
        Color::srgba(1.0, 0.3608, 0.302, alpha)
    }
}

/// 青色 + 显示透明度（探测环、雷达扫描）。
pub const fn cyan_alpha(alpha: f32) -> Color {
    Color::srgba(0.20, 0.85, 1.0, alpha)
}

/// 紫色 + 显示透明度（电子干扰）。
pub const fn purple_alpha(alpha: f32) -> Color {
    Color::srgba(0.714, 0.471, 1.0, alpha)
}

/// 单向坐标转换：定点世界坐标 -> 渲染平面坐标（只用于显示）。
pub fn render_position(pos: PositionFixed) -> Vec2 {
    Vec2::new(pos.x.to_num::<f32>(), pos.y.to_num::<f32>())
}

/// 单向坐标转换：两个定点标量 -> 渲染向量。
pub fn fixed_vec(x: I32F32, y: I32F32) -> Vec2 {
    Vec2::new(x.to_num::<f32>(), y.to_num::<f32>())
}

/// 依据半径给出足够平滑的圆形 gizmo 分段数（默认 32 段对大半径会显棱角）。
pub fn ring_resolution(radius: f32) -> u32 {
    (radius * 4.0).clamp(24.0, 128.0) as u32
}
