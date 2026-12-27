//! Menu, HUD, camera, input and world overlays.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};
use bevy::window::PrimaryWindow;
use fixed::types::I32F32;

use crate::game::{
    nearest_open_cell, placement_valid, Actor, Battlefield, Building, Cmd, Economy, Effects,
    Factions, GameClock, GameCommands, GamePhase, GameResult, GameSettings, Health, MoveGoal,
    Occupancy, Pos, Queues, Selected, Sfx, SfxQueue, Team,
};
use crate::model::*;

const LEFT_PANEL_W: f32 = 292.0;
const RIGHT_PANEL_W: f32 = 356.0;
const TOP_BAR_H: f32 = 44.0;
const BOTTOM_BAR_H: f32 = 30.0;

#[derive(Resource, Default)]
pub struct UiState {
    pub placement: Option<BuildingKind>,
    pub hover_cell: Option<(u16, u16)>,
    pub hover_valid: bool,
    pub notice: String,
    pub notice_timer: f32,
    pub drag_start_screen: Option<Vec2>,
    pub drag_start_world: Option<Vec2>,
    pub dragging: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub enum UiAction {
    SelectMap(usize),
    SelectFaction(Faction),
    StartGame,
    DeploySelected,
    PickBuilding(BuildingKind),
    Train(UnitKind),
    CancelPlacement,
    ReturnMenu,
}

#[derive(Component)]
struct MenuUi;
#[derive(Component)]
struct HudUi;
#[derive(Component)]
struct GameOverUi;
#[derive(Component)]
struct HudTopText;
#[derive(Component)]
struct HudSelectionText;
#[derive(Component)]
struct HudNoticeText;
#[derive(Component)]
struct HudQueueText;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiState>()
            .add_systems(Startup, spawn_camera)
            .add_systems(OnEnter(GamePhase::MainMenu), (reset_camera, spawn_menu))
            .add_systems(OnExit(GamePhase::MainMenu), cleanup_menu)
            .add_systems(
                OnEnter(GamePhase::Playing),
                (reset_camera, spawn_hud, reset_ui_state),
            )
            .add_systems(OnExit(GamePhase::Playing), cleanup_hud)
            .add_systems(OnEnter(GamePhase::GameOver), spawn_game_over)
            .add_systems(OnExit(GamePhase::GameOver), cleanup_game_over)
            .add_observer(on_button_activate)
            .add_systems(
                Update,
                camera_pan_zoom.run_if(in_state(GamePhase::Playing)),
            )
            .add_systems(
                Update,
                (world_input, draw_overlays, update_hud)
                    .chain()
                    .run_if(in_state(GamePhase::Playing)),
            )
            .add_systems(
                Update,
                update_menu_highlights.run_if(in_state(GamePhase::MainMenu)),
            );
    }
}

// ---------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scale: 1.0 / 15.0,
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_xyz(18.0, 20.0, 1000.0),
    ));
    commands.insert_resource(ClearColor(Color::srgb(0.012, 0.022, 0.035)));
}

fn reset_camera(mut cam: Query<(&mut Transform, &mut Projection), With<Camera2d>>) {
    for (mut transform, mut projection) in &mut cam {
        transform.translation.x = 18.0;
        transform.translation.y = 20.0;
        transform.translation.z = 1000.0;
        if let Projection::Orthographic(ortho) = &mut *projection {
            ortho.scale = 1.0 / 15.0;
        }
    }
}

fn camera_pan_zoom(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    mut cam: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    for (mut transform, mut projection) in &mut cam {
        let mut dir = Vec2::ZERO;
        if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
            dir.x -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
            dir.x += 1.0;
        }
        if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
            dir.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
            dir.y -= 1.0;
        }
        if dir != Vec2::ZERO {
            let speed = 26.0 * time.delta_secs();
            transform.translation.x =
                (transform.translation.x + dir.x * speed).clamp(0.0, MAP_W as f32);
            transform.translation.y =
                (transform.translation.y + dir.y * speed).clamp(0.0, MAP_H as f32);
        }
        if scroll.delta.y != 0.0 {
            if let Projection::Orthographic(ortho) = &mut *projection {
                ortho.scale = (ortho.scale * (1.0 - scroll.delta.y * 0.08)).clamp(1.0 / 24.0, 1.0 / 7.0);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// UI construction helpers
// ---------------------------------------------------------------------------

fn action_button(label: impl Into<String>, action: UiAction, width: f32, height: f32) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        action,
        Node {
            width: px(width),
            height: px(height),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.09, 0.13, 0.95)),
        BorderColor::all(Color::srgb(0.16, 0.34, 0.42)),
        children![(
            Text::new(label.into()),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::srgb(0.82, 0.92, 0.96)),
        )],
    )
}

