//! Every animal in sight: brings it on stage, moves its body, and sends it off again. How it is drawn is
//! up to `looks`.

use crate::camera::{CameraRig, Eye};
use crate::client::{Client, Stage, Streets};
use crate::settings::Settings;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use catbody::dog::{DogShape, DogSigns};
use catbody::{Act as Move, CatPose, CatRig, Mode as BodyMode, Posture as BodyPosture, Shape, Signs};
use catsim::cat::{Act, Gesture, Posture, Role};
use catsim::collision::Collision;
use catsim::movement::Mode;
use catsim::species::Species;
use catsim::view::{CatView, Frame};

/// One animal on stage.
#[derive(Component)]
pub struct Actor {
    pub view: CatView,
    pub rig: Option<Box<CatRig>>,
    /// Seconds since a wet dog last shook itself.
    since_shake: f32,
    /// Seconds the body has not been moved for: far animals move in bigger, rarer steps.
    pub owed: f32,
    /// Seconds passed in the last move of the body, for whoever draws it.
    pub dt: f32,
    pub distance: f32,
    pub is_me: bool,
}

/// Paws that touched down this frame, for dust and sound.
#[derive(Resource, Default)]
pub struct Steps(pub Vec<Step>);
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub cat: u32,
    pub at: Vec3,
    pub speed: f32,
}

#[derive(Resource, Default)]
pub struct Cast(pub HashMap<u32, Entity>);

/// How far animals are drawn, by picture quality.
const SEEN: [f32; 3] = [32.0, 55.0, 80.0];

pub fn place_of(c: &CatView) -> Vec3 {
    Vec3::new(c.x as f32, c.y as f32, c.z as f32)
}
/// Roughly where its head is.
pub fn head_of(c: &CatView) -> Vec3 {
    let (s, k) = (c.yaw as f32).sin_cos();
    let low = c.crouch as f32 * 0.1 + if c.posture == Posture::Loaf || c.posture == Posture::Sleep { 0.13 } else { 0.0 };
    let tall = if c.species == Species::Dog { 0.55 } else { 0.28 - low };
    place_of(c) + Vec3::new(s * 0.2, tall, k * 0.2) * c.scale as f32
}

fn shape_of(c: &CatView) -> Shape {
    // Years to the body's scale, where a year-old cat is grown.
    let age = (c.age as f32 / 1.0).clamp(0.0, 1.0);
    if let Some(d) = catsim::design::Design::read(c.seed) {
        return Shape { age: if d.age == 0 { 0.72 } else { 1.0 }, build: d.girth() as f32 };
    }
    let build = if c.girth > 0.002 { (c.girth as f32 / 0.008).min(1.0) } else { ((c.seed % 7) as f32 - 3.0) * 0.1 };
    Shape { age, build }
}

pub fn cast(
    mut commands: Commands,
    client: Res<Client>,
    settings: Res<Settings>,
    eye: Query<&Transform, With<Eye>>,
    mut cast: ResMut<Cast>,
    mut actors: Query<&mut Actor>,
) {
    let Some(frame) = &client.frame else { return };
    let Ok(eye) = eye.single() else { return };
    let far = SEEN[settings.quality.min(2) as usize];
    let distance = |c: &CatView| place_of(c).distance(eye.translation);
    let is_me = |c: &CatView| c.id == frame.me.cat;
    cast.0.retain(|id, entity| {
        let stays = frame.cats.iter().any(|c| c.id == *id && (is_me(c) || distance(c) < far * 1.15));
        if !stays {
            commands.entity(*entity).despawn();
        }
        stays
    });
    for c in &frame.cats {
        let d = distance(c);
        if let Some(entity) = cast.0.get(&c.id) {
            let Ok(mut actor) = actors.get_mut(*entity) else { continue };
            let old = &actor.view;
            if (old.seed, old.species) == (c.seed, c.species) && old.scale == c.scale && (old.age - c.age).abs() < 0.1 {
                actor.view.clone_from(c);
                actor.distance = d;
                actor.is_me = is_me(c);
                continue;
            }
            // The same number, but another animal: a new game began, or the player tried on a coat.
            commands.entity(*entity).despawn();
        }
        if !is_me(c) && d > far {
            continue;
        }
        let shape = shape_of(c);
        let mut rig = if c.species == Species::Dog {
            let kind = DogShape::from_seed(c.seed);
            let mut rig = Box::new(CatRig::new_dog(kind, c.seed));
            rig.scale = c.scale as f32 * kind.size();
            rig
        } else {
            let mut rig = Box::new(CatRig::new(shape, c.seed));
            rig.scale = c.scale as f32 * shape.size();
            rig
        };
        rig.pos = place_of(c);
        let actor = Actor {
            view: c.clone(),
            rig: Some(rig),
            since_shake: 0.0,
            owed: 1.0 / 60.0,
            dt: 0.0,
            distance: d,
            is_me: is_me(c),
        };
        cast.0.insert(c.id, commands.spawn((actor, Transform::default(), Visibility::default())).id());
    }
}

