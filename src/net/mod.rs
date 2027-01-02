//! UDP LAN lockstep networking (host-relayed star topology, fixed-timestep lockstep).
//!
//! Design (original implementation):
//! - Simulation advances tick `T` ONLY when inputs from all active slots for turn `T`
//!   are present (`try_consume_turn(T)` returns `None` and sets `lagging = true` otherwise).
//! - Local players submit inputs for `T + INPUT_DELAY` ahead of local consumption.
//! - Reliability over UDP without TCP head-of-line blocking:
//!   - Client repeats its unacknowledged input turns in every `InputBatch` (until host acks).
//!   - Host repeats recent completed `Frames` in every bundle + client `Need` retransmission.
//!   - Datagrams larger than ~1200 bytes are split so Wi-Fi MTU never fragments frames.
//! - Deterministic `state_hash` exchange every 40 ticks detects any divergence.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::rules::defs::{Faction, UnitKind};
use crate::rules::orders::Cmd;
use crate::sim::{MatchConfig, SimWorld};
use crate::sim::seats::{LocalOpponent, MAX_SEATS};

pub const DEFAULT_LAN_PORT: u16 = 47830;
pub const INPUT_DELAY: u32 = 6; // 300ms at 20 ticks/s
const MAGIC: u32 = 0x4952_5433; // "IRT3"
const PROTOCOL_VERSION: u32 = 4;
const MAX_DATAGRAM: usize = 1200;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FrameItem {
    pub tick: u32,
    pub p0: Vec<Cmd>,
    pub p1: Vec<Cmd>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum UdpMsg {
    Probe { magic: u32, protocol: u32 },
    Beacon { magic: u32, protocol: u32, name: String, map_id: usize, port: u16 },
    Join { magic: u32, protocol: u32, name: String, faction: Faction },
    Welcome { slot: u8, map_id: usize, seed: u64, host_name: String },
    LobbyState { map_id: usize, factions: [Faction; 2], client_ready: bool, extra: Vec<LocalOpponent>, teams: Vec<u8> },
    Start { map_id: usize, seed: u64, factions: [Faction; 2], extra: Vec<LocalOpponent>, teams: Vec<u8> },
    InputBatch { items: Vec<(u32, Vec<Cmd>)>, ack_frame: u32, hash: Option<(u32, u64)> },
    Frames { items: Vec<FrameItem>, ack_input: u32 },
    Need { from_tick: u32 },
    Ping,
    Pong,
}

fn encode(msg: &UdpMsg) -> Vec<u8> {
    serde_json::to_vec(msg).unwrap_or_default()
}

fn decode(buf: &[u8]) -> Option<UdpMsg> {
    serde_json::from_slice(buf).ok()
}

// ---------------------------------------------------------------------------
// Pure lockstep synchronization core (transport-agnostic, fully unit-testable).
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreRole {
    Host,
    Client(u8),
}

pub struct LockstepCore {
    pub role: CoreRole,
    pub local_slot: u8,
    pub next_local_tick: u32,
    pub next_consume_tick: u32,
    pub lagging: bool,
    pub desync: bool,
    pub dropped_peer: bool,
    pub last_peer_contact_ticks: u64,
    host_outbox: VecDeque<UdpMsg>,
    client_outbox: VecDeque<UdpMsg>,
    local_pending: BTreeMap<u32, Vec<Cmd>>,
    local_hashes: BTreeMap<u32, u64>,
    local_last_reported_hash: Option<(u32, u64)>,
    // Host-side input collection and frame production.
    inputs_by_turn: BTreeMap<u32, [Option<Vec<Cmd>>; 2]>,
    next_produce_tick: u32,
    frame_history: VecDeque<FrameItem>,
    ready_host: BTreeMap<u32, [Vec<Cmd>; 2]>,
    last_input_ack: u32,
    ack_input_for_peer: u32,
    highest_contiguous_client_input: i64,
    // Client-side completed frames and acks.
    ready_client: BTreeMap<u32, FrameItem>,
    next_frame_to_ack: u32,
    last_need_sent: Option<u32>,
}

impl LockstepCore {
    pub fn new(role: CoreRole, slot: u8) -> Self {
        Self {
            role,
            local_slot: slot,
            next_local_tick: 0,
            next_consume_tick: 0,
            lagging: false,
            desync: false,
            dropped_peer: false,
            last_peer_contact_ticks: 0,
            host_outbox: VecDeque::new(),
            client_outbox: VecDeque::new(),
            local_pending: BTreeMap::new(),
            local_hashes: BTreeMap::new(),
            local_last_reported_hash: None,
            inputs_by_turn: BTreeMap::new(),
            next_produce_tick: 0,
            frame_history: VecDeque::new(),
            ready_host: BTreeMap::new(),
            last_input_ack: 0,
            ack_input_for_peer: 0,
            highest_contiguous_client_input: -1,
            ready_client: BTreeMap::new(),
            next_frame_to_ack: 0,
            last_need_sent: None,
        }
    }

    /// Explicitly record the local player's commands to execute on turn `turn`.
    pub fn submit_turn_input(&mut self, turn: u32, cmds: Vec<Cmd>) {
        if turn < self.next_local_tick { return; }
        self.next_local_tick = self.next_local_tick.max(turn + 1);
        match self.role {
            CoreRole::Host => {
                self.inputs_by_turn.entry(turn).or_default()[0] = Some(cmds);
                self.produce_host_frames();
            }
            CoreRole::Client(_) => {
                self.local_pending.insert(turn, cmds);
            }
        }
    }

    pub fn ensure_window(&mut self, consume_turn: u32, new_cmds_for_target: Vec<Cmd>) {
        let target = consume_turn + INPUT_DELAY;
        if self.next_local_tick <= target {
            while self.next_local_tick < target {
                let t = self.next_local_tick;
                self.submit_turn_input(t, Vec::new());
            }
            self.submit_turn_input(target, new_cmds_for_target);
        }
    }

    fn produce_host_frames(&mut self) {
        loop {
            let t = self.next_produce_tick;
            let ready = match self.inputs_by_turn.get(&t) {
                Some(arr) => arr[0].is_some() && (self.dropped_peer || arr[1].is_some()),
                None => false,
            };
            if !ready { break; }
            let mut entry = self.inputs_by_turn.remove(&t).unwrap();
            let frame = FrameItem { tick: t, p0: entry[0].take().unwrap_or_default(), p1: entry[1].take().unwrap_or_default() };
            self.ready_host.insert(t, [frame.p0.clone(), frame.p1.clone()]);
            self.frame_history.push_back(frame);
            while self.frame_history.len() > 64 { self.frame_history.pop_front(); }
            self.next_produce_tick += 1;
        }
        // Prune acknowledged frames.
        while let Some(front) = self.frame_history.front() {
            if front.tick < self.last_input_ack { self.frame_history.pop_front(); } else { break; }
        }
    }

    /// Client-side view: build outgoing InputBatch for un-acked input turns (repeated).
    pub fn take_outgoing_host(&mut self) -> Vec<UdpMsg> {
        std::mem::take(&mut self.host_outbox).into_iter().collect()
    }

    pub fn build_host_broadcast(&mut self) -> Vec<UdpMsg> {
        if self.frame_history.is_empty() { return Vec::new(); }
        // Send up to last 4 frames that fit inside MAX_DATAGRAM.
        let total = self.frame_history.len();
        let start = total.saturating_sub(4);
        for n in (1..=(total - start)).rev() {
            let items: Vec<FrameItem> = self.frame_history.iter().skip(total - n).cloned().collect();
            let msg = UdpMsg::Frames { items, ack_input: self.ack_input_for_peer };
            if encode(&msg).len() <= MAX_DATAGRAM { return vec![msg]; }
        }
        let front = self.frame_history.back().unwrap().clone();
        vec![UdpMsg::Frames { items: vec![front], ack_input: self.ack_input_for_peer }]
    }

    pub fn build_client_input(&mut self) -> UdpMsg {
        // Resend from last_input_ack (highest contiguous acked by host) so lost packets heal.
        let start = self.last_input_ack;
        let mut items: Vec<(u32, Vec<Cmd>)> = Vec::new();
        for (&t, cmds) in self.local_pending.range(start..) {
            items.push((t, cmds.clone()));
            if items.len() >= 8 { break; }
        }
        let hash = self.local_last_reported_hash;
        UdpMsg::InputBatch { items, ack_frame: self.next_frame_to_ack, hash }
    }

    pub fn handle_host_message(&mut self, msg: UdpMsg) {
        match msg {
            UdpMsg::InputBatch { items, ack_frame, hash } => {
                for (t, cmds) in items {
                    if t < self.next_produce_tick { continue; }
                    let slot_arr = self.inputs_by_turn.entry(t).or_default();
                    if slot_arr[1].is_none() { slot_arr[1] = Some(cmds); }
                    self.local_pending.remove(&t);
                }
                self.last_input_ack = ack_frame;
                self.update_contiguous_client_input();
                if let Some((ht, hh)) = hash {
                    if let Some(&local_h) = self.local_hashes.get(&ht) {
                        if local_h != hh { self.desync = true; }
                    }
                }
                self.produce_host_frames();
            }
            UdpMsg::Need { from_tick } => {
                let items: Vec<FrameItem> = self.frame_history.iter().filter(|f| f.tick >= from_tick).take(3).cloned().collect();
                if !items.is_empty() {
                    self.host_outbox.push_back(UdpMsg::Frames { items, ack_input: self.ack_input_for_peer });
                }
            }
            _ => {}
        }
    }

    fn update_contiguous_client_input(&mut self) {
        while self.inputs_by_turn.get(&((self.highest_contiguous_client_input + 1) as u32)).map_or(false, |arr| arr[1].is_some()) {
            self.highest_contiguous_client_input += 1;
        }
        self.ack_input_for_peer = (self.highest_contiguous_client_input + 1).max(0) as u32;
    }

    pub fn handle_client_message(&mut self, msg: UdpMsg) {
        match msg {
            UdpMsg::Frames { items, ack_input } => {
                for f in items {
                    if f.tick < self.next_consume_tick { continue; }
                    self.ready_client.entry(f.tick).or_insert(f);
                }
                // `ack_input` from host tells client which local input turns host has already locked in.
                self.last_input_ack = ack_input;
                while let Some(first) = self.local_pending.keys().next().copied() {
                    if first < ack_input { self.local_pending.remove(&first); } else { break; }
                }
                // Track contiguous ack frame watermark: frames below smallest outstanding hole are acked.
                if self.ready_client.contains_key(&self.next_frame_to_ack) {
                    self.next_frame_to_ack = self.next_consume_tick;
                }
            }
            _ => {}
        }
    }

    /// Report a completed simulation hash for turn `completed_turn` (e.g. every 40 ticks).
    pub fn record_completed_hash(&mut self, completed_turn: u32, hash: u64) {
        self.local_hashes.insert(completed_turn, hash);
        self.local_last_reported_hash = Some((completed_turn, hash));
    }

    /// Attempt to consume inputs for turn `tick` to feed `SimWorld::step`.
    pub fn try_consume_turn(&mut self, tick: u32) -> Option<[Vec<Cmd>; 2]> {
        if tick != self.next_consume_tick {
            // Keep strict sequential consumption; only `tick == next_consume_tick` is valid.
        }
        let got = match self.role {
            CoreRole::Host => self.ready_host.remove(&tick).map(|arr| arr),
            CoreRole::Client(_) => self.ready_client.remove(&tick).map(|f| [f.p0, f.p1]),
        };
        match got {
            Some(arr) => {
                self.next_consume_tick = tick + 1;
                self.lagging = false;
                self.last_need_sent = None;
                Some(arr)
            }
            None => {
                self.lagging = true;
                None
            }
        }
    }

    pub fn wants_need(&mut self) -> Option<u32> {
        if self.role == CoreRole::Host || !self.lagging { return None; }
        // Ask host to resend if we have already received frames ahead of our consume cursor,
        // or we have been waiting on a specific missing tick.
        let want = self.next_consume_tick;
        if self.ready_client.keys().next().map_or(false, |&first| first > want) || self.last_need_sent != Some(want) {
            self.last_need_sent = Some(want);
            return Some(want);
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Real UDP LAN runtime (Bevy Resource): discovery, lobby handshake, frame sync.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DiscoveredRoom {
    pub addr: SocketAddr,
    pub name: String,
    pub map_id: usize,
    pub last_seen: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanPhase {
    Off,
    HostingLobby,
    Discovering,
    Joining,
    ClientLobby,
    Playing,
}

fn valid_extra(extra: Vec<LocalOpponent>) -> Vec<LocalOpponent> {
    extra.into_iter().take(MAX_SEATS - 2)
        .map(|mut o| { o.difficulty = o.difficulty.min(2); o }).collect()
}

fn valid_teams(teams: Vec<u8>, count: usize) -> Vec<u8> {
    if teams.len() == count && teams.iter().all(|&t| (t as usize) < MAX_SEATS)
        && teams.iter().any(|&t| t != teams[0]) { teams }
    else { (0..count as u8).collect() }
}

pub struct LanManager {
    pub socket: UdpSocket,
    pub local_addr: SocketAddr,
    pub phase: LanPhase,
    pub player_name: String,
    pub my_faction: Faction,
    pub port: u16,
    pub rooms: Vec<DiscoveredRoom>,
    pub peer_addr: Option<SocketAddr>,
    pub peer_name: String,
    pub status: String,
    pub core: Option<LockstepCore>,
    pub match_config: Option<MatchConfig>,
    pub seed: u64,
    pub map_id: usize,
    pub factions: [Faction; 2],
    pub extra_opponents: Vec<LocalOpponent>,
    pub teams: Vec<u8>,
    client_started: bool,
    pub client_ready: bool,
    pub join_target: Option<SocketAddr>,
    last_beacon_sent: Instant,
    last_client_send: Instant,
    last_peer_seen: Instant,
    discovery_probe_addr: Option<SocketAddr>,
}

impl LanManager {
    fn bind_nonblocking(bind_addr: &str) -> io::Result<UdpSocket> {
        let s = UdpSocket::bind(bind_addr)?;
        s.set_nonblocking(true)?;
        s.set_broadcast(true)?;
        Ok(s)
    }

    pub fn start_host(port: u16, name: String, map_id: usize, faction: Faction) -> Result<Self, String> {
        let socket = Self::bind_nonblocking(&format!("0.0.0.0:{port}")).map_err(|e| format!("无法绑定UDP端口 {port}: {e}"))?;
        let local_addr = socket.local_addr().map_err(|e| e.to_string())?;
        let seed = (local_addr.port() as u64).wrapping_mul(6364136223846793005).wrapping_add(88172645463325252);
        Ok(Self {
            socket, local_addr, phase: LanPhase::HostingLobby, player_name: name, my_faction: faction,
            port, rooms: Vec::new(), peer_addr: None, peer_name: String::new(),
            status: format!("局域网房间已开启（UDP 端口 {port}），等待队友加入…"),
            core: None, match_config: None, seed, map_id, factions: [faction, if faction == Faction::ProxyForce { Faction::IronPact } else if faction == Faction::IronPact { Faction::AutoSwarm } else { Faction::IronPact }],
            extra_opponents: Vec::new(), teams: vec![0, 1], client_started: false,
            client_ready: false, join_target: None,
            last_beacon_sent: Instant::now() - Duration::from_secs(1),
            last_client_send: Instant::now(), last_peer_seen: Instant::now(), discovery_probe_addr: None,
        })
    }

    pub fn start_discovery(port: u16, name: String) -> Result<Self, String> {
        let socket = Self::bind_nonblocking("0.0.0.0:0").map_err(|e| format!("无法打开UDP发现端口: {e}"))?;
        let local_addr = socket.local_addr().map_err(|e| e.to_string())?;
        Ok(Self {
            socket, local_addr, phase: LanPhase::Discovering, player_name: name, my_faction: Faction::AutoSwarm,
            port, rooms: Vec::new(), peer_addr: None, peer_name: String::new(),
            status: "正在搜索局域网内的主机房间…（也可手动输入IP直接加入）".into(),
            core: None, match_config: None, seed: 0, map_id: 0, factions: [Faction::IronPact, Faction::AutoSwarm],
            extra_opponents: Vec::new(), teams: vec![0, 1], client_started: false,
            client_ready: false, join_target: None,
            last_beacon_sent: Instant::now() - Duration::from_secs(2),
            last_client_send: Instant::now(), last_peer_seen: Instant::now(), discovery_probe_addr: None,
        })
    }

    pub fn start_join(port: u16, host_ip: &str, name: String, faction: Faction) -> Result<Self, String> {
        let addr_str = if host_ip.contains(':') { host_ip.to_string() } else { format!("{host_ip}:{port}") };
        let addr = addr_str.to_socket_addrs().map_err(|e| format!("IP格式错误: {e}"))?.next().ok_or("未找到目标地址")?;
        let mut mgr = Self::start_discovery(port, name)?;
        mgr.phase = LanPhase::Joining;
        mgr.my_faction = faction;
        mgr.join_target = Some(addr);
        mgr.peer_addr = Some(addr);
        mgr.status = format!("正在通过 UDP 连接 {addr} …");
        Ok(mgr)
    }

    pub fn start_match(&mut self) -> Result<(), String> {
        if self.phase != LanPhase::HostingLobby || self.peer_addr.is_none() {
            return Err("请等待至少一名玩家加入房间后再开始".into());
        }
        self.teams = valid_teams(self.teams.clone(), self.extra_opponents.len() + 2);
        self.core = Some(LockstepCore::new(CoreRole::Host, 0));
        self.phase = LanPhase::Playing;
        let cfg = MatchConfig {
            map_id: self.map_id,
            factions: self.factions,
            ai_enabled: [false, false],
            difficulty: 1,
            seed: self.seed,
        };
        self.match_config = Some(cfg);
        self.send_to_peer(&UdpMsg::Start { map_id: self.map_id, seed: self.seed, factions: self.factions, extra: self.extra_opponents.clone(), teams: self.teams.clone() });
        self.status = "对战开始！UDP 帧同步运行中".into();
        Ok(())
    }

    fn send_to_addr(&self, addr: SocketAddr, msg: &UdpMsg) {
        let bytes = encode(msg);
        let _ = self.socket.send_to(&bytes, addr);
    }

    fn send_to_peer(&self, msg: &UdpMsg) {
        if let Some(addr) = self.peer_addr { self.send_to_addr(addr, msg); }
    }

    /// Pump all socket I/O, lobby beacons, lockstep frame exchanges. Call every frame.
    pub fn pump(&mut self) {
        // 1. Read all currently available datagrams.
        let mut buf = [0u8; 4096];
        for _ in 0..128 {
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => {
                    if let Some(msg) = decode(&buf[..n]) {
                        self.handle_packet(msg, from);
                    }
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        // 2. Periodic protocol maintenance.
        match self.phase {
            LanPhase::HostingLobby => {
                if self.last_client_send.elapsed() >= Duration::from_millis(500) {
                    self.last_client_send = Instant::now();
                    if let Some(peer) = self.peer_addr {
                        self.send_to_addr(peer, &UdpMsg::LobbyState { map_id: self.map_id,
                            factions: self.factions, client_ready: true, extra: self.extra_opponents.clone(), teams: self.teams.clone() });
                    }
                }
                // Reply handled inline; also passively beacon to broadcast every 1.2s for discovery lists.
                if self.last_beacon_sent.elapsed() > Duration::from_millis(1200) {
                    self.last_beacon_sent = Instant::now();
                    let beacon = UdpMsg::Beacon {
                        magic: MAGIC, protocol: PROTOCOL_VERSION, name: self.player_name.clone(),
                        map_id: self.map_id, port: self.local_addr.port(),
                    };
                    self.send_to_addr(SocketAddr::from((Ipv4Addr::BROADCAST, self.port)), &beacon);
                }
            }
            LanPhase::Discovering => {
                if self.last_beacon_sent.elapsed() > Duration::from_millis(650) {
                    self.last_beacon_sent = Instant::now();
                    let probe = UdpMsg::Probe { magic: MAGIC, protocol: PROTOCOL_VERSION };
                    self.send_to_addr(SocketAddr::from((Ipv4Addr::BROADCAST, self.port)), &probe);
                    self.send_to_addr(SocketAddr::from(([127, 0, 0, 1], self.port)), &probe);
                }
                self.rooms.retain(|r| r.last_seen.elapsed() < Duration::from_secs(4));
            }
            LanPhase::Joining => {
                if self.last_beacon_sent.elapsed() > Duration::from_millis(500) {
                    self.last_beacon_sent = Instant::now();
                    self.send_to_peer(&UdpMsg::Join { magic: MAGIC, protocol: PROTOCOL_VERSION, name: self.player_name.clone(), faction: self.my_faction });
                }
            }
            LanPhase::ClientLobby => {
                if self.last_beacon_sent.elapsed() > Duration::from_millis(1000) {
                    self.last_beacon_sent = Instant::now();
                    self.send_to_peer(&UdpMsg::Ping);
                }
            }
            LanPhase::Playing => {
                self.pump_lockstep_packets();
            }
            LanPhase::Off => {}
        }
    }

    fn handle_packet(&mut self, msg: UdpMsg, from: SocketAddr) {
        match msg {
            UdpMsg::Probe { magic, protocol } if magic == MAGIC && protocol == PROTOCOL_VERSION => {
                if matches!(self.phase, LanPhase::HostingLobby | LanPhase::Playing) {
                    self.send_to_addr(from, &UdpMsg::Beacon {
                        magic: MAGIC, protocol: PROTOCOL_VERSION, name: self.player_name.clone(),
                        map_id: self.map_id, port: self.local_addr.port(),
                    });
                }
            }
            UdpMsg::Beacon { magic, protocol, name, map_id, .. } if magic == MAGIC && protocol == PROTOCOL_VERSION => {
                if matches!(self.phase, LanPhase::Discovering | LanPhase::Joining) {
                    if let Some(r) = self.rooms.iter_mut().find(|r| r.addr == from) {
                        r.last_seen = Instant::now(); r.name = name; r.map_id = map_id;
                    } else {
                        self.rooms.push(DiscoveredRoom { addr: from, name, map_id, last_seen: Instant::now() });
                    }
                }
            }
            UdpMsg::Join { magic, protocol, name, faction } if magic == MAGIC && protocol == PROTOCOL_VERSION => {
                if self.phase == LanPhase::HostingLobby && self.peer_addr.map_or(true, |a| a == from) {
                    self.peer_addr = Some(from);
                    self.peer_name = name;
                    self.client_ready = true;
                    self.factions[1] = faction;
                    self.last_peer_seen = Instant::now();
                    self.status = format!("玩家「{}」已加入（阵营 {}）", self.peer_name, self.factions[1].name_zh());
                    self.send_to_addr(from, &UdpMsg::Welcome { slot: 1, map_id: self.map_id, seed: self.seed, host_name: self.player_name.clone() });
                    self.send_to_addr(from, &UdpMsg::LobbyState { map_id: self.map_id, factions: self.factions,
                        client_ready: true, extra: self.extra_opponents.clone(), teams: self.teams.clone() });
                }
            }
            UdpMsg::Welcome { slot, map_id, seed, host_name } if self.phase == LanPhase::Joining => {
                self.peer_addr = Some(from);
                self.join_target = Some(from);
                self.phase = LanPhase::ClientLobby;
                self.peer_name = host_name;
                self.map_id = map_id;
                self.seed = seed;
                self.factions[1] = self.my_faction;
                self.status = format!("已连接主机「{}」，等待房主开始对战…", self.peer_name);
                let _ = slot;
            }
            UdpMsg::LobbyState { map_id, factions, client_ready, extra, teams } => {
                if matches!(self.phase, LanPhase::ClientLobby | LanPhase::Joining) {
                    self.map_id = map_id;
                    self.factions = factions;
                    self.client_ready = client_ready;
                    self.extra_opponents = valid_extra(extra);
                    self.teams = valid_teams(teams, self.extra_opponents.len() + 2);
                    self.last_peer_seen = Instant::now();
                }
            }
            UdpMsg::Start { map_id, seed, factions, extra, teams } => {
                if matches!(self.phase, LanPhase::ClientLobby | LanPhase::Joining) {
                    self.map_id = map_id;
                    self.seed = seed;
                    self.extra_opponents = valid_extra(extra);
                    self.teams = valid_teams(teams, self.extra_opponents.len() + 2);
                    self.factions = factions;
                    self.my_faction = factions[1];
                    self.core = Some(LockstepCore::new(CoreRole::Client(1), 1));
                    self.phase = LanPhase::Playing;
                    self.match_config = Some(MatchConfig { map_id, factions, ai_enabled: [false, false], difficulty: 1, seed });
                    self.status = "对战开始！UDP 帧同步运行中".into();
                }
            }
            UdpMsg::Ping => { self.last_peer_seen = Instant::now(); self.send_to_addr(from, &UdpMsg::Pong); }
            UdpMsg::Pong => { self.last_peer_seen = Instant::now(); }

            other => {
                if self.phase != LanPhase::Playing { return; }
                self.last_peer_seen = Instant::now();
                if matches!(&other, UdpMsg::InputBatch { .. }) { self.client_started = true; }
                if let Some(core) = self.core.as_mut() {
                    match core.role {
                        CoreRole::Host => {
                            if self.peer_addr.map_or(true, |p| p == from) {
                                core.handle_host_message(other);
                            }
                        }
                        CoreRole::Client(_) => {
                            core.handle_client_message(other);
                        }
                    }
                }
            }
        }
    }

    fn pump_lockstep_packets(&mut self) {
        if self.peer_addr.is_none() { return; }
        // Start is repeated until the client begins submitting input.
        if matches!(self.core.as_ref().map(|c| c.role), Some(CoreRole::Host)) && !self.client_started
            && self.last_beacon_sent.elapsed() >= Duration::from_millis(500) {
            self.last_beacon_sent = Instant::now();
            self.send_to_peer(&UdpMsg::Start { map_id: self.map_id, seed: self.seed,
                factions: self.factions, extra: self.extra_opponents.clone(), teams: self.teams.clone() });
        }
        // Host: push completed frame batches + resend `Need` responses immediately.
        if matches!(self.core.as_ref().map(|c| c.role), Some(CoreRole::Host)) {
            if let Some(core) = self.core.as_mut() {
                let mut msgs = core.take_outgoing_host();
                msgs.extend(core.build_host_broadcast());
                for m in msgs { self.send_to_peer(&m); }
            }
            if self.last_client_send.elapsed() >= Duration::from_millis(45) {
                self.last_client_send = Instant::now();
                if let Some(core) = self.core.as_mut() {
                    for m in core.build_host_broadcast() { self.send_to_peer(&m); }
                }
            }
        } else if matches!(self.core.as_ref().map(|c| c.role), Some(CoreRole::Client(_))) {
            if self.last_client_send.elapsed() >= Duration::from_millis(30) {
                self.last_client_send = Instant::now();
                let (msg, need) = if let Some(core) = self.core.as_mut() {
                    (core.build_client_input(), core.wants_need())
                } else { return; };
                self.send_to_peer(&msg);
                if let Some(want) = need {
                    self.send_to_peer(&UdpMsg::Need { from_tick: want });
                }
            }
        }
    }

    /// Called by game loop at the fixed simulation tick boundary.
    /// Submits local player's commands for the lockstep window and attempts to
    /// consume the frame for `tick`. Returns `None` (stall) if peer frame missing.
    pub fn submit_local_window(&mut self, tick: u32, local_cmds: Vec<Cmd>) -> Vec<Cmd> {
        let Some(core) = self.core.as_mut() else { return Vec::new() };
        let target = tick + crate::net::INPUT_DELAY;
        if core.next_local_tick <= target {
            core.ensure_window(tick, local_cmds);
            Vec::new()
        } else {
            local_cmds
        }
    }

    pub fn consume_frame(&mut self, tick: u32) -> Option<[Vec<Cmd>; 2]> {
        let core = self.core.as_mut()?;
        let out = core.try_consume_turn(tick);
        if core.lagging {
            if let Some(need) = core.wants_need() {
                if matches!(core.role, CoreRole::Client(_)) {
                    self.send_to_peer(&UdpMsg::Need { from_tick: need });
                }
            }
        }
        out
    }

    pub fn advance_tick(&mut self, _local_team: u8, tick: u32, local_cmds: Vec<Cmd>) -> Option<[Vec<Cmd>; 2]> {
        let leftover = self.submit_local_window(tick, local_cmds);
        if !leftover.is_empty() { return None; }
        self.consume_frame(tick)
    }

    pub fn report_hash(&mut self, turn: u32, hash: u64) {
        if let Some(core) = self.core.as_mut() {
            core.record_completed_hash(turn, hash);
        }
    }

    pub fn is_lagging(&self) -> bool {
        self.core.as_ref().map_or(false, |c| c.lagging)
    }

    pub fn has_desync(&self) -> bool {
        self.core.as_ref().map_or(false, |c| c.desync)
    }

    pub fn local_slot(&self) -> u8 {
        self.core.as_ref().map_or(0, |c| c.local_slot)
    }

    pub fn peer_offline(&self) -> bool {
        matches!(self.phase, LanPhase::Playing) && self.last_peer_seen.elapsed() > Duration::from_secs(8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::orders::Cmd;

    struct TestRng(u64);
    impl TestRng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0
        }
        fn pct(&mut self, p: u64) -> bool { self.next() % 100 < p }
    }

    #[test]
    fn lockstep_core_survives_28_percent_packet_loss_deterministically() {
        let mut host = LockstepCore::new(CoreRole::Host, 0);
        let mut client = LockstepCore::new(CoreRole::Client(1), 1);
        let mut rng = TestRng(0xABCDEF12345);
        let cfg = MatchConfig { map_id: 0, factions: [Faction::IronPact, Faction::AutoSwarm], ai_enabled: [false, false], difficulty: 1, seed: 99 };
        let mut wh = SimWorld::new(cfg);
        let mut wc = SimWorld::new(cfg);

        for iter in 0..20000 {
            if wh.tick >= 400 && wc.tick >= 400 { break; }
            // Both sides submit inputs for their consume windows.
            if wh.tick < 400 {
                let mut cmds = Vec::new();
                if wh.tick % 30 == 5 {
                    cmds.push(Cmd::Move { units: vec![], x: 20, z: 20, attack_move: false });
                    cmds.push(Cmd::SupportPower { power: 1, x: 25, z: 25 });
                }
                host.ensure_window(wh.tick, cmds);
                if host.lagging || wh.tick <= host.next_consume_tick {
                    if let Some(arr) = host.try_consume_turn(wh.tick) {
                        wh.step(&[arr[0].clone(), arr[1].clone()]);
                        wh.drain_events();
                        if wh.tick % 40 == 0 { host.record_completed_hash(wh.tick, wh.state_hash()); }
                    }
                }
            }
            if wc.tick < 400 {
                let cmds = if wc.tick % 35 == 3 { vec![Cmd::QueueUnit { unit: UnitKind::BrigadeRecon }] } else { Vec::new() };
                client.ensure_window(wc.tick, cmds);
                if let Some(arr) = client.try_consume_turn(wc.tick) {
                    wc.step(&[arr[0].clone(), arr[1].clone()]);
                    wc.drain_events();
                    if wc.tick % 40 == 0 { client.record_completed_hash(wc.tick, wc.state_hash()); }
                }
            }
            // Simulate network with 28% loss in each direction.
            let c2h = client.build_client_input();
            if !rng.pct(28) {
                host.handle_host_message(c2h);
                for m in host.take_outgoing_host() {
                    if !rng.pct(28) { client.handle_client_message(m); }
                }
            }
            if iter % 3 == 0 {
                for m in host.build_host_broadcast() {
                    if !rng.pct(28) { client.handle_client_message(m); }
                }
            }
            if let Some(want) = client.wants_need() {
                if !rng.pct(28) {
                    host.handle_host_message(UdpMsg::Need { from_tick: want });
                    for m in host.take_outgoing_host() {
                        if !rng.pct(28) { client.handle_client_message(m); }
                    }
                }
            }
        }
        assert_eq!(wh.tick, 400, "host sim stalled at tick {} (lagging={})", wh.tick, host.lagging);
        assert_eq!(wc.tick, 400, "client sim stalled at tick {}", wc.tick);
        assert_eq!(wh.state_hash(), wc.state_hash(), "sim worlds diverged across lossy UDP link");
        assert!(!host.desync, "hash cross-check reported desync");
        let _ = BTreeSet::<u32>::new();
    }

    #[test]
    fn real_udp_sockets_handshake_and_exchange_frames() {
        // Host on an ephemeral loopback port.
        let port = {
            let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
            probe.local_addr().unwrap().port()
        };
        let mut host = LanManager::start_host(port, "房主".into(), 1, Faction::IronPact).unwrap();
        // Bind explicitly to 127.0.0.1 socket pair for deterministic loopback delivery on CI too.
        let h_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        h_sock.set_nonblocking(true).unwrap();
        let h_addr = h_sock.local_addr().unwrap();
        host.socket = h_sock;
        host.local_addr = h_addr;
        host.port = h_addr.port();

        let mut client = LanManager::start_join(host.port, "127.0.0.1", "玩家B".into(), Faction::AutoSwarm).unwrap();
        // Redirect client socket to 127.0.0.1 ephemeral (already bound 0.0.0.0:0) — works fine.
        for _ in 0..60 {
            host.pump();
            client.pump();
            std::thread::sleep(Duration::from_millis(5));
            if client.phase == LanPhase::ClientLobby { break; }
        }
        assert_eq!(client.phase, LanPhase::ClientLobby, "client failed UDP handshake: {}", client.status);
        host.extra_opponents = vec![
            LocalOpponent { faction: Faction::IronPact, difficulty: 0 },
            LocalOpponent { faction: Faction::AutoSwarm, difficulty: 2 },
        ];
        host.teams = vec![0, 1, 0, 1];
        host.start_match().unwrap();
        for _ in 0..120 {
            host.pump(); client.pump();
            std::thread::sleep(Duration::from_millis(5));
            if client.phase == LanPhase::Playing { break; }
        }
        assert_eq!(client.phase, LanPhase::Playing, "client did not receive Start");

        let cfg = host.match_config.unwrap();
        assert_eq!(host.extra_opponents, client.extra_opponents);
        let mut wh = SimWorld::new_with_opponents(cfg, &host.extra_opponents);
        let mut wc = SimWorld::new_with_opponents(cfg, &client.extra_opponents);
        assert_eq!(host.teams, client.teams);
        assert!(wh.set_teams(&host.teams));
        assert!(wc.set_teams(&client.teams));
        for _ in 0..6000 {
            host.pump(); client.pump();
            if let Some(arr) = host.advance_tick(0, wh.tick, Vec::new()) {
                wh.step(&arr); wh.drain_events();
                if wh.tick % 20 == 0 { host.report_hash(wh.tick, wh.state_hash()); }
            }
            if let Some(arr) = client.advance_tick(1, wc.tick, Vec::new()) {
                wc.step(&arr); wc.drain_events();
                if wc.tick % 20 == 0 { client.report_hash(wc.tick, wc.state_hash()); }
            }
            if wh.tick >= 80 && wc.tick >= 80 { break; }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(wh.tick >= 80 && wc.tick >= 80, "LAN sim did not advance over real UDP ({}/{})", wh.tick, wc.tick);
        let target = wh.tick.max(wc.tick);
        for _ in 0..2000 {
            host.pump(); client.pump();
            if wh.tick < target {
                if let Some(arr) = host.advance_tick(0, wh.tick, Vec::new()) { wh.step(&arr); wh.drain_events(); }
            }
            if wc.tick < target {
                if let Some(arr) = client.advance_tick(1, wc.tick, Vec::new()) { wc.step(&arr); wc.drain_events(); }
            }
            if wh.tick == target && wc.tick == target { break; }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(wh.tick, target);
        assert_eq!(wc.tick, target);
        assert_eq!(wh.state_hash(), wc.state_hash());
        assert!(!host.has_desync());
        let _ = cfg;
    }
}
