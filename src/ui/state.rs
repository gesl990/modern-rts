//! UI 层资源与常量：标记目标、生产队列、指针与相机状态。

use bevy::prelude::*;

/// 生产队列容量上限。
pub const QUEUE_CAPACITY: usize = 4;
/// 单条生产队列条目的建造耗时（tick）。
pub const QUEUE_TICKS: u64 = 90;
/// 每次发射的巡飞弹数量。
pub const SWARM_COUNT: u32 = 2;
/// 相机缩放范围与默认值。
pub const MIN_CAMERA_SCALE: f32 = 6.0;
pub const MAX_CAMERA_SCALE: f32 = 28.0;
pub const DEFAULT_CAMERA_SCALE: f32 = 18.0;
pub const CAMERA_Z: f32 = 1000.0;
/// 点选命中半径（逻辑像素）。
pub const PICK_RADIUS_PX: f32 = 24.0;
/// 判定为框选拖拽而非点击的最小位移（逻辑像素）。
pub const DRAG_THRESHOLD_PX: f32 = 5.0;

/// 当前标记的敌方目标（由点击红方单位写入）。
#[derive(Resource, Default, Debug)]
pub struct MarkedTarget(pub Option<Entity>);

/// 一条生产队列条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueEntry {
    pub started_tick: u64,
}

/// 无人战车 / 巡飞弹生产队列。
#[derive(Resource, Default, Debug)]
pub struct ProductionQueue {
    pub entries: Vec<QueueEntry>,
}

impl ProductionQueue {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.entries.len() >= QUEUE_CAPACITY
    }

    /// 入队一条新条目；队列已满返回 false。
    pub fn enqueue(&mut self, tick: u64) -> bool {
        if self.is_full() {
            return false;
        }
        self.entries.push(QueueEntry {
            started_tick: tick,
        });
        true
    }

    /// 第 `slot` 条条目的完成进度（0.0..=1.0）。
    pub fn progress(&self, slot: usize, tick: u64) -> Option<f32> {
        self.entries
            .get(slot)
            .map(|entry| queue_progress(entry.started_tick, tick))
    }

    /// 移除已完成的首条条目。
    pub fn pop_front(&mut self) {
        if !self.entries.is_empty() {
            self.entries.remove(0);
        }
    }
}

/// 由起始 tick 计算 0.0..=1.0 的建造进度。
pub fn queue_progress(started_tick: u64, tick: u64) -> f32 {
    let elapsed = tick.saturating_sub(started_tick);
    ((elapsed as f32) / (QUEUE_TICKS as f32)).clamp(0.0, 1.0)
}

/// 指针 / 触控手势状态，由输入系统写入，供框选覆盖层读取。
#[derive(Resource, Default, Debug)]
pub struct PointerState {
    pub mouse_drag_origin: Option<Vec2>,
    pub touch_id: Option<u64>,
    pub touch_origin: Option<Vec2>,
    pub pinch_active: bool,
    pub box_origin: Option<Vec2>,
    pub box_current: Option<Vec2>,
}

impl PointerState {
    pub fn clear_box(&mut self) {
        self.box_origin = None;
        self.box_current = None;
    }
}

/// 双指捏合缩放状态。
#[derive(Resource, Default, Debug)]
pub struct PinchState {
    pub last_distance: Option<f32>,
}

/// 相机是否已经完成首次取景。
#[derive(Resource, Default, Debug)]
pub struct CameraFraming {
    pub initialized: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_progress_reaches_full_after_ninety_ticks() {
        assert_eq!(queue_progress(10, 10), 0.0);
        assert!((queue_progress(10, 55) - 0.5).abs() < 1e-4);
        assert_eq!(queue_progress(10, 100), 1.0);
        assert_eq!(queue_progress(10, 250), 1.0);
    }

    #[test]
    fn queue_respects_capacity_and_order() {
        let mut queue = ProductionQueue::default();
        assert!(queue.is_empty());
        for i in 0..QUEUE_CAPACITY as u64 {
            assert!(queue.enqueue(i * 100));
        }
        assert!(queue.is_full());
        assert!(!queue.enqueue(999));
        assert_eq!(queue.len(), QUEUE_CAPACITY);
        assert_eq!(queue.progress(0, 45), Some(0.5));
        assert_eq!(queue.progress(QUEUE_CAPACITY, 45), None);
        queue.pop_front();
        assert_eq!(queue.len(), QUEUE_CAPACITY - 1);
        assert!(queue.enqueue(500));
    }

    #[test]
    fn pop_front_on_empty_queue_is_noop() {
        let mut queue = ProductionQueue::default();
        queue.pop_front();
        assert!(queue.is_empty());
    }
}
