//! Player settings persisted as JSON (config dir isolated via `RTS_CONFIG_DIR` for tests).

use std::path::PathBuf;

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

use crate::rules::defs::Faction;

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
pub struct GameSettings {
    pub lan_port: u16,
    pub lan_ip: String,
    pub difficulty: u8, // 0 简单, 1 标准, 2 困难
    pub my_faction: Faction,
    pub map_id: usize,
    pub volume: f32,
    /// 游戏速度档位：0=0.5倍, 1=正常, 2=1.5倍, 3=2倍（单机生效，局域网固定为1）
    pub game_speed: u8,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            lan_port: crate::net::DEFAULT_LAN_PORT,
            lan_ip: "127.0.0.1".into(),
            difficulty: 1,
            my_faction: Faction::HeavyBrigade,
            map_id: 0,
            volume: 0.65,
            game_speed: 1,
        }
    }
}

impl GameSettings {
    /// 将档位转换为实际速度倍数
    pub fn speed_multiplier(&self) -> f32 {
        match self.game_speed {
            0 => 0.5,
            2 => 1.5,
            3 => 2.0,
            _ => 1.0,
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("RTS_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".iron_frontier");
    }
    std::env::temp_dir().join("iron_frontier_cfg")
}

impl GameSettings {
    pub fn load() -> Self {
        let path = config_dir().join("settings.json");
        if let Ok(data) = std::fs::read_to_string(path) {
            if let Ok(s) = serde_json::from_str::<GameSettings>(&data) {
                return s;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(data) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("settings.json"), data);
        }
    }
}
