//! The eye that follows the cat: behind it and out of the walls, or in its head.

use crate::client::{Client, Stage, Streets};
use crate::input::{Controls, Device};
use crate::settings::Settings;
use bevy::prelude::*;
use catsim::collision::Shape;
use catsim::movement::Mode;
use catsim::town::ItemType;
use catsim::world::GameEvent;
use std::f32::consts::{PI, TAU};

#[derive(Component)]
pub struct Eye;

#[derive(Resource)]
pub struct CameraRig {
    pub yaw: f32,
    /// Down is positive.
    pub pitch: f32,
    pub distance: f32,
    /// Distance after walls had their say.
    reach: f32,
    target: Vec3,
    shake: f32,
    fov: f32,
    started: bool,
    /// The head of the player's cat: place and which way it looks. Written by the actors.
    pub head: Option<(Vec3, Vec3)>,
}
impl Default for CameraRig {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.18,
            distance: 1.5,
            reach: 1.5,
            target: Vec3::ZERO,
            shake: 0.0,
            fov: 56.0,
            started: false,
            head: None,
        }
    }
}

const PITCH: (f32, f32) = (-0.55, 1.25);
const DISTANCE: (f32, f32) = (0.7, 5.0);
/// Room between the eye and whatever is behind it.
const PADDING: f32 = 0.07;
const NEAREST: f32 = 0.3;

fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}
fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}
/// Things too thin to be worth jumping forward for.
fn is_slim(kind: ItemType) -> bool {
    use ItemType::*;
    matches!(kind, Bough | Drainpipe | Lamp | Post | Bottle | Pot | Bowl | Gnome | Mailbox | Trellis)
}
fn wide(v: Vec3) -> [f64; 3] {
    v.as_dvec3().to_array()
}

