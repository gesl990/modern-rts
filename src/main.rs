use bevy::prelude::*;
use modern_rts::{
    combat::CombatPlugin,
    render::RenderPlugin,
    shared::{BattlefieldConfig, FactionResources, GameTick},
    sim::SimPlugin,
    ui::UiPlugin,
};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Modern RTS - Unmanned Warfare".into(),
                resolution: (1440.0_f32, 900.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
        .init_resource::<BattlefieldConfig>()
        .init_resource::<FactionResources>()
        .init_resource::<GameTick>()
        .add_plugins((SimPlugin, CombatPlugin, RenderPlugin, UiPlugin))
        .run();
}
