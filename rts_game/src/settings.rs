//! Persistent server, game and display settings.
//!
//! Settings are stored as JSON in the user's config directory (or the
//! directory named by `RTS_CONFIG_DIR`) so the title screen can launch a
//! match straight from the last saved configuration.

use std::path::PathBuf;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::model::Faction;

pub const DEFAULT_PORT: u16 = 47600;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ServerMode {
    #[default]
    SinglePlayer,
    LanHost,
    LanJoin,
}

impl ServerMode {
    pub const ALL: [ServerMode; 3] = [
        ServerMode::SinglePlayer,
        ServerMode::LanHost,
        ServerMode::LanJoin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ServerMode::SinglePlayer => "SINGLE PLAYER",
            ServerMode::LanHost => "LAN HOST",
            ServerMode::LanJoin => "LAN JOIN",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ServerMode::SinglePlayer => {
                "Play offline against the computer commander on the selected theater and difficulty."
            }
            ServerMode::LanHost => {
                "Host a two-player LAN match on TCP port 47600. The opponent joins with your local IP address. Both sides use the host's theater, difficulty and speed."
            }
            ServerMode::LanJoin => {
                "Join a match hosted on your local network. Enter the host's IP address below, then press START GAME."
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY",
            Difficulty::Normal => "NORMAL",
            Difficulty::Hard => "HARD",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Difficulty::Easy => "Slow enemy build-up, smaller attack waves and a smaller starting treasury.",
            Difficulty::Normal => "Balanced enemy economy, steady expansion and regular attack waves.",
            Difficulty::Hard => "Fast enemy expansion, larger starting treasury and frequent heavy waves.",
        }
    }

    pub fn ai_credits(self) -> i32 {
        match self {
            Difficulty::Easy => 2000,
            Difficulty::Normal => 3000,
            Difficulty::Hard => 4500,
        }
    }

    pub fn build_interval(self) -> u64 {
        match self {
            Difficulty::Easy => 110,
            Difficulty::Normal => 70,
            Difficulty::Hard => 45,
        }
    }

    pub fn train_interval(self) -> u64 {
        match self {
            Difficulty::Easy => 85,
            Difficulty::Normal => 50,
            Difficulty::Hard => 32,
        }
    }

    pub fn first_wave_tick(self) -> u64 {
        match self {
            Difficulty::Easy => 1100,
            Difficulty::Normal => 600,
            Difficulty::Hard => 420,
        }
    }

    pub fn wave_interval(self) -> u64 {
        match self {
            Difficulty::Easy => 1900,
            Difficulty::Normal => 1200,
            Difficulty::Hard => 800,
        }
    }

    pub fn wave_min_units(self) -> usize {
        match self {
            Difficulty::Easy => 6,
            Difficulty::Normal => 5,
            Difficulty::Hard => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum GameSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
    Ultra,
}

impl GameSpeed {
    pub const ALL: [GameSpeed; 4] = [
        GameSpeed::Slow,
        GameSpeed::Normal,
        GameSpeed::Fast,
        GameSpeed::Ultra,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GameSpeed::Slow => "0.5x",
            GameSpeed::Normal => "1.0x",
            GameSpeed::Fast => "1.5x",
            GameSpeed::Ultra => "2.0x",
        }
    }

    pub fn multiplier(self) -> f64 {
        match self {
            GameSpeed::Slow => 0.5,
            GameSpeed::Normal => 1.0,
            GameSpeed::Fast => 1.5,
            GameSpeed::Ultra => 2.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum DisplayMode {
    #[default]
    Windowed,
    Fullscreen,
    Borderless,
}

impl DisplayMode {
    pub const ALL: [DisplayMode; 3] = [
        DisplayMode::Windowed,
        DisplayMode::Fullscreen,
        DisplayMode::Borderless,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DisplayMode::Windowed => "WINDOWED",
            DisplayMode::Fullscreen => "FULLSCREEN",
            DisplayMode::Borderless => "BORDERLESS",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            DisplayMode::Windowed => "Runs in a resizable window at the selected resolution.",
            DisplayMode::Fullscreen => "Exclusive fullscreen at the selected resolution.",
            DisplayMode::Borderless => "Borderless fullscreen sized to the desktop.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "LOW",
            Quality::Medium => "MEDIUM",
            Quality::High => "HIGH",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Quality::Low => "No anti-aliasing. Fastest frame rate on integrated graphics.",
            Quality::Medium => "2x MSAA. Balanced image quality and performance.",
            Quality::High => "4x MSAA. Sharpest vector edges and effects.",
        }
    }

    pub fn msaa_samples(self) -> u32 {
        match self {
            Quality::Low => 1,
            Quality::Medium => 2,
            Quality::High => 4,
        }
    }
}

pub const RESOLUTIONS: [(u32, u32); 5] = [
    (1280, 720),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
    (1024, 640),
];

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameSettings {
    pub server_mode: ServerMode,
    pub lan_address: String,
    pub lan_port: u16,
    pub difficulty: Difficulty,
    pub map_index: usize,
    pub player_faction: Faction,
    pub game_speed: GameSpeed,
    pub display_mode: DisplayMode,
    pub resolution_index: usize,
    pub quality: Quality,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            server_mode: ServerMode::SinglePlayer,
            lan_address: "127.0.0.1".to_string(),
            lan_port: DEFAULT_PORT,
            difficulty: Difficulty::Normal,
            map_index: 0,
            player_faction: Faction::BlueShield,
            game_speed: GameSpeed::Normal,
            display_mode: DisplayMode::Windowed,
            resolution_index: 0,
            quality: Quality::Medium,
        }
    }
}

impl GameSettings {
    pub fn resolution(&self) -> (u32, u32) {
        RESOLUTIONS[self.resolution_index.min(RESOLUTIONS.len() - 1)]
    }

