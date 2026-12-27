//! 指挥室风格 HUD：资源条、目标面板、生产队列、单位详情、小地图与底部提示。

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fixed::types::I32F32;

use crate::shared::{
    BattlefieldConfig, ComputeCost, FactionResources, FireLoiteringMunitionEvent, GameTick,
    Health, PositionFixed, Selected, TeamId, UnitKind, MUNITION_COMPUTE_COST,
    MUNITION_ENERGY_COST,
};
use crate::ui::layout::{
    BG_BAR_TRACK, BG_PANEL, BLUE_DOT, BORDER_CYAN, BORDER_ORANGE, EDGE, HINT_BAND_H,
    MINIMAP_DOT_POOL, MINIMAP_INNER_H, MINIMAP_INNER_W, MINIMAP_PANEL_H, MINIMAP_PANEL_W,
    PANEL_GAP, RED_DOT, TEXT_CYAN, TEXT_DIM, TEXT_MAIN, TEXT_ORANGE,
};
use crate::ui::state::{
    queue_progress, MarkedTarget, ProductionQueue, QUEUE_CAPACITY, QUEUE_TICKS, SWARM_COUNT,
};

#[derive(Component, Clone, Copy)]
pub(crate) enum HudText {
    Tick,
    BlueSummary,
    RedSummary,
    TargetInfo,
    Status,
    SelectionInfo,
    QueueHeader,
    QueueSlot(usize),
}

#[derive(Component, Clone, Copy)]
pub(crate) enum BarFill {
    Resource { team: usize, compute: bool },
    Queue { slot: usize },
}

#[derive(Component)]
pub(crate) struct LaunchButton;

#[derive(Component)]
pub(crate) struct QueueButton;

#[derive(Component)]
pub(crate) struct MinimapDot(pub usize);

#[derive(Component)]
pub(crate) struct MinimapView;

/// HUD 与发射逻辑使用的单位快照。
#[derive(Clone, Copy, Debug)]
pub(crate) struct UnitInfo {
    pub entity: Entity,
    pub pos: PositionFixed,
    pub team: TeamId,
    pub health: Health,
    pub compute: ComputeCost,
    pub kind: UnitKind,
}

pub(crate) fn collect_units(
    query: &Query<(Entity, &PositionFixed, &TeamId, &Health, &ComputeCost, &UnitKind)>,
) -> Vec<UnitInfo> {
    let mut units: Vec<UnitInfo> = query
        .iter()
        .map(|(entity, pos, team, health, compute, kind)| UnitInfo {
            entity,
            pos: *pos,
            team: *team,
            health: *health,
            compute: *compute,
            kind: *kind,
        })
        .collect();
    units.sort_by_key(|u| u.entity.to_bits());
    units
}

/// 蓝方指挥所（存活且实体编号最靠前的一个）。
pub(crate) fn find_blue_command_post(units: &[UnitInfo]) -> Option<UnitInfo> {
    units
        .iter()
        .copied()
        .find(|u| u.team.is_blue() && u.kind == UnitKind::CommandPost && u.health.is_alive())
}

/// 解析一次蜂群发射：优先使用标记目标，否则选择距离蓝方指挥所最近的红方存活单位。
pub(crate) fn plan_launch(
    units: &[UnitInfo],
    marked: Option<Entity>,
    count: u32,
) -> Option<FireLoiteringMunitionEvent> {
    let post = find_blue_command_post(units)?;
    let target = marked
        .and_then(|entity| {
            units
                .iter()
                .find(|u| {
                    u.entity == entity && !u.team.is_blue() && u.health.is_alive()
                })
                .copied()
        })
        .or_else(|| {
            let mut best: Option<(I32F32, UnitInfo)> = None;
            for unit in units
                .iter()
                .filter(|u| !u.team.is_blue() && u.health.is_alive())
            {
                let dist = post.pos.distance_squared(unit.pos);
                if best.map_or(true, |(best_d, _)| dist < best_d) {
                    best = Some((dist, *unit));
                }
            }
            best.map(|(_, unit)| unit)
        })?;
    Some(FireLoiteringMunitionEvent {
        team: TeamId::BLUE,
        origin: post.pos,
        target: target.pos,
        target_entity: Some(target.entity),
        count,
    })
}

pub(crate) fn resource_percent(current: i32, max: i32) -> f32 {
    if max <= 0 {
        0.0
    } else {
        ((current as f32 / max as f32) * 100.0).clamp(0.0, 100.0)
    }
}

