//! A player made of code, for checks and pictures: `--script tour` plays by itself.
//!
//! `--script story` goes where the story points.
//! `--script dogs` walks up to the nearest dog.
//! `--script tour` shows a minute of everything: menus, a walk, a run, a leap, a bin, a stray, the map.
//! With `--shot`, frames that no picture needs are not drawn, or a minute would take an hour.

use crate::camera::{CameraRig, Eye};
use crate::client::{Client, Stage, Streets};
use crate::input::Controls;
use crate::ui::{Act, Pressed};
use bevy::prelude::*;
use catsim::cat::Role;
use catsim::species::Species;
use catsim::town::ItemType;
use catsim::world::PlayerInput;
use harness::Args;

#[derive(Clone, Copy, Debug)]
enum Goal {
    Sit,
    /// The nearest of a kind, knocked over or used once there.
    Thing(ItemType),
    Stray,
    Post,
    /// Up to the nearest dog, against all advice.
    Dog,
    /// Wherever the story points, and whatever it wants there.
    Story,
    /// Straight on, at full speed.
    Run,
}

/// Seconds from the start, and what to do from then on.
const TOUR: [(f32, Goal); 8] = [
    (0.0, Goal::Sit),
    (3.0, Goal::Thing(ItemType::Bin)),
    (20.0, Goal::Stray),
    (29.0, Goal::Post),
    (40.0, Goal::Run),
    (47.0, Goal::Thing(ItemType::Tree)),
    (54.0, Goal::Stray),
    (58.0, Goal::Sit),
];

/// `--script dogs`.
const DOGS: [(f32, Goal); 2] = [(0.0, Goal::Sit), (2.0, Goal::Dog)];

/// `--script story`, best with `--mission`.
const STORY: [(f32, Goal); 1] = [(0.0, Goal::Story)];

#[derive(Resource, Default)]
pub struct Tour {
    on: bool,
    plan: &'static [(f32, Goal)],
    clock: f32,
    shot: usize,
    stuck: f32,
    last: Vec3,
    /// The way there, as the animals of the town would walk it.
    route: Vec<catsim::math::Point>,
    replan: f32,
    detour: f32,
}

pub fn start(args: Res<Args>, mut tour: ResMut<Tour>, mut controls: ResMut<Controls>, mut say: MessageWriter<Pressed>) {
    tour.plan = match args.get("script") {
        Some("tour") => &TOUR,
        Some("dogs") => &DOGS,
        Some("story") => &STORY,
        _ => &[],
    };
    tour.on = !tour.plan.is_empty();
    if args.has("touch") {
        controls.device = crate::input::Device::Touch;
    }
    if tour.on || args.has("play") {
        let story = args.has("mission") || args.get("script") == Some("story");
        say.write(Pressed(if args.has("join") { Act::JoinNow } else if story { Act::Story } else { Act::Begin }));
    }
    match args.get("screen") {
        Some("settings") => _ = say.write(Pressed(Act::ShowSettings)),
        Some("keys") => _ = say.write(Pressed(Act::ShowControls)),
        Some("create") => _ = say.write(Pressed(Act::NewGame)),
        Some("join") => _ = say.write(Pressed(Act::Join)),
        Some("chapters") => _ = say.write(Pressed(Act::Chapters)),
        Some("map") => _ = say.write(Pressed(Act::Map)),
        Some("clan") => _ = say.write(Pressed(Act::Show(Stage::Clan))),
        Some("stats") => _ = say.write(Pressed(Act::Show(Stage::Stats))),
        Some("pause") => _ = say.write(Pressed(Act::Pause)),
        _ => {}
    }
}

