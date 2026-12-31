//! Versioned single-player snapshots. Provider credentials are never part of a save.
use std::io::Read;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use crate::core::{MAP_H, MAP_W};
use crate::sim::{seats::MAX_SEATS, SimWorld};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub struct SaveFile<T> {
    version: u32,
    pub world: T,
    pub local_team: u8,
    pub fallback_ai: Vec<Option<u8>>,
    pub camera: [f32; 5],
}

fn path() -> PathBuf { crate::settings::config_dir().join("saves").join("quick.json") }

pub fn available() -> bool { path().is_file() }

pub fn save(world: &SimWorld, local_team: u8, fallback_ai: Vec<Option<u8>>, camera: [f32; 5]) -> Result<(), String> {
    let data = serde_json::to_vec(&SaveFile { version: VERSION, world, local_team, fallback_ai, camera })
        .map_err(|_| "无法整理存档数据".to_string())?;
    if data.len() as u64 > MAX_BYTES { return Err("存档超过大小限制".into()); }
    let path = path();
    let parent = path.parent().ok_or("存档目录不可用")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("无法创建存档目录：{e}"))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(|e| format!("无法写入存档：{e}"))?;
    std::fs::rename(tmp, path).map_err(|e| format!("无法完成存档：{e}"))
}

fn validate(file: &mut SaveFile<SimWorld>) -> bool {
    let w = &mut file.world;
    let n = w.players.len();
    let cells = MAP_W * MAP_H;
    file.version == VERSION && (2..=MAX_SEATS).contains(&n)
        && (file.local_team as usize) < n && file.fallback_ai.len() == n
        && file.fallback_ai.iter().all(|d| d.is_none_or(|v| v <= 2))
        && file.camera.iter().all(|v| v.is_finite())
        && w.teams.len() == n && w.teams.iter().all(|&t| (t as usize) < MAX_SEATS)
        && w.teams.iter().any(|&t| t != w.teams[0])
        && w.ai_difficulties.len() == n && w.spawn_positions.len() == n
        && w.grid.map_id < crate::core::grid::MAP_CATALOG.len()
        && w.grid.terrain.len() == cells && w.grid.ground_occ.len() == cells
        && w.grid.air_occ.len() == cells && w.grid.building_at.len() == cells
        && w.grid.terrain.iter().all(|&t| t <= 7)
        && w.units.iter().enumerate().all(|(i, u)| u.as_ref().is_none_or(|u| u.id as usize == i && (u.team as usize) < n))
        && w.buildings.iter().enumerate().all(|(i, b)| b.as_ref().is_none_or(|b| b.id as usize == i && (b.team as usize) < n))
        && w.lmrs.iter().flatten().all(|u| (u.team as usize) < n)
        && w.projectiles.iter().all(|p| (p.team as usize) < n)
        && w.fog.restore_buffers()
}

pub fn load() -> Result<SaveFile<SimWorld>, String> {
    let file = std::fs::File::open(path()).map_err(|_| "没有可读取的快速存档".to_string())?;
    let mut data = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut data).map_err(|_| "读取存档失败".to_string())?;
    if data.len() as u64 > MAX_BYTES { return Err("存档超过大小限制".into()); }
    let mut saved: SaveFile<SimWorld> = serde_json::from_slice(&data).map_err(|_| "存档格式无法识别".to_string())?;
    if !validate(&mut saved) { return Err("存档版本或数据不兼容".into()); }
    // External controllers are deliberately replaced with built-in AI on load.
    saved.world.ai_difficulties.clone_from_slice(&saved.fallback_ai);
    saved.world.events.clear();
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::MatchConfig;

    #[test]
    fn save_roundtrip_preserves_simulation() {
        let mut world = SimWorld::new(MatchConfig::default());
        for _ in 0..12 { world.step(&[]); }
        let file = SaveFile { version: VERSION, world: &world, local_team: 0,
            fallback_ai: world.ai_difficulties.clone(), camera: [1.0, 0.0, 1.0, 0.0, 24.0] };
        let bytes = serde_json::to_vec(&file).unwrap();
        let mut restored: SaveFile<SimWorld> = serde_json::from_slice(&bytes).unwrap();
        assert!(validate(&mut restored));
        assert_eq!(world.state_hash(), restored.world.state_hash());
        world.step(&[]);
        restored.world.step(&[]);
        assert_eq!(world.state_hash(), restored.world.state_hash());
    }
}