/// 世界坐标映射到小地图内容区（左上角为原点，北向朝上）。
pub(crate) fn minimap_position(
    pos: PositionFixed,
    world_w: I32F32,
    world_h: I32F32,
    inner: Vec2,
) -> Vec2 {
    let wx = world_w.to_num::<f32>().max(f32::EPSILON);
    let wy = world_h.to_num::<f32>().max(f32::EPSILON);
    let nx = (pos.x.to_num::<f32>() / wx).clamp(0.0, 1.0);
    let ny = (pos.y.to_num::<f32>() / wy).clamp(0.0, 1.0);
    Vec2::new(nx * inner.x, (1.0 - ny) * inner.y)
}

// ---------------------------------------------------------------------------
// 启动：构建 HUD 节点树
// ---------------------------------------------------------------------------

fn panel_node(
    left: Option<f32>,
    right: Option<f32>,
    top: Option<f32>,
    bottom: Option<f32>,
    width: f32,
    height: f32,
) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: left.map(Val::Px).unwrap_or(Val::Auto),
        right: right.map(Val::Px).unwrap_or(Val::Auto),
        top: top.map(Val::Px).unwrap_or(Val::Auto),
        bottom: bottom.map(Val::Px).unwrap_or(Val::Auto),
        width: Val::Px(width),
        height: Val::Px(height),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(10.0)),
        border: UiRect::all(Val::Px(1.0)),
        row_gap: Val::Px(4.0),
        overflow: Overflow::clip(),
        ..default()
    }
}

fn bar_track() -> Node {
    Node {
        width: Val::Percent(100.0),
        height: Val::Px(9.0),
        ..default()
    }
}

fn bar_fill(marker: BarFill, height: f32, color: Color) -> impl Bundle {
    (
        marker,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(height),
            ..default()
        },
        BackgroundColor(color),
    )
}

fn hud_text(marker: HudText, text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        marker,
        Text::new(text),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
    )
}

fn label(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
    )
}

