//! Dust, fur, splinters, and the smell of posts.

use crate::actors::{Steps, place_of};
use crate::camera::Eye;
use crate::client::{Client, Streets};
use crate::style::rgb;
use crate::scenery::Air;
use crate::settings::Settings;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use catsim::cat::Act;
use catsim::town::{Cover, ItemType};
use catsim::world::{GameEvent, SoundKind};

#[derive(Component)]
pub struct Bit {
    velocity: Vec3,
    spin: Vec3,
    age: f32,
    life: f32,
    size: Vec3,
    /// Metres it grows in its life. Smoke swells, splinters do not.
    grow: f32,
    /// Share of gravity.
    weight: f32,
    floor: f32,
}

#[derive(Resource)]
pub struct Dustbin {
    puff: Handle<Mesh>,
    chip: Handle<Mesh>,
    ring: Handle<Mesh>,
    chips: HashMap<u32, Handle<StandardMaterial>>,
    smoke: HashMap<u32, Handle<StandardMaterial>>,
    dice: u32,
}
impl FromWorld for Dustbin {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        Self {
            puff: meshes.add(Sphere::new(0.5).mesh().uv(10, 7)),
            chip: meshes.add(Cuboid::from_length(1.0)),
            ring: meshes.add(Torus { minor_radius: 0.012, major_radius: 0.3 }),
            chips: HashMap::default(),
            smoke: HashMap::default(),
            dice: 7,
        }
    }
}
impl Dustbin {
    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 9) as f32 / (1 << 23) as f32
    }
    fn any(&mut self) -> Vec3 {
        Vec3::new(self.roll(), self.roll(), self.roll()) * 2.0 - 1.0
    }
}

/// A ring of scent around a post: block and post.
#[derive(Component)]
pub struct Scent(usize, usize);

const MOST: usize = 160;

#[derive(Clone, Copy)]
enum Stuff {
    Dust,
    Fur(u32),
    Water,
}