    pub fn summary(&self) -> String {
        let map = crate::model::MAPS[self.map_index % crate::model::MAPS.len()].name;
        let (w, h) = self.resolution();
        format!(
            "{}  |  {}  |  {}  |  {}  |  {}  |  {}  |  {}x{}  |  {}",
            self.server_mode.name(),
            map,
            self.player_faction.short(),
            self.difficulty.name(),
            self.game_speed.name(),
            self.display_mode.name(),
            w,
            h,
            self.quality.name()
        )
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(load_settings());
    }
}

pub fn settings_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("RTS_CONFIG_DIR") {
        return PathBuf::from(dir).join("settings.json");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".iron_frontier")
            .join("settings.json");
    }
    PathBuf::from("settings.json")
}

pub fn load_settings() -> GameSettings {
    load_settings_from(&settings_path())
}

pub fn load_settings_from(path: &std::path::Path) -> GameSettings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &GameSettings) {
    save_settings_to(&settings_path(), settings);
}

pub fn save_settings_to(path: &std::path::Path, settings: &GameSettings) {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_through_disk() {
        let dir = std::env::temp_dir().join(format!("rts_settings_test_{}", std::process::id()));
        let path = dir.join("settings.json");
        let mut settings = GameSettings::default();
        settings.server_mode = ServerMode::LanHost;
        settings.difficulty = Difficulty::Hard;
        settings.map_index = 2;
        settings.player_faction = Faction::RedForge;
        settings.game_speed = GameSpeed::Fast;
        settings.display_mode = DisplayMode::Borderless;
        settings.resolution_index = 3;
        settings.quality = Quality::High;
        settings.lan_address = "192.168.1.42".to_string();
        save_settings_to(&path, &settings);
        let loaded = load_settings_from(&path);
        assert_eq!(loaded, settings);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_or_corrupt_file_falls_back_to_defaults() {
        let path = std::env::temp_dir().join("rts_settings_missing_never_written.json");
        assert_eq!(load_settings_from(&path), GameSettings::default());
        let bad = std::env::temp_dir().join(format!("rts_settings_bad_{}.json", std::process::id()));
        std::fs::write(&bad, "{ not json").unwrap();
        assert_eq!(load_settings_from(&bad), GameSettings::default());
        let _ = std::fs::remove_file(&bad);
    }

    #[test]
    fn difficulty_scales_ai_pressure() {
        assert!(Difficulty::Easy.ai_credits() < Difficulty::Normal.ai_credits());
        assert!(Difficulty::Normal.ai_credits() < Difficulty::Hard.ai_credits());
        assert!(Difficulty::Easy.build_interval() > Difficulty::Normal.build_interval());
        assert!(Difficulty::Normal.build_interval() > Difficulty::Hard.build_interval());
        assert!(Difficulty::Easy.wave_interval() > Difficulty::Hard.wave_interval());
        assert!(Difficulty::Easy.first_wave_tick() > Difficulty::Hard.first_wave_tick());
    }
}