fn pose_of(c: &CatView, frame: &Frame, clock: f32) -> CatPose {
    let near = |id: u32| frame.cats.iter().find(|o| o.id == id);
    let mut signs = Signs::default();
    let mut look = c.look.and_then(near).map(head_of);
    let act = match c.action.map(|a| a.kind) {
        None => Move::None,
        Some(kind) => match kind {
            Act::SwipeLeft => Move::SwipeL,
            Act::SwipeRight => Move::SwipeR,
            Act::Bite => Move::Bite,
            Act::Hiss => Move::Hiss,
            Act::Meow | Act::Bark => Move::Meow,
            Act::Eat => Move::Eat,
            Act::Groom | Act::Scratch => Move::Groom,
            Act::Mark => Move::Mark,
            Act::Rub => Move::Rub,
            Act::Hit => Move::Hit,
            Act::Blink => Move::Blink,
            Act::GroomOther => {
                signs.lick = 1.0;
                look = c.tending.and_then(near).map(head_of).or(look);
                Move::None
            }
        },
    };
    let resting = c.posture != Posture::Stand && c.action.is_none();
    if resting && c.feelings.joy > 0.5 {
        signs.knead = if c.posture == Posture::Loaf { 0.8 } else { 0.0 };
        signs.blink = 0.35;
    }
    // Itchy ears, wet ears and nerves show in small ways.
    let itch = f32::from(c.care.all_ticks()) * 0.25;
    let ear = (itch + c.wet as f32 * 0.5).min(1.0);
    signs.ear_flick = [ear, ear * 0.6];
    if c.species == Species::Cat {
        signs_of_cat(c, frame, clock, &mut signs);
    }
    CatPose {
        pos: place_of(c),
        yaw: c.yaw as f32,
        vel: Vec3::new(c.vx as f32, c.vy as f32, c.vz as f32),
        mode: match c.mode {
            Mode::Ground => BodyMode::Ground,
            Mode::Air => BodyMode::Air,
            Mode::Climb => BodyMode::Climb,
            Mode::Down => BodyMode::Down,
        },
        wall: Vec3::new(c.nx as f32, 0.0, c.nz as f32),
        crouch: c.crouch as f32,
        roll: c.roll as f32,
        act,
        act_t: c.action.map_or(0.0, |a| a.progress as f32),
        posture: match c.posture {
            Posture::Stand => BodyPosture::Stand,
            Posture::Sit => BodyPosture::Sit,
            Posture::Loaf => BodyPosture::Loaf,
            Posture::Sleep => BodyPosture::Sleep,
        },
        anger: c.feelings.anger as f32,
        fear: c.feelings.fear as f32,
        joy: c.feelings.joy as f32,
        look,
        limp: c.wounds.map(|w| w as f32),
        charge: c.charge as f32,
        signs,
    }
}

/// What a dog says with its body beyond plain feelings.
fn signs_of_dog(c: &CatView, frame: &Frame, scale: f32, town: &Collision, clock: f32, shakes: bool) -> DogSigns {
    let mut signs = DogSigns { shake: f32::from(u8::from(shakes)), ..default() };
    let speed = c.vx.hypot(c.vz) as f32;
    let (anger, fear, joy) = (c.feelings.anger as f32, c.feelings.fear as f32, c.feelings.joy as f32);
    // Tails lean right for friends and left for worries.
    signs.wag_side = (joy - fear - anger).clamp(-1.0, 1.0);
    let target = c.look.and_then(|id| frame.cats.iter().find(|o| o.id == id));
    let quiet = c.mode == Mode::Ground && c.posture == Posture::Stand && c.action.is_none();
    if let Some(t) = target.filter(|_| quiet) {
        let flat = (t.x - c.x).hypot(t.z - c.z);
        if t.y - c.y > 0.95 && flat < 4.0 && speed < 0.8 && fear < 0.4 {
            signs.wait = 1.0;
            let (s, k) = c.yaw.sin_cos();
            let reach = 0.26 * f64::from(scale);
            let wall = town.ray([c.x, c.y + 0.4 * f64::from(scale) * 0.5, c.z], [s, 0.0, k], reach + 0.3, 0.0);
            if (wall - reach).abs() < 0.12 {
                signs.rear = 1.0;
            }
        } else if joy > 0.5 && flat < 3.5 && speed < 0.4 {
            // Down in front, up behind: come and play. For a moment, now and then.
            signs.bow = f32::from(u8::from((clock * 0.23 + c.id as f32 * 0.37).fract() < 0.3));
        }
    } else if quiet && fear < 0.2 && anger < 0.2 && speed < 1.6 {
        signs.sniff = f32::from(u8::from((clock * 0.09 + c.id as f32 * 0.61).fract() < 0.45));
    }
    if fear > 0.3 && speed < 1.0 {
        signs.whine = fear;
    }
    signs
}

