//! 全中文战术指挥界面：主菜单（3D 实景背景）、单人遭遇战、局域网大厅、战术 HUD（图标卡/队列/小地图/命令栏）。

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::assets::{BoldText, IconBank};
use crate::input::layout;
use crate::net::{LanManager, LanPhase, DEFAULT_LAN_PORT};
use crate::rules::defs::{hq_for_faction, BuildingKind, Faction, UnitKind, WeaponKind};
use crate::rules::orders::Cmd;
use crate::session::{
    AppPhase, BuildPlacement, CameraRig, GameSim, LanSessionResource, LocalSelection, MatchMode,
    OrderMode, PendingMatch, SelectionMode, SupportAim, MatchControls,
};
use crate::settings::GameSettings;
use crate::sim::seats::{LocalOpponent, MAX_SEATS};

const BG_DEEP: Color = Color::srgb(0.03, 0.05, 0.08);
const BG_PANEL: Color = Color::srgba(0.065, 0.095, 0.10, 0.94);
const BG_CARD: Color = Color::srgba(0.10, 0.15, 0.16, 0.96);
const BG_ACTIVE: Color = Color::srgba(0.12, 0.28, 0.27, 0.98);
const BORDER: Color = Color::srgba(0.24, 0.37, 0.37, 0.9);
const CYAN: Color = Color::srgb(0.35, 0.9, 1.0);
const AMBER: Color = Color::srgb(1.0, 0.72, 0.28);
const TEXT_MAIN: Color = Color::srgb(0.9, 0.95, 0.98);
const TEXT_DIM: Color = Color::srgb(0.6, 0.71, 0.8);
const RED_WARN: Color = Color::srgb(1.0, 0.36, 0.32);
const GREEN_OK: Color = Color::srgb(0.36, 0.95, 0.62);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuPage {
    Home,
    Single,
    Opponents,
    Commanders,
    Lan,
    Help,
    Settings,
}

#[derive(Resource, Clone)]
pub struct MenuState {
    pub page: MenuPage,
    pub faction: Faction,
    pub opponent_faction: Faction,
    pub extra_opponents: Vec<LocalOpponent>,
    pub teams: Vec<u8>,
    pub commanders: Vec<crate::commanders::CommanderConfig>,
    pub commander_seat: usize,
    pub commander_select_all: bool,
    pub commander_revision: u64,
    pub map_id: usize,
    pub difficulty: u8,
    pub port_str: String,
    pub ip_str: String,
    pub name_str: String,
    pub focus: Option<u8>,
    pub note: String,
    pub default_speed: u8,  // 0=0.5x, 1=1x, 2=1.5x, 3=2x
    pub volume_pct: u8,     // 0-100
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            page: MenuPage::Home,
            faction: Faction::IronPact,
            opponent_faction: Faction::AutoSwarm,
            extra_opponents: Vec::new(),
            teams: (0..MAX_SEATS as u8).collect(),
            commanders: vec![Default::default(); MAX_SEATS - 1],
            commander_seat: 0,
            commander_select_all: false,
            commander_revision: 0,
            map_id: 0,
            difficulty: 1,
            port_str: DEFAULT_LAN_PORT.to_string(),
            ip_str: "127.0.0.1".into(),
            name_str: "前线指挥官".into(),
            focus: None,
            note: String::new(),
            default_speed: 1,
            volume_pct: 65,
        }
    }
}

impl MenuState {
    pub fn port(&self) -> u16 { self.port_str.parse::<u16>().unwrap_or(DEFAULT_LAN_PORT) }
}

#[derive(Component)]
pub struct MenuRoot;

#[derive(Component)]
pub struct HudRoot;

#[derive(Component, Clone)]
pub enum UiAction {
    GoPage(MenuPage),
    PickFaction(Faction),
    PickOpponentFaction(Faction),
    PickMap(usize),
    PickDiff(u8),
    AddOpponent,
    RemoveOpponent(usize),
    ToggleOpponentFaction(usize),
    CycleOpponentDifficulty(usize),
    CycleTeam(usize),
    LanCycleTeam(usize),
    FocusField(u8),
    PickCommander(usize),
    CycleProvider,
    ClearCommanderField(u8),
    StartSingle,
    LanHost,
    LanDiscover,
    LanJoin,
    LanJoinRoom(usize),
    LanStartMatch,
    LanAddAi,
    LanRemoveAi(usize),
    LanToggleAiFaction(usize),
    LanCycleAiDifficulty(usize),
    LanDisconnect,
    BackToMenu,
    TogglePause,
    SetMatchSpeed(u8),
    QuickSave,
    QuickLoad,
    SetGameSpeed(u8),
    SetVolume(u8), // 0-100 整数，映射到 0.0-1.0
    SetHudTab(HudTab),
    SelectBuild(BuildingKind),
    SelectSkill(u8),
    QueueUnit(UnitKind),
    CancelSlot { building_id: u32, slot: usize },
    OrderStop,
    OrderHold,
    OrderAttackMove,
    OrderRally,
    OrderDeploy,
    OrderRepair,
    OrderSell,
    SelectAllArmy,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HudSlot {
    Energy, Compute, Power, Clock, Net, Tip,
    SkillEmp, SkillRecon,
    SelTitle, SelStats, SelState,
    GameOverTitle, GameOverSub, GameOverStats,
}

/// Local HUD navigation. Tab selection never enters the simulation.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudTab {
    #[default]
    Buildings,
    Production,
}

#[derive(Component, Clone, Copy)]
struct HudSection(HudTab);

#[derive(Component, Clone, Copy)]
struct HudTabButton(HudTab);

#[derive(Component, Clone, Copy)]
enum CardKey {
    Build(BuildingKind),
    Unit(UnitKind),
    Skill(u8),
}

#[derive(Component)]
struct SelIconImg;

#[derive(Component)]
struct QueueContainer;

#[derive(Component)]
struct GameOverPanel;

#[derive(Component)]
struct NoticeText;
#[derive(Component)]
struct NoticePanel;

#[derive(Resource, Default)]
struct BattleNotices {
    entries: std::collections::VecDeque<(String, f64)>,
}

impl BattleNotices {
    fn push(&mut self, message: &str, now: f64) {
        if self.entries.iter().any(|(m, expiry)| m == message && *expiry > now + 2.5) { return; }
        self.entries.push_back((message.to_string(), now + 4.0));
        while self.entries.len() > 3 { self.entries.pop_front(); }
    }
}

#[derive(SystemParam)]
struct UiContext<'w> {
    pending_match: Res<'w, PendingMatch>,
    rig: Res<'w, CameraRig>,
    notices: ResMut<'w, BattleNotices>,
    time: Res<'w, Time<bevy::time::Real>>,
}

#[derive(Component)]
struct PausePanel;
#[derive(Component)]
struct PauseStatus;

#[derive(Resource, Default)]
struct QueueCacheSig(u64);

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuState>()
            .init_resource::<QueueCacheSig>()
            .init_resource::<HudTab>()
            .init_resource::<BattleNotices>()
            .add_systems(OnEnter(AppPhase::Match), clear_battle_notices)
            .add_observer(on_ui_action)
            .add_systems(Startup, (spawn_ui_roots, init_menu_state_from_settings).chain())
            .add_systems(OnEnter(AppPhase::Menu), enter_menu_ui)
            .add_systems(OnExit(AppPhase::Menu), cleanup_menu_despawn)
            .add_systems(OnExit(AppPhase::Match), exit_hud_ui)
            .add_systems(Update, button_hover_feedback)
            .add_systems(Update, (menu_lan_pump, menu_text_field_input, commander_text_input, menu_rebuild_driver, watch_lan_auto_start).chain().run_if(in_state(AppPhase::Menu)))
            .add_systems(OnEnter(AppPhase::Match), enter_hud_ui)
            .add_systems(Update, update_battle_notices
                .after(crate::session::sim_step_system).run_if(in_state(AppPhase::Match)))
            .add_systems(Update, (update_hud_tab, update_hud_texts, update_hud_cards, update_queue_chips, update_sel_icon, minimap_click, match_controls_hotkeys, update_pause_panel).chain().run_if(in_state(AppPhase::Match)));
    }
}

// Preserve the selected state when the pointer leaves a menu button.
// HUD cards have their own affordability and selection feedback.
fn button_hover_feedback(
    mut buttons: Query<(&Hovered, &BackgroundColor, &mut BorderColor), (Changed<Hovered>, Without<CardKey>)>,
) {
    for (hovered, background, mut border) in &mut buttons {
        *border = BorderColor::all(if hovered.0 {
            CYAN
        } else if background.0 == BG_ACTIVE {
            CYAN
        } else {
            BORDER
        });
    }
}

fn spawn_ui_roots(mut commands: Commands) {
    commands.spawn((
        MenuRoot,
        Node { position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: percent(100.0), ..default() },
        GlobalZIndex(10),
    ));
    commands.spawn((
        HudRoot,
        Node { position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: percent(100.0), display: Display::None, ..default() },
        GlobalZIndex(5),
    ));
}

fn init_menu_state_from_settings(settings: Res<crate::settings::GameSettings>, mut ms: ResMut<MenuState>) {
    ms.default_speed = settings.game_speed.min(3);
    ms.volume_pct = (settings.volume * 100.0).round().clamp(0.0, 100.0) as u8;
    ms.map_id = settings.map_id;
    ms.difficulty = settings.difficulty;
}
fn enter_menu_ui(mut ms: ResMut<MenuState>) {
    ms.note.clear();
    ms.focus = None;
}

fn exit_hud_ui(
    mut commands: Commands,
    hud_roots: Query<Entity, With<HudRoot>>,
    mut qsig: ResMut<QueueCacheSig>,
) {
    qsig.0 = 0;
    for h in &hud_roots {
        commands.entity(h).despawn_related::<Children>();
        commands.entity(h).insert(Node { position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: percent(100.0), display: Display::None, ..default() });
    }
}

fn cleanup_menu_despawn(mut commands: Commands, roots: Query<Entity, With<MenuRoot>>) {
    for r in &roots {
        commands.entity(r).despawn_related::<Children>();
    }
}

fn menu_lan_pump(mut lan: Option<ResMut<LanSessionResource>>) {
    if let Some(ref mut l) = lan { l.0.pump(); }
}

fn key_to_char(k: KeyCode) -> Option<char> {
    Some(match k {
        KeyCode::Digit0 | KeyCode::Numpad0 => '0',
        KeyCode::Digit1 | KeyCode::Numpad1 => '1',
        KeyCode::Digit2 | KeyCode::Numpad2 => '2',
        KeyCode::Digit3 | KeyCode::Numpad3 => '3',
        KeyCode::Digit4 | KeyCode::Numpad4 => '4',
        KeyCode::Digit5 | KeyCode::Numpad5 => '5',
        KeyCode::Digit6 | KeyCode::Numpad6 => '6',
        KeyCode::Digit7 | KeyCode::Numpad7 => '7',
        KeyCode::Digit8 | KeyCode::Numpad8 => '8',
        KeyCode::Digit9 | KeyCode::Numpad9 => '9',
        KeyCode::Period | KeyCode::NumpadDecimal => '.',
        KeyCode::Minus | KeyCode::NumpadSubtract => '-',
        KeyCode::KeyA => 'a', KeyCode::KeyB => 'b', KeyCode::KeyC => 'c', KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e', KeyCode::KeyF => 'f', KeyCode::KeyG => 'g', KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i', KeyCode::KeyJ => 'j', KeyCode::KeyK => 'k', KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm', KeyCode::KeyN => 'n', KeyCode::KeyO => 'o', KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q', KeyCode::KeyR => 'r', KeyCode::KeyS => 's', KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u', KeyCode::KeyV => 'v', KeyCode::KeyW => 'w', KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y', KeyCode::KeyZ => 'z',
        _ => return None,
    })
}

fn menu_text_field_input(keys: Res<ButtonInput<KeyCode>>, mut ms: ResMut<MenuState>) {
    if ms.focus.is_none() { return; }
    for k in keys.get_just_pressed() {
        if *k == KeyCode::Enter || *k == KeyCode::Escape { ms.focus = None; break; }
        let target = match ms.focus {
            Some(1) => &mut ms.ip_str,
            Some(2) => &mut ms.port_str,
            Some(3) => &mut ms.name_str,
            _ => break,
        };
        if *k == KeyCode::Backspace { target.pop(); }
        else if let Some(c) = key_to_char(*k) {
            if target.chars().count() < 28 { target.push(c); }
        }
    }
}

