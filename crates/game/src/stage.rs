//! The title screen's own film: animals of the town in the grandest poses they can hold, played with a straight face.
//!
//! ```ignore
//! app.add_plugins(stage::StagePlugin);
//! // Whoever runs the menu writes this, any time:
//! stage.on = true;    // false hands the camera, the sky and the town back to the game
//! stage.dim = 0.4;    // 0..1, darker behind settings and lists
//! stage.cards = false; // no name cards, if the menu draws its own from `stage.names()`
//! ```
//! It needs nothing from the rest of the game: only a camera with `catworld::WorldCamera`, `catworld` and `catfur`.
//! While it is on, it moves that camera after everything else had its say, sets hour and weather, and hides small things of the
//! town that stand in the picture. When it goes off it takes all of that back in one frame, behind a curtain.
//!
//! Every shot is one entry of [`SHOTS`]: where, when, who, and how the camera moves. A set has its own axes: the camera
//! stands at +z and looks towards -z, +x is on the right of the picture, and 0,0,0 is on the ground below the star.
//! For pictures: `--act 0..5` holds one shot, without the curtain and from its `--age`th second.

use bevy::camera::Exposure;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::ColorGrading;
use catbody::glamour::{Glam, GlamPose, Mood};
use catbody::{CatPose, CatRig, DogShape, Posture, Shape, Signs};
use catfur::{Body, Cat, Coat, FurSettings, Near, Plane, Wetness};
use catsim::town::{BlockKind, ItemType, Town};
use catworld::layout::Item;
use catworld::mesher::{Builder, Mat, rgb};
use catworld::place::ItemRef;
use catworld::{DayLight, Plan, Quality, Regions, Shared, TimeOfDay, Walkers, Weather, Wind, WorldCamera, props, textures, town_props};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// What the menu may change, and what it may read.
#[derive(Resource, Clone, Debug)]
pub struct Stage {
    /// Whether the film runs. Off, the game owns camera and sky.
    pub on: bool,
    /// The shot on screen, an index into [`SHOTS`]. Write it to cut to another one.
    pub shot: usize,
    /// 0 clear, 1 as good as black.
    pub dim: f32,
    /// Draw a name in the corner.
    pub cards: bool,
    /// Stay on this shot instead of going on to the next.
    pub hold: bool,
}
impl Default for Stage {
    fn default() -> Self {
        Self { on: false, shot: 0, dim: 0.0, cards: true, hold: false }
    }
}
impl Stage {
    /// Who is on screen: name and line, in order of appearance.
    pub fn names(&self) -> &'static [(&'static str, &'static str)] {
        SHOTS[self.shot % SHOTS.len()].cards
    }
}

/// For `run_if`: everything that would fight over the camera, the sky or the cast.
pub fn is_off(stage: Option<Res<Stage>>) -> bool {
    stage.is_none_or(|s| !s.on)
}

pub struct StagePlugin;
impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stage>().init_resource::<Run>().init_resource::<Stock>();
        // After everything in `Update`, before transforms, fur and lights are read.
        app.add_systems(Startup, arguments).add_systems(SpawnScene, (direct, play, float, light, film, letter).chain());
    }
}

fn arguments(args: Option<Res<harness::Args>>, mut stage: ResMut<Stage>, mut run: ResMut<Run>) {
    let Some(act) = args.as_ref().and_then(|a| a.get("act")).and_then(|a| a.parse().ok()) else { return };
    (stage.shot, stage.hold) = (act, true);
    run.from = args.map(|a| a.num("age", 1.0));
}

// ---------------------------------------------------------------- the shots

/// One picture of the film.
pub struct Shot {
    /// Local solar time; the sun stands as in late March, so it sets exactly at the end of an east-west street.
    hour: f32,
    air: Weather,
    /// Metres per second, along +x of the picture.
    wind: f32,
    seconds: f32,
    /// Where the set stands: its origin and the turn of its axes.
    place: fn(&Town) -> (Vec2, f32),
    build: fn(&mut Set),
    /// Middle of what has to be seen, and its width and height there.
    focus: Vec3,
    size: Vec2,
    /// The camera goes from here to there.
    from: Vec3,
    to: Vec3,
    /// Metres per second at which the star walks along z.
    walk: f32,
    /// Within this many metres of the line of sight, small things of the town are put away.
    clear: f32,
    /// Hedges with the low sun right behind them burn out to white, so these shots do without.
    hedges: bool,
    /// Stops of exposure, warmth, saturation, contrast.
    grade: [f32; 4],
    /// Smaller blurs more; 0 keeps everything sharp.
    f_stop: f32,
    pub cards: &'static [(&'static str, &'static str)],
}

const fn air(cloud: f32, fog: f32, haze: f32, wet: f32) -> Weather {
    Weather { rain: 0.0, cloud, fog, haze, wet, puddles: wet * 0.9 }
}
const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub static SHOTS: [Shot; 6] = [
    Shot {
        hour: 17.7, air: air(0.3, 0.05, 0.5, 0.4), wind: 0.9, seconds: 11.0,
        place: |_| (Vec2::new(-16.0, -0.4), FRAC_PI_2),
        build: bonnet, focus: v(0.12, 0.45, 0.0), size: Vec2::new(1.0, 0.86), from: v(-0.3, 0.42, 2.6), to: v(0.1, 0.46, 2.35), walk: 0.0, clear: 2.6, hedges: false,
        grade: [-1.25, 0.02, 1.1, 1.1], f_stop: 1.6,
        cards: &[("Jinx", "Bad luck. Mostly yours."), ("Thorn", "She is fine. Stop asking.")],
    },
    Shot {
        hour: 18.6, air: Weather { puddles: 0.42, ..air(0.62, 0.12, 0.4, 1.0) }, wind: 2.4, seconds: 10.0,
        place: |_| (Vec2::new(0.0, 26.0), 0.0),
        build: gang, focus: v(0.0, 0.25, -1.0), size: Vec2::new(1.24, 0.46), from: v(-0.25, 0.15, 1.3), to: v(-0.1, 0.13, 3.9), walk: 0.26, clear: 2.6, hedges: true,
        grade: [-0.2, -0.012, 0.9, 1.12], f_stop: 1.4,
        cards: &[("Brick", "He is not shouting. That is his voice.")],
    },
    Shot {
        hour: 20.5, air: air(0.3, 0.16, 0.4, 0.5), wind: 1.2, seconds: 10.0,
        place: yard,
        build: throne, focus: v(0.05, 0.72, 0.0), size: Vec2::new(1.12, 0.66), from: v(0.5, 0.62, 2.6), to: v(0.05, 0.68, 2.25), walk: 0.0, clear: 2.2, hedges: true,
        grade: [-0.15, 0.0, 1.1, 1.05], f_stop: 1.3,
        cards: &[("The fox", "Works nights. Do not ask.")],
    },
    Shot {
        hour: 6.7, air: air(0.45, 0.42, 0.6, 0.0), wind: 0.8, seconds: 9.0,
        place: |_| (Vec2::new(18.0, 54.3), -FRAC_PI_2),
        build: partners, focus: v(-0.07, 0.44, 0.0), size: Vec2::new(1.2, 0.98), from: v(-0.2, 0.34, 2.9), to: v(0.4, 0.3, 2.7), walk: 0.0, clear: 2.6, hedges: false,
        grade: [-0.55, -0.005, 0.95, 1.1], f_stop: 1.4,
        cards: &[("Tiny and Pip", "One of them is dangerous.")],
    },
    Shot {
        hour: 22.0, air: air(0.3, 0.0, 0.3, 0.9), wind: 1.3, seconds: 11.0,
        place: shop_window,
        build: advert, focus: v(0.0, 0.70, 0.0), size: Vec2::new(0.55, 0.48), from: v(-0.25, 0.62, 1.75), to: v(0.12, 0.66, 1.5), walk: 0.0, clear: 1.8, hedges: true,
        grade: [-1.2, 0.0, 1.1, 1.08], f_stop: 1.2,
        cards: &[("Duchess", "Owns the balconies. Look up.")],
    },
    Shot {
        hour: 12.6, air: air(0.12, 0.0, 0.45, 0.0), wind: 0.7, seconds: 10.0,
        place: allotment,
        build: retired, focus: v(-0.02, 0.55, 0.0), size: Vec2::new(0.86, 0.5), from: v(0.35, 0.72, 2.3), to: v(0.05, 0.72, 2.0), walk: 0.0, clear: 1.9, hedges: true,
        grade: [0.25, 0.012, 1.1, 1.04], f_stop: 0.0,
        cards: &[("Nan", "Retired. Do not ask from what.")],
    },
];