/// Takes the controls out of the player's hands.
pub fn drive(
    args: Res<Args>,
    time: Res<Time>,
    client: Res<Client>,
    mut streets: ResMut<Streets>,
    rig: Res<CameraRig>,
    mut tour: ResMut<Tour>,
    mut controls: ResMut<Controls>,
    mut say: MessageWriter<Pressed>,
) {
    if args.get("screen") == Some("wheel") {
        controls.wheel = Some(Vec2::new(0.8, 0.4));
    }
    if !tour.on {
        return;
    }
    let dt = time.delta_secs();
    let before = tour.clock;
    tour.clock += dt;
    let passed = |t: f32| before < t && tour.clock >= t;
    if passed(45.0) && tour.plan.len() == TOUR.len() {
        say.write(Pressed(Act::Map));
    }
    if passed(46.5) && tour.plan.len() == TOUR.len() {
        say.write(Pressed(Act::Back));
    }
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    if client.stage != Stage::Play {
        return;
    }
    let here = crate::actors::place_of(me);
    let goal = tour.plan.iter().rev().find(|g| g.0 <= tour.clock).map_or(Goal::Sit, |g| g.1);
    let flat = |p: Vec3| p.with_y(here.y);
    let nearest = |spots: &mut dyn Iterator<Item = Vec3>| spots.min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
    let target = match goal {
        Goal::Sit => None,
        // What fell out of the bin comes before the next bin.
        Goal::Thing(ItemType::Bin) if frame.loot.iter().any(|l| (l.x - me.x).hypot(l.z - me.z) < 5.0) => {
            nearest(&mut frame.loot.iter().map(|l| Vec3::new(l.x as f32, l.y as f32, l.z as f32)))
        }
        Goal::Thing(kind) => nearest(&mut streets.0.items.iter().filter(|i| i.kind == kind && !i.broken).map(|i| i.position())),
        Goal::Stray => nearest(&mut frame.cats.iter().filter(|c| c.role == Role::Stray).map(crate::actors::place_of)),
        Goal::Dog => nearest(&mut frame.cats.iter().filter(|c| c.species == Species::Dog).map(crate::actors::place_of)),
        Goal::Post => nearest(&mut streets.0.blocks.iter().enumerate().filter(|(b, _)| frame.turf[*b].owner.is_none()).flat_map(|(b, k)| {
            k.posts.iter().zip(frame.turf[b].marks).filter(|(_, m)| *m != Some(frame.me.clan)).map(|(p, _)| Vec3::new(p.x as f32, 0.0, p.z as f32))
        })),
        Goal::Story => {
            let story = frame.me.story.as_ref();
            // Whoever is angry comes first.
            let foes = frame.cats.iter().filter(|c| crate::actors::is_foe(c, frame) && c.feelings.anger > 0.5 && c.look == Some(me.id));
            nearest(&mut foes.map(crate::actors::place_of).filter(|p| p.distance(here) < 6.0))
                .or(story.and_then(|s| s.goal).map(|g| Vec3::new(g[0] as f32, g[1] as f32, g[2] as f32)))
        }
        Goal::Run => Some(here + Vec3::new(rig.yaw.sin(), 0.0, rig.yaw.cos()) * 9.0),
    };
    let mut input = PlayerInput::default();
    if let Some(target) = target {
        let to = flat(target) - here;
        let d = to.length();
        let stop = match goal {
            Goal::Stray => 1.7,
            Goal::Post => 0.5,
            Goal::Dog => 1.4,
            Goal::Story => 0.5,
            Goal::Thing(ItemType::Bin) if frame.loot.is_empty() => 0.6,
            _ => 0.35,
        };
        // Blocked for a while: try another way round, over it if it is low.
        if d > stop && tour.last.distance(here) < 0.4 * dt {
            tour.stuck += dt;
        } else {
            tour.stuck = (tour.stuck - dt).max(0.0);
        }
        if tour.stuck > 0.7 {
            tour.stuck = 0.0;
            tour.detour = if tour.detour > 0.0 { -1.2 } else { 1.2 };
        }
        tour.detour -= tour.detour.signum() * dt.min(tour.detour.abs());
        let far = d;
        if (tour.clock * 2.0).fract() < dt * 2.0 {
            info!("tour {:.1} s: {goal:?} {far:.1} m away, at {here:.2}, {:?}, speed {:.1}, prompt {:?}", tour.clock, me.mode, me.vx.hypot(me.vz), frame.me.prompt);
        }
        tour.replan -= dt;
        if tour.replan < 0.0 && !matches!(goal, Goal::Run) {
            tour.replan = 0.8;
            let point = |v: Vec3| catsim::math::Point { x: f64::from(v.x), z: f64::from(v.z) };
            tour.route = streets.0.nav.path(point(here), point(target), 20_000).unwrap_or_default();
        }
        // Aim a little ahead on the route, and at the goal itself once it is close.
        let next = tour.route.iter().position(|p| (p.x - me.x).hypot(p.z - me.z) < 0.9).map_or(1, |i| i + 2);
        let step = tour.route.get(next).filter(|_| d > 1.5 && !matches!(goal, Goal::Run));
        let to = step.map_or(to, |p| Vec3::new(p.x as f32 - here.x, 0.0, p.z as f32 - here.z));
        let d = to.length().max(0.01);
        if far > stop {
            let way = Quat::from_rotation_y(tour.detour * 1.1) * (to / d);
            // Steering is relative to the camera.
            let (s, c) = rig.yaw.sin_cos();
            input.steer.x = f64::from(-c * way.x + s * way.z);
            input.steer.z = f64::from(s * way.x + c * way.z);
            input.steer.sprint = far > 6.0 || matches!(goal, Goal::Run);
            input.steer.crouch = matches!(goal, Goal::Stray) && far < 4.0;
            input.steer.jump = tour.stuck > 0.25 && tour.stuck < 0.6;
        } else {
            let beat = |every: f32| (tour.clock / every).fract() < dt / every;
            match goal {
                Goal::Thing(ItemType::Bin) => {
                    input.attack = beat(0.8);
                    input.interact = beat(0.5);
                }
                Goal::Stray => {
                    input.blink = beat(2.6);
                    input.interact = beat(1.1);
                }
                Goal::Dog => {}
                Goal::Story => {
                    input.interact = !frame.me.prompt.is_empty() && beat(0.9);
                    input.attack = beat(0.4) && frame.me.prompt.is_empty();
                }
                _ => input.interact = true,
            }
        }
        if matches!(goal, Goal::Thing(ItemType::Bin)) && far < 0.9 {
            input.attack = (tour.clock / 0.8).fract() < dt / 0.8;
        }
    } else if (tour.clock - 1.5).abs() < dt * 0.5 {
        input.meow = true;
    }
    tour.last = here;
    controls.input = input;
}

/// Draws only around the moments of a picture. The strip's times come from the same flags as the shot's.
pub fn blink(args: Res<Args>, mut tour: ResMut<Tour>, mut frame: Local<u32>, mut eye: Query<&mut Camera, With<Eye>>) {
    if !args.has("shot") || !args.has("fast") {
        return;
    }
    *frame += 1;
    let frames = |s: f32| (s * 60.0).round().max(1.0) as u32;
    let due = frames(args.num("t", 0.5)) + tour.shot as u32 * frames(args.num("dt", 0.06));
    let Ok(mut camera) = eye.single_mut() else { return };
    // A few frames before, for meshes, light and fur to arrive.
    let on = *frame + 8 >= due || *frame < 4;
    if camera.is_active != on {
        camera.is_active = on;
    }
    if *frame > due + 1 {
        tour.shot += 1;
    }
}
