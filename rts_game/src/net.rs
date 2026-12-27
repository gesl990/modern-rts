//! Deterministic LAN lockstep over TCP.
//!
//! Both peers run the same fixed-point simulation. Each tick the host
//! collects its own scheduled commands and the client's input for that tick,
//! broadcasts the combined frame, and both sides apply it on the same tick.
//! Inputs are scheduled `INPUT_DELAY` ticks ahead so LAN latency never stalls
//! the simulation under normal conditions.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::game::{Cmd, GameClock, GameCommands, GamePhase, GameSettings, LocalCmds, LocalTeam};
use crate::model::Faction;
use crate::settings::{Difficulty, GameSpeed};

pub const INPUT_DELAY: u64 = 10;

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "t")]
enum NetMsg {
    Start {
        map_index: usize,
        host_faction: Faction,
        difficulty: Difficulty,
        speed: GameSpeed,
        delay: u64,
    },
    Ready,
    Input {
        tick: u64,
        cmds: Vec<Cmd>,
    },
    Frame {
        tick: u64,
        cmds: Vec<Cmd>,
    },
}

pub enum NetEvent {
    Listening(u16),
    Connected,
    Start {
        map_index: usize,
        host_faction: Faction,
        difficulty: Difficulty,
        speed: GameSpeed,
        delay: u64,
    },
    Input {
        tick: u64,
        cmds: Vec<Cmd>,
    },
    Frame {
        tick: u64,
        cmds: Vec<Cmd>,
    },
    Disconnected,
    Error(String),
}

#[derive(Resource, Default)]
pub struct NetStatus(pub String);

#[derive(Resource)]
pub struct NetSession {
    pub is_host: bool,
    pub local_team: u8,
    pub delay: u64,
    pub out_tx: Sender<String>,
    pub ev_rx: Mutex<Receiver<NetEvent>>,
    pub connected: bool,
    pub scheduled: HashMap<u64, Vec<Cmd>>,
    pub remote_inputs: HashMap<u64, Vec<Cmd>>,
    pub frames: HashMap<u64, Vec<Cmd>>,
    pub ready: bool,
    pub step_cmds: Vec<Cmd>,
    pub disconnected: bool,
}

impl NetSession {
    fn new(is_host: bool, delay: u64, out_tx: Sender<String>, ev_rx: Receiver<NetEvent>) -> Self {
        let mut frames = HashMap::new();
        if !is_host {
            for tick in 0..delay {
                frames.insert(tick, Vec::new());
            }
        }
        Self {
            is_host,
            local_team: if is_host { 0 } else { 1 },
            delay,
            out_tx,
            ev_rx: Mutex::new(ev_rx),
            connected: false,
            scheduled: HashMap::new(),
            remote_inputs: HashMap::new(),
            frames,
            ready: false,
            step_cmds: Vec::new(),
            disconnected: false,
        }
    }
}