/// Open ground in the scrapyard with a container for a backdrop.
fn yard(town: &Town) -> (Vec2, f32) {
    let yards = town.blocks.iter().filter(|b| b.kind == BlockKind::Scrapyard);
    let mut best = (f32::MIN, Vec2::ZERO, 0.0);
    for b in yards {
        for k in 0..121 * 8 {
            let (i, j, a) = ((k / 8) % 11, k / 88, k % 8);
            let at = Vec2::new(b.x as f32 + (i as f32 - 5.0) * 3.2, b.z as f32 + (j as f32 - 5.0) * 3.2);
            let yaw = a as f32 * TAU / 8.0 + 0.2;
            let back = -Vec2::new(yaw.sin(), yaw.cos());
            let free = |p: Vec2, r: f64| town.collision.overlap(f64::from(p.x), f64::from(p.y), (0.1, 1.6), r).is_none();
            if !(free(at, 1.3) && free(at - back * 1.5, 0.7) && free(at - back * 3.2, 0.7) && free(at + back * 2.4, 0.9)) {
                continue;
            }
            let score: f32 = town.items.iter().filter(|c| c.kind == ItemType::Container).map(|c| {
                let to = Vec2::new(c.x as f32, c.z as f32) - at;
                let far = to.dot(back);
                if (5.0..17.0).contains(&far) { (1.0 - (to.perp_dot(back) / far).abs() * 1.6).max(0.0) } else { 0.0 }
            }).sum();
            if score > best.0 {
                best = (score, at, yaw);
            }
        }
    }
    (best.1, best.2)
}

/// On the pavement before the window of a shop.
fn shop_window(town: &Town) -> (Vec2, f32) {
    let Some(shop) = town.items.iter().find(|i| i.kind == ItemType::Shop && i.yaw.cos() > 0.9) else { return (Vec2::ZERO, 0.0) };
    let yaw = shop.yaw as f32;
    let (s, c) = yaw.sin_cos();
    let (x, z) = (shop.w as f32 * 0.25, shop.d as f32 * 0.5 + 0.95);
    (Vec2::new(shop.x as f32 + x * c + z * s, shop.z as f32 + z * c - x * s), yaw)
}

/// A path between the beds, looking south, so that the sun comes over the star's shoulder.
fn allotment(town: &Town) -> (Vec2, f32) {
    let Some(b) = town.blocks.iter().find(|b| b.kind == BlockKind::Allotments) else { return (Vec2::ZERO, PI) };
    let beds: Vec<Vec2> = town.items.iter().filter(|i| i.block == Some(b.id) && i.kind == ItemType::Planter).map(|i| Vec2::new(i.x as f32, i.z as f32)).collect();
    let mut best = (f32::MIN, Vec2::new(b.x as f32, b.z as f32));
    for k in 0..29 * 29 {
        let at = Vec2::new(b.x as f32 + (k % 29) as f32 - 14.0, b.z as f32 + (k / 29) as f32 - 14.0);
        let free = |d: f32, r: f64| town.collision.overlap(f64::from(at.x), f64::from(at.y - d), (0.1, 1.5), r).is_none();
        if !(free(0.0, 0.9) && free(1.3, 0.7) && free(2.5, 0.6)) {
            continue;
        }
        let score: f32 = beds.iter().map(|p| *p - at).filter(|d| (2.0..12.0).contains(&d.y) && d.x.abs() < d.y * 0.7).map(|d| 1.0 / d.y).sum();
        if score > best.0 {
            best = (score, at);
        }
    }
    (best.1, PI)
}

// ---------------------------------------------------------------- building a set

/// Everything that belongs to the shot on screen and goes with it.
#[derive(Component)]
struct OnSet;

/// Where eyes go.
#[derive(Clone, Copy)]
enum Look {
    Camera,
    At(Vec3),
    Ahead,
}
/// What an animal rests on.
#[derive(Clone, Copy)]
enum Floor {
    Earth,
    Flat(f32),
    /// Flat, with something under one paw.
    Under(f32, Vec2, f32),
    /// Of a car standing at this place: the inverse of its transform, and its height.
    Bonnet(Transform),
}
impl Floor {
    fn height(&self, town: &Town, x: f32, z: f32) -> f32 {
        match self {
            Floor::Earth => town.collision.terrain.height(f64::from(x), f64::from(z)) as f32,
            Floor::Flat(y) => *y,
            Floor::Under(y, at, h) => y + h * (1.0 - (at.distance(Vec2::new(x, z)) - 0.03).max(0.0) / 0.05).clamp(0.0, 1.0),
            Floor::Bonnet(car) => {
                let q = car.to_matrix().inverse().transform_point3(v(x, car.translation.y, z));
                car.translation.y + bonnet_height(q.x, q.z) * car.scale.y
            }
        }
    }
}
/// The sheet metal of `catworld`'s saloon, in front of the windscreen.
fn bonnet_height(x: f32, z: f32) -> f32 {
    let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let nose = 1.0 - (1.0 - (z / 2.1).clamp(0.0, 1.0).powi(9)).max(0.0).powf(0.42);
    0.9 - 0.1 * s(0.7, 1.9, z) - 0.12 * nose + 0.022 - 0.01 * (x.abs() / 0.45).min(1.0) - 0.03 * s(0.45, 0.8, x.abs())
}

/// An animal playing a part.
#[derive(Component)]
struct Player {
    rig: Box<CatRig>,
    pose: CatPose,
    look: Look,
    floor: Floor,
    /// How fast its time runs: below one is slow motion.
    pace: f32,
}

/// A light that is as bright as the picture needs, whatever the hour: `stops` over a correctly exposed white sheet.
#[derive(Component)]
struct Lamp {
    stops: f32,
    reach: f32,
}
/// A soft round thing in the air that always faces the camera.
#[derive(Component)]
struct Puff {
    from: Vec3,
    drift: Vec3,
    size: (f32, f32),
    life: f32,
    phase: f32,
    strength: f32,
    color: LinearRgba,
}
/// A scrap of paper on the wind.
#[derive(Component)]
struct Scrap {
    from: Vec3,
    drift: Vec3,
    life: f32,
    phase: f32,
}
#[derive(Component)]
struct Butterfly {
    around: Vec3,
}
#[derive(Component)]
struct Wing(f32);

/// The picture and the mesh that every shot shares.
#[derive(Resource, Default)]
struct Stock {
    soft: Handle<Image>,
    sheet: Handle<Mesh>,
}

