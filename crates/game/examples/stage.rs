//! The title screen's film without the game around it, for quick pictures:
//! `cargo run -p game --example stage -- --shot /tmp/a.png --size 960x540 --t 2 --act 0 --quality 1`.
//! For a clip: `--short 3.5` cuts after that many seconds, `--tick 0.05` is the time from one frame to the next.
//! `--dim 0.5`, `--no-cards`, `--off 3` (hand over after 3 s), `--seed 9`.
#[path = "../src/stage.rs"]
#[allow(dead_code)]
mod stage;

use bevy::prelude::*;
use catsim::town::Town;
use stage::{Stage, StagePlugin};

fn main() {
    let mut app = harness::app("Stage");
    let args = app.world().resource::<harness::Args>().clone();
    let quality = args.num("quality", 1.0) as u8;
    let town = Town::first(args.num("seed", Town::DEFAULT_SEED as f32) as u32);
    app.add_plugins(catworld::CatWorldPlugin { quality, town: std::sync::Arc::new(town) })
        .add_plugins((catfur::CatFurPlugin, StagePlugin))
        .insert_resource(catfur::FurSettings { quality: quality as usize, ..default() })
        .insert_resource(Stage { on: true, dim: args.num("dim", 0.0), cards: !args.has("no-cards"), ..default() })
        .add_systems(Startup, eye)
        .add_systems(Update, (leave, hurry));
    if args.has("tick") {
        let tick = std::time::Duration::from_secs_f32(args.num("tick", 0.05));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(tick));
    }
    app.run();
}

fn eye(mut c: Commands, view: Res<harness::View>, quality: Res<catworld::Quality>) {
    let lens = PerspectiveProjection { near: 0.02, far: 400.0, ..default() };
    let mut eye = c.spawn((
        Camera3d::default(),
        view.target(),
        Projection::from(lens),
        Transform::from_xyz(3.0, 1.5, 12.0).looking_at(Vec3::Y, Vec3::Y),
        bevy::core_pipeline::tonemapping::Tonemapping::AgX,
        IsDefaultUiCamera,
        catworld::WorldCamera,
        bevy::camera::ShadowLodOrigin,
        bevy::camera::Hdr,
        bevy::post_process::bloom::Bloom { intensity: 0.06, ..bevy::post_process::bloom::Bloom::NATURAL },
    ));
    if quality.0 == 0 {
        eye.insert(Msaa::Off);
    }
}

fn leave(args: Res<harness::Args>, time: Res<Time>, mut stage: ResMut<Stage>) {
    if args.has("off") && time.elapsed_secs() > args.num("off", 0.0) {
        stage.on = false;
    }
}

fn hurry(args: Res<harness::Args>, time: Res<Time>, mut stage: ResMut<Stage>) {
    if args.has("short") {
        stage.shot = (time.elapsed_secs() / args.num("short", 4.0)) as usize;
    }
}