fn menu_signature(ms: &MenuState, lan: Option<&LanSessionResource>) -> String {
    let mut s = format!("{:?}|{:?}|{:?}|{}|{}|{}|{}|{}|{:?}|{}|", ms.page, ms.faction, ms.opponent_faction, ms.map_id, ms.difficulty, ms.port_str, ms.ip_str, ms.name_str, ms.focus, ms.note);
    s.push_str(&format!("{:?}|{:?}|{}|{}|", ms.extra_opponents, ms.teams, ms.commander_seat, ms.commander_revision));
    if let Some(l) = lan {
        let m = &l.0;
        s.push_str(&format!("{:?}|{}|{}|{}|{}|{}|{:?}|", m.phase, m.status, m.peer_name, m.rooms.len(), m.client_ready, m.my_faction as u8, (&m.extra_opponents, &m.teams)));
        for r in &m.rooms { s.push_str(&format!("{};", r.addr)); }
    }
    s
}

fn menu_rebuild_driver(
    mut commands: Commands,
    ms: Res<MenuState>,
    lan: Option<Res<LanSessionResource>>,
    icons: Option<Res<IconBank>>,
    roots: Query<Entity, With<MenuRoot>>,
    mut last_sig: Local<String>,
) {
    let sig = menu_signature(&ms, lan.as_deref());
    if sig == *last_sig { return; }
    *last_sig = sig;
    let Ok(root) = roots.single() else { return };
    commands.entity(root).despawn_related::<Children>();
    let empty_icons = IconBank { map: std::collections::HashMap::new() };
    let ib = icons.as_deref().unwrap_or(&empty_icons);
    commands.entity(root).with_children(|p| build_menu_ui(p, &ms, lan.as_deref(), ib));
}

fn build_menu_ui(p: &mut ChildSpawnerCommands, ms: &MenuState, lan: Option<&LanSessionResource>, icons: &IconBank) {
    // Right side dim vignette so the 3D battlefield diorama remains visible on the right.
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: percent(100.0), ..default() },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.07, 0.35)),
        Pickable::IGNORE,
    ));
    // Top brand header
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(36.0), top: px(26.0), flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(16.0), ..default() },
    )).with_children(|top| {
        top.spawn((ImageNode::new(icons.get("logo")), Node { width: px(72.0), height: px(72.0), ..default() }));
        top.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2.0), ..default() }).with_children(|c| {
            c.spawn(bold_text("铁原前线：钢铁与算法", 34.0, TEXT_MAIN));
            c.spawn(text("IRON FRONTIER: STEEL & ALGORITHM  |  原创近未来 3D 战术战略对抗", 13.0, CYAN));
        });
    });

    // Left main panel card
    p.spawn((
        Node {
            position_type: PositionType::Absolute, left: px(36.0), top: px(120.0),
            width: px(560.0), height: px(730.0), flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(22.0)), border: UiRect::all(px(1.0)), row_gap: px(12.0), ..default()
        },
        BackgroundColor(BG_PANEL),
        BorderColor::all(BORDER),
    )).with_children(|panel| {
        // Page tabs
        panel.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), margin: UiRect::bottom(px(6.0)), ..default() }).with_children(|tabs| {
            for (label, page) in [("作战主页", MenuPage::Home), ("单人遭遇战", MenuPage::Single), ("局域网对战", MenuPage::Lan), ("战术手册", MenuPage::Help), ("设置", MenuPage::Settings)] {
                tabs.spawn(btn_base(UiAction::GoPage(page), 122.0, 38.0, ms.page == page)).with_child(text(label, 15.0, TEXT_MAIN));
            }
        });

        match ms.page {
            MenuPage::Home => page_home(panel, icons, ms),
            MenuPage::Single => page_single(panel, ms, icons),
            MenuPage::Opponents => page_opponents(panel, ms),
            MenuPage::Commanders => page_commanders(panel, ms),
            MenuPage::Lan => page_lan(panel, ms, lan, icons),
            MenuPage::Help => page_help(panel),
            MenuPage::Settings => page_settings(panel, ms),
        }
    });

    // Bottom-right live diorama caption card
    p.spawn((
        Node {
            position_type: PositionType::Absolute, right: px(32.0), bottom: px(28.0),
            width: px(460.0), flex_direction: FlexDirection::Column, padding: UiRect::all(px(14.0)),
            border: UiRect::all(px(1.0)), row_gap: px(4.0), ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.07, 0.12, 0.82)),
        BorderColor::all(BORDER),
    )).with_children(|b| {
        b.spawn(bold_text("实时 3D 战场实景 · 原创程序化 3D 装备模型（当前垂直切片阶段）", 15.0, CYAN));
        b.spawn(text("几何体拼装 MBT / 自行榴弹炮 / 激光防空 / 巡飞弹发射车 / 四旋翼集群 / 近防炮阵地，无任何原版红警素材。", 12.0, TEXT_DIM));
    });
}

fn page_home(p: &mut ChildSpawnerCommands, icons: &IconBank, ms: &MenuState) {
    if crate::saves::available() {
        p.spawn(btn_base(UiAction::QuickLoad, 240.0, 40.0, false))
            .with_child(text("继续快速存档", 15.0, CYAN));
    }
    if !ms.note.is_empty() {
        p.spawn(text(ms.note.clone(), 13.0, AMBER)).insert(Node { max_width: px(480.0), ..default() });
    }
    p.spawn(bold_text("五大核心现代战争机制", 19.0, CYAN));
    let feats = [
        "1. 低空侦察与巡飞弹蜂群：侦察机照亮战区，巡飞弹巡航待机后锁定目标饱和俯冲。",
        "2. 激光 / 近防炮 / 坦克主动防御分层反导：激光必中但受电力超载限制，近防炮不依赖电网。",
        "3. 电子战致盲干扰：电子战车与干扰机切断敌方数据链并致盲巡飞弹巡航索敌，EMP 瘫痪电路。",
        "4. 超视距火力引导：自行榴弹炮与火箭炮超出自身视野时，依靠侦察机或雷达站提供精确坐标引导。",
        "5. 能源 + 算力双资源：能源驱动重甲火炮与激光防御，算力驱动无人机集群与电子战，电力不足触发拉闸限电。",
    ];
    for f in feats {
        p.spawn(text(f, 14.0, TEXT_MAIN)).insert(Node { max_width: px(512.0), ..default() });
    }
    p.spawn(Node { height: px(6.0), ..default() });
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(12.0), ..default() }).with_children(|row| {
        for f in [Faction::IronPact, Faction::AutoSwarm, Faction::ProxyForce] {
            let badge = match f { Faction::IronPact => "f_0", Faction::AutoSwarm => "f_1", Faction::ProxyForce => "f_2" };
            let accent = match f {
                Faction::IronPact => Color::srgb(0.36, 0.66, 0.95),
                Faction::AutoSwarm => AMBER,
                Faction::ProxyForce => Color::srgb(0.91, 0.77, 0.28),
            };
            row.spawn(Node {
                width: px(248.0), flex_direction: FlexDirection::Column, padding: UiRect::all(px(12.0)),
                border: UiRect::all(px(1.0)), row_gap: px(6.0), ..default()
            }).insert(BackgroundColor(BG_CARD)).insert(BorderColor::all(accent)).with_children(|card| {
                card.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(8.0), ..default() }).with_children(|r| {
                    r.spawn((ImageNode::new(icons.get(badge)), Node { width: px(40.0), height: px(40.0), ..default() }));
                    r.spawn(bold_text(f.name_zh(), 15.0, accent));
                });
                card.spawn(text(f.doctrine_zh(), 12.0, TEXT_DIM));
            });
        }
    });
    p.spawn(Node { height: px(4.0), ..default() });
    p.spawn(btn_base(UiAction::GoPage(MenuPage::Single), 240.0, 44.0, true)).with_child(bold_text("立即进入单人遭遇战", 17.0, TEXT_MAIN));
    p.spawn(btn_base(UiAction::GoPage(MenuPage::Lan), 240.0, 40.0, false)).with_child(text("局域网联机对战 (UDP)", 15.0, CYAN));
}

fn page_single(p: &mut ChildSpawnerCommands, ms: &MenuState, icons: &IconBank) {
    p.spawn(bold_text("选择作战阵营（原创架空设定）", 17.0, CYAN));
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(10.0), ..default() }).with_children(|row| {
        for f in [Faction::IronPact, Faction::AutoSwarm, Faction::ProxyForce] {
            let active = ms.faction == f;
            let badge = match f { Faction::IronPact => "f_0", Faction::AutoSwarm => "f_1", Faction::ProxyForce => "f_2" };
            row.spawn(btn_base(UiAction::PickFaction(f), 248.0, 76.0, active)).with_children(|c| {
                c.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(8.0), ..default() }).with_children(|r| {
                    r.spawn((ImageNode::new(icons.get(badge)), Node { width: px(32.0), height: px(32.0), ..default() }));
                    r.spawn(bold_text(f.name_zh(), 15.0, TEXT_MAIN));
                });
                c.spawn(text(f.doctrine_zh(), 11.5, TEXT_DIM)).insert(Node { max_width: px(220.0), ..default() });
            });
        }
    });
    p.spawn(bold_text("作战地图（96×96 网格 · 双层占用 · 三桥跨河）", 17.0, CYAN));
    let maps = &crate::core::grid::MAP_CATALOG;
    p.spawn(Node {
        flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap,
        column_gap: px(8.0), row_gap: px(6.0), ..default()
    }).with_children(|row| {
        for &(id, name, _) in maps {
            row.spawn(btn_base(UiAction::PickMap(id), 164.0, 36.0, ms.map_id == id))
                .with_child(bold_text(name, 14.0, TEXT_MAIN));
        }
    });
    if let Some((_, _, desc)) = maps.iter().find(|(id, _, _)| *id == ms.map_id) {
        p.spawn(text(*desc, 12.0, TEXT_DIM));
    }
    // Preview the actual simulation terrain instead of a decorative map image.
    let grid = crate::core::grid::Grid::new(ms.map_id);
    p.spawn(Node {
        flex_direction: FlexDirection::Row, column_gap: px(12.0),
        align_items: AlignItems::Center, ..default()
    }).with_children(|row| {
        row.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1.0)), ..default()
            },
            BorderColor::all(BORDER),
        )).with_children(|map| {
            const SAMPLES: usize = 24;
            for z in 0..SAMPLES {
                map.spawn(Node { flex_direction: FlexDirection::Row, ..default() })
                    .with_children(|line| {
                        for x in 0..SAMPLES {
                            use crate::core::grid::Terrain;
                            let terrain = grid.get_terrain(
                                (x * crate::core::MAP_W / SAMPLES) as i32,
                                (z * crate::core::MAP_H / SAMPLES) as i32,
                            );
                            let color = match terrain {
                                Terrain::Plain => Color::srgb(0.42, 0.48, 0.32),
                                Terrain::Grass => Color::srgb(0.30, 0.43, 0.27),
                                Terrain::Road => Color::srgb(0.68, 0.63, 0.49),
                                Terrain::Rough => Color::srgb(0.48, 0.45, 0.34),
                                Terrain::Water => Color::srgb(0.17, 0.40, 0.51),
                                Terrain::Ridge => Color::srgb(0.35, 0.34, 0.32),
                                Terrain::Bridge => Color::srgb(0.78, 0.70, 0.53),
                                Terrain::Urban => Color::srgb(0.55, 0.55, 0.51),
                            };
                            let sx = x * crate::core::MAP_W / SAMPLES;
                            let sz = z * crate::core::MAP_H / SAMPLES;
                            let spawns = crate::sim::player_spawn_cells(ms.map_id);
                            let marked = spawns.iter().any(|&(cx, cz)| {
                                (cx as i32 - sx as i32).abs() < 2 && (cz as i32 - sz as i32).abs() < 2
                            });
                            line.spawn((
                                Node { width: px(6.0), height: px(6.0), ..default() },
                                BackgroundColor(if marked { CYAN } else { color }),
                            ));
                        }
                    });
            }
        });
        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4.0), ..default() })
            .with_children(|legend| {
                legend.spawn(bold_text("战区地形预览", 15.0, TEXT_MAIN));
                legend.spawn(text("蓝色标记 · 双方出生区", 12.0, CYAN));
                legend.spawn(text("水域 / 道路 / 高地 / 城区", 12.0, TEXT_DIM));
                legend.spawn(text("地形来自当前地图的模拟网格", 11.0, TEXT_DIM));
            });
    });
    p.spawn(bold_text("对手阵营", 17.0, CYAN));
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), ..default() }).with_children(|row| {
        for f in [Faction::IronPact, Faction::AutoSwarm, Faction::ProxyForce] {
            row.spawn(btn_base(UiAction::PickOpponentFaction(f), 164.0, 36.0, ms.opponent_faction == f))
                .with_child(text(f.name_zh(), 13.0, TEXT_MAIN));
        }
    });
    p.spawn(bold_text("AI 对手强度", 17.0, CYAN));
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), ..default() }).with_children(|row| {
        for (d, label) in [(0u8, "简单 · 后勤演练"), (1u8, "标准 · 实战对抗"), (2u8, "困难 · 钢铁洪流")] {
            row.spawn(btn_base(UiAction::PickDiff(d), 164.0, 40.0, ms.difficulty == d)).with_child(text(label, 13.0, TEXT_MAIN));
        }
    });
    p.spawn(btn_base(UiAction::GoPage(MenuPage::Opponents), 260.0, 38.0, false))
        .with_child(text(format!("配置额外人机 · 当前 {} 席", 2 + ms.extra_opponents.len()), 14.0, CYAN));
    p.spawn(text("阵营与地图选择将在开始后生效。", 12.0, TEXT_DIM));
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(10.0), margin: UiRect::top(px(4.0)), ..default() }).with_children(|row| {
        row.spawn(btn_base(UiAction::StartSingle, 250.0, 46.0, true)).with_child(bold_text("开始遭遇战部署", 18.0, TEXT_MAIN));
        row.spawn(text("单局目标：摧毁敌方总部主基地。AI 会在模拟内自主运营与发展。", 12.0, TEXT_DIM)).insert(Node { width: px(236.0), ..default() });
    });
}