struct Set<'a, 'w, 's> {
    c: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    paints: &'a mut Assets<StandardMaterial>,
    stock: &'a Stock,
    plan: &'a Plan,
    regions: &'a Regions,
    solid: Handle<catworld::material::SurfaceMaterial>,
    root: Transform,
    /// Where the camera starts.
    eye: Vec3,
    quality: u8,
}
impl Set<'_, '_, '_> {
    fn town(&self) -> &Town {
        &self.plan.0.town
    }
    fn earth(&self, x: f32, z: f32) -> f32 {
        Floor::Earth.height(self.town(), x, z)
    }
    /// From the set into the world, with 0 height on the ground there.
    fn at(&self, p: Vec3) -> Vec3 {
        let mut w = self.root.transform_point(p.with_y(0.0));
        w.y = self.earth(w.x, w.z) + p.y;
        w
    }
    fn turned(&self, yaw: f32) -> f32 {
        self.root.rotation.to_euler(EulerRot::YXZ).0 + yaw
    }
    fn stand(&self, p: Vec3, yaw: f32) -> Transform {
        Transform::from_translation(self.at(p)).with_rotation(Quat::from_rotation_y(self.turned(yaw)))
    }
    /// A thing of the town, made to order.
    fn item(&self, kind: ItemType, size: Vec3, seed: f32) -> Item {
        let any = self.plan.0.items.iter().find(|i| i.kind == kind).or(self.plan.0.items.first());
        let mut item = any.expect("a town has things in it").clone();
        (item.kind, item.w, item.h, item.d, item.seed) = (kind, size.x, size.y, size.z, seed);
        item
    }
    fn solid(&mut self, mesh: Mesh, at: Transform) -> Entity {
        let mesh = self.meshes.add(mesh);
        self.c.spawn((OnSet, Mesh3d(mesh), MeshMaterial3d(self.solid.clone()), at)).id()
    }
    fn painted(&mut self, mesh: Mesh, paint: StandardMaterial, at: Transform) -> Entity {
        let (mesh, paint) = (self.meshes.add(mesh), self.paints.add(paint));
        self.c.spawn((OnSet, Mesh3d(mesh), MeshMaterial3d(paint), at)).id()
    }
    /// Shines by itself; the colour may be brighter than white.
    fn glowing(&mut self, mesh: Mesh, color: LinearRgba, at: Transform) {
        let paint = StandardMaterial { base_color: Color::BLACK, emissive: color, ..default() };
        let e = self.painted(mesh, paint, at);
        self.c.entity(e).insert(bevy::light::NotShadowCaster);
    }
    /// `stops` tells how bright a white sheet would be at `aim`: 0 is just white.
    fn lamp(&mut self, from: Vec3, aim: Vec3, color: Color, stops: f32, shadows: bool) {
        let (from, aim) = (self.at(from), self.at(aim));
        let reach = from.distance(aim);
        let spot = SpotLight { color, range: reach * 3.0, radius: 0.12, inner_angle: 0.45, outer_angle: 0.8, shadow_maps_enabled: shadows && self.quality > 0, ..default() };
        self.c.spawn((OnSet, Lamp { stops, reach }, spot, Transform::from_translation(from).looking_at(aim, Vec3::Y)));
    }
    /// Puts an animal on the set. Returns its left forepaw and the way that points.
    fn cast(&mut self, who: Who, mut pose: CatPose, look: Look, floor: Floor) -> (Vec3, Vec3) {
        let town = &self.plan.0.town;
        let mut rig = Box::new(match who.body {
            Body::Dog(d) => CatRig::new_dog(d, who.seed),
            Body::Cat(s) => CatRig::new(s, who.seed),
        });
        rig.scale = who.scale * match who.body { Body::Dog(d) => d.size(), Body::Cat(s) => s.size() };
        rig.dog = who.signs;
        let ground = |x: f32, z: f32, _: f32| floor.height(town, x, z);
        pose.pos.y = floor.height(town, pose.pos.x, pose.pos.z);
        pose.look = match look { Look::Camera => Some(self.eye), Look::At(p) => Some(p), Look::Ahead => None };
        let settle = |rig: &mut CatRig, pose: &CatPose| for _ in 0..30 { rig.update(pose, 1.0 / 30.0, &ground) };
        settle(&mut rig, &pose);
        // Up against its wall, or back to back with its partner.
        if let (Some(goal), Some(glam)) = (who.against, pose.signs.glam) {
            let spot = rig.spot(glam.pose, glam.mirror);
            let touch = spot.wall.map(|w| w.0).or(spot.partner.map(|p| (p + rig.pos) * 0.5)).or(spot.edge);
            if let Some(touch) = touch {
                pose.pos += (goal - touch).with_y(0.0);
                pose.pos.y = floor.height(town, pose.pos.x, pose.pos.z);
                settle(&mut rig, &pose);
            }
        }
        let mut near = Near::default();
        if !matches!(floor, Floor::Earth) || pose.signs.glam.is_some() || pose.posture != Posture::Stand {
            near.planes.push(Plane::ground(pose.pos.y));
        }
        let quality = if self.quality == 0 || !who.star { None } else { Some(2) };
        let cat = Cat { frame: rig.frame.clone(), body: who.body, coat: who.coat, seed: who.seed, girth: who.girth, near, quality, wet: Wetness::all(who.wet), ..default() };
        let paw = (rig.toe_tip(0), (rig.toe_tip(0) - rig.paw(0).0).with_y(0.0).normalize_or(Vec3::X));
        self.c.spawn((OnSet, cat, Player { rig, pose, look, floor, pace: who.pace }));
        paw
    }
    /// Steam, mist or a beam of light: `n` soft sheets.
    fn air(&mut self, n: usize, puff: impl Fn(f32) -> Puff) {
        let n = if self.quality == 0 { n / 2 } else { n };
        for k in 0..n {
            let mut p = puff((k as f32 * 0.618_034).fract());
            p.phase = k as f32 / n as f32;
            p.from = self.at(p.from);
            p.drift = self.root.rotation * p.drift;
            let paint = StandardMaterial { base_color_texture: Some(self.stock.soft.clone()), base_color: Color::NONE, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, fog_enabled: false, ..default() };
            let paint = self.paints.add(paint);
            self.c.spawn((OnSet, p, Mesh3d(self.stock.sheet.clone()), MeshMaterial3d(paint), Transform::from_scale(Vec3::ZERO), bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
        }
    }
}

/// Who plays.
struct Who {
    body: Body,
    coat: Coat,
    seed: u32,
    scale: f32,
    girth: f32,
    wet: f32,
    pace: f32,
    signs: catbody::DogSigns,
    /// The point on a wall, seat or back that it has to touch.
    against: Option<Vec3>,
    /// Gets the finest fur.
    star: bool,
}
impl Who {
    /// By the looks it has in the story.
    fn cat(seed: u32, scale: f32, girth: f32) -> Self {
        let build = if girth > 0.002 { (girth / 0.008).min(1.0) } else { ((seed % 7) as f32 - 3.0) * 0.1 };
        Self { body: Body::Cat(Shape { age: 1.0, build }), coat: Coat::from_seed(seed), seed, scale, girth, wet: 0.0, pace: 1.0, signs: default(), against: None, star: true }
    }
    fn dog(kind: &str, shape: DogShape) -> Self {
        Self { body: Body::Dog(shape), coat: Coat::dog(kind).expect("a known coat"), ..Self::cat(5, 1.0, 0.0) }
    }
}
fn glam(at: Vec3, yaw: f32, pose: GlamPose, mood: Mood, mirror: bool) -> CatPose {
    CatPose { pos: at, yaw, signs: Signs { glam: Some(Glam { pose, mood, mirror, ..default() }), ..default() }, ..default() }
}

const WARM: Color = Color::srgb(1.0, 0.72, 0.42);
const SODIUM: Color = Color::srgb(1.0, 0.62, 0.28);
const TEAL: Color = Color::srgb(0.35, 0.85, 0.95);
const WHITE: Color = Color::srgb(1.0, 0.95, 0.88);
const PINK: Color = Color::srgb(1.0, 0.3, 0.62);

const SMALL: f32 = 0.68;
/// Dusk, a wet street, a car, and two cats who have seen better cars.
fn bonnet(s: &mut Set) {
    let turn = -0.72;
    let size = s.plan.0.items.iter().find(|i| i.kind == ItemType::Car).map_or(v(1.8, 1.4, 4.2), |i| v(i.w, i.h, i.d));
    let car = s.item(ItemType::Car, size, 0.06);
    // A small car: next to a big one cats look like toys.
    let place = s.stand(v(0.52, -0.018, -0.86), turn).with_scale(Vec3::splat(SMALL));
    let mut mesh = town_props::car(&car, &s.regions.at(place.translation.xz()), true);
    // From this close the dark block inside it would show above the bonnet and below the bumper.
    if let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in points.iter_mut().filter(|p| (p[0].abs() - 0.72).abs() < 1e-3 && (p[2].abs() - 1.95).abs() < 1e-3) {
            p[1] = if p[1] < 0.5 { 0.31 } else if p[2] > 0.0 { 0.6 } else { p[1] };
            p[2] *= if p[1] < 0.5 { 0.92 } else { 1.0 };
        }
    }
    s.solid(mesh, place);
    // The deep shade under it, which holds it to the road.
    let shade = StandardMaterial { base_color_texture: Some(s.stock.soft.clone()), base_color: Color::srgba(0.0, 0.0, 0.0, 0.95), unlit: true, alpha_mode: AlphaMode::Blend, ..default() };
    for (z, long) in [(0.0, 5.2), (1.3, 1.3)] {
        let flat = Transform::from_translation(place.transform_point(v(0.0, 0.05 + z * 0.004, z))).with_rotation(place.rotation * Quat::from_rotation_x(-FRAC_PI_2)).with_scale(v(2.9, long, 1.0) * SMALL);
        let e = s.painted(Rectangle::new(1.0, 1.0).into(), shade.clone(), flat);
        s.c.entity(e).insert((bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
    }
    let on = |x: f32, z: f32| place.transform_point(v(x, 0.0, z));
    let yaw = s.turned(turn);
    // Brakes, seen from behind through the far wheel.
    let iron = StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.03), perceptual_roughness: 0.8, ..default() };
    s.painted(Cylinder::new(0.22, 1.30).into(), iron, place * Transform::from_xyz(0.0, 0.31, 1.3).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    let mut jinx = Who::cat(29, 1.0, 0.0);
    jinx.coat.length = 1.45;
    s.cast(jinx, glam(on(0.30, 1.42), yaw - FRAC_PI_2, GlamPose::Lounge, Mood::SMOULDER, false), Look::Camera, Floor::Bonnet(place));
    // A little inside the tyre, so that it takes her weight.
    let wheel = on(0.80, 1.45);
    let past = s.at(v(3.0, 0.5, 4.0));
    s.cast(Who { against: Some(wheel), ..Who::cat(125, 1.02, 0.0) }, glam(on(1.1, 1.42), yaw, GlamPose::LeanWall, Mood::DEADPAN, true), Look::At(past), Floor::Earth);
    let star = v(0.1, 0.7, 0.0);
    s.lamp(v(-1.9, 1.7, 2.3), star, WHITE, 1.0, true);
    s.lamp(v(-1.6, 1.9, -2.6), star, WARM, 2.4, false);
    s.lamp(v(1.8, 1.5, -2.2), star, WARM, 1.8, false);
}

/// Four cats and a terrier, in step, more or less.
fn gang(s: &mut Set) {
    let pace = 0.42;
    let walk = v(0.0, 0.0, 0.62);
    let wedge = [(33, 1.2, 0.011, 0.0, 0.0), (758, 1.1, 0.006, -0.29, -0.36), (8, 1.0, 0.004, 0.29, -0.4), (759, 1.1, 0.006, 0.60, -0.78)];
    let few = if s.quality == 0 { 3 } else { 4 };
    let yaw = s.turned(0.0);
    let way = s.root.rotation * walk;
    for (k, (seed, scale, girth, x, z)) in wedge.into_iter().take(few).enumerate() {
        let pose = CatPose { pos: s.at(v(x, 0.0, z - 1.0)), yaw, vel: way, anger: 0.55, ..default() };
        let mut who = Who { pace, star: k == 0, ..Who::cat(seed, scale, girth) };
        if seed == 759 { who.coat = Coat::named("grey").expect("a known coat"); }
        s.cast(who, pose, Look::Camera, Floor::Earth);
    }
    let pose = CatPose { pos: s.at(v(-0.66, 0.0, -1.85)), yaw, vel: way, anger: 0.4, ..default() };
    s.cast(Who { pace, ..Who::dog("terrier", DogShape::terrier()) }, pose, Look::Camera, Floor::Earth);
    // Somebody, next to a lamp.
    let lamp = s.item(ItemType::Lamp, v(0.3, 3.4, 0.3), 0.5);
    let look = s.regions.at(s.root.translation.xz());
    let post = v(-3.7, 0.0, -13.7);
    s.solid(props::lamp(&lamp, &look), s.stand(post, 0.0));
    s.lamp(post + v(0.2, 3.0, 0.9), post + v(0.45, 0.15, 0.2), SODIUM, 1.2, false);
    let pose = CatPose { pos: s.at(post + v(0.45, 0.0, 0.2)), yaw: yaw + 0.3, posture: Posture::Sit, ..default() };
    s.cast(Who { star: false, ..Who::cat(13, 0.88, 0.0) }, pose, Look::Ahead, Floor::Earth);
    let star = v(0.0, 0.25, 0.0);
    s.lamp(v(-1.9, 1.7, 3.4), star, WHITE, 0.7, true);
    s.lamp(v(-1.8, 0.42, -3.4), v(0.0, 0.3, -0.6), SODIUM, 2.0, false);
    s.lamp(v(2.0, 0.42, -3.2), v(0.0, 0.3, -0.6), TEAL, 2.0, false);
    s.air(12, |r| Puff { from: v(1.5 - r * 0.5, 0.05, -3.2 - r * 1.6), drift: v(1.0 + r, 1.7, 0.4), size: (0.4, 2.6), life: 6.0, phase: 0.0, strength: 0.17, color: LinearRgba::rgb(0.75, 0.62, 0.5) });
    s.air(8, |r| Puff { from: v(-1.9 - r * 0.4, 0.02, -4.5 - r * 2.0), drift: v(1.5 + r, 1.2, 0.3), size: (0.5, 2.2), life: 7.0, phase: 0.0, strength: 0.13, color: LinearRgba::rgb(0.45, 0.6, 0.66) });
    let paper = s.paints.add(StandardMaterial { base_color: Color::srgb(0.7, 0.67, 0.6), emissive: LinearRgba::rgb(0.5, 0.46, 0.4), perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() });
    for k in 0..7 {
        let r = (k as f32 * 0.618_034).fract();
        let scrap = Scrap { from: s.at(v(-2.6 - r, 0.03, -2.9 + r * 2.0)), drift: s.root.rotation * v(5.2 + r, 0.0, 0.7), life: 5.0 + 2.0 * r, phase: k as f32 / 7.0 };
        s.c.spawn((OnSet, scrap, Mesh3d(s.stock.sheet.clone()), MeshMaterial3d(paper.clone()), Transform::from_scale(Vec3::ZERO)));
    }
}

/// A fox on a bin. The bin has never looked better.
fn throne(s: &mut Set) {
    let size = v(0.58, 1.0, 0.62);
    let look = s.regions.at(s.root.translation.xz());
    let bin = s.item(ItemType::Bin, size, 0.1);
    // On its back, lid towards the camera's right.
    let mut place = s.stand(v(-0.42, 0.31, 0.0), 0.12);
    place.rotation *= Quat::from_rotation_z(-FRAC_PI_2);
    s.solid(props::bin(&bin, &look), place);
    let seat = s.at(Vec3::ZERO).y + 0.31 + size.x * 0.5;
    let mut fox = glam(s.at(v(0.26, 0.0, -0.04)), s.turned(-FRAC_PI_2 + 0.1), GlamPose::Lounge, Mood::SMUG, false);
    fox.pos.y = seat;
    // Three quarters: head on, a fox has no nose to be proud of.
    let past = s.at(v(-2.3, 1.15, 2.0));
    // Try the pose on bare tin to see where the paw comes down; that is where the fish goes.
    let mut trial = CatRig::new_dog(DogShape::fox(), 5);
    trial.scale = DogShape::fox().size();
    for _ in 0..30 { trial.update(&fox, 1.0 / 30.0, &|_, _, _| seat); }
    let paw = trial.toe_tip(0);
    s.cast(Who::dog("fox", DogShape::fox()), fox, Look::At(past), Floor::Under(seat, paw.xz(), 0.046));
    let scales = StandardMaterial { metallic: 0.5, perceptual_roughness: 0.32, double_sided: true, cull_mode: None, ..default() };
    let lies = Transform::from_translation((paw + s.root.rotation * v(-0.075, 0.0, 0.0)).with_y(seat + 0.043)).with_rotation(s.root.rotation * Quat::from_rotation_y(0.12) * Quat::from_rotation_x(-0.45));
    s.painted(fish_mesh(), scales, lies);
    // What the bin had to say.
    for (k, (x, z)) in [(0.62, 0.3), (0.85, -0.1), (0.72, 0.62), (-0.75, 0.55)].into_iter().enumerate() {
        let kind = [ItemType::Bottle, ItemType::Box, ItemType::Bottle, ItemType::Box][k];
        let thing = s.item(kind, if k % 2 == 0 { v(0.08, 0.28, 0.08) } else { v(0.3, 0.22, 0.24) }, 0.3 + 0.2 * k as f32);
        let mut at = s.stand(v(x, 0.0, z), k as f32 * 1.9);
        if k == 0 { at.rotation *= Quat::from_rotation_z(FRAC_PI_2); at.translation.y += 0.04; }
        s.solid(town_props::small(&thing, &look), at);
    }
    let lamp = s.item(ItemType::Lamp, v(0.3, 3.4, 0.3), 0.5);
    s.solid(props::lamp(&lamp, &look), s.stand(v(-0.95, 0.0, -0.8), 0.0));
    let star = v(0.0, 0.95, 0.0);
    s.lamp(v(-0.75, 2.9, -0.6), star, SODIUM, 2.2, true);
    s.lamp(v(-1.1, 1.3, 2.4), star, WHITE, 0.9, false);
    s.lamp(v(1.7, 1.5, -2.0), star, TEAL, 1.9, false);
    harbour(s);
    s.air(8, |r| Puff { from: v(-2.6 + r * 4.0, 0.1, -3.0 - r * 3.0), drift: v(0.9, 0.35, 0.0), size: (1.6, 3.0), life: 9.0, phase: 0.0, strength: 0.07, color: LinearRgba::rgb(0.5, 0.6, 0.68) });
}
/// A crane and the lights of ships, far behind.
fn harbour(s: &mut Set) {
    let dark = Mat::new(textures::METAL, rgb(0x20262a), 0.6);
    for (x, z, h, yaw) in [(-9.0, -46.0, 22.0, 0.5), (13.0, -60.0, 26.0, -0.4)] {
        let mut b = Builder::new();
        for (a, c) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] { b.tube(&[v(a, 0.0, c), v(a * 0.4, h, c * 0.4)], &[0.16, 0.1], 5, dark, None, false); }
        for k in 0..9 { let y = h * k as f32 / 9.0; let w = 1.2 - 0.8 * k as f32 / 9.0; let q = if k % 2 == 0 { 1.0 } else { -1.0 }; b.tube(&[v(-w * q, y, w), v(w * q, y + h / 9.0, w)], &[0.07; 2], 4, dark, None, false); }
        b.tube(&[v(-7.0, h + 0.4, 0.0), v(15.0, h + 3.4, 0.0)], &[0.3, 0.16], 6, dark, None, false);
        b.tube(&[v(0.0, h + 4.0, 0.0), v(14.0, h + 3.3, 0.0)], &[0.05; 2], 4, dark, None, false);
        b.tube(&[v(12.0, h + 3.0, 0.0), v(12.0, h - 9.0, 0.0)], &[0.03; 2], 4, dark, None, false);
        let at = s.stand(v(x, 0.0, z), yaw);
        s.solid(b.build(), at);
        let top = Transform::from_translation(at.transform_point(v(15.0, h + 3.7, 0.0)));
        s.glowing(Sphere::new(0.22).into(), LinearRgba::rgb(9.0, 0.6, 0.3), top);
    }
    for k in 0..14 {
        let r = (k as f32 * 0.618_034).fract();
        let color = [LinearRgba::rgb(7.0, 3.6, 1.2), LinearRgba::rgb(2.0, 5.5, 6.0), LinearRgba::rgb(6.0, 5.0, 3.6)][k % 3];
        let at = Transform::from_translation(s.at(v(-16.0 + 34.0 * r, 2.6 + 4.0 * ((k * 5) as f32 * 0.37).fract(), -38.0 - 8.0 * r)));
        s.glowing(Sphere::new(0.11).into(), color, at);
    }
}
/// A bream: its nose at -x, its back up, its side towards +z. The colours are in the vertices.
fn fish_mesh() -> Mesh {
    const N: usize = 72;
    const M: usize = 40;
    let (mut at, mut color, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let ease = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    for i in 0..=N {
        let t = i as f32 / N as f32;
        // Deep behind the head, slim before the tail.
        let deep = (0.055 * (t.powf(0.62) * PI).sin().max(0.0).powf(0.8)).max(0.0105 * ease(0.0, 0.08, t));
        let wide = 0.36 * deep + 0.002;
        for j in 0..=M {
            let a = j as f32 / M as f32 * TAU;
            let (up, out) = (a.sin(), a.cos());
            at.push([t * 0.27 - 0.135, up * deep * if up > 0.0 { 1.0 } else { 0.86 }, out.signum() * out.abs().powf(0.8) * wide]);
            let back = ease(0.15, 0.75, up);
            let mut c = v(0.72, 0.74, 0.74).lerp(v(0.10, 0.17, 0.21), back).lerp(v(0.85, 0.62, 0.50), 0.35 * ease(-0.3, -0.9, up));
            let head = t < 0.25 - 0.035 * (1.0 - up * up);
            // Rows of scales, each row set off by half a scale; a smooth head with a dark edge at the gill.
            let (row, along) = ((j / 2) % 2, (i + (j / 2) % 2) % 2);
            if head { c *= v(0.80, 0.82, 0.86) } else if t < 0.93 { c *= if along == 0 { 1.12 } else { 0.70 } * if row == 0 { 1.0 } else { 0.92 } }
            if (t - 0.25 + 0.035 * (1.0 - up * up)).abs() < 0.009 && up.abs() < 0.86 { c *= 0.16 }
            // The mouth, with an opinion.
            if t < 0.055 && (up + 0.25).abs() < 0.12 { c *= 0.2 }
            color.push(c.extend(1.0).to_array());
            if i < N && j < M {
                let (p, q) = ((i * (M + 1) + j) as u32, ((i + 1) * (M + 1) + j) as u32);
                idx.extend([p, q, p + 1, p + 1, q, q + 1]);
            }
        }
    }
    // Fins are fans of rays: tail, back, belly, and one on the side.
    let mut fan = |root: [Vec3; 2], rim: &[Vec3]| {
        for (k, p) in rim.iter().enumerate() {
            let u = k as f32 / (rim.len() - 1) as f32;
            at.extend([root[0].lerp(root[1], u).to_array(), p.to_array()]);
            let ray = if k % 2 == 0 { 0.34 } else { 0.17 };
            color.extend([v(ray, ray * 1.05, ray * 1.1).extend(1.0).to_array(), v(ray * 0.7, ray * 0.6, ray * 0.6).extend(1.0).to_array()]);
            if k > 0 { let n = at.len() as u32 - 4; idx.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]); }
        }
    };
    let tail: Vec<Vec3> = (0..=16).map(|k| { let u = k as f32 / 8.0 - 1.0; v(0.165 + 0.045 * u.abs().powf(1.4), 0.062 * u, 0.0) }).collect();
    fan([v(0.128, -0.009, 0.0), v(0.128, 0.009, 0.0)], &tail);
    let back: Vec<Vec3> = (0..=18).map(|k| { let u = k as f32 / 18.0; v(-0.045 + 0.13 * u, 0.074 - 0.045 * u * u - 0.02 * (1.0 - u).powi(6), 0.0) }).collect();
    fan([v(-0.055, 0.046, 0.0), v(0.075, 0.020, 0.0)], &back);
    let belly: Vec<Vec3> = (0..=10).map(|k| { let u = k as f32 / 10.0; v(0.045 + 0.05 * u, -0.052 + 0.026 * u, 0.0) }).collect();
    fan([v(0.03, -0.035, 0.0), v(0.08, -0.013, 0.0)], &belly);
    let side: Vec<Vec3> = (0..=8).map(|k| { let u = k as f32 / 8.0; v(-0.022 + 0.012 * (u * PI).sin(), 0.006 - 0.034 * u, 0.028) }).collect();
    fan([v(-0.058, -0.004, 0.0205), v(-0.056, -0.014, 0.0205)], &side);
    // Eyes: gold, and black.
    for (r, bulge, c) in [(0.0085, 0.0, v(0.75, 0.62, 0.25)), (0.005, 0.0016, Vec3::splat(0.008))] {
        for side in [-1.0f32, 1.0] {
            let (mid, n) = (v(-0.106, 0.010, side * (0.0128 + bulge)), at.len() as u32);
            for a in 0..=6 { for b in 0..=12 {
                let (a, b) = (a as f32 / 6.0 * PI, b as f32 / 12.0 * TAU);
                at.push((mid + v(a.sin() * b.cos(), a.sin() * b.sin(), a.cos() * 0.4) * r).to_array());
                color.push(c.extend(1.0).to_array());
            } }
            for a in 0..6 { for b in 0..12 { let p = n + a * 13 + b; idx.extend([p, p + 13, p + 1, p + 1, p + 13, p + 14]); } }
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
        .with_computed_smooth_normals()
}

/// The law and its enforcer.
fn partners(s: &mut Set) {
    let touch = s.at(v(0.13, 0.0, 0.0));
    let turn = 1.12;
    let yaw = s.turned(-turn);
    let past = s.at(v(-2.6, 0.75, 2.2));
    let dog = glam(s.at(v(0.0, 0.0, 0.0)), yaw, GlamPose::BackToBack, Mood::DEADPAN, false);
    s.cast(Who { seed: 2, against: Some(touch), ..Who::dog("guard", DogShape::guard()) }, dog, Look::At(past), Floor::Earth);
    let pip = Who { body: Body::Cat(Shape { age: 0.32, build: 0.0 }), against: Some(touch + s.root.rotation * v(0.02, 0.0, 0.02)), ..Who::cat(9, 1.0, 0.0) };
    s.cast(pip, glam(s.at(v(0.2, 0.0, 0.0)), yaw + PI, GlamPose::BackToBack, Mood::DEADPAN, true), Look::Camera, Floor::Earth);
    let star = v(0.0, 0.45, 0.0);
    s.lamp(v(-1.8, 1.5, 2.4), star, WHITE, -0.1, true);
    s.lamp(v(1.9, 1.7, -2.4), star, WARM, 2.2, false);
    s.lamp(v(-1.9, 1.6, -2.4), star, TEAL, 0.9, false);
    s.air(7, |r| Puff { from: v(-3.0 + 5.0 * r, 0.15, -3.0 - 3.0 * r), drift: v(0.8, 0.12, 0.0), size: (2.0, 3.2), life: 10.0, phase: 0.0, strength: 0.09, color: LinearRgba::rgb(0.85, 0.8, 0.74) });
}

/// Because she is worth it, and knows by whom.
fn advert(s: &mut Set) {
    let look = s.regions.at(s.root.translation.xz());
    let crate_ = s.item(ItemType::Crate, v(0.46, 0.46, 0.46), 0.4);
    s.solid(town_props::small(&crate_, &look), s.stand(v(0.0, 0.0, -0.02), 0.2));
    let seat = s.at(Vec3::ZERO).y + 0.46;
    let mut her = glam(s.at(v(0.0, 0.0, -0.02)), s.turned(0.0), GlamPose::Shampoo, Mood::SMOULDER, false);
    her.pos.y = seat;
    let mut who = Who::cat(77, 1.0, 0.0);
    who.coat.length = 1.65;
    s.cast(who, her, Look::Ahead, Floor::Flat(seat));
    // The shutter is down, and shines a little.
    let mut b = Builder::new();
    for k in 0..26 { let y = 0.45 + k as f32 * 0.085; b.cuboid(v(-2.4, y, -0.035), v(2.4, y + 0.079, 0.0), 0.012, Mat::new(textures::PLASTER, rgb(0x223038), 0.3)); }
    s.solid(b.build(), s.stand(v(0.0, 0.0, -0.86), 0.0));
    // The sign in the window: a fish, a wave, and a word nobody in this town can read.
    let tube = |s: &mut Set, points: &[Vec3], color: LinearRgba| {
        let mut b = Builder::new();
        b.tube(points, &vec![0.0085; points.len()], 8, Mat::new(0, Vec3::ONE, 0.0), None, true);
        let at = s.stand(v(0.0, -0.56, -0.80), 0.0);
        s.glowing(b.build(), color, at);
    };
    let (pink, teal) = (LinearRgba::rgb(13.0, 0.9, 4.6), LinearRgba::rgb(0.5, 5.5, 7.0));
    let body: Vec<Vec3> = (0..=44).map(|k| { let a = k as f32 / 44.0 * TAU; v(0.46 + 0.20 * a.cos(), 1.50 + 0.105 * a.sin() * (1.0 + 0.35 * a.cos()), 0.0) }).collect();
    tube(s, &body, pink);
    tube(s, &[v(0.27, 1.50, 0.0), v(0.175, 1.58, 0.0), v(0.20, 1.50, 0.0), v(0.175, 1.42, 0.0), v(0.27, 1.50, 0.0)], pink);
    let wave = |y: f32| (0..=60).map(|k| { let x = k as f32 / 60.0; v(-0.72 + 1.6 * x, y + 0.035 * (x * 30.0).sin(), 0.0) }).collect::<Vec<_>>();
    tube(s, &wave(1.12), teal);
    let eye: Vec<Vec3> = (0..=14).map(|k| { let a = k as f32 / 14.0 * TAU; v(0.58 + 0.012 * a.cos(), 1.53 + 0.015 * a.sin(), 0.0) }).collect();
    tube(s, &eye, teal);
    let star = v(0.0, 0.72, 0.0);
    s.lamp(v(-1.2, 1.0, 1.8), star, WHITE, 1.3, true);
    s.lamp(v(1.3, 0.72, -0.62), star, PINK, 3.2, false);
    s.lamp(v(-1.3, 0.72, -0.62), star, TEAL, 3.2, false);
}

/// Old, warm, and finished with all of it.
fn retired(s: &mut Set) {
    let place = s.stand(v(0.0, 0.0, 0.0), 0.5);
    s.solid(barrow(), place);
    let seat = place.translation.y + 0.455;
    let at = place.transform_point(v(0.0, 0.0, 0.02));
    let mut nan = glam(at, s.turned(0.5), GlamPose::Lounge, Mood { smoulder: 0.8, smug: 0.0, deadpan: 0.6 }, false);
    nan.yaw = s.turned(0.5) - FRAC_PI_2;
    nan.joy = 0.6;
    nan.signs.blink = 0.35;
    s.cast(Who::cat(4, 0.95, 0.006), nan, Look::Camera, Floor::Flat(seat));
    let star = v(0.0, 0.5, 0.0);
    s.lamp(v(-1.5, 1.6, 2.0), star, WHITE, -0.4, false);
    s.lamp(v(1.2, 2.2, -1.8), star, WARM, 1.8, true);
    s.air(5, |r| Puff { from: v(0.2 + 0.7 * r, 1.0, -0.9 - 0.5 * r), drift: v(0.05, 0.0, 0.0), size: (0.5, 0.5), life: 14.0, phase: 0.0, strength: 0.10, color: LinearRgba::rgb(1.0, 0.86, 0.6) });
    let orange = s.paints.add(StandardMaterial { base_color: Color::srgb(0.93, 0.45, 0.10), unlit: true, cull_mode: None, ..default() });
    let wing = s.meshes.add(wing_mesh());
    let fly = Butterfly { around: s.at(v(-0.36, 0.70, 0.10)) };
    s.c.spawn((OnSet, fly, Transform::default(), Visibility::default())).with_children(|p| {
        for side in [-1.0f32, 1.0] { p.spawn((Wing(side), Mesh3d(wing.clone()), MeshMaterial3d(orange.clone()), Transform::from_scale(v(side, 1.0, 1.0)))); }
    });
}
/// Two lobes, seen from above; the body lies along z.
fn wing_mesh() -> Mesh {
    let mut b = Builder::new();
    let m = Mat::new(0, Vec3::ONE, 0.0);
    let edge = Mat::new(0, Vec3::splat(0.05), 0.0);
    // Each is an egg with its broad end away from the body.
    for (at, r, to) in [(v(0.023, 0.0, 0.013), 0.019, 0.75f32), (v(0.016, 0.0, -0.012), 0.0135, -0.7)] {
        for (k, m) in [(1.0f32, edge), (0.8, m)] {
            for i in 0..24 {
                let p = |i: i32| {
                    let a = i as f32 / 24.0 * TAU;
                    let far = r * (1.0 + 0.32 * (a - to).cos() + 0.13 * (3.0 * (a - to)).cos()) * k;
                    at + v(a.cos() * far, if k < 1.0 { 0.0006 } else { 0.0 }, a.sin() * far)
                };
                b.quad([at + v(0.0, if k < 1.0 { 0.0006 } else { 0.0 }, 0.0), p(i + 1), p(i), at], [Vec2::ZERO; 4], m);
            }
        }
    }
    b.tube(&[v(0.0, 0.0, -0.024), v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.018)], &[0.0012, 0.0030, 0.0022], 6, edge, None, true);
    b.build()
}
/// A wheelbarrow with a sack and straw in it. Its wheel is at -x, the handles at +x.
fn barrow() -> Mesh {
    let mut b = Builder::new();
    let green = Mat::new(textures::METAL, rgb(0x3d5a45), 0.9);
    let steel = Mat::new(textures::METAL, rgb(0x6a6660), 0.8);
    let wood = Mat::new(textures::WOOD, Vec3::splat(1.0), 0.7);
    let sack = Mat::new(textures::PLASTER, rgb(0xa58a5c), 0.8);
    // The tray: floor and four leaning walls, each with an inside.
    let (lo, hi) = ([v(-0.30, 0.27, 0.20), v(0.30, 0.27, 0.20), v(0.30, 0.27, -0.20), v(-0.30, 0.27, -0.20)], [v(-0.48, 0.50, 0.30), v(0.40, 0.44, 0.30), v(0.40, 0.44, -0.30), v(-0.48, 0.50, -0.30)]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        b.face([lo[i], lo[j], hi[j], hi[i]], Vec2::splat(i as f32), green);
        b.face([lo[j], lo[i], hi[i], hi[j]], Vec2::splat(i as f32 + 0.5), green.ao(0.7));
        b.tube(&[hi[i], hi[j]], &[0.011; 2], 6, steel, None, true);
    }
    b.face([lo[3], lo[2], lo[1], lo[0]], Vec2::ZERO, green.ao(0.4));
    // The sack fills it, a little higher in the middle.
    let g = |i: usize, j: usize| { let (x, z) = (i as f32 / 12.0 * 2.0 - 1.0, j as f32 / 8.0 * 2.0 - 1.0); v(-0.02 + 0.37 * x, 0.455 - 0.04 * x.abs().powi(6) - 0.04 * z.abs().powi(6) + 0.006 * (x * 17.0 + z * 9.0).sin(), 0.25 * z) };
    for i in 0..12 { for j in 0..8 { b.face([g(i, j + 1), g(i + 1, j + 1), g(i + 1, j), g(i, j)], Vec2::new(i as f32 * 0.07, j as f32 * 0.07), sack); } }
    for z in [-1.0f32, 1.0] {
        b.tube(&[v(-0.66, 0.17, z * 0.05), v(-0.34, 0.26, z * 0.17), v(0.40, 0.33, z * 0.25), v(0.86, 0.47, z * 0.27)], &[0.018; 4], 8, wood, None, true);
        b.tube(&[v(0.86, 0.47, z * 0.27), v(0.98, 0.50, z * 0.27)], &[0.021; 2], 8, Mat::new(textures::PLASTER, rgb(0x1a1a1a), 0.4), None, true);
        b.tube(&[v(0.22, 0.30, z * 0.22), v(0.28, 0.0, z * 0.25)], &[0.013; 2], 6, steel, None, true);
    }
    let rubber = Mat::new(textures::PLASTER, rgb(0x1c1c1c), 0.6);
    let ring: Vec<Vec3> = (0..=20).map(|k| { let a = k as f32 / 20.0 * TAU; v(-0.66 + 0.145 * a.cos(), 0.17 + 0.145 * a.sin(), 0.0) }).collect();
    b.tube(&ring, &[0.028; 21], 8, rubber, None, false);
    for k in 0..6 { let a = k as f32 / 6.0 * TAU; b.tube(&[v(-0.66, 0.17, 0.0), v(-0.66 + 0.13 * a.cos(), 0.17 + 0.13 * a.sin(), 0.0)], &[0.006; 2], 5, steel, None, false); }
    let straw = Mat::new(textures::WOOD, v(1.5, 1.25, 0.6), 0.2);
    for k in 0..70 {
        let r = |n: f32| ((k as f32 + 1.0) * n).fract();
        let (x, z, a) = (-0.22 + 0.46 * r(0.618), -0.16 + 0.32 * r(0.414), r(0.732) * TAU);
        let e = v(a.cos() * 0.09, 0.012 + 0.03 * r(0.27), a.sin() * 0.09);
        let c = v(x, 0.455, z);
        b.tube(&[c - e * v(1.0, 0.2, 1.0), c + e], &[0.0022; 2], 4, straw, None, false);
    }
    b.build()
}

