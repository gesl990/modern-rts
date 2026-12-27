//! 跨模块通信事件契约。

use bevy::prelude::*;
use fixed::types::I32F32;

use crate::shared::components::{PositionFixed, TeamId, UnitKind};

/// 请求发射一组巡飞弹。
#[derive(Event, Clone, Copy, Debug)]
pub struct FireLoiteringMunitionEvent {
    pub team: TeamId,
    pub origin: PositionFixed,
    pub target: PositionFixed,
    pub target_entity: Option<Entity>,
    pub count: u32,
}

/// 传感器发现目标。
#[derive(Event, Clone, Copy, Debug)]
pub struct RadarDetectedEvent {
    pub observer: Entity,
    pub observer_team: TeamId,
    pub target: Entity,
    pub target_team: TeamId,
    pub position: PositionFixed,
}

/// 电子干扰生效。
#[derive(Event, Clone, Copy, Debug)]
pub struct JammingActiveEvent {
    pub jammer: Entity,
    pub team: TeamId,
    pub center: PositionFixed,
    pub radius: I32F32,
}

/// 爆炸 / 命中特效。
#[derive(Event, Clone, Copy, Debug)]
pub struct ExplosionEvent {
    pub position: PositionFixed,
    pub team: TeamId,
    pub radius: I32F32,
    pub victim_entity: Option<Entity>,
}

/// 防空拦截（近防炮 / 防空导弹）开火。
#[derive(Event, Clone, Copy, Debug)]
pub struct InterceptionEvent {
    pub origin: PositionFixed,
    pub target: PositionFixed,
    pub team: TeamId,
    pub successful: bool,
}

/// 单位被摧毁。
#[derive(Event, Clone, Copy, Debug)]
pub struct UnitDestroyedEvent {
    pub entity: Entity,
    pub kind: UnitKind,
    pub team: TeamId,
    pub position: PositionFixed,
}