/// The small things a cat shows to a neighbour.
fn signs_of_cat(c: &CatView, frame: &Frame, clock: f32, signs: &mut Signs) {
    let me = frame.cats.iter().find(|o| o.id == frame.me.cat);
    let quiet = c.mode == Mode::Ground && c.action.is_none() && c.feelings.anger < 0.3;
    match c.gesture {
        Some(Gesture::Knead) => signs.knead = 0.9,
        Some(Gesture::LookAway) => signs.away = if c.id.is_multiple_of(2) { 1.0 } else { -1.0 },
        // One ear goes flat. It is always the same ear.
        Some(Gesture::Sigh) => (signs.floor, signs.ears_back, signs.ear_flick) = (0.55, 0.45, [1.0, 0.0]),
        Some(Gesture::HoldLaugh) => (signs.twitch, signs.whiskers, signs.floor) = (1.0, 1.0, 0.3),
        Some(Gesture::LookDown) => signs.floor = 1.0,
        None => {}
    }
    if c.gesture.is_some() {
        return;
    }
    signs.whiskers = if c.feelings.fear > 0.4 { -0.8 } else if c.crouch > 0.5 { 1.0 } else { 0.0 };
    if c.wet > 0.4 {
        signs.ears_back = 0.5;
    }
    if c.action.is_some_and(|a| a.kind == Act::Rub) {
        signs.bump = 1.0;
    }
    if !quiet || c.vx.hypot(c.vz) > 0.3 {
        return;
    }
    // Sitting close to a friend: lean on them.
    let friend = frame.cats.iter().find(|o| {
        o.id != c.id && o.clan == c.clan && c.clan.is_some() && o.posture != Posture::Stand && (o.x - c.x).hypot(o.z - c.z) < 0.4
    });
    if let Some(o) = friend.filter(|_| c.posture != Posture::Stand) {
        // Its left is +X in its own space.
        let left = (o.x - c.x) * c.yaw.cos() - (o.z - c.z) * c.yaw.sin();
        signs.lean = left.signum() as f32 * 0.8;
    }
    let Some(me) = me.filter(|m| m.id != c.id) else { return };
    let near = (me.x - c.x).hypot(me.z - c.z) < 3.5;
    if !near {
        return;
    }
    let turn = (clock * 0.19 + c.id as f32 * 0.43).fract();
    if c.role == Role::Stray && c.trust > 0.15 && c.trust < 0.55 {
        // Curious but shy: looks, then pretends it did not.
        signs.away = if turn < 0.45 { if c.id.is_multiple_of(2) { 0.8 } else { -0.8 } } else { 0.0 };
        signs.floor = if turn > 0.75 { 0.5 } else { 0.0 };
    } else if (c.trust > 0.6 || c.bond > 0.4) && turn < 0.16 {
        signs.blink = 1.0;
    }
}

/// Moves the bodies. Near ones every frame, far ones less often.
pub fn act(
    time: Res<Time>,
    client: Res<Client>,
    streets: Res<Streets>,
    mut steps: ResMut<Steps>,
    mut camera: ResMut<CameraRig>,
    mut actors: Query<&mut Actor>,
) {
    steps.0.clear();
    let Some(frame) = &client.frame else { return };
    let dt = time.delta_secs().min(0.1) * client.pace();
    if dt == 0.0 && client.stage != Stage::Title {
        return;
    }
    let ground = &streets.0.collision;
    for mut actor in &mut actors {
        // Changes only when the body really moves, so that whoever draws it can skip the rest.
        let a = actor.bypass_change_detection();
        a.owed += dt;
        let every = match a.distance {
            d if a.is_me || d < 14.0 => 0.0,
            d if d < 28.0 => 1.0 / 31.0,
            _ => 1.0 / 16.0,
        };
        if a.owed < every {
            continue;
        }
        let a = &mut *actor;
        a.dt = std::mem::take(&mut a.owed);
        let Some(rig) = &mut a.rig else { continue };
        let pose = pose_of(&a.view, frame, client.clock);
        let top = |x: f32, z: f32, y: f32| ground.ground(f64::from(x), f64::from(z), f64::from(y)).y as f32;
        if rig.is_dog() {
            a.since_shake += a.dt;
            let still = a.view.vx.hypot(a.view.vz) < 0.3 && a.view.mode == Mode::Ground;
            if a.since_shake > 7.0 && a.view.wet > 0.3 && still {
                a.since_shake = 0.0;
            }
            let shakes = a.since_shake < 1.5 && a.view.wet > 0.2;
            rig.dog = signs_of_dog(&a.view, frame, rig.scale, ground, client.clock, shakes);
        }
        rig.update(&pose, a.dt.min(0.1), &top);
        for f in rig.footfalls.drain(..) {
            steps.0.push(Step { cat: a.view.id, at: f.pos, speed: f.speed });
        }
        if a.is_me {
            let head = rig.joint(catbody::anatomy::SKULL);
            let (s, c) = a.view.yaw.sin_cos();
            camera.head = Some((head, Vec3::new(s as f32, 0.0, c as f32)));
        }
    }
}

/// Whether this one would rather fight the player than know them.
pub fn is_foe(c: &CatView, frame: &Frame) -> bool {
    let rival = c.clan.is_some_and(|id| id != frame.me.clan && frame.clans.iter().any(|k| k.id == id && k.rival));
    if c.truce {
        return false;
    }
    rival || (c.role == Role::Dog && c.feelings.anger > 0.4)
}