// ---------------------------------------------------------------- running it

/// State between frames.
#[derive(Resource, Default)]
struct Run {
    /// Which shot stands, if any.
    set: Option<usize>,
    /// Seconds on this shot.
    age: f32,
    /// 0 open, 1 closed. Goes on past 1 to leave on the other side.
    curtain: f32,
    /// The curtain fades instead of sliding: at the very start and at the hand-over.
    fades: bool,
    /// Frames since the set was built.
    frames: u32,
    root: Transform,
    /// What of the town was put away.
    hidden: Vec<Entity>,
    /// Sky and air as the game had them.
    before: Option<(TimeOfDay, Weather, Wind, FurSettings)>,
    pointer: Vec2,
    eye: Vec3,
    /// For pictures: open at once, at this second of the shot.
    from: Option<f32>,
}

/// Seconds a cut takes to close and to open.
const CUT: f32 = 0.30;
/// Frames a new set gets behind the curtain, for meshes, light and fur to arrive.
const READY: u32 = 8;

fn direct(
    mut c: Commands,
    time: Res<Time>,
    mut stage: ResMut<Stage>,
    mut run: ResMut<Run>,
    mut stock: ResMut<Stock>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    world: (Option<Res<Shared>>, Option<Res<Plan>>, Option<Res<Regions>>, Res<Quality>),
    sky: (ResMut<TimeOfDay>, ResMut<Weather>, ResMut<Wind>, ResMut<FurSettings>, ResMut<Walkers>),
    old: Query<Entity, (With<OnSet>, Without<ChildOf>)>,
    cameras: Query<Entity, With<WorldCamera>>,
    mut things: Query<(Entity, &ItemRef, &mut Visibility)>,
) {
    let (Some(shared), Some(plan), Some(regions), quality) = world else { return };
    let (mut hour, mut weather, mut wind, mut fur, mut walkers) = sky;
    let dt = time.delta_secs().min(0.05);
    let run = &mut *run;
    let put_back = |run: &mut Run, things: &mut Query<(Entity, &ItemRef, &mut Visibility)>| {
        for e in run.hidden.drain(..) {
            if let Ok((_, _, mut seen)) = things.get_mut(e) {
                *seen = Visibility::Inherited;
            }
        }
    };
    if !stage.on {
        if run.set.take().is_some() {
            old.iter().for_each(|e| c.entity(e).despawn());
            put_back(run, &mut things);
            cameras.iter().for_each(|e| { c.entity(e).remove::<DepthOfField>(); });
            if let Some((h, w, a, f)) = run.before.take() {
                (*hour, *weather, *wind, *fur) = (h, w, a, f);
            }
            walkers.0.clear();
            (run.curtain, run.fades, run.frames) = (1.0, true, 0);
        } else if run.curtain > 0.0 {
            // The town around the player's cat needs a moment too.
            run.frames += 1;
            if run.frames > READY {
                run.curtain = (run.curtain - dt / 0.5).max(0.0);
            }
        }
        return;
    }
    if run.before.is_none() {
        run.before = Some((*hour, *weather, *wind, fur.clone()));
        (run.curtain, run.fades) = (1.0, true);
    }
    let want = stage.shot % SHOTS.len();
    let shot = &SHOTS[want];
    if run.set != Some(want) {
        // Close, then change the set.
        if run.curtain < 1.0 {
            run.curtain = (run.curtain + dt / CUT).min(1.0);
            return;
        }
        old.iter().for_each(|e| c.entity(e).despawn());
        put_back(run, &mut things);
        if stock.soft == Handle::default() {
            stock.soft = images.add(soft_ball());
            stock.sheet = meshes.add(Rectangle::new(1.0, 1.0));
        }
        let (at, yaw) = (shot.place)(&plan.0.town);
        run.root = Transform::from_xyz(at.x, plan.0.town.collision.terrain.height(f64::from(at.x), f64::from(at.y)) as f32, at.y).with_rotation(Quat::from_rotation_y(yaw));
        let mut set = Set { c: &mut c, meshes: &mut meshes, paints: &mut paints, stock: &stock, plan: &plan, regions: &regions, solid: shared.solid.clone(), root: run.root, eye: run.root.transform_point(shot.from), quality: quality.0 };
        (shot.build)(&mut set);
        // Bins and flower pots are not in the script.
        let (a, b) = (run.root.transform_point(v(0.0, 0.0, -1.2)).xz(), run.root.transform_point(shot.from.with_y(0.0) * 1.15).xz());
        for (e, item, mut seen) in &mut things {
            use ItemType::*;
            let i = &plan.0.items[item.0];
            let line = |p: Vec2| { let d = b - a; a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) };
            let stays = matches!(i.kind, House | Extension | Shop | Flats | Container | Awning | Balcony | Lamp);
            let burns = i.kind == Hedge && !shot.hedges;
            if !stays && *seen != Visibility::Hidden && (burns || i.distance(line(i.xz())) < shot.clear) {
                *seen = Visibility::Hidden;
                run.hidden.push(e);
            }
        }
        (run.set, run.age, run.frames) = (Some(want), run.from.unwrap_or(0.0), 0);
    } else {
        run.frames += 1;
        if run.frames > READY {
            run.age += dt;
            if run.from.is_some() {
                run.curtain = 0.0;
            } else if run.fades {
                run.curtain = (run.curtain - dt / 0.7).max(0.0);
                run.fades = run.curtain > 0.0;
            } else if run.curtain >= 1.0 {
                run.curtain += dt / CUT;
                if run.curtain >= 2.0 {
                    run.curtain = 0.0;
                }
            }
        }
        if run.age > shot.seconds && !stage.hold {
            stage.shot = (want + 1) % SHOTS.len();
        }
    }
    (hour.hour, hour.declination, hour.rate) = (shot.hour, 1.5, 0.0);
    *weather = shot.air;
    let way = run.root.rotation * v(1.0, 0.0, 0.12);
    (wind.dir, wind.speed, wind.gust) = (way.xz().normalize_or(Vec2::X), shot.wind, 0.35);
    (fur.wind, fur.gust) = (way * shot.wind, 0.35);
    walkers.0.clear();
    walkers.0.push((run.root.translation, 0.5));
}

