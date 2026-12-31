//! Optional, asynchronous commanders for single-player matches.
//! Model responses are translated into ordinary player commands.
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use bevy::prelude::Resource;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::core::{MAP_H, MAP_W, SUB};
use crate::rules::defs::{is_mcv, BuildingKind, UnitKind};
use crate::rules::orders::Cmd;
use crate::sim::SimWorld;

const INTERVAL: Duration = Duration::from_secs(30);
const MAX_REQUESTS: u32 = 20;
const RESPONSE_LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Provider {
    #[default]
    Local,
    Qwen,
    DeepSeek,
    Compatible,
}

// Deliberately has no Debug or serialization implementation.
#[derive(Clone, Default)]
pub struct CommanderConfig {
    pub provider: Provider,
    pub endpoint: String,
    pub model: String,
    pub key: String,
}

impl CommanderConfig {
    pub fn cycle_provider(&mut self) {
        self.provider = match self.provider {
            Provider::Local => Provider::Qwen,
            Provider::Qwen => Provider::DeepSeek,
            Provider::DeepSeek => Provider::Compatible,
            Provider::Compatible => Provider::Local,
        };
        self.endpoint.clear();
        self.model.clear();
        self.key.clear();
        match self.provider {
            Provider::Qwen => self.model = "qwen-plus".into(),
            Provider::DeepSeek => {
                self.endpoint = "https://api.deepseek.com/chat/completions".into();
                self.model = "deepseek-chat".into();
            }
            _ => {}
        }
    }