fn page_opponents(p: &mut ChildSpawnerCommands, ms: &MenuState) {
    p.spawn(bold_text("单机人机席位", 20.0, CYAN));
    p.spawn(text("每个席位独立对抗。首个人机的阵营与难度在遭遇战页面设置。", 14.0, TEXT_DIM))
        .insert(Node { max_width: px(480.0), ..default() });
    p.spawn(bold_text(format!("当前 {} / {} 席", 2 + ms.extra_opponents.len(), MAX_SEATS), 16.0, TEXT_MAIN));
    p.spawn(text("玩家属于阵线 1。相同阵线的席位共享视野并共同获胜。", 13.0, TEXT_DIM));
    p.spawn(btn_base(UiAction::CycleTeam(1), 210.0, 32.0, false))
        .with_child(text(format!("人机 1 · 阵线 {}", ms.teams[1] + 1), 13.0, CYAN));
    for (i, opponent) in ms.extra_opponents.iter().enumerate() {
        p.spawn(Node {
            flex_direction: FlexDirection::Row, align_items: AlignItems::Center,
            column_gap: px(5.0), padding: UiRect::all(px(6.0)), ..default()
        }).insert(BackgroundColor(BG_CARD)).with_children(|row| {
            row.spawn(text(format!("人机 {}", i + 2), 13.0, TEXT_MAIN));
            row.spawn(btn_base(UiAction::ToggleOpponentFaction(i), 150.0, 36.0, false))
                .with_child(text(opponent.faction.name_zh(), 12.0, TEXT_MAIN));
            row.spawn(btn_base(UiAction::CycleTeam(i + 2), 70.0, 36.0, false))
                .with_child(text(format!("阵线 {}", ms.teams[i + 2] + 1), 12.0, CYAN));
            let label = ["简单", "标准", "困难"][opponent.difficulty.min(2) as usize];
            row.spawn(btn_base(UiAction::CycleOpponentDifficulty(i), 72.0, 36.0, false))
                .with_child(text(label, 12.0, CYAN));
            row.spawn(btn_base(UiAction::RemoveOpponent(i), 60.0, 36.0, false))
                .with_child(text("移除", 12.0, TEXT_DIM));
        });
    }
    if ms.extra_opponents.len() < MAX_SEATS - 2 {
        p.spawn(btn_base(UiAction::AddOpponent, 190.0, 40.0, false))
            .with_child(text("添加人机", 15.0, CYAN));
    }
    p.spawn(btn_base(UiAction::GoPage(MenuPage::Commanders), 220.0, 40.0, false))
        .with_child(text("配置各席 AI 模型", 15.0, CYAN));
    p.spawn(btn_base(UiAction::GoPage(MenuPage::Single), 190.0, 40.0, true))
        .with_child(text("返回遭遇战配置", 15.0, TEXT_MAIN));
}

fn page_commanders(p: &mut ChildSpawnerCommands, ms: &MenuState) {
    p.spawn(bold_text("人机模型控制台", 20.0, CYAN));
    p.spawn(text("按席位配置。密钥仅保留在本次运行内存中。启用后会向所选服务发送该席位可见的战场信息。", 14.0, TEXT_DIM))
        .insert(Node { max_width: px(480.0), ..default() });
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(6.0), ..default() }).with_children(|row| {
        for i in 0..=ms.extra_opponents.len() {
            row.spawn(btn_base(UiAction::PickCommander(i), 88.0, 36.0, ms.commander_seat == i))
                .with_child(text(format!("人机 {}", i + 1), 13.0, TEXT_MAIN));
        }
    });
    let config = &ms.commanders[ms.commander_seat];
    p.spawn(btn_base(UiAction::CycleProvider, 220.0, 38.0, true))
        .with_child(text(format!("服务 · {}  ›", config.label()), 14.0, CYAN));
    if config.provider != crate::commanders::Provider::Local {
        for (field, label, value) in [
            (4, "完整 Chat Completions 地址", config.endpoint.clone()),
            (5, "模型名称", config.model.clone()),
            (6, "API 密钥", "•".repeat(config.key.chars().count().min(48))),
        ] {
            text_input_box(p, field, label, &value, ms.focus == Some(field), 480.0);
        }
        p.spawn(text("点击字段编辑。桌面端支持 Ctrl/⌘ + A 全选、Ctrl/⌘ + V 粘贴。千问地址请填写百炼工作空间提供的完整接口地址。", 12.0, TEXT_DIM))
            .insert(Node { max_width: px(480.0), ..default() });
        for (field, label) in [(4, "清空地址"), (5, "清空模型"), (6, "删除密钥")] {
            p.spawn(btn_base(UiAction::ClearCommanderField(field), 130.0, 30.0, false))
                .with_child(text(label, 12.0, TEXT_DIM));
        }
        p.spawn(text("每席约 30 秒请求一次，每局最多 20 次。失败或额度用尽时自动使用本地 AI。接口可能产生费用。", 12.0, AMBER))
            .insert(Node { max_width: px(480.0), ..default() });
    }
    p.spawn(btn_base(UiAction::GoPage(MenuPage::Opponents), 190.0, 38.0, true))
        .with_child(text("返回人机席位", 14.0, TEXT_MAIN));
}

fn commander_text_input(
    mut events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    mut ms: ResMut<MenuState>,
) {
    use bevy::input::ButtonState;
    let modifier = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)
        || keys.pressed(KeyCode::SuperLeft) || keys.pressed(KeyCode::SuperRight);
    let Some(field @ 4..=6) = ms.focus else { for _ in events.read() {} return; };
    let seat = ms.commander_seat;
    let mut changed = false;
    for event in events.read() {
        if event.state != ButtonState::Pressed { continue; }
        if event.key_code == KeyCode::Enter || event.key_code == KeyCode::Escape {
            ms.focus = None;
            ms.commander_select_all = false;
            break;
        }
        if modifier && event.key_code == KeyCode::KeyA {
            ms.commander_select_all = true;
            continue;
        }
        let mut insert = String::new();
        if modifier && event.key_code == KeyCode::KeyV {
            #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(value) = clipboard.get_text() { insert = value; }
            }
        } else if !modifier {
            if let Some(value) = &event.text { insert.push_str(value); }
        }
        let insert: String = insert.chars().filter(|c| !c.is_control()).collect();
        if event.key_code != KeyCode::Backspace && insert.is_empty() { continue; }
        let select_all = ms.commander_select_all;
        ms.commander_select_all = false;
        let config = &mut ms.commanders[seat];
        let target = match field { 4 => &mut config.endpoint, 5 => &mut config.model, _ => &mut config.key };
        if select_all { target.clear(); }
        if event.key_code == KeyCode::Backspace {
            if !select_all { target.pop(); }
        } else {
            let limit: usize = if field == 4 { 512 } else if field == 5 { 100 } else { 512 };
            let remaining = limit.saturating_sub(target.chars().count());
            target.extend(insert.chars().take(remaining));
        }
        changed = true;
    }
    if changed { ms.commander_revision = ms.commander_revision.wrapping_add(1); }
}

fn text_input_box(p: &mut ChildSpawnerCommands, field_id: u8, label: &str, val: &str, focused: bool, w: f32) {
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(3.0), width: px(w), ..default() }).with_children(|col| {
        col.spawn(text(label, 12.0, TEXT_DIM));
        col.spawn(btn_base(UiAction::FocusField(field_id), w, 34.0, focused)).insert(Node { justify_content: JustifyContent::FlexStart, padding: UiRect::axes(px(10.0), px(0.0)), ..default() }).with_child(
            text(if focused { format!("{val}|") } else { val.to_string() }, 14.0, if focused { CYAN } else { TEXT_MAIN })
        );
    });
}