#[allow(clippy::too_many_arguments)]
pub fn kick_up(
    mut commands: Commands,
    client: Res<Client>,
    streets: Res<Streets>,
    steps: Res<Steps>,
    settings: Res<Settings>,
    eye: Query<&Transform, With<Eye>>,
    bits: Query<(), With<Bit>>,
    mut bin: ResMut<Dustbin>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(frame) = &client.frame else { return };
    let Ok(eye) = eye.single() else { return };
    let room = MOST.saturating_sub(bits.iter().count());
    let near = |p: Vec3| p.distance(eye.translation) < 18.0;
    let mut puffs: Vec<(Vec3, Stuff, f32, usize)> = Vec::new();
    for s in steps.0.iter().filter(|s| s.speed > 3.5 && near(s.at)) {
        let cover = streets.0.footing(f64::from(s.at.x), f64::from(s.at.z)).cover;
        let on_grass = matches!(cover, Cover::Lawn | Cover::TallGrass | Cover::Bush | Cover::Water);
        let stuff = if frame.rain > 0.2 { Stuff::Water } else { Stuff::Dust };
        if !on_grass || frame.rain > 0.2 {
            puffs.push((s.at, stuff, 0.35, 1));
        }
    }
    let mut chips: Vec<(Vec3, Vec3, u32, f32, usize)> = Vec::new();
    for event in &client.news {
        match event {
            GameEvent::Hit { id, at, v, .. } => {
                let at = Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32);
                let seed = client.cat(*id).map_or(0, |c| c.seed);
                puffs.push((at + Vec3::Y * 0.05, Stuff::Fur(seed), 0.5 + *v as f32 * 0.02, 5));
            }
            GameEvent::Sound { sound: SoundKind::Land, id, v, .. } if *v > 0.5 => {
                if let Some(c) = client.cat(*id) {
                    puffs.push((place_of(c), Stuff::Dust, 0.6, 4));
                }
            }
            GameEvent::Break { item, dx, dz, v, tip } => {
                let i = &streets.0.items[*item as usize];
                let (color, count) = match i.kind {
                    ItemType::Pot | ItemType::Bowl => (0xb0633f, 12),
                    ItemType::Bottle => (0x4c7a55, 9),
                    ItemType::Gnome => (0xc23b2e, 10),
                    ItemType::Greenhouse => (0xb8d0d4, 22),
                    ItemType::Box => (0xb08d5b, 8),
                    ItemType::Bin => (0xd8d2c0, 7),
                    _ => (0x7a5a3a, 16),
                };
                let push = Vec3::new(*dx as f32, 0.6, *dz as f32) * (0.6 + *v as f32 * 0.25);
                let size = if *tip { 0.05 } else { (i.size().max_element() * 0.12).clamp(0.02, 0.16) };
                let at = i.position() + Vec3::Y * i.h as f32 * 0.5;
                chips.push((at, push, color, size, count));
                puffs.push((at, Stuff::Dust, 1.0, 4));
            }
            _ => {}
        }
    }
    // Paws in motion while washing or scratching a post shed a little too.
    for c in frame.cats.iter().filter(|c| c.action.is_some_and(|a| a.kind == Act::Scratch)) {
        if near(place_of(c)) && bin.roll() < 0.06 {
            puffs.push((place_of(c) + Vec3::Y * 0.15, Stuff::Fur(c.seed), 0.25, 1));
        }
    }

    let thin = [0.4, 0.8, 1.0][settings.quality.min(2) as usize];
    let mut left = (room as f32 * thin) as usize;
    let b = &mut *bin;
    for (at, stuff, size, count) in puffs {
        if !near(at) {
            continue;
        }
        let color = match stuff {
            Stuff::Dust => 0xb8a78c,
            Stuff::Water => 0xc4d2dc,
            Stuff::Fur(seed) => [0xc9a67a, 0xd98f45, 0x5a5550, 0xb6b8bc, 0xf0ebe0][seed as usize % 5],
        };
        let paint = b.smoke.entry(color).or_insert_with(|| {
            materials.add(StandardMaterial { base_color: rgb(color).with_alpha(0.2), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() })
        }).clone();
        for _ in 0..count.min(left) {
            left -= 1;
            let way = b.any();
            let bit = Bit {
                velocity: Vec3::new(way.x, way.y.abs() + 0.4, way.z) * 0.35 * (1.0 + size),
                spin: Vec3::ZERO,
                age: 0.0,
                life: 0.35 + 0.45 * b.roll(),
                size: Vec3::splat(0.05 * size),
                grow: 0.16 * size,
                weight: 0.02,
                floor: -9.0,
            };
            commands.spawn((bit, Mesh3d(b.puff.clone()), MeshMaterial3d(paint.clone()), Transform::from_translation(at).with_scale(Vec3::splat(0.01)), NotShadowCaster));
        }
    }
    for (at, push, color, size, count) in chips {
        let paint = b.chips.entry(color).or_insert_with(|| {
            materials.add(StandardMaterial { base_color: rgb(color), perceptual_roughness: 0.75, ..default() })
        }).clone();
        let floor = streets.0.collision.terrain.height(f64::from(at.x), f64::from(at.z)) as f32;
        for _ in 0..count.min(left) {
            left -= 1;
            let way = b.any();
            let shape = Vec3::new(0.4 + b.roll(), 0.15 + 0.3 * b.roll(), 0.5 + b.roll()) * size;
            let bit = Bit {
                velocity: push + way * 1.3 + Vec3::Y * 0.8,
                spin: b.any() * 9.0,
                age: 0.0,
                life: 2.0 + 2.5 * b.roll(),
                size: shape,
                grow: 0.0,
                weight: 1.0,
                floor: floor + shape.y * 0.5,
            };
            commands.spawn((bit, Mesh3d(b.chip.clone()), MeshMaterial3d(paint.clone()), Transform::from_translation(at + way * size).with_scale(shape)));
        }
    }
}