pub fn start_host(settings: &GameSettings) -> NetSession {
    let (ev_tx, ev_rx) = mpsc::channel();
    let (out_tx, out_rx) = mpsc::channel::<String>();
    let stop = Arc::new(AtomicBool::new(false));
    let port = settings.lan_port;
    let start_msg = serde_json::to_string(&NetMsg::Start {
        map_index: settings.map_index,
        host_faction: settings.player_faction,
        difficulty: settings.difficulty,
        speed: settings.game_speed,
        delay: INPUT_DELAY,
    })
    .unwrap_or_default();
    thread::spawn(move || {
        let listener = match TcpListener::bind(("0.0.0.0", port)) {
            Ok(l) => l,
            Err(e) => {
                let _ = ev_tx.send(NetEvent::Error(format!("Cannot listen on port {port}: {e}")));
                return;
            }
        };
        let _ = listener.set_nonblocking(true);
        let _ = ev_tx.send(NetEvent::Listening(port));
        let mut accepted = None;
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    accepted = Some(stream);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(40));
                }
                Err(e) => {
                    let _ = ev_tx.send(NetEvent::Error(format!("Accept failed: {e}")));
                    return;
                }
            }
        }
        let Some(stream) = accepted else {
            return;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_nodelay(true);
        let Ok(mut write_half) = stream.try_clone() else {
            let _ = ev_tx.send(NetEvent::Error("Socket clone failed".into()));
            return;
        };
        if writeln!(write_half, "{start_msg}").is_err() || write_half.flush().is_err() {
            let _ = ev_tx.send(NetEvent::Error("Handshake write failed".into()));
            return;
        }
        thread::spawn(move || {
            while let Ok(line) = out_rx.recv() {
                if writeln!(write_half, "{line}").is_err() || write_half.flush().is_err() {
                    break;
                }
            }
        });
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            let Ok(msg) = serde_json::from_str::<NetMsg>(&line) else {
                continue;
            };
            match msg {
                NetMsg::Ready => {
                    let _ = ev_tx.send(NetEvent::Connected);
                }
                NetMsg::Input { tick, cmds } => {
                    let _ = ev_tx.send(NetEvent::Input { tick, cmds });
                }
                _ => {}
            }
        }
        let _ = ev_tx.send(NetEvent::Disconnected);
    });
    NetSession::new(true, INPUT_DELAY, out_tx, ev_rx)
}

pub fn start_join(settings: &GameSettings) -> NetSession {
    let (ev_tx, ev_rx) = mpsc::channel();
    let (out_tx, out_rx) = mpsc::channel::<String>();
    let addr_text = format!("{}:{}", settings.lan_address.trim(), settings.lan_port);
    thread::spawn(move || {
        let Ok(addr) = addr_text.parse::<SocketAddr>() else {
            let _ = ev_tx.send(NetEvent::Error(format!(
                "Invalid host address '{addr_text}' - use an IP such as 192.168.1.20"
            )));
            return;
        };
        let stream = match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
            Ok(s) => s,
            Err(e) => {
                let _ = ev_tx.send(NetEvent::Error(format!("Cannot connect to {addr}: {e}")));
                return;
            }
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_nodelay(true);
        let Ok(mut write_half) = stream.try_clone() else {
            let _ = ev_tx.send(NetEvent::Error("Socket clone failed".into()));
            return;
        };
        let mut reader = BufReader::new(stream);
        let mut first = String::new();
        if reader.read_line(&mut first).is_err() || first.is_empty() {
            let _ = ev_tx.send(NetEvent::Error("Host closed the connection".into()));
            return;
        }
        let Ok(NetMsg::Start {
            map_index,
            host_faction,
            difficulty,
            speed,
            delay,
        }) = serde_json::from_str::<NetMsg>(&first)
        else {
            let _ = ev_tx.send(NetEvent::Error("Unexpected handshake from host".into()));
            return;
        };
        let ready = serde_json::to_string(&NetMsg::Ready).unwrap_or_default();
        if writeln!(write_half, "{ready}").is_err() || write_half.flush().is_err() {
            let _ = ev_tx.send(NetEvent::Error("Handshake failed".into()));
            return;
        }
        let _ = ev_tx.send(NetEvent::Start {
            map_index,
            host_faction,
            difficulty,
            speed,
            delay,
        });
        thread::spawn(move || {
            while let Ok(line) = out_rx.recv() {
                if writeln!(write_half, "{line}").is_err() || write_half.flush().is_err() {
                    break;
                }
            }
        });
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            let Ok(msg) = serde_json::from_str::<NetMsg>(&line) else {
                continue;
            };
            if let NetMsg::Frame { tick, cmds } = msg {
                let _ = ev_tx.send(NetEvent::Frame { tick, cmds });
            }
        }
        let _ = ev_tx.send(NetEvent::Disconnected);
    });
    NetSession::new(false, INPUT_DELAY, out_tx, ev_rx)
}

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NetStatus>()
            .add_systems(OnEnter(GamePhase::MainMenu), cleanup_net_session)
            .add_systems(
                Update,
                net_menu_poll.run_if(in_state(GamePhase::MainMenu)),
            )
            .add_systems(
                FixedUpdate,
                net_fixed_system
                    .before(crate::game::SimSet)
                    .run_if(in_state(GamePhase::Playing)),
            )
            .add_systems(
                FixedUpdate,
                net_debug_log
                    .after(crate::game::SimSet)
                    .run_if(in_state(GamePhase::Playing)),
            );
    }
}

