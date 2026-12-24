//! The eye that follows the cat: behind it and out of the walls, or in its head.

use crate::client::{Client, Stage, Streets};
use crate::input::{Controls, Device};
use crate::settings::Settings;
use bevy::camera::SubCameraView;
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
    /// Whom it follows.
    whose: u32,
    /// Who has the word in a scene, and for how many seconds.
    speaker: Option<(u32, f32)>,
    /// The head of the player's cat: place and which way it looks. Written by the actors.
    pub head: Option<(Vec3, Vec3)>,
}
impl Default for CameraRig {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: LEVEL,
            distance: CLOSE,
            reach: CLOSE,
            target: Vec3::ZERO,
            shake: 0.0,
            fov: 56.0,
            started: false,
            whose: 0,
            speaker: None,
            head: None,
        }
    }
}

/// Low behind the cat, so that it fills a good part of the picture and the town looks tall.
const LEVEL: f32 = 0.13;
const CLOSE: f32 = 1.05;
const PITCH: (f32, f32) = (-0.45, 1.25);
const DISTANCE: (f32, f32) = (0.6, 4.0);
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
pub fn is_slim(kind: ItemType) -> bool {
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
    mut eye: Query<(&mut Transform, &mut Projection, &mut Camera), With<Eye>>,
) {
    let Some(me) = client.me() else { return };
    let rig = &mut *rig;
    let dt = time.delta_secs().min(0.1);
    let town = &streets.0;
    let at = Vec3::new(me.x as f32, me.y as f32, me.z as f32);
    let velocity = Vec3::new(me.vx as f32, me.vy as f32, me.vz as f32);
    let speed = velocity.xz().length();
    let playing = client.stage.in_game();
    // Whoever is being dressed stands beside the list, not behind it. The picture slides, the camera stays.
    let mut tall = false;
    if let Ok((_, _, mut camera)) = eye.single_mut() {
        let size = camera.physical_target_size().unwrap_or(UVec2::new(16, 9));
        tall = size.x < size.y;
        let part = if tall { Vec2::new(0.0, 0.29) } else { Vec2::new(-0.21, 0.0) };
        let view = matches!(client.stage, Stage::Create(_)).then(|| SubCameraView { full_size: size, offset: size.as_vec2() * part, size });
        if camera.sub_camera_view != view {
            camera.sub_camera_view = view;
        }
    }

    if !rig.started || rig.whose != me.id {
        rig.started = true;
        rig.whose = me.id;
        // On the turntable one wants to see a face first.
        rig.yaw = me.yaw as f32 + if matches!(client.stage, Stage::Create(_)) { PI - 0.7 } else { 0.0 };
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
                rig.pitch += (LEVEL - rig.pitch) * ease(0.9, dt);
            }
        }
        // In a scene it looks over the listener's shoulder at whoever speaks, unless the player looks elsewhere.
        for event in &client.news {
            if let GameEvent::Say { id, seconds, .. } = event
                && *id != me.id
            {
                rig.speaker = Some((*id, *seconds as f32 + 0.5));
            }
        }
        rig.speaker = rig.speaker.map(|(id, left)| (id, left - dt)).filter(|s| s.1 > 0.0);
        let speaker = rig.speaker.and_then(|s| client.cat(s.0)).filter(|_| speed < 0.4 && controls.idle > 1.0);
        if let Some(c) = speaker {
            let to = Vec2::new((c.x - me.x) as f32, (c.z - me.z) as f32);
            if (0.3..12.0).contains(&to.length()) {
                let off = turn(rig.yaw, to.x.atan2(to.y));
                // Far enough to the side that the listener does not cover them.
                let want = off - off.signum() * 0.42;
                if off.abs() > 0.6 || off.abs() < 0.25 {
                    rig.yaw += want * ease(1.6, dt);
                }
            }
        }
    } else {
        let turned = matches!(client.stage, Stage::Create(_));
        rig.yaw -= if turned { controls.look.x } else { 0.0 };
        if !turned || controls.idle > 2.5 {
            rig.yaw += dt * if turned { 0.3 } else { 0.12 };
        }
        rig.pitch += (LEVEL - rig.pitch) * ease(2.0, dt);
        rig.distance += (if !turned { 1.3 } else if tall { 2.6 } else { 1.1 } - rig.distance) * ease(2.0, dt);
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

    let Ok((mut place, mut projection, _)) = eye.single_mut() else {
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
    let squeezed = (1.0 - rig.reach / 1.2).max(0.0);
    let roof = town.collision.ceiling(f64::from(eye.x), f64::from(eye.z), f64::from(eye.y)) as f32;
    let lift = (0.34 * squeezed).min((roof - eye.y - PADDING).max(0.0));
    let look_at = pivot + Vec3::Y * 0.05 * squeezed;
    *place = Transform::from_translation(eye + Vec3::Y * lift + wobble).looking_at(look_at + ahead * 0.5, Vec3::Y);
}
