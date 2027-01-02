//! 《铁原前线：钢铁与算法》 Iron Frontier: Steel & Algorithm
//! 100% 原创近未来 3D 战术战略对战游戏（Rust + Bevy 0.20，纯确定性整数模拟与表现层解耦）。

pub mod assets;
pub mod audio;
pub mod core;
pub mod commanders;
pub mod input;
pub mod net;
pub mod rules;
pub mod session;
pub mod saves;
pub mod settings;
pub mod sim;
pub mod ui;
pub mod view;

use std::time::Duration;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::time::Real;

use crate::rules::defs::Faction;
use crate::session::{create_world_for_match, AppPhase, GameSim, MatchMode, PendingMatch};
use crate::settings::GameSettings;

pub fn run() {
    let asset_file_path = assets::resolve_asset_dir().to_string_lossy().into_owned();

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin { file_path: asset_file_path, ..default() })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "铁原前线：钢铁与算法 | Iron Frontier: Steel & Algorithm".into(),
                        resolution: (1440, 900).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.06, 0.09, 0.13)))
        .insert_resource(GameSettings::load())
        .add_plugins((
            assets::UiAssetsPlugin,
            session::SessionPlugin,
            view::ViewPlugin,
            input::InputPlugin,
            ui::GameUiPlugin,
            audio::GameAudioPlugin,
        ))
        .add_systems(Startup, autostart_for_dev)
        .add_systems(Update, dev_screenshot_system)
        .run();
}

/// Entry point annotated for Android (NativeActivity) and mobile toolchains.
#[bevy::prelude::bevy_main]
pub fn main() {
    run();
}

/// Exported C symbol for iOS Xcode shell (`main.m` calls this after `UIApplicationMain` setup or directly).
#[unsafe(no_mangle)]
pub extern "C" fn iron_frontier_ios_main() {
    run();
}

fn autostart_for_dev(
    mut commands: Commands,
    settings: Res<GameSettings>,
    mut next: ResMut<NextState<AppPhase>>,
    mut menu: ResMut<ui::MenuState>,
) {
    if let Ok(mp) = std::env::var("RTS_MENU_PAGE") {
        menu.page = match mp.as_str() {
            "single" => ui::MenuPage::Single,
            "lan" => ui::MenuPage::Lan,
            "help" => ui::MenuPage::Help,
            _ => ui::MenuPage::Home,
        };
    }
    menu.focus = None;

    // Direct LAN host autostart for quick multi-instance testing
    if std::env::var("RTS_AUTOSTART").ok().as_deref() == Some("host") {
        if let Ok(mut l) = net::LanManager::start_host(settings.lan_port, "Host".into(), settings.map_id, settings.my_faction) {
            l.map_id = settings.map_id;
            commands.insert_resource(session::LanSessionResource(l));
            menu.page = ui::MenuPage::Lan;
        }
        if std::env::var("RTS_SHOT_MENU").ok().as_deref() != Some("1") { return; }
    }

    let shot_menu = std::env::var("RTS_SHOT_MENU").ok().as_deref() == Some("1");
    let demo_env = std::env::var("RTS_DEMO").ok();
    let auto_env = std::env::var("RTS_AUTOSTART").ok().as_deref() == Some("1");
    let shot_auto = std::env::var_os("RTS_SCREENSHOT").is_some() && !shot_menu;
    if shot_menu || (!shot_auto && !auto_env && demo_env.is_none()) { return; }

    let map_id = std::env::var("RTS_MAP_ID").ok().and_then(|s| s.parse::<usize>().ok()).unwrap_or(settings.map_id);
    let swarm_local = std::env::var("RTS_FACTION").ok().as_deref() == Some("swarm");
    let factions = [Faction::IronPact, Faction::AutoSwarm];
    let local_team = if swarm_local { 1 } else { 0 };
    let has_demo_flag = demo_env.is_some();
    let demo = demo_env.or_else(|| if shot_auto { Some("base".into()) } else { None });
    let camera_override = {
        let x = std::env::var("RTS_CAM_X").ok().and_then(|s| s.parse::<f32>().ok());
        let z = std::env::var("RTS_CAM_Z").or_else(|_| std::env::var("RTS_CAM_Y")).ok().and_then(|s| s.parse::<f32>().ok());
        let zoom = std::env::var("RTS_CAM_ZOOM").ok().and_then(|s| s.parse::<f32>().ok());
        match (x, z, zoom) {
            (Some(x), Some(z), Some(zm)) => Some((x, z, zm)),
            _ => None,
        }
    };
    let pm = PendingMatch {
        config: sim::MatchConfig {
            map_id,
            factions,
            ai_enabled: if has_demo_flag { [false, false] } else { [false, true] },
            difficulty: settings.difficulty,
            seed: 0x5EED_2026_12_29,
        },
        extra_opponents: Vec::new(),
        teams: Vec::new(),
        local_team,
        mode: MatchMode::SinglePlayer,
        demo,
        camera_override,
    };
    let (world, rig) = create_world_for_match(&pm, &settings);
    commands.insert_resource(pm.clone());
    commands.insert_resource(rig);
    commands.insert_resource(GameSim {
        world,
        local_team,
        accum: 0.0,
        carry_cmds: Vec::new(),
        ai_batches: Vec::new(),
        events: Vec::new(),
        alpha: 0.0,
        mode: MatchMode::SinglePlayer,
    });
    next.set(AppPhase::Match);
}

#[derive(Default)]
struct ShotTimer {
    elapsed: Duration,
    triggered: bool,
    exit_wait: Duration,
    exit_after_ms: u64,
}

fn dev_screenshot_system(
    time: Res<Time<Real>>,
    mut timer: Local<ShotTimer>,
    mut commands: Commands,
    mut exit: bevy::ecs::message::MessageWriter<bevy::app::AppExit>,
) {
    let Ok(path) = std::env::var("RTS_SCREENSHOT") else { return };
    if timer.triggered {
        timer.exit_wait += time.delta();
        let saved = std::fs::metadata(&path).map(|m| m.len() > 1024).unwrap_or(false);
        if saved || timer.exit_wait.as_millis() as u64 >= timer.exit_after_ms {
            exit.write(bevy::app::AppExit::Success);
        }
        return;
    }
    timer.elapsed += time.delta();
    let delay: f32 = std::env::var("RTS_SCREENSHOT_DELAY").ok().and_then(|s| s.parse().ok()).unwrap_or(3.0);
    if timer.elapsed.as_secs_f32() >= delay {
        timer.triggered = true;
        timer.exit_after_ms = std::env::var("RTS_SCREENSHOT_EXIT_MS").ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(2800).max(3000);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        let safety_ms = timer.exit_after_ms + 8000;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(safety_ms));
            std::process::exit(0);
        });
    }
}