/// Moves the animals: they breathe, blink, walk and keep an eye on the camera, and on the pointer.
fn play(time: Res<Time>, stage: Res<Stage>, mut run: ResMut<Run>, plan: Option<Res<Plan>>, windows: Query<&Window>, mut players: Query<(&mut Player, &mut Cat)>) {
    let Some(plan) = plan.filter(|_| stage.on) else { return };
    let dt = time.delta_secs().min(0.05);
    let aim = windows.iter().next().and_then(|w| w.cursor_position().map(|p| (p / w.size() * 2.0 - 1.0) * Vec2::new(1.0, -1.0))).unwrap_or_default();
    run.pointer = run.pointer.lerp(aim, 1.0 - (-5.0 * dt).exp());
    let side = run.root.rotation * Vec3::X;
    let eye = run.eye + side * run.pointer.x * 0.9 + Vec3::Y * run.pointer.y * 0.45;
    for (mut p, mut cat) in &mut players {
        let p = &mut *p;
        let dt = dt * p.pace;
        p.pose.pos += p.pose.vel * dt;
        p.pose.look = match p.look { Look::Camera => Some(eye), Look::At(p) => Some(p), Look::Ahead => None };
        let floor = p.floor;
        let town = &plan.0.town;
        if matches!(floor, Floor::Earth) {
            p.pose.pos.y = floor.height(town, p.pose.pos.x, p.pose.pos.z);
        }
        p.rig.update(&p.pose, dt, &|x, z, _| floor.height(town, x, z));
        cat.frame.clone_from(&p.rig.frame);
    }
}