fn title_text(text: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text.to_string()),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

// ---------------------------------------------------------------------------
// Main menu
// ---------------------------------------------------------------------------

fn spawn_menu(mut commands: Commands) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(px(22)),
                row_gap: px(10),
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.028, 0.045, 0.97)),
            MenuUi,
        ))
        .with_children(|root| {
            root.spawn(title_text(
                "IRON FRONTIER: UNMANNED ERA",
                46.0,
                Color::srgb(0.35, 0.88, 1.0),
            ));
            root.spawn(title_text(
                "ORIGINAL MODERN RTS  |  TWO ASYMMETRIC FACTIONS  |  FOUR THEATERS",
                15.0,
                Color::srgb(0.55, 0.72, 0.80),
            ));
            root.spawn(Node {
                margin: UiRect::top(px(8)),
                flex_direction: FlexDirection::Row,
                column_gap: px(12),
                ..default()
            })
            .with_children(|row| {
                for (index, map) in MAPS.iter().enumerate() {
                    row.spawn((
                        Button,
                        Hovered::default(),
                        UiAction::SelectMap(index),
                        Node {
                            width: px(292),
                            height: px(214),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::all(px(12)),
                            row_gap: px(6),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.04, 0.07, 0.10)),
                        BorderColor::all(Color::srgb(0.15, 0.30, 0.40)),
                    ))
                    .with_children(|card| {
                        card.spawn(title_text(
                            map.name,
                            22.0,
                            Color::srgb(0.95, 0.85, 0.50),
                        ));
                        card.spawn(title_text(
                            map.subtitle,
                            14.0,
                            Color::srgb(0.50, 0.85, 0.95),
                        ));
                        card.spawn((
                            Text::new(map.description.to_string()),
                            TextFont {
                                font_size: FontSize::Px(12.5),
                                ..default()
                            },
                            TextColor(Color::srgb(0.72, 0.80, 0.84)),
                            Node {
                                width: px(266),
                                ..default()
                            },
                        ));
                        card.spawn(title_text(
                            "72 x 40  |  4 orefields  |  click to select",
                            12.0,
                            Color::srgb(0.50, 0.62, 0.68),
                        ));
                    });
                }
            });

            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(14),
                margin: UiRect::top(px(4)),
                ..default()
            })
            .with_children(|row| {
                for faction in Faction::ALL {
                    row.spawn((
                        Button,
                        Hovered::default(),
                        UiAction::SelectFaction(faction),
                        Node {
                            width: px(590),
                            height: px(124),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::all(px(12)),
                            row_gap: px(5),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.04, 0.07, 0.10)),
                        BorderColor::all(Color::srgb(0.15, 0.30, 0.40)),
                    ))
                    .with_children(|card| {
                        card.spawn(title_text(faction.name(), 21.0, faction.color()));
                        card.spawn((
                            Text::new(faction.description().to_string()),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.75, 0.82, 0.86)),
                            Node {
                                width: px(560),
                                ..default()
                            },
                        ));
                    });
                }
            });

            root.spawn((
                Button,
                Hovered::default(),
                UiAction::StartGame,
                Node {
                    margin: UiRect::top(px(6)),
                    width: px(360),
                    height: px(56),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.05, 0.18, 0.22)),
                BorderColor::all(Color::srgb(0.35, 0.88, 1.0)),
                children![(
                    Text::new("DEPLOY TO BATTLE"),
                    TextFont {
                        font_size: FontSize::Px(24.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.96, 1.0)),
                )],
            ));

            root.spawn(title_text(
                "Select a theater and a faction. Build a base from your MCV, gather ore, produce modern unmanned forces and destroy the enemy command post.",
                13.0,
                Color::srgb(0.62, 0.72, 0.78),
            ));
            root.spawn(title_text(
                "LMB select / box select  |  RMB move or attack  |  WASD pan  |  Wheel zoom  |  Space deploy MCV  |  Esc cancel / deselect",
                12.0,
                Color::srgb(0.46, 0.56, 0.62),
            ));
        });
}

