//! 统一死亡清理：生命值归零的单位 despawn 并广播 UnitDestroyedEvent。

use std::collections::HashSet;

use bevy::prelude::*;

use crate::shared::components::{Health, PositionFixed, TeamId, UnitKind};
use crate::shared::events::UnitDestroyedEvent;

pub fn cleanup_system(
    mut commands: Commands,
    mut destroyed: EventWriter<UnitDestroyedEvent>,
    mut reported: Local<HashSet<Entity>>,
    units: Query<(Entity, &Health, &UnitKind, &TeamId, &PositionFixed)>,
) {
    for (entity, health, kind, team, position) in units.iter() {
        if health.current <= 0 && reported.insert(entity) {
            destroyed.send(UnitDestroyedEvent {
                entity,
                kind: *kind,
                team: *team,
                position: *position,
            });
            commands.entity(entity).despawn_recursive();
        }
    }
}