/// Steam, paper, a butterfly.
fn float(
    time: Res<Time>,
    stage: Res<Stage>,
    run: Res<Run>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    mut puffs: Query<(&Puff, &mut Transform, &MeshMaterial3d<StandardMaterial>), (Without<Scrap>, Without<Butterfly>, Without<Wing>)>,
    mut scraps: Query<(&Scrap, &mut Transform), (Without<Butterfly>, Without<Wing>)>,
    mut flies: Query<(&Butterfly, &mut Transform), Without<Wing>>,
    mut wings: Query<(&Wing, &mut Transform)>,
) {
    if !stage.on {
        return;
    }
    let t = time.elapsed_secs();
    for (p, mut at, paint) in &mut puffs {
        let u = (t / p.life + p.phase).fract();
        at.translation = p.from + p.drift * u + Vec3::Y * 0.1 * (t * 0.7 + p.phase * 9.0).sin() * u;
        let turn = Quat::from_rotation_z(p.phase * TAU + u * 0.8);
        *at = Transform::from_translation(at.translation).looking_at(run.eye, Vec3::Y);
        at.rotation *= turn;
        at.scale = Vec3::splat(p.size.0 + (p.size.1 - p.size.0) * u);
        if let Some(mut m) = paints.get_mut(&paint.0) {
            let a = p.strength * (u * PI).sin().max(0.0);
            m.base_color = LinearRgba { alpha: a, ..p.color }.into();
        }
    }
    for (s, mut at) in &mut scraps {
        let u = (t / s.life + s.phase).fract();
        let k = t * 3.1 + s.phase * 20.0;
        at.translation = s.from + s.drift * (u + 0.03 * k.sin()) + Vec3::Y * (0.02 + 0.13 * (k * 0.7).sin().max(0.0));
        at.rotation = Quat::from_euler(EulerRot::YXZ, k * 0.8, FRAC_PI_2 + (k * 1.3).sin() * 0.9, k * 0.3);
        at.scale = v(0.10 + 0.05 * s.phase, 0.075, 1.0);
    }
    for (f, mut at) in &mut flies {
        let a = t * 0.7;
        let to = |a: f32| v(0.24 * a.sin() + 0.06 * (a * 3.7).sin(), 0.07 * (a * 2.3).sin() + 0.02 * (a * 11.0).sin(), 0.13 * (a * 1.3).cos());
        let (p, q) = (to(a), to(a + 0.03));
        *at = Transform::from_translation(f.around + p).looking_to((p - q).normalize_or(Vec3::Z), (Vec3::Y + (run.eye - f.around).normalize_or_zero() * 1.3).normalize());
    }
    for (w, mut at) in &mut wings {
        let flap = 0.35 + 0.95 * (t * 21.0).sin();
        at.rotation = Quat::from_rotation_z(w.0 * flap);
    }
}