fn button_node() -> Node {
    Node {
        flex_grow: 1.0,
        height: Val::Px(30.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect::all(Val::Px(1.0)),
        ..default()
    }
}

const LAUNCH_BG: Color = Color::srgba(0.04, 0.24, 0.30, 0.92);
const QUEUE_BG: Color = Color::srgba(0.28, 0.14, 0.04, 0.92);

pub fn spawn_hud(mut commands: Commands, windows: Query<&Window, With<PrimaryWindow>>) {
    let win = windows
        .iter()
        .next()
        .map(|w| Vec2::new(w.width(), w.height()))
        .unwrap_or(Vec2::new(1440.0, 900.0));
    let lw = crate::ui::layout::left_panel_w(win);
    let rw = crate::ui::layout::right_panel_w(win);
    let top_h = crate::ui::layout::top_panel_h(win);
    let qh = crate::ui::layout::queue_panel_h(win);
    let bh = crate::ui::layout::bottom_panel_h(win);
    let corner = BorderRadius::all(Val::Px(6.0));

    // ---- 左上：标题 / tick / 双方能源与算力 ----
    commands
        .spawn((
            Name::new("TopLeftPanel"),
            panel_node(Some(EDGE), None, Some(EDGE), None, lw, top_h),
            BackgroundColor(BG_PANEL),
            BorderColor(BORDER_CYAN),
            corner,
        ))
        .with_children(|p| {
            p.spawn(label(
                "AEGIS COMMAND // UNMANNED RTS",
                16.0,
                TEXT_CYAN,
            ));
            p.spawn(hud_text(HudText::Tick, "TICK 000000", 11.0, TEXT_DIM));
            p.spawn(hud_text(
                HudText::BlueSummary,
                "BLUE  ENERGY 0/0  COMPUTE 0/0",
                11.0,
                TEXT_CYAN,
            ));
            p.spawn((bar_track(), BackgroundColor(BG_BAR_TRACK)))
                .with_children(|b| {
                    b.spawn(bar_fill(
                        BarFill::Resource {
                            team: 0,
                            compute: false,
                        },
                        9.0,
                        TEXT_CYAN,
                    ));
                });
            p.spawn((bar_track(), BackgroundColor(BG_BAR_TRACK)))
                .with_children(|b| {
                    b.spawn(bar_fill(
                        BarFill::Resource {
                            team: 0,
                            compute: true,
                        },
                        9.0,
                        Color::srgb(0.34, 0.60, 1.0),
                    ));
                });
            p.spawn(hud_text(
                HudText::RedSummary,
                "RED   ENERGY 0/0  COMPUTE 0/0",
                11.0,
                TEXT_ORANGE,
            ));
            p.spawn((bar_track(), BackgroundColor(BG_BAR_TRACK)))
                .with_children(|b| {
                    b.spawn(bar_fill(
                        BarFill::Resource {
                            team: 1,
                            compute: false,
                        },
                        9.0,
                        TEXT_ORANGE,
                    ));
                });
            p.spawn((bar_track(), BackgroundColor(BG_BAR_TRACK)))
                .with_children(|b| {
                    b.spawn(bar_fill(
                        BarFill::Resource {
                            team: 1,
                            compute: true,
                        },
                        9.0,
                        Color::srgb(1.0, 0.84, 0.36),
                    ));
                });
        });

    // ---- 右上：标记目标与操作按钮 ----
    commands
        .spawn((
            Name::new("TopRightPanel"),
            panel_node(None, Some(EDGE), Some(EDGE), None, rw, top_h),
            BackgroundColor(BG_PANEL),
            BorderColor(BORDER_ORANGE),
            corner,
        ))
        .with_children(|p| {
            p.spawn(label("TARGET DESIGNATION", 13.0, TEXT_ORANGE));
            p.spawn(hud_text(
                HudText::TargetInfo,
                "NO TARGET LOCKED",
                12.0,
                TEXT_MAIN,
            ));
            p.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Button,
                    LaunchButton,
                    button_node(),
                    BackgroundColor(LAUNCH_BG),
                    BorderColor(BORDER_CYAN),
                    BorderRadius::all(Val::Px(4.0)),
                ))
                .with_children(|b| {
                    b.spawn(label("LAUNCH SWARM (2)", 11.0, TEXT_CYAN));
                });
                row.spawn((
                    Button,
                    QueueButton,
                    button_node(),
                    BackgroundColor(QUEUE_BG),
                    BorderColor(BORDER_ORANGE),
                    BorderRadius::all(Val::Px(4.0)),
                ))
                .with_children(|b| {
                    b.spawn(label("QUEUE BUILD", 11.0, TEXT_ORANGE));
                });
            });
            p.spawn(hud_text(
                HudText::Status,
                "SWARM BAY READY",
                10.0,
                TEXT_DIM,
            ));
        });

    // ---- 右侧：生产队列（4 槽） ----
    commands
        .spawn((
            Name::new("QueuePanel"),
            panel_node(
                None,
                Some(EDGE),
                Some(EDGE + top_h + PANEL_GAP),
                None,
                rw,
                qh,
            ),
            BackgroundColor(BG_PANEL),
            BorderColor(BORDER_ORANGE),
            corner,
        ))
        .with_children(|p| {
            p.spawn(hud_text(
                HudText::QueueHeader,
                "PRODUCTION QUEUE // 0/4",
                12.0,
                TEXT_ORANGE,
            ));
            for slot in 0..QUEUE_CAPACITY {
                p.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    ..default()
                })
                .with_children(|s| {
                    s.spawn(hud_text(
                        HudText::QueueSlot(slot),
                        format!("[{}] — EMPTY SLOT —", slot + 1),
                        10.0,
                        TEXT_DIM,
                    ));
                    s.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(6.0),
                            ..default()
                        },
                        BackgroundColor(BG_BAR_TRACK),
                    ))
                    .with_children(|b| {
                        b.spawn(bar_fill(BarFill::Queue { slot }, 6.0, TEXT_ORANGE));
                    });
                });
            }
        });

    // ---- 左下：选中单位信息 ----
    commands
        .spawn((
            Name::new("SelectionPanel"),
            panel_node(
                Some(EDGE),
                None,
                None,
                Some(HINT_BAND_H + 4.0),
                lw,
                bh,
            ),
            BackgroundColor(BG_PANEL),
            BorderColor(BORDER_CYAN),
            corner,
        ))
        .with_children(|p| {
            p.spawn(label("UNIT DOSSIER // SELECTION", 12.0, TEXT_CYAN));
            p.spawn(hud_text(
                HudText::SelectionInfo,
                "NO UNIT SELECTED",
                11.0,
                TEXT_MAIN,
            ));
        });

    // ---- 右下：战术小地图 ----
    commands
        .spawn((
            Name::new("MinimapPanel"),
            panel_node(
                None,
                Some(EDGE),
                None,
                Some(HINT_BAND_H + 4.0),
                MINIMAP_PANEL_W,
                MINIMAP_PANEL_H,
            ),
            BackgroundColor(BG_PANEL),
            BorderColor(BORDER_CYAN),
            corner,
        ))
        .with_children(|p| {
            p.spawn(label("TACTICAL MINIMAP", 11.0, TEXT_CYAN));
            p.spawn((
                Node {
                    position_type: PositionType::Relative,
                    width: Val::Px(MINIMAP_INNER_W + 2.0),
                    height: Val::Px(MINIMAP_INNER_H + 2.0),
                    border: UiRect::all(Val::Px(1.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.01, 0.03, 0.05, 0.95)),
                BorderColor(Color::srgba(0.10, 0.78, 0.92, 0.35)),
            ))
            .with_children(|map| {
                for index in 0..MINIMAP_DOT_POOL {
                    map.spawn((
                        MinimapDot(index),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Px(3.0),
                            height: Val::Px(3.0),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(BLUE_DOT),
                    ));
                }
                map.spawn((
                    MinimapView,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(0.0),
                        height: Val::Px(0.0),
                        border: UiRect::all(Val::Px(1.0)),
                        display: Display::None,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
                ));
            });
        });

    // ---- 底部：操作提示 ----
    commands.spawn((
        Name::new("HintBar"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(6.0),
            height: Val::Px(28.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.015, 0.04, 0.06, 0.74)),
    ))
    .with_children(|p| {
        p.spawn(label(
            "WASD/ARROWS PAN · WHEEL ZOOM · LMB CLICK/DRAG SELECT · SHIFT ADD · RMB MOVE · CLICK RED = MARK TARGET · TOUCH TAP/PINCH",
            11.0,
            TEXT_DIM,
        ));
    });
}