fn page_lan(p: &mut ChildSpawnerCommands, ms: &MenuState, lan: Option<&LanSessionResource>, icons: &IconBank) {
    p.spawn(bold_text("局域网 UDP 帧同步联机（固定输入延迟窗口 + 冗余重传 + 哈希校验）", 15.0, CYAN));
    if let Some(l) = lan {
        let m = &l.0;
        let in_room = matches!(m.phase, LanPhase::HostingLobby | LanPhase::ClientLobby | LanPhase::Joining);
        if in_room || m.phase == LanPhase::Discovering {
            p.spawn(text(format!("当前状态：{:?} · {}", m.phase, m.status), 13.0, TEXT_MAIN)).insert(Node { max_width: px(510.0), ..default() });
            p.spawn(text(format!("我方阵营：{}  本地地址：{}  对方玩家：{}", m.my_faction.name_zh(), m.local_addr, if m.peer_name.is_empty() { "尚未加入".into() } else { m.peer_name.clone() }), 13.0, CYAN));
            if m.phase == LanPhase::HostingLobby {
                p.spawn(text("相同阵线的席位共享视野并共同获胜。", 12.0, TEXT_DIM));
                for i in 0..2 {
                    p.spawn(btn_base(UiAction::LanCycleTeam(i), 180.0, 28.0, false))
                        .with_child(text(format!("玩家 {} · 阵线 {}", i + 1, m.teams[i] + 1), 12.0, CYAN));
                }
                for (i, opponent) in m.extra_opponents.iter().enumerate() {
                    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(5.0), ..default() }).with_children(|row| {
                        row.spawn(text(format!("人机 {}", i + 1), 13.0, TEXT_MAIN));
                        row.spawn(btn_base(UiAction::LanToggleAiFaction(i), 150.0, 30.0, false))
                            .with_child(text(opponent.faction.name_zh(), 12.0, CYAN));
                        row.spawn(btn_base(UiAction::LanCycleTeam(i + 2), 65.0, 30.0, false))
                            .with_child(text(format!("阵线 {}", m.teams[i + 2] + 1), 12.0, CYAN));
                        row.spawn(btn_base(UiAction::LanCycleAiDifficulty(i), 70.0, 30.0, false))
                            .with_child(text(["简单", "标准", "困难"][opponent.difficulty.min(2) as usize], 12.0, TEXT_MAIN));
                        row.spawn(btn_base(UiAction::LanRemoveAi(i), 60.0, 30.0, false))
                            .with_child(text("移除", 12.0, TEXT_DIM));
                    });
                }
                if m.extra_opponents.len() < MAX_SEATS - 2 {
                    p.spawn(btn_base(UiAction::LanAddAi, 180.0, 32.0, false))
                        .with_child(text("添加本地人机", 13.0, CYAN));
                }
                if m.peer_addr.is_some() {
                    p.spawn(btn_base(UiAction::LanStartMatch, 240.0, 44.0, true)).with_child(bold_text("对手已就绪 · 开始对局", 16.0, TEXT_MAIN));
                } else {
                    p.spawn(text("请通知局域网内好友点击「搜索并加入」，或在下方搜索房间列表点选加入。", 12.0, TEXT_DIM));
                }
            }
            if m.phase == LanPhase::ClientLobby {
                p.spawn(text(format!("已配置 {} 个额外本地人机", m.extra_opponents.len()), 13.0, CYAN));
                p.spawn(text(if m.client_ready { "已成功接入房主房间，等待房主点击开始对局…" } else { "正在握手同步…" }, 14.0, GREEN_OK));
            }
            if m.phase == LanPhase::Discovering && !m.rooms.is_empty() {
                p.spawn(bold_text("搜索到的局域网房间（点击直接加入）：", 13.0, AMBER));
                for (idx, r) in m.rooms.iter().take(4).enumerate() {
                    p.spawn(btn_base(UiAction::LanJoinRoom(idx), 500.0, 38.0, false)).with_child(
                        text(format!("房间：{}  |  地址 {}  |  地图 {}  （点击加入）", r.name, r.addr, r.map_id), 13.0, TEXT_MAIN)
                    );
                }
            }
            p.spawn(btn_base(UiAction::LanDisconnect, 200.0, 36.0, false)).with_child(text("断开并返回联机配置", 13.0, TEXT_MAIN));
            return;
        }
    }
    let _ = icons;
    p.spawn(text("提示：两台设备接入同一局域网，一台点「创建主机」，另一台点「搜索并加入」或输入主机 IP 加入。同一台电脑也可开两个窗口测试。", 12.0, TEXT_DIM)).insert(Node { max_width: px(510.0), ..default() });
    p.spawn(bold_text("房主地图", 14.0, CYAN));
    p.spawn(Node {
        flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap,
        column_gap: px(6.0), row_gap: px(4.0), ..default()
    }).with_children(|row| {
        for &(id, name, _) in &crate::core::grid::MAP_CATALOG {
            row.spawn(btn_base(UiAction::PickMap(id), 120.0, 30.0, ms.map_id == id))
                .with_child(text(name, 12.0, TEXT_MAIN));
        }
    });
    p.spawn(bold_text("我方联机阵营", 14.0, TEXT_MAIN));
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), ..default() }).with_children(|row| {
        for f in [Faction::IronPact, Faction::AutoSwarm, Faction::ProxyForce] {
            row.spawn(btn_base(UiAction::PickFaction(f), 246.0, 38.0, ms.faction == f)).with_child(text(f.name_zh(), 13.0, TEXT_MAIN));
        }
    });
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(12.0), ..default() }).with_children(|row| {
        text_input_box(row, 2, "UDP 端口号", &ms.port_str, ms.focus == Some(2), 140.0);
        text_input_box(row, 3, "玩家昵称（字母数字）", &ms.name_str, ms.focus == Some(3), 170.0);
    });
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(12.0), align_items: AlignItems::FlexEnd, ..default() }).with_children(|row| {
        text_input_box(row, 1, "目标主机 IP 地址", &ms.ip_str, ms.focus == Some(1), 240.0);
        row.spawn(btn_base(UiAction::LanHost, 128.0, 34.0, true)).with_child(text("创建主机", 14.0, TEXT_MAIN));
        row.spawn(btn_base(UiAction::LanDiscover, 128.0, 34.0, false)).with_child(text("搜索并加入", 14.0, CYAN));
    });
    p.spawn(btn_base(UiAction::LanJoin, 240.0, 40.0, false)).with_child(text("使用上方 IP 直接加入主机", 14.0, AMBER));
}

fn page_help(p: &mut ChildSpawnerCommands) {
    p.spawn(bold_text("操作指南与战术要点（键鼠 + 触控双适配）", 17.0, CYAN));
    let lines = [
        "【视角】WASD / 方向键平移，Q / E 旋转，滚轮缩放，鼠标中键拖拽平移。",
        "【选择与编队】左键点选或按住拖框多选，Shift 加选；Ctrl + 数字键 1-9 编组，数字键召回编队。",
        "【命令】右键地面移动（自动阵型展开），右键敌方单位或建筑攻击；选中部队按 A 进入攻击移动模式，左键点目标地执行。",
        "【常用热键】S 停止，H 驻守，D 或「展开基地车」按钮展开机动基地车（MCV）为总部，Esc 取消放置/瞄准或返回主菜单。",
        "【建造与生产】左侧选择建筑卡后左键在基地范围内放置；右侧点击单位图标卡安排生产（自动分配到对应厂房）。",
        "【战略支援】左侧下方「电磁脉冲」「侦察脉冲」卡：点击后瞄准目标区域释放。EMP 使敌方单位与防御塔瘫痪，侦察脉冲临时点亮战争迷雾。",
        "【触屏手势】单指轻点选择/确认放置/释放支援；单指滑动平移视角；双指捏合缩放并双指拖动平移；底部按钮下达攻击移动、停止、驻守与展开指令。",
        "【战术链】超视距火炮需要侦察机（侦察无人机）前出照亮目标才能精确齐射；激光阵地在电力拉闸或 EMP 时停火，近防炮始终可用。",
    ];
    for l in lines {
        p.spawn(text(l, 13.5, TEXT_MAIN)).insert(Node { max_width: px(508.0), margin: UiRect::bottom(px(3.0)), ..default() });
    }
}

fn page_settings(p: &mut ChildSpawnerCommands, ms: &MenuState) {
    p.spawn(bold_text("游戏设置", 19.0, CYAN));
    p.spawn(text("以下设置保存到本地配置文件，下次启动自动恢复。", 13.0, TEXT_DIM))
        .insert(Node { margin: UiRect::bottom(px(10.0)), ..default() });

    // ── 游戏速度 ──────────────────────────────────────────
    p.spawn(bold_text("默认游戏速度（单机有效，局域网固定为正常速度）", 15.0, TEXT_MAIN))
        .insert(Node { margin: UiRect::top(px(6.0)), ..default() });
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), margin: UiRect::bottom(px(14.0)), ..default() })
        .with_children(|row| {
            for (idx, label, hint) in [
                (0u8, "0.5 倍 · 慢速", "适合新手，有充足时间思考"),
                (1,   "正常 · 1 倍",   "标准游戏节奏（推荐）"),
                (2,   "1.5 倍 · 快速",  "适合熟练玩家"),
                (3,   "2 倍 · 极速",   "高强度快攻节奏"),
            ] {
                row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4.0), align_items: AlignItems::Center, ..default() })
                    .with_children(|col| {
                        col.spawn(btn_base(UiAction::SetGameSpeed(idx), 134.0, 40.0, ms.default_speed == idx))
                            .with_child(text(label, 13.5, TEXT_MAIN));
                        col.spawn(text(hint, 11.0, TEXT_DIM))
                            .insert(Node { max_width: px(134.0), ..default() });
                    });
            }
        });

    // ── 音量 ───────────────────────────────────────────────
    p.spawn(bold_text("主音量", 15.0, TEXT_MAIN))
        .insert(Node { margin: UiRect::top(px(4.0)), ..default() });
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), margin: UiRect::bottom(px(14.0)), align_items: AlignItems::Center, ..default() })
        .with_children(|row| {
            for (pct, label) in [(0u8, "静音"), (25, "25%"), (50, "50%"), (65, "65%"), (80, "80%"), (100, "100%")] {
                let vol_now = (ms.volume_pct as f32 / 100.0 * 100.0).round() as u8;
                let active = (vol_now as i32 - pct as i32).abs() <= 5;
                row.spawn(btn_base(UiAction::SetVolume(pct), 76.0, 36.0, active))
                    .with_child(text(label, 13.0, TEXT_MAIN));
            }
        });

    // ── 提示 ───────────────────────────────────────────────
    p.spawn(text("💡 提示：对局中也可在「对局菜单（P 键）」里即时调整当前局的速度（0.5 / 正常 / 2 倍）。", 13.0, TEXT_DIM))
        .insert(Node { max_width: px(540.0), ..default() });
}

// ---------------- HUD ----------------