/// Lamps that suit the exposure of the moment.
fn light(stage: Res<Stage>, day: Res<DayLight>, mut lamps: Query<(&Lamp, &mut SpotLight)>) {
    if !stage.on {
        return;
    }
    for (l, mut s) in &mut lamps {
        // The light on a white sheet that the camera at this exposure shows as white.
        let lux = PI * 1.2 * day.ev100.exp2() * l.stops.exp2();
        s.intensity = lux * 4.0 * PI * l.reach * l.reach;
    }
}

/// Points the camera.
fn film(
    mut c: Commands,
    stage: Res<Stage>,
    mut run: ResMut<Run>,
    quality: Res<Quality>,
    time: Res<Time>,
    mut eyes: Query<(Entity, &Camera, &mut Transform, &mut Projection, Option<&mut ColorGrading>, Option<&mut DepthOfField>, Option<&Exposure>), With<WorldCamera>>,
) {
    let Some(shot) = run.set.filter(|_| stage.on).map(|s| &SHOTS[s]) else { return };
    for (e, camera, mut at, mut lens, grade, blur, _) in &mut eyes {
        let aspect = camera.logical_viewport_size().map_or(16.0 / 9.0, |s| s.x / s.y.max(1.0));
        let u = (run.age / (shot.seconds + 1.0)).min(1.0);
        let t = time.elapsed_secs();
        // A hand holds it, a steady one.
        let sway = v((t * 0.61).sin() + 0.5 * (t * 1.27).sin(), (t * 0.83).sin(), 0.0) * 0.0035;
        let root = run.root;
        let eye = root.transform_point(shot.from.lerp(shot.to, u) + sway);
        let aim = root.transform_point(shot.focus + Vec3::Z * shot.walk * run.age);
        let far = eye.distance(aim);
        // The menu is on the left of a wide screen and at the bottom of a tall one; the star gets the rest.
        let (seat, room) = if aspect > 1.2 { (Vec2::new(0.30, 0.13), Vec2::new(0.68, 0.72)) } else { (Vec2::new(0.0, 0.40), Vec2::new(0.94, 0.54)) };
        let half = (shot.size.y * 0.5 / room.y).max(shot.size.x * 0.5 / (room.x * aspect)) / shot.from.distance(shot.focus);
        let mut to = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
        to.rotate_y((seat.x * aspect * half).atan());
        to.rotate_local_x(-(seat.y * half).atan());
        *at = to;
        run.eye = eye;
        let fov = 2.0 * half.atan();
        if let Projection::Perspective(p) = &mut *lens {
            p.fov = fov;
        }
        if let Some(mut g) = grade {
            (g.global.exposure, g.global.temperature, g.global.post_saturation) = (shot.grade[0], shot.grade[1], shot.grade[2]);
            for s in g.all_sections_mut() {
                s.contrast = shot.grade[3];
            }
        }
        if quality.0 > 0 && shot.f_stop > 0.0 {
            let want = DepthOfField { mode: DepthOfFieldMode::Gaussian, focal_distance: far, aperture_f_stops: shot.f_stop * 2.2, max_depth: 60.0, ..default() };
            if let Some(mut b) = blur { *b = want } else { c.entity(e).insert(want); }
        } else if blur.is_some() {
            c.entity(e).remove::<DepthOfField>();
        }
    }
}