    pub fn label(&self) -> &'static str {
        match self.provider {
            Provider::Local => "本地 AI",
            Provider::Qwen => "通义千问",
            Provider::DeepSeek => "DeepSeek",
            Provider::Compatible => "兼容接口",
        }
    }

    fn ready(&self) -> bool {
        self.provider != Provider::Local && self.endpoint.starts_with("https://")
            && !self.model.trim().is_empty() && !self.key.trim().is_empty()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    orders: Vec<PlanOrder>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum PlanOrder {
    Build { kind: BuildingKind, x: i32, z: i32 },
    Produce { kind: UnitKind },
    Move { units: Vec<u32>, x: i32, z: i32 },
    Hold { units: Vec<u32> },
    Engage { units: Vec<u32>, target: u32 },
    Deploy { units: Vec<u32> },
}

fn translate(plan: Plan, world: &SimWorld, team: u8) -> Vec<Cmd> {
    let faction = world.players[team as usize].faction;
    let valid_pos = |x: i32, z: i32| x >= 1 && z >= 1 && x < MAP_W as i32 - 1 && z < MAP_H as i32 - 1;
    let owned = |ids: Vec<u32>| {
        let mut ids: Vec<_> = ids.into_iter().take(32)
            .filter(|id| world.unit(*id).is_some_and(|u| u.team == team && u.hp > 0)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    plan.orders.into_iter().take(4).filter_map(|order| match order {
        PlanOrder::Build { kind, x, z } if valid_pos(x, z) && BuildingKind::for_faction(faction).contains(&kind) =>
            Some(Cmd::PlaceBuilding { kind, x, z }),
        PlanOrder::Produce { kind } if UnitKind::for_faction(faction).contains(&kind) =>
            Some(Cmd::QueueUnit { unit: kind }),
        PlanOrder::Move { units, x, z } if valid_pos(x, z) => {
            let units = owned(units);
            (!units.is_empty()).then_some(Cmd::Move { units, x, z, attack_move: false })
        }
        PlanOrder::Engage { units, target } => {
            let visible_enemy = world.unit(target).is_some_and(|u| !world.allied(u.team, team) && u.hp > 0 && world.unit_visible_to(u, team))
                || world.building(target).is_some_and(|b| !world.allied(b.team, team) && b.hp > 0 && world.building_visible_to(b, team));
            let units = owned(units);
            (visible_enemy && !units.is_empty()).then_some(Cmd::Attack { units, target })
        }
        PlanOrder::Deploy { units } => {
            let units: Vec<_> = owned(units).into_iter().filter(|id| world.unit(*id).is_some_and(|u| is_mcv(u.kind))).collect();
            (!units.is_empty()).then_some(Cmd::DeployMcv { units })
        }
        PlanOrder::Hold { units } => {
            let units = owned(units);
            (!units.is_empty()).then_some(Cmd::Hold { units })
        }
        _ => None,
    }).collect()
}

fn observation(world: &SimWorld, team: u8) -> Value {
    let player = &world.players[team as usize];
    let units: Vec<_> = world.units.iter().flatten()
        .filter(|u| u.hp > 0 && (u.team == team || world.unit_visible_to(u, team)))
        .take(100)
        .map(|u| json!({"id":u.id,"kind":u.kind,"team":u.team,"x":u.x / SUB,"z":u.z / SUB}))
        .collect();
    let buildings: Vec<_> = world.buildings.iter().flatten()
        .filter(|b| b.hp > 0 && (b.team == team || world.building_visible_to(b, team)))
        .take(100)
        .map(|b| json!({"id":b.id,"kind":b.kind,"team":b.team,"x":b.x,"z":b.z,"complete":b.completed(),"queue":b.queue.len()}))
        .collect();
    let buildable: Vec<_> = BuildingKind::for_faction(player.faction).iter()
        .map(|k| json!({"kind":k,"energy":k.def().cost_e,"compute":k.def().cost_c})).collect();
    let producible: Vec<_> = UnitKind::for_faction(player.faction).iter()
        .map(|k| json!({"kind":k,"energy":k.def().cost_e,"compute":k.def().cost_c})).collect();
    json!({"team":team,"tick":world.tick,"map_width":MAP_W,"map_height":MAP_H,
        "energy":player.energy,"compute":player.compute,"power_gen":player.power_gen,
        "power_load":player.power_load,"buildable":buildable,"producible":producible,
        "units":units,"buildings":buildings})
}

#[cfg(not(target_arch = "wasm32"))]
fn request(config: CommanderConfig, observation: Value) -> Result<Plan, ()> {
    use std::io::Read;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15)).build().map_err(|_| ())?;
    let instructions = r#"You control one fictional RTS seat. Return only JSON {"orders":[...]} with at most four orders.
Allowed forms: {"action":"build","kind":"BuildingKind","x":12,"z":12},
{"action":"produce","kind":"UnitKind"},{"action":"move","units":[1],"x":12,"z":12},
{"action":"hold","units":[1]},{"action":"engage","units":[1],"target":2},
{"action":"deploy","units":[1]}. Use exact kind names from the observation. Only move your own units.
Build near your base on free land. Prioritize power and production. Return an empty orders list if no action is appropriate."#;
    let body = json!({"model":config.model,"stream":false,"messages":[
        {"role":"system","content":instructions},
        {"role":"user","content":observation.to_string()}
    ]});
    let response = client.post(&config.endpoint).bearer_auth(&config.key).json(&body)
        .send().map_err(|_| ())?.error_for_status().map_err(|_| ())?;
    let mut bytes = Vec::new();
    response.take(RESPONSE_LIMIT + 1).read_to_end(&mut bytes).map_err(|_| ())?;
    if bytes.len() as u64 > RESPONSE_LIMIT { return Err(()); }
    let response: Value = serde_json::from_slice(&bytes).map_err(|_| ())?;
    let content = response.pointer("/choices/0/message/content").and_then(Value::as_str).ok_or(())?;
    serde_json::from_str(content).map_err(|_| ())
}

struct Controller {
    team: u8,
    difficulty: u8,
    config: CommanderConfig,
    next: Instant,
    last_success: Option<Instant>,
    requests: u32,
    pending: Option<Mutex<mpsc::Receiver<Result<Plan, ()>>>>,
}

#[derive(Resource, Default)]
pub struct CloudCommanders {
    controllers: Vec<Controller>,
}

impl CloudCommanders {
    pub fn new(configs: &[CommanderConfig], world: &SimWorld) -> Self {
        let mut controllers = Vec::new();
        if !cfg!(target_arch = "wasm32") {
            for (i, config) in configs.iter().enumerate() {
                let team = i + 1;
                if team >= world.players.len() || !config.ready() { continue; }
                if let Some(difficulty) = world.ai_difficulties[team] {
                    controllers.push(Controller { team: team as u8, difficulty, config: config.clone(),
                        next: Instant::now(), last_success: None, requests: 0, pending: None });
                }
            }
        }
        Self { controllers }
    }

    /// Called on the render thread. Networking runs outside the simulation.
    pub fn poll(&mut self, world: &mut SimWorld) -> Vec<(u8, Vec<Cmd>)> {
        let now = Instant::now();
        let mut batches = Vec::new();
        for c in &mut self.controllers {
            let team = c.team as usize;
            if world.players[team].defeated { continue; }
            let result = c.pending.as_ref().and_then(|r| {
                match r.lock().ok()?.try_recv() {
                    Ok(result) => Some(result),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => Some(Err(())),
                }
            });
            if let Some(result) = result {
                c.pending = None;
                match result {
                    Ok(plan) => {
                        let cmds = translate(plan, world, c.team);
                        if !cmds.is_empty() {
                            world.ai_difficulties[team] = None;
                            c.last_success = Some(now);
                            batches.push((c.team, cmds));
                        } else {
                            world.ai_difficulties[team] = Some(c.difficulty);
                            c.last_success = None;
                        }
                    }
                    Err(()) => {
                        world.ai_difficulties[team] = Some(c.difficulty);
                        c.last_success = None;
                    }
                }
            }
            if c.last_success.is_some_and(|t| now.duration_since(t) > INTERVAL * 3) {
                world.ai_difficulties[team] = Some(c.difficulty);
                c.last_success = None;
            }
            if c.pending.is_none() && now >= c.next {
                if c.requests >= MAX_REQUESTS {
                    world.ai_difficulties[team] = Some(c.difficulty);
                    continue;
                }
                c.requests += 1;
                c.next = now + INTERVAL;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let snapshot = observation(world, c.team);
                    let config = c.config.clone();
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || { let _ = tx.send(request(config, snapshot)); });
                    c.pending = Some(Mutex::new(rx));
                }
            }
        }
        batches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::defs::Faction;
    use crate::sim::MatchConfig;

    fn world() -> SimWorld {
        SimWorld::new(MatchConfig {
            map_id: 0, factions: [Faction::HeavyBrigade, Faction::Swarm],
            ai_enabled: [false, true], difficulty: 1, seed: 42,
        })
    }

    #[test]
    fn commanders_reject_unknown_fields_and_actions() {
        assert!(serde_json::from_str::<Plan>(r#"{"orders":[{"action":"unknown"}]}"#).is_err());
        assert!(serde_json::from_str::<Plan>(r#"{"orders":[{"action":"hold","units":[],"extra":1}]}"#).is_err());
    }

    #[test]
    fn commanders_filter_invalid_orders_and_foreign_units() {
        let world = world();
        let foreign = world.units.iter().flatten().find(|u| u.team == 0).unwrap().id;
        let plan = serde_json::from_value(json!({"orders":[
            {"action":"move","units":[foreign],"x":5,"z":5},
            {"action":"build","kind":"EnergyPlant","x":-1,"z":3}
        ]})).unwrap();
        assert!(translate(plan, &world, 1).is_empty());
    }

    #[test]
    fn commanders_observation_obeys_fog() {
        let world = world();
        let snapshot = observation(&world, 1);
        for entry in snapshot["units"].as_array().unwrap() {
            let id = entry["id"].as_u64().unwrap() as u32;
            let unit = world.unit(id).unwrap();
            assert!(unit.team == 1 || world.unit_visible_to(unit, 1));
        }
        for entry in snapshot["buildings"].as_array().unwrap() {
            let id = entry["id"].as_u64().unwrap() as u32;
            let building = world.building(id).unwrap();
            assert!(building.team == 1 || world.building_visible_to(building, 1));
        }
    }
}