// ---------------------------------------------------------------------------
// 每帧更新
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn update_hud(
    resources: Res<FactionResources>,
    tick: Res<GameTick>,
    queue: Res<ProductionQueue>,
    mut marked: ResMut<MarkedTarget>,
    config: Option<Res<BattlefieldConfig>>,
    unit_q: Query<(
        Entity,
        &PositionFixed,
        &TeamId,
        &Health,
        &ComputeCost,
        &UnitKind,
        Option<&Selected>,
    )>,
    mut texts: Query<(&mut Text, &HudText)>,
    mut bars: Query<(&mut Node, &BarFill)>,
) {
    let mut units: Vec<(UnitInfo, Option<&Selected>)> = unit_q
        .iter()
        .map(|(entity, pos, team, health, compute, kind, selected)| {
            (
                UnitInfo {
                    entity,
                    pos: *pos,
                    team: *team,
                    health: *health,
                    compute: *compute,
                    kind: *kind,
                },
                selected,
            )
        })
        .collect();
    units.sort_by_key(|(u, _)| u.entity.to_bits());

    if let Some(entity) = marked.0 {
        let valid = units
            .iter()
            .any(|(u, _)| u.entity == entity && !u.team.is_blue() && u.health.is_alive());
        if !valid {
            marked.0 = None;
        }
    }

    let infos: Vec<UnitInfo> = units.iter().map(|(u, _)| *u).collect();
    let has_post = find_blue_command_post(&infos).is_some();
    let has_target = plan_launch(&infos, marked.0, SWARM_COUNT).is_some();

    let selected: Vec<UnitInfo> = units
        .iter()
        .filter(|(u, sel)| u.team.is_blue() && sel.is_some())
        .map(|(u, _)| *u)
        .collect();

    let grid_suffix = |pos: PositionFixed| -> String {
        config
            .as_deref()
            .and_then(|cfg| cfg.world_to_cell(pos))
            .map(|cell| format!("  ·  GRID {},{}", cell.x, cell.y))
            .unwrap_or_default()
    };

    for (mut text, kind) in &mut texts {
        match *kind {
            HudText::Tick => {
                text.0 = format!("TICK {:06}", tick.0);
            }
            HudText::BlueSummary => {
                text.0 = format!(
                    "BLUE  ENERGY {}/{}  COMPUTE {}/{}",
                    resources.energy_of(TeamId::BLUE),
                    resources.max_energy[TeamId::BLUE.index()],
                    resources.compute_of(TeamId::BLUE),
                    resources.max_compute[TeamId::BLUE.index()]
                );
            }
            HudText::RedSummary => {
                text.0 = format!(
                    "RED   ENERGY {}/{}  COMPUTE {}/{}",
                    resources.energy_of(TeamId::RED),
                    resources.max_energy[TeamId::RED.index()],
                    resources.compute_of(TeamId::RED),
                    resources.max_compute[TeamId::RED.index()]
                );
            }
            HudText::TargetInfo => {
                let found = marked
                    .0
                    .and_then(|entity| infos.iter().find(|u| u.entity == entity));
                text.0 = match found {
                    Some(unit) => format!(
                        "TARGET: {}\nHP {}/{}  ·  RED{}",
                        unit.kind.name().to_uppercase(),
                        unit.health.current,
                        unit.health.max,
                        grid_suffix(unit.pos)
                    ),
                    None => "NO TARGET LOCKED\nClick a red unit to designate".to_string(),
                };
            }
            HudText::Status => {
                text.0 = if !has_post {
                    "NO BLUE COMMAND POST".to_string()
                } else if !has_target {
                    "NO TARGET LOCKED".to_string()
                } else {
                    format!(
                        "SWARM BAY READY  ·  QUEUE {}/{}",
                        queue.len(),
                        QUEUE_CAPACITY
                    )
                };
            }
            HudText::SelectionInfo => {
                text.0 = match selected.first() {
                    Some(unit) => format!(
                        "SELECTED: {} {}\n{}  ·  BLUE\nHP {}/{}  ·  COMPUTE {}",
                        selected.len(),
                        if selected.len() == 1 { "UNIT" } else { "UNITS" },
                        unit.kind.name().to_uppercase(),
                        unit.health.current,
                        unit.health.max,
                        unit.compute.0
                    ),
                    None => "NO UNIT SELECTED\nLMB click or drag over blue units."
                        .to_string(),
                };
            }
            HudText::QueueHeader => {
                text.0 = format!(
                    "PRODUCTION QUEUE // {}/{}",
                    queue.len(),
                    QUEUE_CAPACITY
                );
            }
            HudText::QueueSlot(slot) => {
                text.0 = match queue.entries.get(slot) {
                    Some(entry) => {
                        let progress = queue_progress(entry.started_tick, tick.0);
                        if progress >= 1.0 {
                            format!("[{}] LOITERING MUNITION x2  —  READY", slot + 1)
                        } else {
                            format!(
                                "[{}] LOITERING MUNITION x2  —  {:02}%",
                                slot + 1,
                                (progress * 100.0).round() as u32
                            )
                        }
                    }
                    None => format!("[{}] — EMPTY SLOT —", slot + 1),
                };
            }
        }
    }

    for (mut node, fill) in &mut bars {
        match *fill {
            BarFill::Resource { team, compute } => {
                let team = team.min(1);
                let (current, max) = if compute {
                    (resources.compute[team], resources.max_compute[team])
                } else {
                    (resources.energy[team], resources.max_energy[team])
                };
                node.width = Val::Percent(resource_percent(current, max));
            }
            BarFill::Queue { slot } => {
                let percent = queue
                    .progress(slot, tick.0)
                    .map(|p| p * 100.0)
                    .unwrap_or(0.0);
                node.width = Val::Percent(percent);
            }
        }
    }
}