fn enter_hud_ui(
    mut commands: Commands,
    icons: Option<Res<IconBank>>,
    menu_roots: Query<Entity, With<MenuRoot>>,
    hud_roots: Query<Entity, With<HudRoot>>,
    sim: Option<Res<GameSim>>,
    mini: Res<crate::view::MinimapTexture>,
    mut tab: ResMut<HudTab>,
) {
    *tab = HudTab::Buildings;
    for r in &menu_roots { commands.entity(r).despawn_related::<Children>(); }
    let Ok(hud) = hud_roots.single() else { return };
    commands.entity(hud).despawn_related::<Children>();
    commands.entity(hud).insert(Node {
        position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: percent(100.0),
        display: Display::Flex, flex_direction: FlexDirection::Row, ..default()
    });
    let Some(sim) = sim else { return };
    let faction = sim.world.players[sim.local_team as usize].faction;
    let fallback = std::collections::HashMap::new();
    let owned_empty = IconBank { map: fallback };
    let ib = icons.as_deref().unwrap_or(&owned_empty);

    commands.entity(hud).with_children(|root| {
        // Top resource & status bar
        root.spawn(Node {
            position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: px(layout::TOP_H),
            flex_direction: FlexDirection::Row, align_items: AlignItems::Center, padding: UiRect::axes(px(16.0), px(0.0)),
            column_gap: px(20.0), border: UiRect::bottom(px(1.0)), ..default()
        }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(BORDER)).with_children(|bar| {
            bar.spawn(bold_text(format!("{} 指挥部", faction.name_zh()), 14.0, match faction { Faction::IronPact => Color::srgb(0.45, 0.75, 1.0), Faction::AutoSwarm => AMBER, Faction::ProxyForce => Color::srgb(0.85, 0.75, 0.3) }));
            bar.spawn(text("能源 0 (+0/秒)", 15.0, TEXT_MAIN)).insert((HudSlot::Energy, BoldText));
            bar.spawn(text("算力 0 (+0/秒)", 15.0, TEXT_MAIN)).insert((HudSlot::Compute, BoldText));
            bar.spawn(text("电力 0 / 0", 14.0, GREEN_OK)).insert(HudSlot::Power);
            bar.spawn(text("00:00", 13.0, TEXT_DIM)).insert(HudSlot::Clock);
            bar.spawn(text("", 13.0, AMBER)).insert(HudSlot::Net);
            bar.spawn(Node { flex_grow: 1.0, ..default() });
            bar.spawn(btn_base(UiAction::TogglePause, 108.0, 32.0, false)).with_child(text("对局菜单", 13.0, TEXT_MAIN));
        });

        // Compact support controls remain separate from the production drawer.
        root.spawn(Node {
            position_type: PositionType::Absolute, left: px(10.0), top: px(layout::TOP_H + 8.0),
            width: px(layout::LEFT_W - 20.0), flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(8.0)), border: UiRect::all(px(1.0)), row_gap: px(6.0), ..default()
        }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(BORDER)).with_children(|left| {
            left.spawn(bold_text("战略支援", 14.0, AMBER));
            for (p_id, key, name) in [(0u8, "p_emp", "电磁脉冲 EMP"), (1u8, "p_recon", "侦察脉冲")] {
                left.spawn(btn_base(UiAction::SelectSkill(p_id), 194.0, 44.0, false)).insert(CardKey::Skill(p_id)).with_children(|row| {
                    row.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: px(8.0), ..default() }).with_children(|r| {
                        r.spawn((ImageNode::new(ib.get(key)), Node { width: px(32.0), height: px(32.0), ..default() }));
                        r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, ..default() }).with_children(|c| {
                            c.spawn(bold_text(name, 12.0, TEXT_MAIN));
                            c.spawn(text("就绪", 10.5, GREEN_OK)).insert(if p_id == 0 { HudSlot::SkillEmp } else { HudSlot::SkillRecon });
                        });
                    });
                });
            }
        });

        // Shared right drawer. Tabs keep the battlefield visible and preserve
        // the existing build/production actions and queue controls.
        root.spawn(Node {
            position_type: PositionType::Absolute, right: px(10.0), top: px(layout::TOP_H + 8.0),
            width: px(layout::RIGHT_W - 20.0), flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(8.0)), border: UiRect::all(px(1.0)), row_gap: px(8.0), ..default()
        }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(BORDER)).with_children(|right| {
            right.spawn(bold_text("基地管理", 15.0, CYAN));
            right.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(4.0), ..default() }).with_children(|row| {
                for (tab, label) in [(HudTab::Buildings, "建筑"), (HudTab::Production, "单位")] {
                    row.spawn(btn_base(UiAction::SetHudTab(tab), 118.0, 34.0, tab == HudTab::Buildings))
                        .insert(HudTabButton(tab)).with_child(bold_text(label, 14.0, TEXT_MAIN));
                }
            });
            right.spawn((HudSection(HudTab::Buildings), Node {
                display: Display::Flex, flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap,
                column_gap: px(4.0), row_gap: px(4.0), ..default()
            })).with_children(|g| {
                for &bk in &BuildingKind::for_faction(faction)[1..] {
                    let bd = bk.def();
                    g.spawn(btn_base(UiAction::SelectBuild(bk), 118.0, 70.0, false)).insert(CardKey::Build(bk)).with_children(|card| {
                        card.spawn((ImageNode::new(ib.building(bk)), Node { width: px(30.0), height: px(30.0), ..default() }));
                        card.spawn(text(format!("{} E{}", bd.short_zh, bd.cost_e), 11.0, TEXT_MAIN));
                        if bd.cost_c > 0 { card.spawn(text(format!("需算力 {}", bd.cost_c), 10.0, TEXT_DIM)); }
                    });
                }
            });
            right.spawn((HudSection(HudTab::Production), Node {
                display: Display::None, flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap,
                column_gap: px(4.0), row_gap: px(4.0), ..default()
            })).with_children(|g| {
                for &uk in UnitKind::for_faction(faction) {
                    let ud = uk.def();
                    g.spawn(btn_base(UiAction::QueueUnit(uk), 118.0, 70.0, false)).insert(CardKey::Unit(uk)).with_children(|card| {
                        card.spawn((ImageNode::new(ib.unit(uk)), Node { width: px(28.0), height: px(28.0), ..default() }));
                        card.spawn(bold_text(ud.short_zh, 12.0, TEXT_MAIN));
                        card.spawn(text(format!("E{} C{}", ud.cost_e, ud.cost_c), 10.0, TEXT_DIM));
                    });
                }
            });
            right.spawn(text("生产队列 · 点击条目取消", 12.0, TEXT_DIM));
            right.spawn((QueueContainer, Node { flex_direction: FlexDirection::Column, row_gap: px(4.0), max_height: px(210.0), overflow: Overflow::clip(), ..default() }));
        });

        // Bottom selection & command bar
        root.spawn(Node {
            position_type: PositionType::Absolute, left: px(layout::LEFT_W), right: px(layout::RIGHT_W), bottom: px(8.0),
            height: px(layout::BOTTOM_H - 16.0), flex_direction: FlexDirection::Row,
            padding: UiRect::all(px(10.0)), border: UiRect::all(px(1.0)), column_gap: px(12.0), align_items: AlignItems::Center, ..default()
        }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(BORDER)).with_children(|bottom| {
            bottom.spawn(Node {
                width: px(52.0), height: px(52.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)), ..default()
            }).insert(BackgroundColor(BG_CARD)).insert(BorderColor::all(BORDER)).with_children(|box_i| {
                box_i.spawn((SelIconImg, ImageNode::new(ib.get("logo")), Node { width: px(40.0), height: px(40.0), ..default() }));
            });
            bottom.spawn(Node { width: px(120.0), flex_direction: FlexDirection::Column, row_gap: px(3.0), ..default() }).with_children(|info| {
                info.spawn(bold_text("未选中单位", 14.5, TEXT_MAIN)).insert(HudSlot::SelTitle);
                info.spawn(text("", 12.0, TEXT_DIM)).insert(HudSlot::SelStats);
                info.spawn(text("", 11.5, AMBER)).insert(HudSlot::SelState);
            });
            bottom.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: px(3.0), row_gap: px(3.0), width: px(240.0), ..default() }).with_children(|cmds| {
                cmds.spawn(btn_base(UiAction::OrderAttackMove, 76.0, 27.0, false)).with_child(text("攻移(A)", 12.0, TEXT_MAIN));
                cmds.spawn(btn_base(UiAction::OrderStop, 76.0, 27.0, false)).with_child(text("停止(S)", 12.0, TEXT_MAIN));
                cmds.spawn(btn_base(UiAction::OrderHold, 76.0, 27.0, false)).with_child(text("驻守(H)", 12.0, TEXT_MAIN));
                cmds.spawn(btn_base(UiAction::OrderDeploy, 76.0, 27.0, false)).with_child(text("展开(D)", 11.5, AMBER));
                cmds.spawn(btn_base(UiAction::OrderRepair, 76.0, 27.0, false)).with_child(text("维修", 11.5, TEXT_MAIN));
                cmds.spawn(btn_base(UiAction::OrderRally, 76.0, 27.0, false)).with_child(text("集结点", 11.5, CYAN));
                cmds.spawn(btn_base(UiAction::OrderSell, 76.0, 27.0, false)).with_child(text("出售", 11.5, RED_WARN));
                cmds.spawn(btn_base(UiAction::SelectAllArmy, 76.0, 27.0, false)).with_child(text("全选兵", 11.5, CYAN));
            });
        });

        // Minimap panel bottom-left
        root.spawn(Node {
            position_type: PositionType::Absolute, left: px(10.0), bottom: px(8.0),
            width: px(196.0), height: px(174.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center,
            padding: UiRect::all(px(5.0)), border: UiRect::all(px(1.0)), row_gap: px(2.0), ..default()
        }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(BORDER)).with_children(|m| {
            m.spawn((ImageNode::new(mini.handle.clone()), Node { width: px(148.0), height: px(148.0), flex_shrink: 0.0, margin: UiRect::left(px(18.0)), ..default() }));
            m.spawn(text("左键跳视角 · 右键调兵", 10.0, TEXT_DIM)).insert(Node { flex_shrink: 0.0, ..default() });
        });

        // Tips line above bottom bar
        root.spawn(text("", 13.0, CYAN)).insert((
            HudSlot::Tip,
            Node { position_type: PositionType::Absolute, left: px(layout::LEFT_W + 14.0), bottom: px(layout::BOTTOM_H + 6.0), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.72)),
        ));

        root.spawn((
            PausePanel,
            Node {
                position_type: PositionType::Absolute, left: px(0.0), top: px(0.0),
                width: percent(100.0), height: percent(100.0),
                align_items: AlignItems::Center, justify_content: JustifyContent::Center,
                display: Display::None, ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.76)),
            GlobalZIndex(60),
        )).with_children(|overlay| {
            overlay.spawn(Node {
                width: px(460.0), flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center, padding: UiRect::all(px(26.0)),
                border: UiRect::all(px(2.0)), row_gap: px(14.0), ..default()
            }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(CYAN)).with_children(|card| {
                card.spawn(bold_text("对局菜单", 26.0, CYAN));
                card.spawn(text("", 15.0, TEXT_DIM)).insert(PauseStatus);
                card.spawn(Node { flex_direction: FlexDirection::Row, column_gap: px(8.0), ..default() }).with_children(|row| {
                    for (i, label) in [(0, "0.5 倍"), (1, "正常"), (2, "2 倍")] {
                        row.spawn(btn_base(UiAction::SetMatchSpeed(i), 112.0, 38.0, false))
                            .with_child(text(label, 14.0, TEXT_MAIN));
                    }
                });
                card.spawn(text("快捷操作", 15.0, CYAN));
                card.spawn(text("1–9 编队 · Ctrl + 数字保存编队 · 双击数字聚焦\nA 移动进攻 · S 停止 · H 守位 · D 展开基地车\nQ / E 旋转视角 · P 打开菜单", 13.0, TEXT_DIM))
                    .insert(Node { max_width: px(400.0), ..default() });
                card.spawn(btn_base(UiAction::QuickSave, 230.0, 38.0, false))
                    .with_child(text("保存快速存档", 14.0, CYAN));
                card.spawn(btn_base(UiAction::TogglePause, 230.0, 42.0, true))
                    .with_child(bold_text("继续对局", 17.0, TEXT_MAIN));
                card.spawn(btn_base(UiAction::BackToMenu, 230.0, 38.0, false))
                    .with_child(text("返回主菜单", 14.0, TEXT_DIM));
            });
        });

        root.spawn((
            Node {
                position_type: PositionType::Absolute, top: px(layout::TOP_H + 12.0),
                left: percent(35.0), width: px(370.0), padding: UiRect::all(px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.05, 0.07, 0.78)),
            Pickable::IGNORE,
            NoticePanel,
        )).with_children(|panel| { panel.spawn(text("", 14.0, AMBER)).insert(NoticeText); });

        // Game over overlay
        root.spawn((
            GameOverPanel,
            Node {
                position_type: PositionType::Absolute, left: px(0.0), top: px(0.0), width: percent(100.0), height: percent(100.0),
                align_items: AlignItems::Center, justify_content: JustifyContent::Center, display: Display::None, ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.78)),
            GlobalZIndex(40),
        )).with_children(|ov| {
            ov.spawn(Node {
                width: px(460.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center,
                padding: UiRect::all(px(28.0)), border: UiRect::all(px(2.0)), row_gap: px(14.0), ..default()
            }).insert(BackgroundColor(BG_PANEL)).insert(BorderColor::all(CYAN)).with_children(|card| {
                card.spawn(bold_text("", 34.0, CYAN)).insert(HudSlot::GameOverTitle);
                card.spawn(text("", 15.0, TEXT_DIM)).insert(HudSlot::GameOverSub);
                card.spawn(text("", 14.0, CYAN)).insert(HudSlot::GameOverStats);
                card.spawn(btn_base(UiAction::BackToMenu, 220.0, 44.0, true)).with_child(bold_text("返回主菜单", 16.0, TEXT_MAIN));
            });
        });
    });
}

fn update_hud_tab(
    tab: Res<HudTab>,
    mut sections: Query<(&HudSection, &mut Node)>,
    mut buttons: Query<(&HudTabButton, &mut BackgroundColor, &mut BorderColor)>,
) {
    if !tab.is_changed() { return; }
    for (section, mut node) in &mut sections {
        node.display = if section.0 == *tab { Display::Flex } else { Display::None };
    }
    for (button, mut bg, mut border) in &mut buttons {
        let active = button.0 == *tab;
        bg.0 = if active { BG_ACTIVE } else { BG_CARD };
        *border = BorderColor::all(if active { CYAN } else { BORDER });
    }
}