fn update_menu_highlights(
    settings: Res<GameSettings>,
    mut buttons: Query<(&UiAction, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (action, mut background, mut border) in &mut buttons {
        match action {
            UiAction::SelectMap(index) => {
                if *index == settings.map_index {
                    *background = BackgroundColor(Color::srgb(0.06, 0.14, 0.18));
                    *border = BorderColor::all(Color::srgb(0.40, 0.90, 1.0));
                } else {
                    *background = BackgroundColor(Color::srgb(0.04, 0.07, 0.10));
                    *border = BorderColor::all(Color::srgb(0.15, 0.30, 0.40));
                }
            }
            UiAction::SelectFaction(faction) => {
                if *faction == settings.player_faction {
                    *background = BackgroundColor(Color::srgb(0.07, 0.12, 0.16));
                    *border = BorderColor::all(faction.color());
                } else {
                    *background = BackgroundColor(Color::srgb(0.04, 0.07, 0.10));
                    *border = BorderColor::all(Color::srgb(0.15, 0.30, 0.40));
                }
            }
            _ => {}
        }
    }
}

fn cleanup_menu(mut commands: Commands, entities: Query<Entity, With<MenuUi>>) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// In-game HUD
// ---------------------------------------------------------------------------

fn reset_ui_state(mut ui: ResMut<UiState>) {
    *ui = UiState::default();
}

fn spawn_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            },
            HudUi,
        ))
        .with_children(|root| {
            // Top status bar.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(0),
                    left: px(0),
                    width: percent(100),
                    height: px(TOP_BAR_H),
                    padding: UiRect::all(px(8)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.08, 0.93)),
                children![(
                    Text::new("..."),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.70, 0.92, 1.0)),
                    HudTopText,
                )],
            ));

            // Left construction panel.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(50),
                    left: px(8),
                    width: px(276),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(8)),
                    row_gap: px(4),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.025, 0.055, 0.08, 0.90)),
                BorderColor::all(Color::srgb(0.14, 0.32, 0.40)),
            ))
            .with_children(|panel| {
                panel.spawn(title_text(
                    "CONSTRUCTION",
                    17.0,
                    Color::srgb(0.38, 0.86, 1.0),
                ));
                panel.spawn(action_button(
                    "DEPLOY SELECTED MCV  [SPACE]",
                    UiAction::DeploySelected,
                    258.0,
                    28.0,
                ));
                for kind in BuildingKind::PALETTE {
                    panel.spawn(action_button(
                        format!("{}   ${}   [{}]", kind.name(), kind.cost(), power_hint(kind)),
                        UiAction::PickBuilding(kind),
                        258.0,
                        25.0,
                    ));
                }
                panel.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(12.5),
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.84, 0.42)),
                    HudNoticeText,
                ));
            });

            // Right production panel.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(50),
                    right: px(8),
                    width: px(340),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(8)),
                    row_gap: px(3),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.025, 0.055, 0.08, 0.90)),
                BorderColor::all(Color::srgb(0.40, 0.26, 0.14)),
            ))
            .with_children(|panel| {
                panel.spawn(title_text(
                    "PRODUCTION",
                    17.0,
                    Color::srgb(1.0, 0.68, 0.42),
                ));
                for producer in ProducerKind::ALL {
                    panel.spawn(title_text(producer.name(), 13.0, Color::srgb(0.82, 0.72, 0.55)));
                    for unit in units_for(producer) {
                        panel.spawn(action_button(
                            format!(
                                "{}  ${}  c{}  {}t",
                                unit.name(),
                                unit.cost(),
                                unit.compute_cost(),
                                unit.build_ticks()
                            ),
                            UiAction::Train(unit),
                            322.0,
                            23.0,
                        ));
                    }
                }
                panel.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.86, 0.92)),
                    HudQueueText,
                ));
            });

            // Selection + notice panel at the bottom left.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(BOTTOM_BAR_H + 6.0),
                    left: px(8),
                    width: px(276),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.025, 0.055, 0.08, 0.90)),
                BorderColor::all(Color::srgb(0.14, 0.32, 0.40)),
                children![(
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.86, 0.94, 0.97)),
                    HudSelectionText,
                )],
            ));

            // Bottom controls strip.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(0),
                    left: px(0),
                    width: percent(100),
                    height: px(BOTTOM_BAR_H),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.08, 0.94)),
                children![(
                    Text::new("LMB select / box  |  RMB move or attack  |  WASD pan  |  Wheel zoom  |  Space deploy MCV  |  Esc cancel"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.52, 0.64, 0.70)),
                )],
            ));
        });
}