fn cleanup_net_session(mut commands: Commands, mut local: ResMut<LocalCmds>, mut team: ResMut<LocalTeam>) {
    commands.remove_resource::<NetSession>();
    local.cmds.clear();
    team.0 = 0;
}

fn net_menu_poll(
    mut commands: Commands,
    session: Option<ResMut<NetSession>>,
    mut settings: ResMut<GameSettings>,
    mut status: ResMut<NetStatus>,
    mut local_team: ResMut<LocalTeam>,
    mut next: ResMut<NextState<GamePhase>>,
) {
    let Some(mut net) = session else {
        return;
    };
    let mut events = Vec::new();
    while let Ok(ev) = net.ev_rx.lock().unwrap().try_recv() {
        events.push(ev);
    }
    let mut drop_session = false;
    for ev in events {
        match ev {
            NetEvent::Listening(port) => {
                status.0 = format!("Listening on TCP port {port} - waiting for opponent...");
            }
            NetEvent::Start {
                map_index,
                host_faction,
                difficulty,
                speed,
                delay,
            } => {
                settings.map_index = map_index % crate::model::MAPS.len();
                settings.player_faction = host_faction.other();
                settings.difficulty = difficulty;
                settings.game_speed = speed;
                net.delay = delay;
                net.local_team = 1;
                net.connected = true;
                local_team.0 = 1;
                status.0 = "Opponent found - deploying to battle".into();
                next.set(GamePhase::Playing);
            }
            NetEvent::Connected => {
                net.connected = true;
                net.local_team = 0;
                local_team.0 = 0;
                status.0 = "Opponent connected - deploying to battle".into();
                next.set(GamePhase::Playing);
            }
            NetEvent::Error(message) => {
                status.0 = message;
                drop_session = true;
            }
            NetEvent::Disconnected => {
                status.0 = "Connection closed".into();
                drop_session = true;
            }
            NetEvent::Input { .. } | NetEvent::Frame { .. } => {}
        }
    }
    if drop_session {
        commands.remove_resource::<NetSession>();
    }
}

fn net_fixed_system(
    session: Option<ResMut<NetSession>>,
    clock: Res<GameClock>,
    mut local: ResMut<LocalCmds>,
    mut cmds: ResMut<GameCommands>,
    mut status: ResMut<NetStatus>,
    mut next: ResMut<NextState<GamePhase>>,
) {
    let Some(mut net) = session else {
        cmds.cmds.append(&mut local.cmds);
        return;
    };
    let outcome = step_session(&mut net, clock.0, &mut local.cmds);
    if outcome.disconnected {
        status.0 = "Opponent disconnected".into();
        next.set(GamePhase::MainMenu);
        return;
    }
    if outcome.ready {
        cmds.cmds.extend(outcome.cmds);
    }
}

pub struct StepOutcome {
    pub ready: bool,
    pub cmds: Vec<Cmd>,
    pub disconnected: bool,
}