fn update_hud_texts(
    sim: Res<GameSim>,
    build: Res<BuildPlacement>,
    aim: Res<SupportAim>,
    mode: Res<OrderMode>,
    local_sel: Res<LocalSelection>,
    lan: Option<Res<LanSessionResource>>,
    mut q: Query<(&HudSlot, &mut Text, &mut TextColor)>,
    mut panels: Query<&mut Node, With<GameOverPanel>>,
) {
    let p = &sim.world.players[sim.local_team as usize];
    let mut texts: Vec<(HudSlot, String, Color)> = Vec::new();
    if p.faction == Faction::ProxyForce {
        texts.push((HudSlot::Energy, format!("补给 {} (+{:.1}/秒)", p.energy, p.income_e_milli as f32 / 1000.0), TEXT_MAIN));
        texts.push((HudSlot::Compute, "算力 —".into(), TEXT_MAIN));
    } else {
        texts.push((HudSlot::Energy, format!("能源 {} (+{:.1}/秒)", p.energy, p.income_e_milli as f32 / 1000.0), TEXT_MAIN));
        texts.push((HudSlot::Compute, format!("算力 {} (+{:.1}/秒)", p.compute, p.income_c_milli as f32 / 1000.0), TEXT_MAIN));
    }
    texts.push((HudSlot::Power, if p.brownout {
        format!("电力超载 {} / {} 拉闸限电中", p.power_load, p.power_gen)
    } else {
        format!("电力负载 {}/{}  电网正常", p.power_load, p.power_gen)
    }, if p.brownout { RED_WARN } else { GREEN_OK }));
    let secs = sim.world.tick / 20;
    texts.push((HudSlot::Clock, format!("{:02}:{:02}  第 {} 帧", secs / 60, secs % 60, sim.world.tick), TEXT_DIM));
    let net_str = if let Some(l) = &lan {
        if l.0.has_desync() { ("UDP 校验不同步！".into(), RED_WARN) }
        else if l.0.peer_offline() { ("对手离线".into(), RED_WARN) }
        else if l.0.is_lagging() { ("等待对手帧同步…".into(), AMBER) }
        else { (format!("UDP 帧同步正常 · 阵营槽 {}", l.0.local_slot()), GREEN_OK) }
    } else { ("单人离线模拟 · 20 帧/秒确定性锁步".into(), TEXT_DIM) };
    texts.push((HudSlot::Net, net_str.0, net_str.1));

    // Skill cooldown labels are folded into tip area to keep slot enum simple.
    let tip = if let Some(bk) = build.0 {
        format!("放置模式：{} — 在己方建筑半径内点击地面放置（绿色可建，红色受阻），右键取消", bk.def().name_zh)
    } else if let Some(s) = aim.0 {
        format!("瞄准模式：{} — 点击地图任意位置释放，右键取消", if s == 0 { "电磁脉冲 EMP" } else { "侦察脉冲" })
    } else if mode.0 == SelectionMode::Rally {
        "集结点模式：点击地图设置所选生产建筑的出兵位置，Esc 取消".into()
    } else if mode.0 == SelectionMode::AttackMove {
        "攻击移动模式：左键点击目标位置，部队沿途迎击敌军（Esc 取消）".into()
    } else {
        let emp_s = p.emp_cd / 20;
        let rec_s = p.recon_cd / 20;
        format!("EMP 冷却 {} 秒 · 侦察冷却 {} 秒  |  左键框选/右键指令/A 攻击移动/Ctrl+数字编队/WASD 移图", emp_s, rec_s)
    };
    texts.push((HudSlot::SkillEmp, if p.emp_cd == 0 { "就绪 · 点击释放".into() } else { format!("冷却中 {} 秒", p.emp_cd / 20) }, if p.emp_cd == 0 { GREEN_OK } else { TEXT_DIM }));
    texts.push((HudSlot::SkillRecon, if p.recon_cd == 0 { "就绪 · 点击释放".into() } else { format!("冷却中 {} 秒", p.recon_cd / 20) }, if p.recon_cd == 0 { GREEN_OK } else { TEXT_DIM }));
    texts.push((HudSlot::Tip, tip, if build.0.is_some() || aim.0.is_some() || mode.0 != SelectionMode::Normal { AMBER } else { TEXT_DIM }));

    // Selection summary
    let mut own_units = 0usize;
    let mut own_blds = 0usize;
    let mut sum_hp = 0i32;
    let mut sum_max = 0i32;
    let mut tags: Vec<&str> = Vec::new();
    let mut first_title = String::new();
    let mut single_hp = (0, 0);
    for &id in &local_sel.0 {
        if let Some(u) = sim.world.unit(id).filter(|u| u.hp > 0) {
            own_units += 1; sum_hp += u.hp; sum_max += u.kind.def().max_hp;
            if own_units == 1 { first_title = u.kind.def().name_zh.to_string(); single_hp = (u.hp, u.kind.def().max_hp); }
            if u.aps > 0 && !tags.contains(&"主动防御") { tags.push("APS防护"); }
            if u.jam_ticks > 0 && !tags.contains(&"受干扰") { tags.push("受干扰"); }
            if u.emp_ticks > 0 && !tags.contains(&"被瘫痪") { tags.push("EMP瘫痪"); }
        } else if let Some(b) = sim.world.building(id).filter(|b| b.hp > 0) {
            own_blds += 1; sum_hp += b.hp; sum_max += b.kind.def().max_hp;
            if own_blds == 1 && own_units == 0 { first_title = b.kind.def().name_zh.to_string(); single_hp = (b.hp, b.kind.def().max_hp); }
        }
    }
    let pct = if sum_max > 0 { (sum_hp as f32 * 100.0 / sum_max as f32) as i32 } else { 0 };
    if local_sel.0.is_empty() {
        texts.push((HudSlot::SelTitle, "未选中作战单位或建筑".into(), TEXT_MAIN));
        texts.push((HudSlot::SelStats, "左键点选或拖框圈选你的部队".into(), TEXT_DIM));
        texts.push((HudSlot::SelState, "提示：先造机动基地车或直接用基地车展开总部（若有 MCV）".into(), TEXT_DIM));
    } else if own_units + own_blds == 1 {
        texts.push((HudSlot::SelTitle, first_title, TEXT_MAIN));
        texts.push((HudSlot::SelStats, format!("耐久 {}/{} ({}%)", single_hp.0, single_hp.1, pct), TEXT_MAIN));
        texts.push((HudSlot::SelState, if tags.is_empty() { "状态良好 · 右键下达移动/攻击指令".into() } else { format!("状态：{}", tags.join("、")) }, if tags.is_empty() { GREEN_OK } else { AMBER }));
    } else {
        texts.push((HudSlot::SelTitle, format!("已选中 {} 个编队目标（地面 {} / 建筑 {}）", own_units + own_blds, own_units, own_blds), TEXT_MAIN));
        texts.push((HudSlot::SelStats, format!("编队总耐久 {}% · 右键地面阵型展开移动，右键敌军集火", pct), TEXT_MAIN));
        texts.push((HudSlot::SelState, if tags.is_empty() { "按 A 后点地进入攻击移动".into() } else { format!("警告：{}", tags.join("、")) }, if tags.is_empty() { CYAN } else { RED_WARN }));
    }

    // Game over
    let mut show_go = false;
    if let Some(w) = sim.world.winner {
        show_go = true;
        let win = sim.world.allied(w, sim.local_team);
        texts.push((HudSlot::GameOverTitle, if win { "任务达成 · 敌方总部覆灭".into() } else { "阵地失守 · 指挥部被摧毁".into() }, if win { GREEN_OK } else { RED_WARN }));
        texts.push((HudSlot::GameOverSub, format!("战役结束于 {} 分 {} 秒 · 共推演 {} 逻辑帧", secs / 60, secs % 60, sim.world.tick), TEXT_DIM));
    } else if sim.world.game_over {
        show_go = true;
        texts.push((HudSlot::GameOverTitle, "双方指挥部同归于尽 · 平局".into(), AMBER));
        texts.push((HudSlot::GameOverSub, "点击返回主菜单重新部署作战方案".into(), TEXT_DIM));
    }
    if show_go {
        let stats = &sim.world.players[sim.local_team as usize].stats;
        texts.push((HudSlot::GameOverStats, format!("生产单位 {} · 完工建筑 {}\n损失单位 {} · 损失建筑 {}",
            stats.units_produced, stats.buildings_completed, stats.units_lost, stats.buildings_lost), CYAN));
    }
    for (slot, mut text, mut col) in &mut q {
        if let Some((_, new_str, c)) = texts.iter().find(|(s, _, _)| s == slot) {
            if text.0 != *new_str { text.0 = new_str.clone(); }
            col.0 = *c;
        }
    }
    for mut node in &mut panels {
        node.display = if show_go { Display::Flex } else { Display::None };
    }
}

fn update_hud_cards(
    sim: Res<GameSim>,
    build: Res<BuildPlacement>,
    aim: Res<SupportAim>,
    mut q: Query<(&CardKey, &mut BackgroundColor, &mut BorderColor)>,
) {
    let p = &sim.world.players[sim.local_team as usize];
    for (key, mut bg, mut bc) in &mut q {
        match key {
            CardKey::Build(bk) => {
                let bd = bk.def();
                let affordable = p.energy >= bd.cost_e as i64 && p.compute >= bd.cost_c as i64;
                let req_ok = bd.requires.map_or(true, |r| sim.world.has_completed_building(sim.local_team, r));
                let active = build.0 == Some(*bk);
                bg.0 = if active { BG_ACTIVE } else if affordable && req_ok { BG_CARD } else { Color::srgba(0.05, 0.07, 0.1, 0.9) };
                *bc = BorderColor::all(if active { CYAN } else if affordable && req_ok { BORDER } else { Color::srgba(0.5, 0.25, 0.25, 0.8) });
            }
            CardKey::Unit(uk) => {
                let ud = uk.def();
                let has_prod = ud.producers.iter().any(|&pk| sim.world.has_completed_building(sim.local_team, pk));
                let affordable = p.energy >= ud.cost_e as i64 && p.compute >= ud.cost_c as i64;
                bg.0 = if has_prod && affordable { BG_CARD } else { Color::srgba(0.05, 0.07, 0.1, 0.9) };
                *bc = BorderColor::all(if has_prod && affordable { BORDER } else { Color::srgba(0.45, 0.3, 0.25, 0.8) });
            }
            CardKey::Skill(s) => {
                let active = aim.0 == Some(*s);
                let cd = if *s == 0 { p.emp_cd } else { p.recon_cd };
                bg.0 = if active { BG_ACTIVE } else { BG_CARD };
                *bc = BorderColor::all(if active { AMBER } else if cd == 0 { GREEN_OK } else { BORDER });
            }
        }
    }
}

fn update_queue_chips(
    sim: Res<GameSim>,
    icons: Option<Res<IconBank>>,
    mut sig: ResMut<QueueCacheSig>,
    containers: Query<Entity, With<QueueContainer>>,
    mut commands: Commands,
) {
    let Ok(c) = containers.single() else { return };
    let mut hash: u64 = 1469598103934665603;
    for b in sim.world.buildings.iter().flatten().filter(|b| b.team == sim.local_team && b.hp > 0 && !b.queue.is_empty()) {
        hash = hash.wrapping_mul(31).wrapping_add(b.id as u64);
        for it in &b.queue { hash = hash.wrapping_mul(31).wrapping_add(it.unit as u64); }
        // Bucket remaining into 10 steps so progress bars redraw at 10% intervals, not every tick.
        for it in &b.queue { hash = hash.wrapping_mul(7).wrapping_add(((it.total - it.remaining) * 10 / it.total.max(1)) as u64); }
    }
    if hash == sig.0 { return; }
    sig.0 = hash;
    commands.entity(c).despawn_related::<Children>();
    let Some(icons) = icons else { return };
    commands.entity(c).with_children(|parent| {
        let mut shown = 0;
        for b in sim.world.buildings.iter().flatten().filter(|b| b.team == sim.local_team && b.hp > 0 && !b.queue.is_empty()) {
            for (slot, it) in b.queue.iter().take(4).enumerate() {
                if shown >= 6 { break; }
                let pct = ((it.total - it.remaining) as f32 * 100.0 / it.total.max(1) as f32).clamp(4.0, 100.0);
                parent.spawn(btn_base(UiAction::CancelSlot { building_id: b.id, slot }, 244.0, 28.0, false)).insert(Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::FlexStart, padding: UiRect::axes(px(5.0), px(1.0)), ..default() }).with_children(|chip| {
                    chip.spawn((ImageNode::new(icons.unit(it.unit)), Node { width: px(22.0), height: px(22.0), ..default() }));
                    chip.spawn(text(format!("{} {:3}%", it.unit.def().short_zh, pct as i32), 11.0, TEXT_MAIN)).insert(Node { margin: UiRect::left(px(4.0)), ..default() });
                    chip.spawn(Node {
                        width: px(pct * 0.45), height: px(4.0), position_type: PositionType::Absolute, left: px(30.0), bottom: px(2.0), ..default()
                    }).insert(BackgroundColor(CYAN));
                });
                shown += 1;
            }
        }
    });
}

fn update_sel_icon(
    sim: Res<GameSim>,
    local_sel: Res<LocalSelection>,
    icons: Option<Res<IconBank>>,
    mut q: Query<&mut ImageNode, With<SelIconImg>>,
) {
    let (Ok(mut img), Some(icons)) = (q.single_mut(), icons) else { return };
    if !local_sel.is_changed() { return; }
    let new_handle = if let Some(&first) = local_sel.0.first() {
        if let Some(u) = sim.world.unit(first) { icons.unit(u.kind) }
        else if let Some(b) = sim.world.building(first) { icons.building(b.kind) }
        else { icons.get("logo") }
    } else { icons.get("logo") };
    img.image = new_handle;
}

