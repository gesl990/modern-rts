//! 子智能体 4：全平台原生输入与 UI 界面。
//!
//! - 相机控制（键鼠 / 触屏捏合）
//! - 蓝方单位点选与框选、红方目标标记、右键移动指令
//! - 指挥室风格 HUD：资源条、目标面板、生产队列、单位详情、战术小地图
//!
//! 本模块只读取模拟层数据，通过 `Selected`、`MoveGoal` 组件与
//! `FireLoiteringMunitionEvent` 事件与其它模块交互。

mod camera;
mod hud;
mod input;
mod layout;
mod state;

pub use state::MarkedTarget;

use bevy::prelude::*;

use crate::shared::FireLoiteringMunitionEvent;
use state::{CameraFraming, PinchState, PointerState, ProductionQueue};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<FireLoiteringMunitionEvent>()
            .init_resource::<MarkedTarget>()
            .init_resource::<ProductionQueue>()
            .init_resource::<PointerState>()
            .init_resource::<PinchState>()
            .init_resource::<CameraFraming>()
            .add_systems(
                Startup,
                (layout::spawn_selection_box, hud::spawn_hud),
            )
            .add_systems(
                Update,
                (
                    camera::camera_controls,
                    input::pointer_input,
                    layout::update_selection_box,
                    hud::button_feedback,
                    hud::button_actions,
                    hud::advance_production_queue,
                    hud::update_hud,
                    hud::update_minimap,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{BattlefieldConfig, FactionResources, GameTick};
    use bevy::input::mouse::MouseWheel;
    use bevy::input::touch::Touches;
    use bevy::MinimalPlugins;

    #[test]
    fn plugin_runs_without_camera_or_window() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<BattlefieldConfig>()
            .init_resource::<FactionResources>()
            .init_resource::<GameTick>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Touches>()
            .add_event::<MouseWheel>()
            .add_plugins(UiPlugin);
        app.update();
        app.update();
        assert!(app.world().get_resource::<MarkedTarget>().is_some());
        assert!(app.world().get_resource::<ProductionQueue>().is_some());
    }
}