pub fn button_feedback(
    mut buttons: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&LaunchButton>,
            Option<&QueueButton>,
        ),
        (Changed<Interaction>, With<Button>),
    >,
) {
    for (interaction, mut background, launch, queue) in &mut buttons {
        let (normal, hovered, pressed) = if launch.is_some() {
            (
                LAUNCH_BG,
                Color::srgba(0.08, 0.42, 0.52, 0.96),
                Color::srgba(0.10, 0.62, 0.74, 1.0),
            )
        } else if queue.is_some() {
            (
                QUEUE_BG,
                Color::srgba(0.46, 0.24, 0.07, 0.96),
                Color::srgba(0.66, 0.36, 0.10, 1.0),
            )
        } else {
            continue;
        };
        background.0 = match interaction {
            Interaction::Pressed => pressed,
            Interaction::Hovered => hovered,
            Interaction::None => normal,
        };
    }
}

pub fn button_actions(
    launch_q: Query<&Interaction, (Changed<Interaction>, With<LaunchButton>)>,
    queue_q: Query<&Interaction, (Changed<Interaction>, With<QueueButton>)>,
    tick: Res<GameTick>,
    mut queue: ResMut<ProductionQueue>,
    marked: Res<MarkedTarget>,
    unit_q: Query<(Entity, &PositionFixed, &TeamId, &Health, &ComputeCost, &UnitKind)>,
    mut events: EventWriter<FireLoiteringMunitionEvent>,
) {
    if launch_q.iter().any(|i| *i == Interaction::Pressed) {
        let units = collect_units(&unit_q);
        if let Some(event) = plan_launch(&units, marked.0, SWARM_COUNT) {
            events.send(event);
        }
    }
    if queue_q.iter().any(|i| *i == Interaction::Pressed) {
        queue.enqueue(tick.0);
    }
}

