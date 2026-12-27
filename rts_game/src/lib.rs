//! Iron Frontier: Unmanned Era — an original cross-platform RTS.
//!
//! All gameplay, rendering, UI, audio and AI live in this crate so desktop and
//! mobile entry points can share the same `run()` function.

pub mod audio;
pub mod flow_field;
pub mod game;
pub mod model;
pub mod ui;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;

pub fn run() {
    let asset_path = std::path::Path::new("assets");
    let asset_file_path = if asset_path.is_dir() {
        std::fs::canonicalize(asset_path)
            .unwrap_or_else(|_| "assets".into())
            .to_string_lossy()
            .into_owned()
    } else {
        "assets".to_string()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: asset_file_path,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Iron Frontier: Unmanned Era".into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.015, 0.025, 0.04)))
        .add_plugins((
            game::GamePlugin,
            ui::UiPlugin,
            audio::AudioPlugin,
        ))
        .add_systems(Startup, autostart_for_dev)
        .run();
}

/// Development shortcut: `RTS_AUTOSTART=1 cargo run` skips the main menu.
fn autostart_for_dev(mut next: ResMut<NextState<game::GamePhase>>) {
    if std::env::var_os("RTS_AUTOSTART").is_some() {
        next.set(game::GamePhase::Playing);
    }
}