fn minimap_click(
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    controls: Res<MatchControls>,
    sim: Res<GameSim>,
    selection: Res<LocalSelection>,
    mut rig: ResMut<CameraRig>,
    mut pending: ResMut<crate::session::PendingCmds>,
) {
    if controls.open { return; }
    let Ok(window) = windows.single() else { return };
    let Some(pos) = window.cursor_position() else { return };
    let wh = window.height();
    // Minimap image rect: left 15, top = wh - 178, size 148.
    let mx = pos.x - (10.0 + 5.0 + 18.0);
    let my = pos.y - (wh - 8.0 - 174.0 + 5.0);
    if mx < 0.0 || my < 0.0 || mx > 148.0 || my > 148.0 { return; }
    if mouse.just_pressed(MouseButton::Left) {
        let gx = mx / 148.0 * 72.0;
        let gz = my / 148.0 * 72.0;
        rig.target = Vec3::new(gx.clamp(2.0, 70.0), 0.0, gz.clamp(2.0, 70.0));
    } else if mouse.just_pressed(MouseButton::Right) {
        let own: Vec<u32> = selection.0.iter().copied().filter(|&id|
            sim.world.unit(id).is_some_and(|u| u.team == sim.local_team && u.hp > 0)).collect();
        if !own.is_empty() {
            crate::session::issue_group_move(&mut pending, &own, (mx / 148.0 * 72.0) as i32, (my / 148.0 * 72.0) as i32, false);
        }
    }
}

fn clear_battle_notices(mut notices: ResMut<BattleNotices>) {
    notices.entries.clear();
}

fn update_battle_notices(
    time: Res<Time<bevy::time::Real>>,
    events: Res<crate::session::FrameSimEvents>,
    sim: Option<Res<GameSim>>,
    mut notices: ResMut<BattleNotices>,
    mut text_query: Query<&mut Text, With<NoticeText>>,
    mut panels: Query<&mut Node, With<NoticePanel>>,
) {
    let Some(sim) = sim else { return };
    let now = time.elapsed_secs_f64();
    notices.entries.retain(|(_, expiry)| *expiry > now);
    for event in &events.0 {
        use crate::sim::SimEvent;
        let message = match event {
            SimEvent::BuildingPlaced { team } if *team == sim.local_team => "建筑已部署",
            SimEvent::BuildingDone { team } if *team == sim.local_team => "建筑施工完成",
            SimEvent::UnitReady { team } if *team == sim.local_team => "单位生产完成",
            SimEvent::UnderAttack { team } if *team == sim.local_team => "基地受到攻击",
            SimEvent::EmpPulse { team, .. } if *team == sim.local_team => "支援技能已释放",
            SimEvent::ReconPulse { team, .. } if *team == sim.local_team => "侦察技能已释放",
            _ => continue,
        };
        notices.push(message, now);
    }
    let message = notices.entries.iter().map(|(m, _)| m.as_str()).collect::<Vec<_>>().join("\n");
    for mut panel in &mut panels {
        panel.display = if message.is_empty() { Display::None } else { Display::Flex };
    }
    for mut label in &mut text_query {
        if label.0 != message { label.0 = message.clone(); }
    }
}

fn match_controls_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut controls: ResMut<MatchControls>,
    mut build: ResMut<BuildPlacement>,
    mut aim: ResMut<SupportAim>,
    mut mode: ResMut<OrderMode>,
    sim: Option<Res<GameSim>>,
) {
    if sim.as_ref().is_some_and(|s| s.world.game_over) { controls.open = false; return; }
    if keys.just_pressed(KeyCode::Escape) {
        if !controls.open && build.0.is_some() { build.0 = None; return; }
        if !controls.open && aim.0.is_some() { aim.0 = None; return; }
        if !controls.open && mode.0 != SelectionMode::Normal {
            mode.0 = SelectionMode::Normal; return;
        }
        controls.open = !controls.open;
        controls.message.clear();
    } else if keys.just_pressed(KeyCode::KeyP) {
        controls.open = !controls.open;
        controls.message.clear();
    }
}

fn update_pause_panel(
    controls: Res<MatchControls>,
    sim: Option<Res<GameSim>>,
    mut panel: Query<&mut Node, With<PausePanel>>,
    mut status: Query<&mut Text, With<PauseStatus>>,
) {
    if let Ok(mut node) = panel.single_mut() {
        node.display = if controls.open { Display::Flex } else { Display::None };
    }
    if let Ok(mut label) = status.single_mut() {
        let lan = sim.as_ref().is_some_and(|s| s.mode == MatchMode::Lan);
        let message = if !controls.message.is_empty() { controls.message.clone() }
            else if lan { "局域网对局继续运行，速度由同步规则固定。".to_string() }
            else { format!("单机已暂停 · 当前速度 {:.1} 倍", controls.speed()) };
        if label.0 != message { label.0 = message; }
    }
}

// ---------------- Button Activation Observer ----------------

