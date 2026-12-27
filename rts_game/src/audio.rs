//! Original procedural sound effects and ambient music.

use bevy::prelude::*;

use crate::game::{Sfx, SfxQueue};

pub struct AudioPlugin;

#[derive(Resource)]
struct SfxHandles {
    click: Handle<AudioSource>,
    deploy: Handle<AudioSource>,
    build_start: Handle<AudioSource>,
    build_complete: Handle<AudioSource>,
    train_done: Handle<AudioSource>,
    cannon: Handle<AudioSource>,
    laser: Handle<AudioSource>,
    missile: Handle<AudioSource>,
    explosion: Handle<AudioSource>,
    alert: Handle<AudioSource>,
    victory: Handle<AudioSource>,
    defeat: Handle<AudioSource>,
}

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_audio)
            .add_systems(Update, play_sfx)
            .add_systems(Startup, start_ambient);
    }
}

fn load_audio(asset_server: Res<AssetServer>, mut commands: Commands) {
    commands.insert_resource(SfxHandles {
        click: asset_server.load("audio/ui_click.wav"),
        deploy: asset_server.load("audio/deploy.wav"),
        build_start: asset_server.load("audio/build_start.wav"),
        build_complete: asset_server.load("audio/build_complete.wav"),
        train_done: asset_server.load("audio/train_done.wav"),
        cannon: asset_server.load("audio/cannon.wav"),
        laser: asset_server.load("audio/laser.wav"),
        missile: asset_server.load("audio/missile.wav"),
        explosion: asset_server.load("audio/explosion.wav"),
        alert: asset_server.load("audio/alert.wav"),
        victory: asset_server.load("audio/victory.wav"),
        defeat: asset_server.load("audio/defeat.wav"),
    });
}

fn play_sfx(
    mut commands: Commands,
    handles: Option<Res<SfxHandles>>,
    mut queue: ResMut<SfxQueue>,
) {
    let Some(handles) = handles else {
        queue.queue.clear();
        return;
    };
    for sfx in queue.queue.drain(..) {
        let handle = match sfx {
            Sfx::Click => &handles.click,
            Sfx::Deploy => &handles.deploy,
            Sfx::BuildStart => &handles.build_start,
            Sfx::BuildComplete => &handles.build_complete,
            Sfx::TrainDone => &handles.train_done,
            Sfx::Cannon => &handles.cannon,
            Sfx::Laser => &handles.laser,
            Sfx::Missile => &handles.missile,
            Sfx::Explosion => &handles.explosion,
            Sfx::Alert => &handles.alert,
            Sfx::Victory => &handles.victory,
            Sfx::Defeat => &handles.defeat,
        };
        commands.spawn((AudioPlayer::new(handle.clone()), PlaybackSettings::DESPAWN));
    }
}

fn start_ambient(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        AudioPlayer::new(asset_server.load("audio/ambient.wav")),
        PlaybackSettings::LOOP,
    ));
}