/// Advance one lockstep tick for `now`. Returns the commands both peers must
/// apply on this tick, or `ready = false` when the peer has to wait.
pub fn step_session(net: &mut NetSession, now: u64, local: &mut Vec<Cmd>) -> StepOutcome {
    let mut events = Vec::new();
    while let Ok(ev) = net.ev_rx.lock().unwrap().try_recv() {
        events.push(ev);
    }
    for ev in events {
        match ev {
            NetEvent::Input { tick, cmds } => {
                net.remote_inputs.insert(tick, cmds);
            }
            NetEvent::Frame { tick, cmds } => {
                net.frames.insert(tick, cmds);
            }
            NetEvent::Disconnected => {
                net.disconnected = true;
            }
            _ => {}
        }
    }
    if net.disconnected {
        return StepOutcome {
            ready: false,
            cmds: Vec::new(),
            disconnected: true,
        };
    }
    net.ready = false;
    net.step_cmds.clear();
    if net.is_host {
        let target = now + net.delay;
        if !local.is_empty() {
            net.scheduled
                .entry(target)
                .or_default()
                .append(local);
        }
        let mut due: Vec<u64> = net
            .remote_inputs
            .keys()
            .copied()
            .filter(|&tick| tick <= target)
            .collect();
        due.sort_unstable();
        for tick in due {
            if let Some(remote) = net.remote_inputs.remove(&tick) {
                let mut combined = net.scheduled.remove(&tick).unwrap_or_default();
                combined.extend(remote);
                if let Ok(msg) = serde_json::to_string(&NetMsg::Frame {
                    tick,
                    cmds: combined.clone(),
                }) {
                    let _ = net.out_tx.send(msg);
                }
                net.frames.insert(tick, combined);
            }
        }
        if now < net.delay {
            net.step_cmds = Vec::new();
            net.ready = true;
        } else if let Some(frame) = net.frames.remove(&now) {
            net.step_cmds = frame;
            net.ready = true;
        }
    } else {
        let batch = std::mem::take(local);
        if let Ok(msg) = serde_json::to_string(&NetMsg::Input {
            tick: now + net.delay,
            cmds: batch,
        }) {
            let _ = net.out_tx.send(msg);
        }
        if let Some(frame) = net.frames.remove(&now) {
            net.step_cmds = frame;
            net.ready = true;
        }
    }
    StepOutcome {
        ready: net.ready,
        cmds: std::mem::take(&mut net.step_cmds),
        disconnected: false,
    }
}

fn net_debug_log(
    clock: Res<GameClock>,
    economy: Res<crate::game::Economy>,
    actors: Query<&crate::game::Actor>,
    session: Option<Res<NetSession>>,
) {
    if std::env::var_os("RTS_NET_LOG").is_none() || clock.0 == 0 || clock.0 % 200 != 0 {
        return;
    }
    let role = session.map_or("solo", |net| if net.is_host { "host" } else { "client" });
    println!(
        "[net] role={role} tick={} credits={:?} actors={}",
        clock.0,
        economy.credits,
        actors.iter().count()
    );
}

