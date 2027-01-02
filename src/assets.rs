//! Asset directory resolution, embedded-style bundled Chinese fonts, and SVG->PNG icon handles.

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::text::FontSource;

use crate::rules::defs::{BuildingKind, UnitKind};

pub fn resolve_asset_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RTS_ASSETS_DIR") {
        let p = PathBuf::from(dir);
        if p.is_dir() { return p; }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("Resources").join("assets"));
            }
        }
    }
    for c in &candidates {
        if c.is_dir() { return c.canonicalize().unwrap_or_else(|_| c.clone()); }
    }
    candidates.into_iter().next().unwrap_or_else(|| PathBuf::from("assets"))
}

#[derive(Resource, Clone)]
pub struct GameFonts {
    pub regular: FontSource,
    pub bold: FontSource,
}

#[derive(Component, Clone, Copy, Default)]
pub struct BoldText;

#[derive(Component)]
struct FontAssigned;

#[derive(Resource, Clone)]
pub struct IconBank {
    pub map: HashMap<String, Handle<Image>>,
}

impl IconBank {
    pub fn get(&self, key: &str) -> Handle<Image> {
        self.map.get(key).cloned().unwrap_or_default()
    }
    pub fn unit(&self, kind: UnitKind) -> Handle<Image> { self.get(kind.def().icon) }
    pub fn building(&self, kind: BuildingKind) -> Handle<Image> { self.get(kind.def().icon) }
}

pub struct UiAssetsPlugin;

impl Plugin for UiAssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_fonts_and_icons)
            .add_systems(PostUpdate, apply_fonts.before(bevy::ui::UiSystems::Content));
    }
}

fn load_fonts_and_icons(mut commands: Commands, asset_server: Res<AssetServer>) {
    let regular: Handle<Font> = asset_server.load("fonts/ui_regular.otf");
    let bold: Handle<Font> = asset_server.load("fonts/ui_bold.otf");
    commands.insert_resource(GameFonts {
        regular: FontSource::Handle(regular),
        bold: FontSource::Handle(bold),
    });
    let mut map = HashMap::new();
    let keys = [
        "u_mcv_b", "u_recon_b", "u_ifv_b", "u_mbt_b", "u_how_b", "u_mlrs_b", "u_laser_b", "u_ciws_b", "u_lmr_b", "u_ew_b",
        "u_mcv_s", "u_recon_s", "u_ugv_s", "u_fpv_s", "u_lmr_s", "u_bomber_s", "u_ciws_s", "u_jam_s", "u_rocket_s", "u_mech_s",
        "b_solar", "b_nuclear", "b_ore",
        "b_hq_b", "b_power_b", "b_comp_b", "b_armor_b", "b_arty_b", "b_radar_b", "b_laser_b", "b_ciws_b", "b_ew_b",
        "b_hive_s", "b_fusion_s", "b_edge_s", "b_uavfac_s", "b_airfac_s", "b_relay_s", "b_laser_s", "b_ciws_s", "b_jam_s",
        "px_mcv", "px_gun", "px_rocket", "px_moto", "px_suicide", "px_fpv", "px_rpg", "px_sniper", "px_manpads", "px_tunnel", "px_scud",
        "px_cave", "px_gen", "px_cache", "px_dshop", "px_garage", "px_snest", "px_ied", "px_manpad", "px_scan",
        "p_emp", "p_recon", "f_0", "f_1", "f_2", "logo", "app_icon",
    ];
    for k in keys {
        let h: Handle<Image> = asset_server.load(format!("icons/{k}.png"));
        map.insert(k.to_string(), h);
    }
    commands.insert_resource(IconBank { map });
}

fn apply_fonts(
    fonts: Option<Res<GameFonts>>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut TextFont, Option<&BoldText>), Without<FontAssigned>>,
) {
    let Some(fonts) = fonts else { return };
    for (entity, mut text_font, bold) in &mut query {
        if text_font.font == FontSource::default() {
            text_font.font = if bold.is_some() { fonts.bold.clone() } else { fonts.regular.clone() };
        }
        commands.entity(entity).insert(FontAssigned);
    }
}
