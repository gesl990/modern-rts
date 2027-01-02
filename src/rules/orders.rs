//! Networked player commands (`Cmd`) and per-unit state machine orders (`Order`).
//! Selection is intentionally NOT part of `Cmd` (local-only state, like classic RTS lockstep).

use serde::{Deserialize, Serialize};

use super::defs::{BuildingKind, UnitKind};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Cmd {
    Move { units: Vec<u32>, x: i32, z: i32, attack_move: bool },
    Attack { units: Vec<u32>, target: u32 },
    AttackGround { units: Vec<u32>, x: i32, z: i32 },
    Stop { units: Vec<u32> },
    Hold { units: Vec<u32> },
    DeployMcv { units: Vec<u32> },
    PlaceBuilding { kind: BuildingKind, x: i32, z: i32 },
    QueueUnit { unit: UnitKind },
    CancelQueue { building_id: u32, slot: u32 },
    SetRally { building_id: u32, x: i32, z: i32 },
    SellBuilding { building_id: u32 },
    RepairBuilding { building_id: u32 },
    /// Support power: 0 = EMP electromagnetic suppression pulse, 1 = high-altitude recon sweep.
    SupportPower { power: u8, x: i32, z: i32 },
    /// ProxyForce tunnel network: link two cells (at most 20 cells apart, 3 links per team, 200 supply).
    BuildTunnel { from_x: i32, from_z: i32, to_x: i32, to_z: i32 },
}

/// Per-unit behavior state machine. Waypoints are packed `(x << 8) | z` cell indices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Idle,
    Hold,
    Move { waypoints: Vec<u16>, goal_x: i32, goal_z: i32, attack_move: bool },
    Attack { target: u32, pursue: bool },
    AttackGround { x: i64, z: i64 },
    /// ProxyForce tunnel raiders: disappear into the tunnel network and surface at the exit cell.
    UseTunnel { exit_x: i32, exit_z: i32 },
}

pub fn pack_cell(x: i32, z: i32) -> u16 {
    (((x.clamp(0, 255)) as u16) << 8) | ((z.clamp(0, 255)) as u16)
}

pub fn unpack_cell(v: u16) -> (i32, i32) {
    ((v >> 8) as i32, (v & 0xff) as i32)
}

/// Shared context-sensitive order resolution used by both mouse right-click and
/// touch context tap. Priority: enemy target -> attack; attack modifier -> attack-move;
/// force ground strike -> bombardment; otherwise formation move.
pub fn context_cmd_for_click(
    selected: &[u32],
    target_enemy: Option<u32>,
    ground: (i32, i32),
    attack_mod: bool,
    force_ground: bool,
) -> Option<Cmd> {
    if selected.is_empty() {
        return None;
    }
    let mut ids = selected.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if force_ground {
        return Some(Cmd::AttackGround { units: ids, x: ground.0, z: ground.1 });
    }
    if let Some(t) = target_enemy {
        return Some(Cmd::Attack { units: ids, target: t });
    }
    if attack_mod {
        return Some(Cmd::Move { units: ids, x: ground.0, z: ground.1, attack_move: true });
    }
    Some(Cmd::Move { units: ids, x: ground.0, z: ground.1, attack_move: false })
}