pub fn follow(
    time: Res<Time>,
    client: Res<Client>,
    streets: Res<Streets>,
    controls: Res<Controls>,
    settings: Res<Settings>,
    mut rig: ResMut<CameraRig>,
    mut eye: Query<(&mut Transform, &mut Projection), With<Eye>>,
) {
    let Some(me) = client.me() else { return };
    let rig = &mut *rig;
    let dt = time.delta_secs().min(0.1);
    let town = &streets.0;
    let at = Vec3::new(me.x as f32, me.y as f32, me.z as f32);
    let velocity = Vec3::new(me.vx as f32, me.vy as f32, me.vz as f32);
    let speed = velocity.xz().length();
    let playing = client.stage.in_game();

    if !rig.started {
        rig.started = true;
        rig.yaw = me.yaw as f32;
        rig.target = at;
    }
    let first_person = settings.first_person && playing && me.mode != Mode::Down;
    if playing {
        rig.yaw -= controls.look.x;
        rig.pitch = (rig.pitch + controls.look.y).clamp(PITCH.0, PITCH.1);
        rig.distance = (rig.distance * (1.0 + controls.zoom)).clamp(DISTANCE.0, DISTANCE.1);
        // Left alone, it drifts back behind a cat on the move. A thumb has less time to steer it.
        let patience = if controls.device == Device::Touch { 0.7 } else { 1.6 };
        if controls.idle > patience && client.stage == Stage::Play {
            let climbing = me.mode == Mode::Climb;
            let behind = if climbing { f32::atan2(-me.nx as f32, -me.nz as f32) } else { me.yaw as f32 };
            // Walking towards the camera must not make it spin.
            let off = turn(rig.yaw, behind);
            if climbing || (speed > 0.6 && off.abs() < 2.5) {
                let rate = if climbing { 2.0 } else { (speed * 0.5).min(1.8) };
                rig.yaw += off * ease(rate, dt);
                rig.pitch += (0.2 - rig.pitch) * ease(0.6, dt);
            }
        }
    } else {
        rig.yaw += dt * 0.12;
        rig.pitch += (0.14 - rig.pitch) * ease(2.0, dt);
        rig.distance += (1.5 - rig.distance) * ease(2.0, dt);
    }
    rig.yaw = rig.yaw.rem_euclid(TAU);

    for event in &client.news {
        rig.shake += match event {
            GameEvent::Hit { id, v, .. } if *id == me.id => 0.5 + *v as f32 * 0.03,
            GameEvent::Hit { by: Some(by), .. } if *by == me.id => 0.25,
            GameEvent::Break { item, v, .. } => {
                let far = town.items[*item as usize].position().distance(at);
                (*v as f32 * 0.12).min(0.7) * (1.0 - far / 6.0).max(0.0)
            }
            _ => 0.0,
        };
    }
    rig.shake = (rig.shake.min(1.0) - dt * 2.4).max(0.0);

    let (sy, cy) = rig.yaw.sin_cos();
    let (sp, cp) = rig.pitch.sin_cos();
    let ahead = Vec3::new(sy * cp, -sp, cy * cp);
    let height = 0.27 - 0.1 * me.crouch as f32;
    let goal = at + Vec3::Y * height * me.scale as f32;
    // Up and down more softly than sideways, or stairs would rattle it.
    let jump = goal.distance(rig.target) > 3.0;
    let (flat, up) = if jump { (1.0, 1.0) } else { (ease(26.0, dt), ease(9.0, dt)) };
    rig.target.x += (goal.x - rig.target.x) * flat;
    rig.target.z += (goal.z - rig.target.z) * flat;
    rig.target.y += (goal.y - rig.target.y) * up;

    rig.target.y = rig.target.y.max(at.y + 0.12);
    // Next to a wall, or on it, the point to look from has to stand clear of it.
    let mut pivot = rig.target;
    for _ in 0..2 {
        let (y, r) = (f64::from(pivot.y), f64::from(PADDING) + 0.02);
        let Some(wall) = town.collision.overlap(f64::from(pivot.x), f64::from(pivot.z), (y, y + 0.02), r) else { break };
        pivot += Vec3::new((wall.nx * wall.depth) as f32, 0.0, (wall.nz * wall.depth) as f32);
    }

    let shapes = |s: &Shape| {
        let item = town.item_of(s.id);
        is_slim(item.kind) || item.broken
    };
    let free = town.collision.ray_through(wide(pivot), wide(-ahead), f64::from(rig.distance) + 0.1, f64::from(PADDING), shapes) as f32;
    let room = (free - 0.05).clamp(NEAREST, rig.distance);
    let quick = if room < rig.reach { 30.0 } else { 3.0 };
    rig.reach += (room - rig.reach) * if jump { 1.0 } else { ease(quick, dt) };
    // Never past a wall, not even while easing.
    rig.reach = rig.reach.min(free.max(NEAREST));

    let Ok((mut place, mut projection)) = eye.single_mut() else {
        return;
    };
    let t = time.elapsed_secs();
    let shake = rig.shake * rig.shake * settings.shake as f32 / 100.0;
    let wobble = Vec3::new((t * 47.0).sin(), (t * 59.0).sin(), (t * 41.0).cos()) * shake * 0.03;
    let base = if first_person { 74.0 } else { 56.0 };
    let want = base + (speed - 3.0).clamp(0.0, 5.5) * 1.7 + if client.pace() < 0.9 && client.pace() > 0.0 { 7.0 } else { 0.0 };
    rig.fov += (want - rig.fov) * ease(5.0, dt);
    if let Projection::Perspective(p) = &mut *projection {
        p.fov = rig.fov.to_radians();
    }
    if first_person && let Some((head, _)) = rig.head {
        let level = Vec3::new(sy, 0.0, cy);
        *place = Transform::from_translation(head + level * 0.05 + Vec3::Y * 0.015 + wobble * 0.3).looking_to(ahead, Vec3::Y);
        return;
    }
    let mut eye = pivot - ahead * rig.reach;
    let floor = town.collision.terrain.height(f64::from(eye.x), f64::from(eye.z)) as f32 + 0.07;
    eye.y = eye.y.max(floor);
    // From close by, look over the cat's back rather than at it.
    let lift = 0.12 * (1.0 - rig.reach / 1.2).max(0.0);
    let look_at = pivot + Vec3::Y * lift;
    *place = Transform::from_translation(eye + Vec3::Y * lift + wobble).looking_at(look_at + ahead * 0.5, Vec3::Y);
}
