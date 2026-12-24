//! The real thing: `catfur`.

use crate::actors::{Actor, act};
use crate::settings::Settings;
use bevy::prelude::*;
use catfur::{Body, Capsule, Cat, CatFurPlugin, Coat, FurSettings, Near, Plane, Scar, Wetness};
use catbody::CatRig;
use catsim::cat::Posture;

pub fn plugin(app: &mut App) {
    app.add_plugins(CatFurPlugin)
        .add_systems(Update, (dress, wear, weather).chain().after(act));
}

fn body_and_coat(rig: &CatRig, seed: u32) -> (Body, Coat) {
    match rig.dog_shape() {
        Some(shape) => (Body::Dog(shape), Coat::dog_from_seed(seed)),
        None => (Body::Cat(rig.shape()), super::coat::coat(seed)),
    }
}

/// Scars are kept as a place and a width; the renderer wants a direction and a length too.
fn scars(actor: &Actor) -> Vec<Scar> {
    let scar = |s: &catsim::cat::Scar| Scar {
        pos: Vec3::new(s.x as f32, s.y as f32, s.z as f32),
        dir: Vec3::new(0.1, 0.5, 0.85).normalize(),
        len: s.w as f32 * 2.4,
        width: s.w as f32 * 0.28,
    };
    actor.view.scars.iter().map(scar).collect()
}

fn dress(mut commands: Commands, new: Query<(Entity, &Actor), Without<Cat>>) {
    for (entity, actor) in &new {
        let Some(rig) = &actor.rig else { continue };
        // Bodies are posed in the same frame they appear, or there is nothing to draw yet.
        if rig.frame.joints.is_empty() {
            continue;
        }
        let (body, coat) = body_and_coat(rig, actor.view.seed);
        commands.entity(entity).insert(Cat {
            frame: rig.frame.clone(),
            body,
            coat,
            seed: actor.view.seed,
            girth: actor.view.girth as f32,
            scars: scars(actor),
            ..default()
        });
    }
}

fn wear(mut cats: Query<(Ref<Actor>, &mut Cat)>, others: Query<&Actor>) {
    for (actor, mut cat) in &mut cats {
        if !actor.is_changed() {
            continue;
        }
        let Some(rig) = &actor.rig else { continue };
        let v = &actor.view;
        cat.frame.clone_from(&rig.frame);
        let wet = v.wet as f32;
        if (cat.wet.wet[0] - wet).abs() > 0.01 {
            cat.wet = Wetness::all(wet);
        }
        if cat.scars.len() != v.scars.len() {
            cat.scars = scars(&actor);
        }
        if cat.seed != v.seed {
            cat.seed = v.seed;
            (cat.body, cat.coat) = body_and_coat(rig, v.seed);
        }
        let mut near = Near::default();
        if actor.distance < 8.0 {
            if v.posture != Posture::Stand || v.crouch > 0.6 {
                near.planes.push(Plane::ground(v.y as f32));
            }
            for o in others.iter().filter(|o| o.view.id != v.id) {
                let (a, b) = (crate::actors::place_of(v), crate::actors::place_of(&o.view));
                if a.distance_squared(b) < 0.36 {
                    let (s, c) = (o.view.yaw as f32).sin_cos();
                    let along = Vec3::new(s, 0.0, c) * 0.13;
                    let mid = b + Vec3::Y * 0.17;
                    let vel = Vec3::new(o.view.vx as f32, 0.0, o.view.vz as f32);
                    near.capsules.push(Capsule { a: mid - along, b: mid + along, ra: 0.075, rb: 0.07, vel, soft: 0.0 });
                }
            }
        }
        cat.near = near;
    }
}

fn weather(settings: Res<Settings>, client: Res<crate::client::Client>, air: Res<crate::scenery::Air>, mut fur: ResMut<FurSettings>) {
    fur.quality = settings.quality.min(2) as usize;
    fur.wind = air.wind;
    fur.gust = air.gust;
    fur.night = client.frame.as_ref().map_or(0.0, |f| crate::scenery::darkness(f.time));
}