#[allow(clippy::too_many_arguments)]
fn on_ui_action(
    activate: On<Activate>,
    actions: Query<&UiAction>,
    mut commands: Commands,
    mut ms: ResMut<MenuState>,
    mut hud_tab: ResMut<HudTab>,
    mut controls: ResMut<MatchControls>,
    mut next_phase: ResMut<NextState<AppPhase>>,
    mut context: UiContext,
    mut local_sel: ResMut<LocalSelection>,
    mut pending: ResMut<crate::session::PendingCmds>,
    mut build: ResMut<BuildPlacement>,
    mut aim: ResMut<SupportAim>,
    mut mode: ResMut<OrderMode>,
    lan: Option<ResMut<LanSessionResource>>,
    sim: Option<Res<GameSim>>,
    mut settings: ResMut<GameSettings>,
) {
    let Ok(action) = actions.get(activate.entity) else { return };
    match action {
        UiAction::QuickSave => {
            let Some(s) = sim.as_ref() else { return };
            if s.mode != MatchMode::SinglePlayer {
                controls.message = "局域网对局不支持本地快照。".into(); return;
            }
            let mut fallback = Vec::new();
            for i in 0..s.world.players.len() {
                let d = if i == s.local_team as usize { None }
                    else if i < 2 { context.pending_match.config.ai_enabled[i].then_some(context.pending_match.config.difficulty.min(2)) }
                    else { context.pending_match.extra_opponents.get(i-2).map(|o| o.difficulty.min(2)) };
                fallback.push(d);
            }
            let camera = [context.rig.target.x, context.rig.target.y, context.rig.target.z, context.rig.yaw, context.rig.zoom];
            controls.message = match crate::saves::save(&s.world, s.local_team, fallback, camera) {
                Ok(()) => "快速存档已保存。".into(), Err(e) => e,
            };
        }
        UiAction::QuickLoad => {
            match crate::saves::load() {
                Err(e) => { ms.note = e; }
                Ok(saved) => {
                    let world = saved.world;
                    let extra_opponents = world.players.iter().enumerate().skip(2).map(|(i, p)| LocalOpponent {
                        faction: p.faction, difficulty: saved.fallback_ai[i].unwrap_or(1),
                    }).collect();
                    let pm = PendingMatch { config: world.config, extra_opponents, teams: world.teams.clone(),
                        local_team: saved.local_team, mode: MatchMode::SinglePlayer, demo: None, camera_override: None };
                    let [x, y, z, yaw, zoom] = saved.camera;
                    commands.insert_resource(CameraRig { target: Vec3::new(x, y, z), yaw, zoom: zoom.clamp(6.0, 70.0) });
                    commands.insert_resource(GameSim { world, local_team: saved.local_team, accum: 0.0,
                        carry_cmds: Vec::new(), ai_batches: Vec::new(), alpha: 1.0, events: Vec::new(), mode: MatchMode::SinglePlayer });
                    commands.insert_resource(pm);
                    commands.insert_resource(crate::commanders::CloudCommanders::default());
                    local_sel.0.clear(); pending.0.clear(); ms.note.clear();
                    next_phase.set(AppPhase::Match);
                }
            }
        }
        UiAction::TogglePause => { controls.open = !controls.open; controls.message.clear(); }
        UiAction::SetMatchSpeed(speed) => {
            if sim.as_ref().is_some_and(|s| s.mode == MatchMode::SinglePlayer) {
                controls.speed_index = (*speed).min(2);
            }
        }
        UiAction::SetGameSpeed(speed) => {
            let spd = (*speed).min(3);
            ms.default_speed = spd;
            settings.game_speed = spd;
            settings.save();
        }
        UiAction::SetVolume(pct) => {
            let p = (*pct).min(100);
            ms.volume_pct = p;
            let vol = p as f32 / 100.0;
            settings.volume = vol;
            settings.save();
            // 音量变更通过 GameSettings 持久化，音效系统在下一个 Audio 播放时读取 settings.volume
        }
        UiAction::SetHudTab(tab) => { *hud_tab = *tab; }
        UiAction::GoPage(pg) => { ms.page = *pg; ms.focus = None; ms.note.clear(); }
        UiAction::PickFaction(f) => {
            ms.faction = *f;
            if let Some(mut l) = lan { if matches!(l.0.phase, LanPhase::Discovering) { l.0.my_faction = *f; } }
        }
        UiAction::PickOpponentFaction(f) => { ms.opponent_faction = *f; }
        UiAction::PickMap(id) => { ms.map_id = *id; }
        UiAction::PickDiff(d) => { ms.difficulty = *d; }
        UiAction::AddOpponent => {
            if ms.extra_opponents.len() < MAX_SEATS - 2 {
                let faction = if ms.extra_opponents.len() % 2 == 0 { ms.faction } else { ms.opponent_faction };
                let difficulty = ms.difficulty;
                ms.extra_opponents.push(LocalOpponent { faction, difficulty });
            }
        }
        UiAction::RemoveOpponent(i) => {
            if *i < ms.extra_opponents.len() {
                ms.extra_opponents.remove(*i);
                ms.teams.remove(*i + 2);
                let unused = (0..MAX_SEATS as u8).find(|t| !ms.teams.contains(t)).unwrap_or(0);
                ms.teams.push(unused);
                ms.commanders.remove(*i + 1);
                ms.commanders.push(Default::default());
                ms.commander_seat = 0;
            }
        }
        UiAction::ToggleOpponentFaction(i) => {
            if let Some(o) = ms.extra_opponents.get_mut(*i) {
                o.faction = match o.faction { Faction::IronPact => Faction::AutoSwarm, Faction::AutoSwarm => Faction::ProxyForce, Faction::ProxyForce => Faction::IronPact };
            }
        }
        UiAction::CycleTeam(i) => {
            let count = 2 + ms.extra_opponents.len();
            cycle_team(&mut ms.teams, *i, count);
        }
        UiAction::LanCycleTeam(i) => {
            if let Some(mut l) = lan {
                if l.0.phase == LanPhase::HostingLobby {
                    let count = 2 + l.0.extra_opponents.len();
                    cycle_team(&mut l.0.teams, *i, count);
                }
            }
        }
        UiAction::CycleOpponentDifficulty(i) => {
            if let Some(o) = ms.extra_opponents.get_mut(*i) { o.difficulty = (o.difficulty + 1) % 3; }
        }
        UiAction::PickCommander(i) => { ms.commander_seat = *i; ms.focus = None; }
        UiAction::CycleProvider => {
            let seat = ms.commander_seat;
            ms.commanders[seat].cycle_provider();
            ms.focus = None;
            ms.commander_revision = ms.commander_revision.wrapping_add(1);
        }
        UiAction::ClearCommanderField(field) => {
            let seat = ms.commander_seat;
            let config = &mut ms.commanders[seat];
            match field { 4 => config.endpoint.clear(), 5 => config.model.clear(), _ => config.key.clear() }
            ms.focus = None;
            ms.commander_revision = ms.commander_revision.wrapping_add(1);
        }
        UiAction::FocusField(id) => {
            ms.focus = if ms.focus == Some(*id) { None } else { Some(*id) };
            ms.commander_select_all = false;
        }
        UiAction::StartSingle => {
            let cfg = crate::sim::MatchConfig {
                map_id: ms.map_id,
                factions: [ms.faction, ms.opponent_faction],
                ai_enabled: [false, true],
                difficulty: ms.difficulty,
                seed: 0x1F_2026_12_29_u64,
            };
            if !ms.teams[..2 + ms.extra_opponents.len()].iter().any(|&t| t != ms.teams[0]) {
                ms.note = "至少需要两条对抗阵线".into(); return;
            }
            start_single_match(&mut commands, cfg, ms.extra_opponents.clone(), &ms.teams,
                &ms.commanders, &settings, &mut next_phase);
        }
        UiAction::LanHost => {
            let mut l = match LanManager::start_host(ms.port(), ms.name_str.clone(), 0, ms.faction) {
                Ok(mut l) => { l.my_faction = ms.faction; l.factions = [ms.faction, match ms.faction { Faction::IronPact => Faction::AutoSwarm, Faction::AutoSwarm => Faction::IronPact, Faction::ProxyForce => Faction::IronPact }]; l },
                Err(e) => { ms.note = e; return; }
            };
            l.map_id = ms.map_id;
            commands.insert_resource(LanSessionResource(l));
            ms.note.clear();
        }
        UiAction::LanDiscover => {
            match LanManager::start_discovery(ms.port(), ms.name_str.clone()) {
                Ok(mut l) => { l.my_faction = ms.faction; commands.insert_resource(LanSessionResource(l)); }
                Err(e) => { ms.note = e; }
            }
        }
        UiAction::LanJoin => {
            match LanManager::start_join(ms.port(), &ms.ip_str, ms.name_str.clone(), ms.faction) {
                Ok(l) => { commands.insert_resource(LanSessionResource(l)); }
                Err(e) => { ms.note = e; }
            }
        }
        UiAction::LanJoinRoom(idx) => {
            if let Some(mut l) = lan {
                if let Some(room) = l.0.rooms.get(*idx).cloned() {
                    let ip = room.addr.ip().to_string();
                    match LanManager::start_join(ms.port(), &ip, ms.name_str.clone(), ms.faction) {
                        Ok(nl) => { commands.insert_resource(LanSessionResource(nl)); ms.note.clear(); }
                        Err(e) => { ms.note = e; }
                    }
                }
            }
        }
        UiAction::LanAddAi => {
            if let Some(mut l) = lan {
                if l.0.phase == LanPhase::HostingLobby && l.0.extra_opponents.len() < MAX_SEATS - 2 {
                    let faction = if l.0.extra_opponents.len() % 2 == 0 { Faction::IronPact } else { Faction::AutoSwarm };
                    l.0.extra_opponents.push(LocalOpponent { faction, difficulty: ms.difficulty });
                    let unused = (0..MAX_SEATS as u8).find(|t| !l.0.teams.contains(t)).unwrap_or(0);
                    l.0.teams.push(unused);
                }
            }
        }
        UiAction::LanRemoveAi(i) => {
            if let Some(mut l) = lan {
                if l.0.phase == LanPhase::HostingLobby && *i < l.0.extra_opponents.len() {
                    l.0.extra_opponents.remove(*i);
                    l.0.teams.remove(*i + 2);
                }
            }
        }
        UiAction::LanToggleAiFaction(i) => {
            if let Some(mut l) = lan {
                if l.0.phase == LanPhase::HostingLobby {
                    if let Some(o) = l.0.extra_opponents.get_mut(*i) {
                        o.faction = match o.faction { Faction::IronPact => Faction::AutoSwarm, Faction::AutoSwarm => Faction::ProxyForce, Faction::ProxyForce => Faction::IronPact };
                    }
                }
            }
        }
        UiAction::LanCycleAiDifficulty(i) => {
            if let Some(mut l) = lan {
                if l.0.phase == LanPhase::HostingLobby {
                    if let Some(o) = l.0.extra_opponents.get_mut(*i) { o.difficulty = (o.difficulty + 1) % 3; }
                }
            }
        }
        UiAction::LanStartMatch => {
            if let Some(mut l) = lan { l.0.map_id = ms.map_id; if let Err(e) = l.0.start_match() { ms.note = e; } }
        }
        UiAction::LanDisconnect => { commands.remove_resource::<LanSessionResource>(); }
        UiAction::BackToMenu => {
                controls.open = false;
                commands.remove_resource::<LanSessionResource>();
                commands.insert_resource(crate::commanders::CloudCommanders::default());
                next_phase.set(AppPhase::Menu);
        }
        UiAction::SelectBuild(bk) => {
            mode.0 = SelectionMode::Normal;
            build.0 = if build.0 == Some(*bk) { None } else { Some(*bk) };
            aim.0 = None;
        }
        UiAction::SelectSkill(p) => {
            mode.0 = SelectionMode::Normal;
            aim.0 = if aim.0 == Some(*p) { None } else { Some(*p) };
            build.0 = None;
        }
        UiAction::QueueUnit(uk) => {
            if let Some(s) = sim.as_ref() {
                let p = &s.world.players[s.local_team as usize];
                let d = uk.def();
                let reason = if !d.producers.iter().any(|&k| s.world.has_completed_building(s.local_team, k)) {
                    Some("需要已完成的生产建筑")
                } else if p.energy < d.cost_e as i64 || p.compute < d.cost_c as i64 {
                    Some(if p.faction == Faction::ProxyForce { "补给不足" } else { "能源或算力不足" })
                } else { None };
                if let Some(reason) = reason {
                    let now = context.time.elapsed_secs_f64();
                    context.notices.push(reason, now);
                    return;
                }
            }
            pending.0.push(Cmd::QueueUnit { unit: *uk });
        }
        UiAction::CancelSlot { building_id, slot } => { pending.0.push(Cmd::CancelQueue { building_id: *building_id, slot: *slot as u32 }); }
        UiAction::OrderStop => {
            if let Some(sim) = &sim {
                let ids: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).is_some()).collect();
                if !ids.is_empty() { pending.0.push(Cmd::Stop { units: ids }); }
            }
        }
        UiAction::OrderHold => {
            if let Some(sim) = &sim {
                let ids: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).is_some()).collect();
                if !ids.is_empty() { pending.0.push(Cmd::Hold { units: ids }); }
            }
        }
        UiAction::OrderAttackMove => {
            build.0 = None;
            aim.0 = None;
            mode.0 = SelectionMode::AttackMove;
        }
        UiAction::OrderRally => {
            if let Some(s) = sim.as_ref() {
                if !crate::input::rally_commands(s, &local_sel, 1.0, 1.0).is_empty() {
                    build.0 = None;
                    aim.0 = None;
                    mode.0 = SelectionMode::Rally;
                } else {
                    let now = context.time.elapsed_secs_f64();
                    context.notices.push("请先选择已完成的生产建筑", now);
                }
            }
        }
        UiAction::OrderDeploy => {
            if let Some(sim) = &sim {
                let mcvs: Vec<u32> = local_sel.0.iter().copied().filter(|&id| sim.world.unit(id).map_or(false, |u| crate::rules::defs::is_mcv(u.kind))).collect();
                if !mcvs.is_empty() { pending.0.push(Cmd::DeployMcv { units: mcvs }); }
            }
        }
        UiAction::OrderRepair => {
            if let Some(sim) = &sim {
                for &id in &local_sel.0 { if sim.world.building(id).map_or(false, |b| b.team == sim.local_team) { pending.0.push(Cmd::RepairBuilding { building_id: id }); } }
            }
        }
        UiAction::OrderSell => {
            if let Some(sim) = &sim {
                for &id in &local_sel.0 { if sim.world.building(id).map_or(false, |b| b.team == sim.local_team && b.kind != hq_for_faction(sim.world.players[b.team as usize].faction)) { pending.0.push(Cmd::SellBuilding { building_id: id }); } }
            }
        }
        UiAction::SelectAllArmy => {
            if let Some(sim) = &sim {
                local_sel.0 = sim.world.units.iter().flatten().filter(|u| u.team == sim.local_team && u.hp > 0 && u.kind != UnitKind::BrigadeMcv && u.kind != UnitKind::SwarmMcv).map(|u| u.id).collect();
            }
        }
    }
}

fn cycle_team(teams: &mut [u8], seat: usize, count: usize) {
    if seat >= count || count > teams.len() { return; }
    let old = teams[seat];
    for offset in 1..=MAX_SEATS as u8 {
        teams[seat] = (old + offset) % MAX_SEATS as u8;
        if teams[..count].iter().any(|&t| t != teams[0]) { break; }
    }
}

fn start_single_match(
    commands: &mut Commands,
    cfg: crate::sim::MatchConfig,
    extra_opponents: Vec<LocalOpponent>,
    teams: &[u8],
    commanders: &[crate::commanders::CommanderConfig],
    settings: &GameSettings,
    next_phase: &mut NextState<AppPhase>,
) {
    let pm = PendingMatch {
        config: cfg,
        teams: teams[..2 + extra_opponents.len()].to_vec(),
        extra_opponents,
        local_team: 0,
        mode: MatchMode::SinglePlayer,
        demo: None,
        camera_override: None,
    };
    let (world, rig) = crate::session::create_world_for_match(&pm, settings);
    commands.insert_resource(crate::commanders::CloudCommanders::new(commanders, &world));
    commands.insert_resource(pm);
    commands.insert_resource(GameSim {
        world,
        local_team: 0,
        accum: 0.0,
        carry_cmds: Vec::new(),
        ai_batches: Vec::new(),
        events: Vec::new(),
        alpha: 0.0,
        mode: MatchMode::SinglePlayer,
    });
    commands.insert_resource(rig);
    next_phase.set(AppPhase::Match);
}

/// Called by UI Update when LAN transitions to Playing.
fn watch_lan_auto_start(
    mut commands: Commands,
    lan: Option<Res<LanSessionResource>>,
    settings: Res<GameSettings>,
    mut next_phase: ResMut<NextState<AppPhase>>,
    mut started: Local<bool>,
    state: Res<State<AppPhase>>,
) {
    if *state != AppPhase::Menu { *started = false; return; }
    if *started { return; }
    let Some(lan) = lan else { return };
    if lan.0.phase == LanPhase::Playing && lan.0.match_config.is_some() {
        *started = true;
        let cfg = *lan.0.match_config.as_ref().unwrap();
        let local_team = lan.0.local_slot();
        let pm = PendingMatch {
            config: cfg,
            extra_opponents: lan.0.extra_opponents.clone(),
            teams: lan.0.teams.clone(),
            local_team,
            mode: MatchMode::Lan,
            demo: None,
            camera_override: None,
        };
        let (world, rig) = crate::session::create_world_for_match(&pm, &settings);
        commands.insert_resource(pm);
        commands.insert_resource(GameSim {
            world,
            local_team,
            accum: 0.0,
            carry_cmds: Vec::new(),
        ai_batches: Vec::new(),
            events: Vec::new(),
            alpha: 0.0,
            mode: MatchMode::Lan,
        });
        commands.insert_resource(rig);
        next_phase.set(AppPhase::Match);
    }
}

pub fn btn_base(action: UiAction, w: f32, h: f32, active: bool) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        action,
        Node {
            width: px(w), height: px(h), min_width: px(0.0),
            flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center,
            padding: UiRect::axes(px(6.0), px(3.0)), border: UiRect::all(px(1.0)), row_gap: px(2.0), flex_shrink: 0.0, ..default()
        },
        BackgroundColor(if active { BG_ACTIVE } else { BG_CARD }),
        BorderColor::all(if active { CYAN } else { BORDER }),
    )
}

pub fn text(content: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(content.into()),
        TextFont { font_size: FontSize::Px(size), ..default() },
        TextColor(color),
    )
}

pub fn bold_text(content: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (text(content, size, color), BoldText)
}

fn unit_role_short(uk: UnitKind) -> &'static str {
    let ud = uk.def();
    if ud.jammer_radius > 0 { return "电子干扰"; }
    if ud.bvr_spotter { return "侦察引导"; }
    match ud.weapon.kind {
        WeaponKind::Laser => "激光反导",
        WeaponKind::Ciws => "近防拦截",
        WeaponKind::Artillery | WeaponKind::RocketSalvo => "超视距火炮",
        WeaponKind::LmrSwarm => "巡飞弹群",
        WeaponKind::Suicide => "自爆蜂群",
        _ if ud.air => "空中平台",
        _ => "装甲突击",
    }
}
