//! HUD 布局常量、屏幕区域命中判断与框选覆盖层。

use bevy::prelude::*;

use crate::ui::state::{PointerState, DRAG_THRESHOLD_PX};

/// 面板与屏幕边缘的间距。
pub const EDGE: f32 = 16.0;
/// 右侧面板之间的垂直间距。
pub const PANEL_GAP: f32 = 10.0;
/// 底部操作提示条高度（用于让出底部面板空间）。
pub const HINT_BAND_H: f32 = 40.0;
/// 小地图内容区尺寸。
pub const MINIMAP_INNER_W: f32 = 180.0;
pub const MINIMAP_INNER_H: f32 = 100.0;
/// 小地图面板外框尺寸。
pub const MINIMAP_PANEL_W: f32 = 204.0;
pub const MINIMAP_PANEL_H: f32 = 148.0;
/// 小地图红蓝点对象池容量。
pub const MINIMAP_DOT_POOL: usize = 192;

pub const BG_PANEL: Color = Color::srgba(0.016, 0.043, 0.066, 0.86);
pub const BG_BAR_TRACK: Color = Color::srgba(0.05, 0.10, 0.14, 0.92);
pub const BORDER_CYAN: Color = Color::srgba(0.10, 0.78, 0.92, 0.58);
pub const BORDER_ORANGE: Color = Color::srgba(1.0, 0.52, 0.16, 0.62);
pub const TEXT_CYAN: Color = Color::srgb(0.42, 0.93, 1.0);
pub const TEXT_ORANGE: Color = Color::srgb(1.0, 0.68, 0.36);
pub const TEXT_DIM: Color = Color::srgb(0.56, 0.68, 0.76);
pub const TEXT_MAIN: Color = Color::srgb(0.86, 0.95, 1.0);
pub const BLUE_DOT: Color = Color::srgb(0.25, 0.88, 1.0);
pub const RED_DOT: Color = Color::srgb(1.0, 0.45, 0.2);

pub fn left_panel_w(win: Vec2) -> f32 {
    (win.x * 0.28).clamp(260.0, 360.0)
}

pub fn right_panel_w(win: Vec2) -> f32 {
    (win.x * 0.27).clamp(250.0, 344.0)
}

pub fn top_panel_h(win: Vec2) -> f32 {
    (win.y * 0.23).clamp(150.0, 178.0)
}

pub fn queue_panel_h(win: Vec2) -> f32 {
    (win.y * 0.27).clamp(154.0, 214.0)
}

pub fn bottom_panel_h(win: Vec2) -> f32 {
    (win.y * 0.24).clamp(116.0, 170.0)
}

/// 屏幕空间的轴对齐矩形。
#[derive(Clone, Copy, Debug)]
pub struct ScreenBox {
    pub min: Vec2,
    pub max: Vec2,
}

impl ScreenBox {
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

/// HUD 面板占用的保守命中区域（坐标原点为窗口左上角）。
pub fn blocking_boxes(win: Vec2) -> [ScreenBox; 6] {
    let lw = left_panel_w(win) + EDGE * 2.0;
    let rw = right_panel_w(win) + EDGE * 2.0;
    let top_h = top_panel_h(win);
    let qh = queue_panel_h(win);
    let bh = bottom_panel_h(win);
    [
        ScreenBox {
            min: Vec2::ZERO,
            max: Vec2::new(lw, top_h + EDGE * 2.0),
        },
        ScreenBox {
            min: Vec2::new(win.x - rw, 0.0),
            max: Vec2::new(win.x, top_h + EDGE * 2.0),
        },
        ScreenBox {
            min: Vec2::new(win.x - rw, EDGE + top_h),
            max: Vec2::new(win.x, EDGE + top_h + PANEL_GAP + qh + EDGE),
        },
        ScreenBox {
            min: Vec2::new(0.0, win.y - HINT_BAND_H - 4.0 - bh),
            max: Vec2::new(lw, win.y),
        },
        ScreenBox {
            min: Vec2::new(
                win.x - MINIMAP_PANEL_W - EDGE * 2.0,
                win.y - HINT_BAND_H - 4.0 - MINIMAP_PANEL_H,
            ),
            max: Vec2::new(win.x, win.y),
        },
        ScreenBox {
            min: Vec2::new(0.0, win.y - HINT_BAND_H),
            max: Vec2::new(win.x, win.y),
        },
    ]
}

/// 屏幕点是否落在 HUD 面板上。
pub fn point_over_ui(point: Vec2, win: Vec2) -> bool {
    blocking_boxes(win).iter().any(|b| b.contains(point))
}

/// 框选拖拽矩形覆盖层。
#[derive(Component)]
pub struct SelectionBoxOverlay;

pub fn spawn_selection_box(mut commands: Commands) {
    commands.spawn((
        SelectionBoxOverlay,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(0.0),
            height: Val::Px(0.0),
            border: UiRect::all(Val::Px(1.0)),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.25, 0.85, 1.0, 0.14)),
        BorderColor(Color::srgba(0.38, 0.95, 1.0, 0.9)),
        ZIndex(10),
        Name::new("SelectionBoxOverlay"),
    ));
}

pub fn update_selection_box(
    pointer: Res<PointerState>,
    mut overlay: Query<&mut Node, With<SelectionBoxOverlay>>,
) {
    let Ok(mut node) = overlay.get_single_mut() else {
        return;
    };
    match (pointer.box_origin, pointer.box_current) {
        (Some(a), Some(b)) if a.distance(b) >= DRAG_THRESHOLD_PX => {
            let min = a.min(b);
            let max = a.max(b);
            node.display = Display::Flex;
            node.left = Val::Px(min.x);
            node.top = Val::Px(min.y);
            node.width = Val::Px(max.x - min.x);
            node.height = Val::Px(max.y - min.y);
        }
        _ => {
            node.display = Display::None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_do_not_overlap_on_reference_resolutions() {
        for (w, h) in [(1280.0_f32, 720.0_f32), (1440.0, 900.0), (1920.0, 1080.0)] {
            let win = Vec2::new(w, h);
            let lw = left_panel_w(win);
            let rw = right_panel_w(win);
            assert!(
                lw + rw + EDGE * 4.0 < w,
                "left and right HUD columns overlap at {w}x{h}"
            );
            assert!(top_panel_h(win) + EDGE < h * 0.5);
            assert!(bottom_panel_h(win) + HINT_BAND_H + 4.0 < h * 0.5);
            assert!(MINIMAP_PANEL_H + HINT_BAND_H + 8.0 < h * 0.5);
        }
    }

    #[test]
    fn ui_regions_block_corner_panels_but_not_center() {
        let win = Vec2::new(1280.0, 720.0);
        assert!(point_over_ui(Vec2::new(20.0, 20.0), win));
        assert!(point_over_ui(Vec2::new(1260.0, 20.0), win));
        assert!(point_over_ui(Vec2::new(1260.0, 240.0), win));
        assert!(point_over_ui(Vec2::new(20.0, 700.0), win));
        assert!(point_over_ui(Vec2::new(1260.0, 690.0), win));
        assert!(point_over_ui(Vec2::new(640.0, 712.0), win));
        assert!(!point_over_ui(Vec2::new(640.0, 360.0), win));
        assert!(!point_over_ui(Vec2::new(640.0, 80.0), win));
    }

    #[test]
    fn blocking_region_reaches_lower_portable_resolution() {
        let win = Vec2::new(960.0, 540.0);
        assert!(point_over_ui(Vec2::new(8.0, 8.0), win));
        assert!(!point_over_ui(Vec2::new(480.0, 270.0), win));
    }
}
