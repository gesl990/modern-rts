//! Iron Frontier: Unmanned Era — an original cross-platform RTS.
//!
//! All gameplay, rendering, UI, audio and AI live in this crate so desktop and
//! mobile entry points can share the same `run()` function.

pub mod audio;
pub mod flow_field;
pub mod game;
pub mod model;
pub mod net;
pub mod settings;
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
            settings::SettingsPlugin,
            net::NetPlugin,
            game::GamePlugin,
            ui::UiPlugin,
            audio::AudioPlugin,
        ))
        .add_systems(Startup, autostart_for_dev)
        .run();
}

/// Development shortcuts:
/// - `RTS_AUTOSTART=1` skips the main menu into a single-player match.
/// - `RTS_AUTOSTART=host` / `RTS_AUTOSTART=join` start a LAN session directly.
/// - `RTS_MENU_PAGE=server|game|display` opens a settings page at startup.
fn autostart_for_dev(
    mut next: ResMut<NextState<game::GamePhase>>,
    mut page: ResMut<ui::MenuPage>,
    mut settings: ResMut<game::GameSettings>,
    mut status: ResMut<net::NetStatus>,
    mut commands: Commands,
) {
    if let Ok(page_name) = std::env::var("RTS_MENU_PAGE") {
        *page = match page_name.as_str() {
            "server" => ui::MenuPage::Server,
            "game" => ui::MenuPage::Game,
            "display" => ui::MenuPage::Display,
            _ => ui::MenuPage::Title,
        };
    }
    match std::env::var("RTS_AUTOSTART").as_deref() {
        Ok("host") => {
            settings.server_mode = settings::ServerMode::LanHost;
            status.0 = format!(
                "Listening on TCP port {} - waiting for opponent...",
                settings.lan_port
            );
            commands.insert_resource(net::start_host(&settings));
        }
        Ok("join") => {
            settings.server_mode = settings::ServerMode::LanJoin;
            status.0 = format!(
                "Connecting to {}:{}...",
                settings.lan_address.trim(),
                settings.lan_port
            );
            commands.insert_resource(net::start_join(&settings));
        }
        Ok(_) => next.set(game::GamePhase::Playing),
        Err(_) => {}
    }
}