pub fn advance_production_queue(
    tick: Res<GameTick>,
    resources: Res<FactionResources>,
    mut queue: ResMut<ProductionQueue>,
    marked: Res<MarkedTarget>,
    unit_q: Query<(Entity, &PositionFixed, &TeamId, &Health, &ComputeCost, &UnitKind)>,
    mut events: EventWriter<FireLoiteringMunitionEvent>,
) {
    if queue.is_empty() {
        return;
    }
    let Some(front) = queue.entries.first().copied() else {
        return;
    };
    if tick.0.saturating_sub(front.started_tick) < QUEUE_TICKS {
        return;
    }
    let units = collect_units(&unit_q);
    let Some(event) = plan_launch(&units, marked.0, SWARM_COUNT) else {
        return;
    };
    let energy_cost = MUNITION_ENERGY_COST * SWARM_COUNT as i32;
    let compute_cost = MUNITION_COMPUTE_COST * SWARM_COUNT as i32;
    if !resources.can_afford(TeamId::BLUE, energy_cost, compute_cost) {
        return;
    }
    events.send(event);
    queue.pop_front();
}

pub fn update_minimap(
    config: Option<Res<BattlefieldConfig>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    unit_q: Query<(Entity, &PositionFixed, &TeamId)>,
    mut dots: Query<(&MinimapDot, &mut Node, &mut BackgroundColor)>,
    mut view_q: Query<&mut Node, (With<MinimapView>, Without<MinimapDot>)>,
) {
    let world_w = config
        .as_deref()
        .map(|cfg| cfg.world_width())
        .unwrap_or_else(|| I32F32::from_num(80));
    let world_h = config
        .as_deref()
        .map(|cfg| cfg.world_height())
        .unwrap_or_else(|| I32F32::from_num(45));
    let inner = Vec2::new(MINIMAP_INNER_W, MINIMAP_INNER_H);

    let mut units: Vec<(Entity, PositionFixed, TeamId)> = unit_q
        .iter()
        .map(|(entity, pos, team)| (entity, *pos, *team))
        .collect();
    units.sort_by_key(|(entity, ..)| entity.to_bits());

    for (dot, mut node, mut background) in &mut dots {
        if let Some((_, pos, team)) = units.get(dot.0) {
            let point = minimap_position(*pos, world_w, world_h, inner);
            node.display = Display::Flex;
            node.left = Val::Px((point.x - 1.5).clamp(0.0, MINIMAP_INNER_W - 3.0));
            node.top = Val::Px((point.y - 1.5).clamp(0.0, MINIMAP_INNER_H - 3.0));
            background.0 = if team.is_blue() { BLUE_DOT } else { RED_DOT };
        } else {
            node.display = Display::None;
        }
    }

    if let Ok(mut view_node) = view_q.get_single_mut() {
        let camera = camera_q.iter().next();
        let window = windows.iter().next();
        match (camera, window) {
            (Some((_, cam_tf)), Some(window)) => {
                let scale = cam_tf.scale().x.max(0.001);
                let center = cam_tf.translation().truncate();
                let half = Vec2::new(window.width() * 0.5 / scale, window.height() * 0.5 / scale);
                let min = center - half;
                let max = center + half;
                let top_left = minimap_position(
                    PositionFixed {
                        x: I32F32::from_num(min.x),
                        y: I32F32::from_num(max.y),
                    },
                    world_w,
                    world_h,
                    inner,
                );
                let bottom_right = minimap_position(
                    PositionFixed {
                        x: I32F32::from_num(max.x),
                        y: I32F32::from_num(min.y),
                    },
                    world_w,
                    world_h,
                    inner,
                );
                view_node.display = Display::Flex;
                view_node.left = Val::Px(top_left.x);
                view_node.top = Val::Px(top_left.y);
                view_node.width = Val::Px((bottom_right.x - top_left.x).max(2.0));
                view_node.height = Val::Px((bottom_right.y - top_left.y).max(2.0));
            }
            _ => {
                view_node.display = Display::None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::state::QueueEntry;

    fn unit(entity: Entity, kind: UnitKind, team: TeamId, x: i32, y: i32) -> UnitInfo {
        UnitInfo {
            entity,
            pos: PositionFixed::from_ints(x, y),
            team,
            health: Health::new(kind.max_health()),
            compute: ComputeCost(kind.compute_cost()),
            kind,
        }
    }

    fn entities(n: usize) -> Vec<Entity> {
        let mut world = World::new();
        (0..n).map(|_| world.spawn_empty().id()).collect()
    }

    #[test]
    fn resource_percent_is_clamped() {
        assert_eq!(resource_percent(50, 100), 50.0);
        assert_eq!(resource_percent(200, 100), 100.0);
        assert_eq!(resource_percent(-10, 100), 0.0);
        assert_eq!(resource_percent(10, 0), 0.0);
    }

    #[test]
    fn minimap_maps_world_corners_with_north_up() {
        let inner = Vec2::new(180.0, 100.0);
        let w = I32F32::from_num(80);
        let h = I32F32::from_num(45);
        let bottom_left = minimap_position(PositionFixed::from_ints(0, 0), w, h, inner);
        let top_right = minimap_position(PositionFixed::from_ints(80, 45), w, h, inner);
        assert!((bottom_left.x - 0.0).abs() < 1e-3 && (bottom_left.y - 100.0).abs() < 1e-3);
        assert!((top_right.x - 180.0).abs() < 1e-3 && (top_right.y - 0.0).abs() < 1e-3);
    }

    #[test]
    fn plan_launch_from_command_post_prefers_marked_red_target() {
        let ids = entities(4);
        let units = vec![
            unit(ids[0], UnitKind::CommandPost, TeamId::BLUE, 10, 10),
            unit(ids[1], UnitKind::ReconDrone, TeamId::BLUE, 12, 10),
            unit(ids[2], UnitKind::SamSite, TeamId::RED, 40, 10),
            unit(ids[3], UnitKind::CuasTurret, TeamId::RED, 15, 10),
        ];
        let event = plan_launch(&units, Some(ids[2]), 2).unwrap();
        assert_eq!(event.team, TeamId::BLUE);
        assert_eq!(event.origin, PositionFixed::from_ints(10, 10));
        assert_eq!(event.target, PositionFixed::from_ints(40, 10));
        assert_eq!(event.target_entity, Some(ids[2]));
        assert_eq!(event.count, 2);

        let auto = plan_launch(&units, None, 2).unwrap();
        assert_eq!(auto.target_entity, Some(ids[3]));
    }

    #[test]
    fn plan_launch_requires_command_post_and_live_red_target() {
        let ids = entities(3);
        let no_post = vec![
            unit(ids[0], UnitKind::ReconDrone, TeamId::BLUE, 1, 1),
            unit(ids[1], UnitKind::Radar, TeamId::RED, 30, 30),
        ];
        assert!(plan_launch(&no_post, Some(ids[1]), 2).is_none());

        let mut dead_red = unit(ids[2], UnitKind::SamSite, TeamId::RED, 30, 30);
        dead_red.health.current = 0;
        let only_dead = vec![
            unit(ids[0], UnitKind::CommandPost, TeamId::BLUE, 5, 5),
            dead_red,
        ];
        assert!(plan_launch(&only_dead, Some(ids[2]), 2).is_none());
    }

    #[test]
    fn queue_entry_progress_uses_game_tick() {
        let entry = QueueEntry { started_tick: 30 };
        assert_eq!(queue_progress(entry.started_tick, 30), 0.0);
        assert!((queue_progress(entry.started_tick, 75) - 0.5).abs() < 1e-4);
        assert_eq!(queue_progress(entry.started_tick, 120), 1.0);
    }
}