pub fn drift(mut commands: Commands, time: Res<Time>, client: Res<Client>, air: Res<Air>, mut bits: Query<(Entity, &mut Bit, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05) * client.pace();
    for (entity, mut bit, mut place) in &mut bits {
        let b = &mut *bit;
        b.age += dt;
        if b.age > b.life {
            commands.entity(entity).despawn();
            continue;
        }
        b.velocity.y -= 9.81 * b.weight * dt;
        if b.weight < 0.5 {
            // Smoke goes where the wind goes.
            let drag = 1.0 - (-3.0 * dt).exp();
            b.velocity = b.velocity.lerp(air.wind * 0.25 + Vec3::Y * 0.1, drag);
        }
        place.translation += b.velocity * dt;
        if place.translation.y < b.floor {
            place.translation.y = b.floor;
            b.velocity = Vec3::new(b.velocity.x * 0.5, -b.velocity.y * 0.3, b.velocity.z * 0.5);
            b.spin *= 0.4;
        }
        let spin = b.spin * dt;
        place.rotate(Quat::from_euler(EulerRot::XYZ, spin.x, spin.y, spin.z));
        let t = b.age / b.life;
        // Swell, then thin out to nothing.
        let fade = ((1.0 - t) * 5.0).min(1.0);
        place.scale = (b.size + Vec3::splat(b.grow * t.sqrt())) * fade;
    }
}

/// Scented posts wear the colour of whoever marked them last.
pub fn scents(
    mut commands: Commands,
    time: Res<Time>,
    client: Res<Client>,
    streets: Res<Streets>,
    eye: Query<&Transform, (With<Eye>, Without<Scent>)>,
    mut bin: ResMut<Dustbin>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut rings: Query<(Entity, &Scent, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(frame) = &client.frame else { return };
    let Ok(eye) = eye.single() else { return };
    let owner = |s: &Scent| frame.turf.get(s.0).and_then(|t| t.marks[s.1]);
    let color = |id: u32| frame.clans.iter().find(|c| c.id == id).map_or(0xff_ffff, |c| c.color);
    let mut have = Vec::new();
    let mut paint = |bin: &mut Dustbin, c: u32| {
        let glow = bin.smoke.entry(c | 0x100_0000).or_insert_with(|| {
            materials.add(StandardMaterial { base_color: rgb(c).with_alpha(0.55), alpha_mode: AlphaMode::Blend, unlit: true, ..default() })
        });
        glow.clone()
    };
    let t = time.elapsed_secs();
    for (entity, scent, mut place, mut material) in &mut rings {
        let near = place.translation.xz().distance(eye.translation.xz()) < 30.0;
        let Some(id) = owner(scent).filter(|_| near) else {
            commands.entity(entity).despawn();
            continue;
        };
        have.push((scent.0, scent.1));
        let want = paint(&mut bin, color(id));
        if material.0 != want {
            material.0 = want;
        }
        // It rises and falls along the post, like something you smell rather than see.
        let beat = (t * 1.1 + scent.0 as f32 + scent.1 as f32 * 2.0).sin();
        place.translation.y = 0.2 + 0.1 * beat;
        place.scale = Vec3::new(1.0 + 0.08 * beat, 0.6, 1.0 + 0.08 * beat);
    }
    for (b, block) in streets.0.blocks.iter().enumerate() {
        for (k, post) in block.posts.iter().enumerate() {
            let at = Vec3::new(post.x as f32, 0.2, post.z as f32);
            let Some(id) = owner(&Scent(b, k)) else { continue };
            if have.contains(&(b, k)) || at.xz().distance(eye.translation.xz()) > 28.0 {
                continue;
            }
            let paint = paint(&mut bin, color(id));
            commands.spawn((Scent(b, k), Mesh3d(bin.ring.clone()), MeshMaterial3d(paint), Transform::from_translation(at), NotShadowCaster, NotShadowReceiver));
        }
    }
}
