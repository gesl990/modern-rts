//! 现代战术风格 GPU 渲染插件（`src/render`）。
//!
//! - `camera`：全项目唯一的 `Camera2d` 与深蓝指挥室背景；
//! - `terrain`：启动时一次性 GPU 批量绘制 80x45 地形瓦片，并预计算网格 / 等高线线段；
//! - `units`：`PositionFixed -> Transform` 单向换算、兵种矢量战术符号、雷达 / 干扰 / 尾迹 / 血条 / 选中环；
//! - `effects`：只读消费 `shared` 事件，绘制探测环、爆炸、拦截弹道与干扰脉冲。
//!
//! 渲染层只读取模拟 / 战斗数据，绝不修改任何战斗组件或定点数。

mod camera;
mod effects;
mod terrain;
mod theme;
mod units;

use bevy::prelude::*;

use crate::shared::{ExplosionEvent, InterceptionEvent, JammingActiveEvent, RadarDetectedEvent};

pub use theme::{fixed_vec, render_position};

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        // 幂等注册渲染层只读消费的事件（若其他插件已注册则复用同一队列）。
        app.add_event::<RadarDetectedEvent>()
            .add_event::<ExplosionEvent>()
            .add_event::<InterceptionEvent>()
            .add_event::<JammingActiveEvent>()
            .init_resource::<effects::VisualEffects>()
            .add_systems(
                Startup,
                (
                    camera::setup_camera,
                    terrain::setup_terrain,
                    units::setup_unit_assets,
                ),
            )
            .add_systems(
                Update,
                (
                    effects::collect_visual_events,
                    camera::sync_camera_projection,
                    units::sync_unit_visuals,
                    units::cleanup_orphan_visuals,
                    terrain::draw_terrain_overlay,
                    units::draw_unit_overlays,
                    effects::draw_effects.after(effects::collect_visual_events),
                ),
            );
    }
}