/// The curtain, the dimming and the names.
#[derive(Component)]
struct Curtain;
#[derive(Component)]
struct Dim;
#[derive(Component)]
struct Card(usize, usize);

fn letter(
    mut c: Commands,
    stage: Res<Stage>,
    run: Res<Run>,
    mut fonts: ResMut<Assets<Font>>,
    mut font: Local<Option<Handle<Font>>>,
    eyes: Query<&Camera, With<WorldCamera>>,
    mut curtain: Query<(&mut Node, &mut BackgroundColor, &mut Visibility), (With<Curtain>, Without<Dim>, Without<Card>)>,
    mut dim: Query<(&mut BackgroundColor, &mut Visibility), (With<Dim>, Without<Curtain>, Without<Card>)>,
    mut cards: Query<(Entity, &Card, &mut UiTransform, &Children)>,
    mut words: Query<(&mut TextColor, &mut TextShadow)>,
) {
    let all = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    let Ok((mut node, mut shade, mut seen)) = curtain.single_mut() else {
        c.spawn((Dim, all.clone(), BackgroundColor(Color::NONE), GlobalZIndex(-3), Visibility::Hidden));
        c.spawn((Curtain, all, BackgroundColor(Color::NONE), GlobalZIndex(-2), Visibility::Hidden));
        return;
    };
    let show = |b: bool| if b { Visibility::Inherited } else { Visibility::Hidden };
    let k = run.curtain;
    seen.set_if_neq(show(k > 0.0));
    if k > 0.0 {
        // Slides in from the right, leaves to the left.
        let slide = |x: f32| x * x * (3.0 - 2.0 * x);
        let left = if run.fades { 0.0 } else if k <= 1.0 { 1.0 - slide(k) } else { -slide(k - 1.0) };
        node.left = Val::Percent(left * 100.0);
        shade.0 = Color::srgba(0.016, 0.014, 0.018, if run.fades { slide(k.min(1.0)) } else { 1.0 });
    }
    if let Ok((mut shade, mut seen)) = dim.single_mut() {
        let k = if stage.on { stage.dim.clamp(0.0, 1.0) } else { 0.0 };
        seen.set_if_neq(show(k > 0.0));
        shade.set_if_neq(BackgroundColor(Color::srgba(0.016, 0.014, 0.018, k * 0.96)));
    }
    // Which name is up, and for how long it has been.
    let shot = run.set.filter(|_| stage.on && stage.cards);
    let up = shot.and_then(|s| {
        let shot = &SHOTS[s];
        let each = shot.seconds / shot.cards.len() as f32;
        let n = (run.age / each) as usize;
        (n < shot.cards.len() && run.age > 0.0).then(|| (s, n, run.age - n as f32 * each, each))
    });
    let mut there = false;
    for (e, card, mut at, parts) in &mut cards {
        let Some((_, _, age, each)) = up.filter(|u| (u.0, u.1) == (card.0, card.1)) else {
            c.entity(e).despawn();
            continue;
        };
        there = true;
        let k = ((age - 0.5) / 0.35).clamp(0.0, 1.0).min(((each - 0.4 - age) / 0.3).clamp(0.0, 1.0)) * (1.0 - run.curtain).clamp(0.0, 1.0);
        at.translation = Val2::px((1.0 - k) * 26.0, 0.0);
        for part in parts {
            if let Ok((mut color, mut shadow)) = words.get_mut(*part) {
                color.0.set_alpha(k);
                shadow.color.set_alpha(0.55 * k * k);
            }
        }
    }
    let Some((s, n, ..)) = up.filter(|_| !there) else { return };
    let font = font.get_or_insert_with(|| fonts.add(Font::from_bytes(include_bytes!("../assets/BarlowCondensed-Bold.ttf").to_vec())));
    let screen = eyes.iter().next().and_then(|c| c.logical_viewport_size()).unwrap_or(Vec2::new(1280.0, 720.0));
    let wide = screen.x > screen.y * 1.2;
    // A phone on its side has room for the menu and the picture, no more.
    if wide && screen.y < 480.0 {
        return;
    }
    let Some(&(name, line)) = stage.names().get(n) else { return };
    let place = if wide {
        Node { position_type: PositionType::Absolute, left: Val::Vw(40.0), bottom: Val::Vh(3.5), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, ..default() }
    } else {
        Node { position_type: PositionType::Absolute, right: Val::Vw(5.0), top: Val::Vh(3.0), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() }
    };
    let words = |text: String, size: f32, color: Color| (Text::new(text), TextFont::from_font_size(size).with_font(font.clone()), TextColor(color.with_alpha(0.0)), TextShadow { offset: Vec2::splat(2.0), color: Color::NONE });
    c.spawn((Card(s, n), place, GlobalZIndex(-1), UiTransform::default(), children![
        words(name.to_uppercase(), if wide { 48.0 } else { 36.0 }, Color::srgb(1.0, 0.74, 0.22)),
        words(line.into(), if wide { 21.0 } else { 18.0 }, Color::srgb(0.97, 0.95, 0.90)),
    ]));
}

/// A round, slightly uneven cloud: white, with its shape in the alpha.
fn soft_ball() -> Image {
    const N: usize = 64;
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / N as f32 * 2.0 - 1.0;
            let a = p.y.atan2(p.x);
            let r = p.length() * (1.0 + 0.10 * (a * 3.0).sin() + 0.06 * (a * 5.0 + 1.0).sin());
            let k = (1.0 - r).clamp(0.0, 1.0);
            data.extend([255, 255, 255, (k * k * (3.0 - 2.0 * k) * 255.0) as u8]);
        }
    }
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, bevy::asset::RenderAssetUsages::RENDER_WORLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saves bring their own town, so a set has to find its place in any of them.
    #[test]
    fn every_town_has_room_for_every_shot() {
        for seed in [Town::DEFAULT_SEED, 1, 77, 4021] {
            let town = Town::first(seed);
            for (k, shot) in SHOTS.iter().enumerate() {
                let (at, yaw) = (shot.place)(&town);
                let root = Transform::from_xyz(at.x, 0.0, at.y).with_rotation(Quat::from_rotation_y(yaw));
                let solid = |p: Vec3| {
                    let w = root.transform_point(p);
                    let hit = town.collision.overlap(f64::from(w.x), f64::from(w.z), (0.25, 1.2), 0.2);
                    // What is small enough is put away.
                    hit.is_some_and(|h| matches!(town.item_of(h.shape).kind, ItemType::House | ItemType::Shop | ItemType::Flats | ItemType::Extension | ItemType::Container))
                };
                assert!(at != Vec2::ZERO, "shot {k} found no place in town {seed}");
                for t in [0.0, 0.35, 0.7, 1.0] {
                    assert!(!solid(shot.from.lerp(shot.focus, t)) && !solid(shot.to), "shot {k} stands in a building of town {seed}");
                }
            }
        }
    }

    #[test]
    fn names_fit_on_a_phone() {
        for (name, line) in SHOTS.iter().flat_map(|s| s.cards) {
            assert!(name.len() <= 14 && line.len() <= 42, "{name}: {line}");
        }
    }

    #[test]
    fn the_menu_can_ask_for_any_shot() {
        for shot in [0, 5, 6, 999] {
            assert!(!Stage { shot, ..default() }.names().is_empty());
        }
    }
}
