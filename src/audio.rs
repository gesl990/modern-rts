//! Original DSP-synthesized WAV playback with per-category rate limiting.

use std::collections::HashMap;

use bevy::audio::Volume;
use bevy::prelude::*;

use crate::rules::defs::WeaponKind;
use crate::settings::GameSettings;
use crate::sim::SimEvent;

#[derive(Resource, Clone)]
pub struct SoundBank {
    clips: HashMap<&'static str, Handle<AudioSource>>,
}

impl SoundBank {
    pub fn handle(&self, name: &'static str) -> Handle<AudioSource> {
        self.clips.get(name).cloned().unwrap_or_default()
    }
}

#[derive(Resource, Default)]
pub struct AudioThrottles {
    last_played: HashMap<&'static str, f64>,
}

#[derive(Resource, Default)]
pub struct UiSoundQueue(pub Vec<&'static str>);

pub fn spawn_clip(commands: &mut Commands, bank: &SoundBank, name: &'static str, volume: f32) {
    commands.spawn((
        AudioPlayer::new(bank.handle(name)),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume.max(0.0))),
    ));
}

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioThrottles>()
            .init_resource::<UiSoundQueue>()
            .add_systems(Startup, setup_audio)
            .add_systems(Update, play_frame_audio);
    }
}

fn setup_audio(mut commands: Commands, asset_server: Res<AssetServer>, settings: Res<GameSettings>) {
    let names = [
        "ui_click", "ui_confirm", "cannon", "artillery", "explosion", "explosion_big", "missile",
        "lmr_launch", "laser", "ciws", "drone_buzz", "jam", "emp", "radar_ping", "alarm",
        "build_done", "victory", "defeat", "bgm_loop",
    ];
    let mut clips = HashMap::new();
    for n in names {
        clips.insert(n, asset_server.load(format!("audio/{n}.wav")));
    }
    let bank = SoundBank { clips };
    let bgm = bank.handle("bgm_loop");
    commands.spawn((
        AudioPlayer::new(bgm),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(settings.volume * 0.24)),
    ));
    commands.insert_resource(bank);
}

fn play_frame_audio(
    time: Res<Time>,
    settings: Res<GameSettings>,
    bank: Option<Res<SoundBank>>,
    events: Res<crate::session::FrameSimEvents>,
    sim: Option<Res<crate::session::GameSim>>,
    mut throttles: ResMut<AudioThrottles>,
    mut ui_sounds: ResMut<UiSoundQueue>,
    mut commands: Commands,
) {
    let Some(bank) = bank else { return };
    let now = time.elapsed_secs_f64();
    let vol = settings.volume;

    for name in ui_sounds.0.drain(..) {
        spawn_clip(&mut commands, &bank, name, vol * 0.55);
    }

    for ev in &events.0 {
        let (clip, gap, gain) = match ev {
            SimEvent::Shot { kind, .. } => match kind {
                WeaponKind::Cannon => ("cannon", 0.09, 0.34),
                WeaponKind::Artillery => ("artillery", 0.14, 0.38),
                WeaponKind::RocketSalvo => ("missile", 0.11, 0.30),
                WeaponKind::AtMissile => ("missile", 0.13, 0.32),
                WeaponKind::Laser => ("laser", 0.12, 0.32),
                WeaponKind::Ciws | WeaponKind::Autocannon => ("ciws", 0.10, 0.24),
                WeaponKind::LmrSwarm => ("lmr_launch", 0.24, 0.40),
                _ => continue,
            },
            SimEvent::Explosion { big, air, .. } => {
                if matches!(big, true) { ("explosion_big", 0.16, 0.52) } else if matches!(air, true) { ("explosion", 0.15, 0.20) } else { ("explosion", 0.13, 0.34) }
            }
            SimEvent::EmpPulse { .. } => ("emp", 1.5, 0.70),
            SimEvent::ReconPulse { .. } => ("radar_ping", 0.8, 0.45),
            SimEvent::UnderAttack { team } => {
                // Local faction's alarm only (handled via match local team resource if present).
                if local_team_eq(team, crate::session::local_viewer_team()) { ("alarm", 4.5, 0.40) } else { continue; }
            }
            SimEvent::BuildingPlaced { team } => {
                if local_team_eq(team, crate::session::local_viewer_team()) { ("ui_confirm", 0.15, 0.35) } else { continue; }
            }
            SimEvent::BuildingDone { team } | SimEvent::UnitReady { team } => {
                if local_team_eq(team, crate::session::local_viewer_team()) { ("build_done", 0.35, 0.40) } else { continue; }
            }
            SimEvent::GameOver { winner } => {
                if sim.as_ref().map_or_else(
                    || team_opt_eq(winner, crate::session::local_viewer_team()),
                    |s| winner.is_some_and(|w| s.world.allied(w, s.local_team)),
                ) { ("victory", 999.0, 0.7) } else { ("defeat", 999.0, 0.65) }
            }
            SimEvent::DataLink { .. } => continue,
        };
        let ready = throttles.last_played.get(clip).map_or(true, |&t| now - t >= gap);
        if ready {
            throttles.last_played.insert(clip, now);
            spawn_clip(&mut commands, &bank, clip, vol * gain);
        }
    }
}

fn local_team_eq(team: &u8, local: u8) -> bool { *team == local }
fn team_opt_eq(winner: &Option<u8>, local: u8) -> bool { *winner == Some(local) }