/// Run condition for the simulation chain: in LAN mode the chain only steps
/// once the frame for the current tick is available.
pub fn net_can_step(session: Option<Res<NetSession>>) -> bool {
    session.map_or(true, |net| net.ready)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BuildingKind, ProducerKind, UnitKind};

    #[test]
    fn net_messages_roundtrip_as_json() {
        let msgs = vec![
            NetMsg::Start {
                map_index: 2,
                host_faction: Faction::RedForge,
                difficulty: Difficulty::Hard,
                speed: GameSpeed::Fast,
                delay: INPUT_DELAY,
            },
            NetMsg::Ready,
            NetMsg::Input {
                tick: 42,
                cmds: vec![
                    Cmd::Deploy { team: 0 },
                    Cmd::PlaceBuilding {
                        team: 1,
                        kind: BuildingKind::PowerPlant,
                        cell: (12, 20),
                    },
                    Cmd::Train {
                        team: 0,
                        unit: UnitKind::ExoSquad,
                    },
                    Cmd::Cancel {
                        team: 1,
                        producer: ProducerKind::Drone,
                        index: 2,
                    },
                    Cmd::Move {
                        team: 1,
                        units: vec![3, 7, 11],
                        cell: (30, 12),
                    },
                ],
            },
            NetMsg::Frame {
                tick: 43,
                cmds: vec![Cmd::Deploy { team: 1 }],
            },
        ];
        for msg in msgs {
            let text = serde_json::to_string(&msg).unwrap();
            let parsed: NetMsg = serde_json::from_str(&text).unwrap();
            assert_eq!(format!("{msg:?}"), format!("{parsed:?}"));
        }
    }

    #[test]
    fn lan_lockstep_delivers_same_frames_to_both_peers() {
        let port = {
            let probe = TcpListener::bind("127.0.0.1:0").unwrap();
            probe.local_addr().unwrap().port()
        };
        let mut host_settings = crate::settings::GameSettings::default();
        host_settings.server_mode = crate::settings::ServerMode::LanHost;
        host_settings.lan_port = port;
        let mut client_settings = crate::settings::GameSettings::default();
        client_settings.server_mode = crate::settings::ServerMode::LanJoin;
        client_settings.lan_address = "127.0.0.1".into();
        client_settings.lan_port = port;

        let mut host = start_host(&host_settings);
        let mut client = start_join(&client_settings);

        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut host_connected = false;
        let mut client_started = false;
        while (!host_connected || !client_started) && std::time::Instant::now() < deadline {
            while let Ok(ev) = host.ev_rx.lock().unwrap().try_recv() {
                if matches!(ev, NetEvent::Connected) {
                    host_connected = true;
                }
            }
            while let Ok(ev) = client.ev_rx.lock().unwrap().try_recv() {
                if let NetEvent::Start {
                    map_index,
                    host_faction,
                    ..
                } = ev
                {
                    assert_eq!(map_index, host_settings.map_index);
                    assert_eq!(host_faction, host_settings.player_faction);
                    client_started = true;
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(host_connected, "host should see the client ready");
        assert!(client_started, "client should receive the host start message");

        let mut host_tick = 0u64;
        let mut client_tick = 0u64;
        let mut host_log: Vec<(u64, String)> = Vec::new();
        let mut client_log: Vec<(u64, String)> = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while (host_tick < 30 || client_tick < 30) && std::time::Instant::now() < deadline {
            let mut local = if host_tick == 3 {
                vec![Cmd::Train {
                    team: 0,
                    unit: UnitKind::ExoSquad,
                }]
            } else {
                Vec::new()
            };
            let out = step_session(&mut host, host_tick, &mut local);
            if out.ready {
                host_log.push((host_tick, format!("{:?}", out.cmds)));
                host_tick += 1;
            }
            let mut local = if client_tick == 5 {
                vec![Cmd::Deploy { team: 1 }]
            } else {
                Vec::new()
            };
            let out = step_session(&mut client, client_tick, &mut local);
            if out.ready {
                client_log.push((client_tick, format!("{:?}", out.cmds)));
                client_tick += 1;
            }
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(host_tick, 30, "host should step every tick");
        assert_eq!(client_tick, 30, "client should step every tick");
        for tick in 0..30u64 {
            let h = host_log.iter().find(|(t, _)| *t == tick).unwrap();
            let c = client_log.iter().find(|(t, _)| *t == tick).unwrap();
            assert_eq!(h.1, c.1, "tick {tick} must apply identical commands on both peers");
        }
        let host_cmd_tick = host_log
            .iter()
            .find(|(_, cmds)| cmds.contains("ExoSquad"))
            .map(|(t, _)| *t);
        let client_cmd_tick = client_log
            .iter()
            .find(|(_, cmds)| cmds.contains("ExoSquad"))
            .map(|(t, _)| *t);
        assert_eq!(host_cmd_tick, Some(3 + INPUT_DELAY));
        assert_eq!(client_cmd_tick, Some(3 + INPUT_DELAY));
        let deploy_tick = client_log
            .iter()
            .find(|(_, cmds)| cmds.contains("Deploy"))
            .map(|(t, _)| *t);
        assert_eq!(deploy_tick, Some(5 + INPUT_DELAY));
    }
}