fn power_hint(kind: BuildingKind) -> String {
    if kind.power_out() > 0 {
        format!("+{}p", kind.power_out())
    } else if kind.power_use() > 0 {
        format!("-{}p", kind.power_use())
    } else {
        "tech".to_string()
    }
}

fn cleanup_hud(mut commands: Commands, entities: Query<Entity, With<HudUi>>) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// Game over screen
// ---------------------------------------------------------------------------

fn spawn_game_over(mut commands: Commands, result: Res<GameResult>) {
    let victory = result.winner == Some(PLAYER);
    let title = if victory { "VICTORY" } else { "DEFEAT" };
    let color = if victory {
        Color::srgb(0.4, 0.95, 0.8)
    } else {
        Color::srgb(1.0, 0.4, 0.35)
    };
    let subtitle = if victory {
        "Enemy command structure destroyed. Theater secured."
    } else {
        "Our command structure was lost. Enemy forces hold the theater."
    };
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(Color::srgba(0.012, 0.025, 0.04, 0.95)),
            GameOverUi,
        ))
        .with_children(|root| {
            root.spawn(title_text("BATTLE REPORT", 18.0, Color::srgb(0.55, 0.76, 0.85)));
            root.spawn(title_text(title, 64.0, color));
            root.spawn(title_text(subtitle, 17.0, Color::srgb(0.75, 0.84, 0.88)));
            root.spawn((
                Button,
                Hovered::default(),
                UiAction::ReturnMenu,
                Node {
                    margin: UiRect::top(px(10)),
                    width: px(280),
                    height: px(52),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.05, 0.16, 0.20)),
                BorderColor::all(Color::srgb(0.35, 0.88, 1.0)),
                children![(
                    Text::new("RETURN TO MAIN MENU"),
                    TextFont {
                        font_size: FontSize::Px(20.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.96, 1.0)),
                )],
            ));
        });
}

fn cleanup_game_over(mut commands: Commands, entities: Query<Entity, With<GameOverUi>>) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// Button activation observer
// ---------------------------------------------------------------------------

fn on_button_activate(
    activate: On<Activate>,
    actions: Query<&UiAction>,
    actors: Query<(Entity, &Team, &Actor, Option<&Selected>)>,
    mut settings: ResMut<GameSettings>,
    mut ui: ResMut<UiState>,
    mut commands: ResMut<GameCommands>,
    mut sfx: ResMut<SfxQueue>,
    mut next: ResMut<NextState<GamePhase>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    sfx.push(Sfx::Click);
    match *action {
        UiAction::SelectMap(index) => settings.map_index = index,
        UiAction::SelectFaction(faction) => settings.player_faction = faction,
        UiAction::StartGame => next.set(GamePhase::Playing),
        UiAction::DeploySelected => {
            let entity = actors
                .iter()
                .find(|(_, team, actor, selected)| {
                    team.0 == PLAYER
                        && selected.is_some()
                        && matches!(actor, Actor::Unit(UnitKind::Mcv))
                })
                .or_else(|| {
                    actors.iter().find(|(_, team, actor, _)| {
                        team.0 == PLAYER && matches!(actor, Actor::Unit(UnitKind::Mcv))
                    })
                })
                .map(|(entity, _, _, _)| entity);
            if let Some(entity) = entity {
                commands.push(Cmd::Deploy(entity));
            } else {
                ui.notice = "No MCV available to deploy".into();
                ui.notice_timer = 2.0;
            }
        }
        UiAction::PickBuilding(kind) => {
            ui.placement = Some(kind);
            ui.notice = format!("Placing {} - LMB to confirm, RMB/Esc to cancel", kind.name());
            ui.notice_timer = 2.5;
        }
        UiAction::Train(unit) => {
            commands.push(Cmd::Train {
                team: PLAYER,
                unit,
            });
        }
        UiAction::CancelPlacement => {
            ui.placement = None;
        }
        UiAction::ReturnMenu => next.set(GamePhase::MainMenu),
    }
}

// ---------------------------------------------------------------------------
// World input
// ---------------------------------------------------------------------------

fn pointer_over_ui(cursor: Vec2, window: &Window) -> bool {
    cursor.x < LEFT_PANEL_W
        || cursor.x > window.width() - RIGHT_PANEL_W
        || cursor.y < TOP_BAR_H
        || cursor.y > window.height() - BOTTOM_BAR_H
}

fn cursor_world(
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<Vec2> {
    let cursor = window.cursor_position()?;
    camera.viewport_to_world_2d(camera_transform, cursor).ok()
}

fn world_input(
    mut commands: Commands,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    battle: Res<Battlefield>,
    occupancy: Res<Occupancy>,
    economy: Res<Economy>,
    actors: Query<(Entity, &Team, &Actor, &Pos, &Health, Option<&Selected>)>,
    buildings: Query<(Entity, &Team, &Building)>,
    selected_q: Query<Entity, With<Selected>>,
    mut ui: ResMut<UiState>,
    mut cmd_queue: ResMut<GameCommands>,
    mut sfx: ResMut<SfxQueue>,
) {
    let (camera, camera_transform) = *camera_q;
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let over_ui = pointer_over_ui(cursor, &window);
    let Some(world) = cursor_world(&window, camera, camera_transform) else {
        return;
    };

    let clear_selection = |commands: &mut Commands| {
        for entity in &selected_q {
            commands.entity(entity).remove::<Selected>();
        }
    };

    // Esc always cancels placement and clears selection.
    if keys.just_pressed(KeyCode::Escape) {
        ui.placement = None;
        ui.hover_cell = None;
        clear_selection(&mut commands);
        return;
    }

    // Placement mode.
    if let Some(kind) = ui.placement {
        if mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::KeyX) {
            ui.placement = None;
            ui.hover_cell = None;
            return;
        }
        let wx = I32F32::from_num(world.x);
        let wy = I32F32::from_num(world.y);
        if let Some(under) = world_to_cell(wx, wy) {
            let (w, h) = kind.footprint();
            let cell = (
                under.0.saturating_sub((w - 1) / 2),
                under.1.saturating_sub((h - 1) / 2),
            );
            let team_buildings: Vec<(BuildingKind, (u16, u16))> = buildings
                .iter()
                .filter(|(_, team, _)| team.0 == PLAYER)
                .map(|(_, _, b)| (b.kind, b.cell))
                .collect();
            let valid = placement_valid(
                &battle,
                &occupancy,
                kind,
                cell,
                &team_buildings,
            ) && economy.credits[PLAYER as usize] >= kind.cost();
            ui.hover_cell = Some(cell);
            ui.hover_valid = valid;
            if mouse.just_pressed(MouseButton::Left) && !over_ui {
                if valid {
                    cmd_queue.push(Cmd::PlaceBuilding {
                        team: PLAYER,
                        kind,
                        cell,
                    });
                    if !keys.pressed(KeyCode::ShiftLeft) && !keys.pressed(KeyCode::ShiftRight) {
                        ui.placement = None;
                    }
                } else {
                    ui.notice = "Cannot build there (radius, terrain, ore or occupancy)".into();
                    ui.notice_timer = 2.5;
                    sfx.push(Sfx::Click);
                }
            }
        } else {
            ui.hover_cell = None;
            ui.hover_valid = false;
        }
        return;
    }

    // D: deploy selected MCV.
    if keys.just_pressed(KeyCode::Space) {
        for (entity, team, actor, _pos, _health, selected) in &actors {
            if team.0 == PLAYER
                && selected.is_some()
                && matches!(actor, Actor::Unit(UnitKind::Mcv))
            {
                cmd_queue.push(Cmd::Deploy(entity));
            }
        }
    }

    // Start a possible box selection.
    if mouse.just_pressed(MouseButton::Left) && !over_ui {
        ui.drag_start_screen = Some(cursor);
        ui.drag_start_world = Some(world);
        ui.dragging = false;
    }
    if mouse.pressed(MouseButton::Left) {
        if let Some(start) = ui.drag_start_screen {
            if cursor.distance(start) > 6.0 {
                ui.dragging = true;
            }
        }
    }

    // Finish selection on release.
    if mouse.just_released(MouseButton::Left) {
        if let Some(start_world) = ui.drag_start_world {
            let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
            let mut chosen: Vec<Entity> = Vec::new();
            if ui.dragging {
                let min = start_world.min(world);
                let max = start_world.max(world);
                for (entity, team, actor, pos, _health, _selected) in &actors {
                    if team.0 != PLAYER {
                        continue;
                    }
                    if !matches!(actor, Actor::Unit(_)) {
                        continue;
                    }
                    let p = Vec2::new(pos.x.to_num::<f32>(), pos.y.to_num::<f32>());
                    if p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y {
                        chosen.push(entity);
                    }
                }
            } else {
                let click_w = Vec2::new(world.x, world.y);
                let mut best: Option<(f32, Entity)> = None;
                for (entity, team, actor, pos, _health, _selected) in &actors {
                    if team.0 != PLAYER {
                        continue;
                    }
                    if !matches!(actor, Actor::Unit(_)) {
                        continue;
                    }
                    let p = Vec2::new(pos.x.to_num::<f32>(), pos.y.to_num::<f32>());
                    let d = p.distance(click_w);
                    if d <= 0.75 && best.map_or(true, |(bd, _)| d < bd) {
                        best = Some((d, entity));
                    }
                }
                if let Some((_, entity)) = best {
                    chosen.push(entity);
                } else {
                    // Try a player building under the cursor cell.
                    if let Some(cell) = world_to_cell(
                        I32F32::from_num(world.x),
                        I32F32::from_num(world.y),
                    ) {
                        for (entity, team, building) in &buildings {
                            if team.0 != PLAYER {
                                continue;
                            }
                            if footprint_cells(building.kind, building.cell)
                                .iter()
                                .any(|&c| c == cell)
                            {
                                chosen.push(entity);
                                break;
                            }
                        }
                    }
                }
            }
            if !shift {
                clear_selection(&mut commands);
            }
            for entity in chosen {
                commands.entity(entity).insert(Selected);
            }
        }
        ui.drag_start_screen = None;
        ui.drag_start_world = None;
        ui.dragging = false;
    }

    // Right click: move / attack order.
    if mouse.just_pressed(MouseButton::Right) && !over_ui {
        if let Some(cell) = world_to_cell(
            I32F32::from_num(world.x),
            I32F32::from_num(world.y),
        ) {
            let goal = nearest_open_cell(&battle.terrain, cell);
            let mut moved = false;
            for (entity, team, actor, _pos, _health, selected) in &actors {
                if team.0 == PLAYER && selected.is_some() && matches!(actor, Actor::Unit(_)) {
                    commands.entity(entity).insert(MoveGoal { cell: goal });
                    moved = true;
                }
            }
            if moved {
                sfx.push(Sfx::Click);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Overlays (Gizmos): selection box, build ghost, health bars, tracers, blasts
// ---------------------------------------------------------------------------

fn draw_overlays(
    mut gizmos: Gizmos,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_q: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    actors: Query<(&Pos, &Actor, &Health, Option<&Selected>)>,
    buildings: Query<(&Team, &Building)>,
    effects: Res<Effects>,
    ui: Res<UiState>,
) {
    let (camera, camera_transform) = *camera_q;

    // Selection rectangle.
    if ui.dragging {
        if let (Some(start), Some(cur)) = (
            ui.drag_start_world,
            cursor_world(&window, camera, camera_transform),
        ) {
            let min = start.min(cur);
            let max = start.max(cur);
            let color = Color::srgb(0.75, 1.0, 0.45);
            let a = Vec2::new(min.x, min.y);
            let b = Vec2::new(max.x, min.y);
            let c = Vec2::new(max.x, max.y);
            let d = Vec2::new(min.x, max.y);
            gizmos.line_2d(a, b, color);
            gizmos.line_2d(b, c, color);
            gizmos.line_2d(c, d, color);
            gizmos.line_2d(d, a, color);
        }
    }

    // Build radius rings and ghost footprint.
    if let Some(kind) = ui.placement {
        for (team, building) in &buildings {
            if team.0 == PLAYER && building.kind == BuildingKind::CommandCenter {
                let (cx, cy) = building_center_pos(building.kind, building.cell);
                gizmos.circle_2d(
                    Vec2::new(cx.to_num::<f32>(), cy.to_num::<f32>()),
                    BUILD_RADIUS as f32,
                    Color::srgba(0.25, 0.8, 1.0, 0.35),
                );
            }
        }
        if let Some(cell) = ui.hover_cell {
            let (w, h) = kind.footprint();
            let x0 = cell.0 as f32;
            let y0 = cell.1 as f32;
            let x1 = x0 + w as f32;
            let y1 = y0 + h as f32;
            let color = if ui.hover_valid {
                Color::srgb(0.35, 1.0, 0.5)
            } else {
                Color::srgb(1.0, 0.3, 0.3)
            };
            gizmos.line_2d(Vec2::new(x0, y0), Vec2::new(x1, y0), color);
            gizmos.line_2d(Vec2::new(x1, y0), Vec2::new(x1, y1), color);
            gizmos.line_2d(Vec2::new(x1, y1), Vec2::new(x0, y1), color);
            gizmos.line_2d(Vec2::new(x0, y1), Vec2::new(x0, y0), color);
        }
    }

    // Unit rings and health bars.
    for (pos, actor, health, selected) in &actors {
        let p = Vec2::new(pos.x.to_num::<f32>(), pos.y.to_num::<f32>());
        if selected.is_some() {
            gizmos.circle_2d(p, 0.75, Color::srgb(0.85, 1.0, 0.45));
        }
        if health.current < health.max && health.current > 0 {
            let ratio = (health.current as f32 / health.max as f32).clamp(0.0, 1.0);
            let width = 0.95;
            let y = p.y + match actor {
                Actor::Building(_) => 1.75,
                _ => 0.72,
            };
            let left = p.x - width * 0.5;
            let right = p.x + width * 0.5;
            gizmos.line_2d(Vec2::new(left, y), Vec2::new(right, y), Color::srgba(0.15, 0.05, 0.05, 0.9));
            gizmos.line_2d(
                Vec2::new(left, y),
                Vec2::new(left + width * ratio, y),
                Color::srgb(0.3, 0.95, 0.45),
            );
        }
        if actor.is_building() {
            if let Actor::Building(BuildingKind::CommandCenter) = actor {
                gizmos.circle_2d(p, 1.9, Color::srgba(0.25, 0.8, 1.0, 0.25));
            }
        }
    }

    // Tracers.
    for tracer in &effects.tracers {
        let alpha = (tracer.ttl as f32 / 9.0).clamp(0.0, 1.0);
        let color = tracer.color.with_alpha(alpha);
        let from = Vec2::new(tracer.from.0, tracer.from.1);
        let to = Vec2::new(tracer.to.0, tracer.to.1);
        gizmos.line_2d(from, to, color);
        if tracer.weapon == WeaponKind::Laser {
            let glow = color.with_alpha(alpha * 0.4);
            gizmos.line_2d(from, to, glow);
        }
    }

    // Explosions.
    for fx in &effects.explosions {
        let t = 1.0 - fx.ttl as f32 / fx.max_ttl as f32;
        let p = Vec2::new(fx.pos.0, fx.pos.1);
        let r = fx.radius * (0.35 + 0.9 * t);
        gizmos.circle_2d(p, r, Color::srgba(1.0, 0.68, 0.25, (1.0 - t).max(0.0)));
        gizmos.circle_2d(
            p,
            fx.radius * 0.5 * t,
            Color::srgba(1.0, 0.9, 0.5, (1.0 - t).max(0.0) * 0.6),
        );
    }
}

// ---------------------------------------------------------------------------
// Per-frame HUD text refresh
// ---------------------------------------------------------------------------

fn update_hud(
    time: Res<Time>,
    economy: Res<Economy>,
    factions: Res<Factions>,
    clock: Res<GameClock>,
    queues: Res<Queues>,
    actors: Query<(&Team, &Actor, &Health, Option<&Selected>, Option<&Building>)>,
    mut texts: Query<(
        &mut Text,
        Option<&HudTopText>,
        Option<&HudSelectionText>,
        Option<&HudNoticeText>,
        Option<&HudQueueText>,
    )>,
    mut ui: ResMut<UiState>,
) {
    if ui.notice_timer > 0.0 {
        ui.notice_timer -= time.delta_secs();
        if ui.notice_timer <= 0.0 {
            ui.notice.clear();
        }
    }

    let team = PLAYER as usize;
    let faction = factions.team[team];
    let power_online = economy.power_prod[team] >= economy.power_use[team];
    let compute_online = economy.compute_prod[team] >= economy.compute_use[team];
    let mut top = format!(
        "{}  |  CREDITS {}  |  POWER {}/{}  |  COMPUTE {}/{}  |  TICK {}",
        faction.short(),
        economy.credits[team],
        economy.power_prod[team],
        economy.power_use[team],
        economy.compute_prod[team],
        economy.compute_use[team],
        clock.0
    );
    if faction == Faction::BlueShield {
        let has_command = actors.iter().any(|(t, a, ..)| {
            t.0 == PLAYER as u8 && matches!(a, Actor::Building(BuildingKind::CommandCenter))
        });
        top.push_str(if power_online && compute_online && has_command {
            "  |  UPLINK ONLINE +20% RANGE"
        } else if !has_command {
            "  |  UPLINK STANDBY"
        } else {
            "  |  UPLINK OFFLINE"
        });
    } else {
        top.push_str("  |  SALVAGE ACTIVE");
    }
    if !power_online {
        top.push_str("  |  LOW POWER");
    }

    let selected: Vec<(&Actor, &Health, Option<&Building>)> = actors
        .iter()
        .filter(|(_, _, _, selected, _)| selected.is_some())
        .map(|(_, actor, health, _, building)| (actor, health, building))
        .collect();
    let selection_text = if selected.is_empty() {
        "NO SELECTION\nLMB select or box-select units | RMB move / attack\nSpace deploy MCV | Esc cancel".to_string()
    } else {
        let (actor, health, building) = selected[0];
        let status = if let Some(b) = building {
            if b.under_construction > 0 {
                format!("BUILDING {}/{}", b.total_build - b.under_construction, b.total_build)
            } else {
                "ONLINE".to_string()
            }
        } else {
            String::new()
        };
        format!(
            "SELECTED {}  |  {}  HP {}/{}\n{}",
            selected.len(),
            actor.name(),
            health.current,
            health.max,
            status
        )
    };

    let names = ["ARMS", "WAR", "DRONE", "ROBOT"];
    let mut queue_parts = Vec::new();
    for (i, producer) in ProducerKind::ALL.iter().enumerate() {
        let q = &queues.queues[team][producer.index()];
        if let Some(item) = q.first() {
            queue_parts.push(format!(
                "{} {} {}/{} x{}",
                names[i],
                item.unit.name(),
                item.remaining,
                item.total,
                q.len()
            ));
        } else {
            queue_parts.push(format!("{} -", names[i]));
        }
    }
    let queue_text = format!("QUEUES\n{}", queue_parts.join("\n"));

    let notice = ui.notice.clone();
    for (mut text, top_mark, selection_mark, notice_mark, queue_mark) in &mut texts {
        if top_mark.is_some() {
            **text = top.clone();
        }
        if selection_mark.is_some() {
            **text = selection_text.clone();
        }
        if notice_mark.is_some() {
            **text = notice.clone();
        }
        if queue_mark.is_some() {
            **text = queue_text.clone();
        }
    }
}
