//! Small and simple things that move: mice, pigeons, food, and cars.

use crate::camera::Eye;
use crate::client::Client;
use crate::style::rgb;
use crate::scenery::CarModels;
use crate::settings::Settings;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use catsim::cat::Food;
use catsim::world::PreyKind;
use std::f32::consts::FRAC_PI_2;

#[derive(Resource)]
pub struct Toybox {
    ball: Handle<Mesh>,
    pill: Handle<Mesh>,
    cube: Handle<Mesh>,
    cone: Handle<Mesh>,
    paint: HashMap<u32, Handle<StandardMaterial>>,
}
impl FromWorld for Toybox {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        Self {
            ball: meshes.add(Sphere::new(0.5).mesh().uv(14, 10)),
            pill: meshes.add(Capsule3d::new(0.25, 0.5).mesh().longitudes(10).latitudes(6)),
            cube: meshes.add(Cuboid::from_length(1.0)),
            cone: meshes.add(Cone::new(0.5, 1.0)),
            paint: HashMap::default(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Prey(u32),
    Loot(u32),
    Car(u32),
    Carried(u32),
}
#[derive(Component)]
pub struct Critter;
/// A wing: left or right.
#[derive(Component)]
pub struct Wing(f32);

struct Kit<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    toys: &'a mut Toybox,
    materials: &'a mut Assets<StandardMaterial>,
}
impl Kit<'_, '_, '_> {
    fn root(&mut self) -> Entity {
        self.commands.spawn((Critter, Transform::default(), Visibility::default())).id()
    }
    fn part(&mut self, parent: Entity, mesh: &Handle<Mesh>, color: u32, place: Transform) -> Entity {
        let paint = self.toys.paint.entry(color).or_insert_with(|| {
            self.materials.add(StandardMaterial { base_color: rgb(color), perceptual_roughness: 0.8, reflectance: 0.3, ..default() })
        });
        self.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), place, ChildOf(parent))).id()
    }

    fn mouse(&mut self) -> Entity {
        let e = self.root();
        let (ball, pill) = (self.toys.ball.clone(), self.toys.pill.clone());
        let at = Transform::from_xyz;
        self.part(e, &ball, 0x7b6a58, at(0.0, 0.018, 0.0).with_scale(Vec3::new(0.034, 0.034, 0.07)));
        self.part(e, &ball, 0x7b6a58, at(0.0, 0.021, 0.036).with_scale(Vec3::new(0.022, 0.022, 0.036)));
        for x in [0.01, -0.01] {
            self.part(e, &ball, 0xc49a8c, at(x, 0.034, 0.03).with_scale(Vec3::new(0.014, 0.015, 0.004)));
            self.part(e, &ball, 0x0a0a0a, at(x * 0.8, 0.026, 0.047).with_scale(Vec3::splat(0.004)));
        }
        let back = Quat::from_rotation_x(FRAC_PI_2 * 0.93);
        self.part(e, &pill, 0xb98d80, at(0.0, 0.01, -0.07).with_rotation(back).with_scale(Vec3::new(0.007, 0.085, 0.007)));
        e
    }
    fn bird(&mut self) -> Entity {
        let e = self.root();
        let (ball, cone) = (self.toys.ball.clone(), self.toys.cone.clone());
        let at = Transform::from_xyz;
        let lean = Quat::from_rotation_x(-0.35);
        self.part(e, &ball, 0x7c8590, at(0.0, 0.09, 0.0).with_rotation(lean).with_scale(Vec3::new(0.1, 0.1, 0.2)));
        self.part(e, &ball, 0x4d6b64, at(0.0, 0.155, 0.075).with_scale(Vec3::new(0.052, 0.075, 0.056)));
        self.part(e, &ball, 0x566070, at(0.0, 0.19, 0.088).with_scale(Vec3::splat(0.05)));
        self.part(e, &cone, 0x3a3634, at(0.0, 0.187, 0.122).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(0.012, 0.026, 0.012)));
        self.part(e, &ball, 0x5a626c, at(0.0, 0.065, -0.12).with_rotation(Quat::from_rotation_x(0.2)).with_scale(Vec3::new(0.07, 0.014, 0.13)));
        for side in [1.0, -1.0] {
            self.part(e, &ball, 0xd06a20, at(0.018 * side, 0.195, 0.1).with_scale(Vec3::splat(0.008)));
            self.part(e, &ball, 0xc05a50, at(0.022 * side, 0.02, 0.01).with_scale(Vec3::new(0.008, 0.05, 0.008)));
            let hinge = self.commands.spawn((Wing(side), at(0.04 * side, 0.115, 0.01), Visibility::default(), ChildOf(e))).id();
            self.part(hinge, &ball, 0x9aa3ad, at(0.075 * side, 0.0, -0.015).with_scale(Vec3::new(0.17, 0.012, 0.11)));
        }
        e
    }
    fn food(&mut self, kind: Food) -> Entity {
        match kind {
            Food::Mouse => return self.mouse(),
            Food::Bird => return self.bird(),
            _ => {}
        }
        let e = self.root();
        let (ball, cone, pill) = (self.toys.ball.clone(), self.toys.cone.clone(), self.toys.pill.clone());
        let at = Transform::from_xyz;
        if kind == Food::Fish {
            self.part(e, &ball, 0x8fa3b0, at(0.0, 0.016, 0.0).with_scale(Vec3::new(0.05, 0.03, 0.14)));
            self.part(e, &cone, 0x6d818f, at(0.0, 0.016, -0.08).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(0.06, 0.05, 0.012)));
            self.part(e, &ball, 0x101010, at(0.014, 0.026, 0.05).with_scale(Vec3::splat(0.007)));
        } else {
            let turn = Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_x(0.5);
            self.part(e, &pill, 0xa4552c, at(0.0, 0.014, 0.0).with_rotation(turn).with_scale(Vec3::new(0.04, 0.09, 0.04)));
            self.part(e, &ball, 0xc9a24b, at(0.04, 0.011, 0.03).with_scale(Vec3::new(0.05, 0.022, 0.035)));
            self.part(e, &ball, 0x7d8a3c, at(-0.03, 0.008, 0.035).with_scale(Vec3::new(0.04, 0.012, 0.04)));
        }
        e
    }
    /// Only for when the real town and its cars are not there.
    fn car(&mut self, color: i32) -> Entity {
        let e = self.root();
        let (cube, ball) = (self.toys.cube.clone(), self.toys.ball.clone());
        let at = Transform::from_xyz;
        let paint = [0xb23a2e, 0x2f5d8c, 0xd9d6cc, 0x3c3f42, 0x6d8b57][color.rem_euclid(5) as usize];
        self.part(e, &cube, paint, at(0.0, 0.62, 0.0).with_scale(Vec3::new(1.75, 0.6, 4.1)));
        self.part(e, &cube, 0x1d2329, at(0.0, 1.15, -0.2).with_scale(Vec3::new(1.5, 0.5, 2.1)));
        for (x, z) in [(0.85, 1.3), (-0.85, 1.3), (0.85, -1.3), (-0.85, -1.3)] {
            self.part(e, &ball, 0x101010, at(x, 0.32, z).with_scale(Vec3::new(0.22, 0.64, 0.64)));
        }
        e
    }
}

/// Keeps one entity for everything in the frame, and moves it there.
#[allow(clippy::too_many_arguments)]
pub fn play(
    mut commands: Commands,
    time: Res<Time>,
    client: Res<Client>,
    settings: Res<Settings>,
    models: Res<CarModels>,
    mut toys: ResMut<Toybox>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    eye: Query<&Transform, (With<Eye>, Without<Critter>, Without<Wing>)>,
    mut stage: Local<HashMap<Key, Entity>>,
    mut places: Query<&mut Transform, (With<Critter>, Without<Wing>)>,
    mut wings: Query<(&Wing, &ChildOf, &mut Transform), Without<Critter>>,
) {
    let Some(frame) = &client.frame else { return };
    let Ok(eye) = eye.single() else { return };
    let far = [22.0f32, 35.0, 50.0][settings.quality.min(2) as usize];
    let t = time.elapsed_secs();
    let mut kit = Kit { commands: &mut commands, toys: &mut toys, materials: &mut materials };
    let mut wanted: HashMap<Key, Transform> = HashMap::default();
    let mut flying = Vec::new();

    for p in &frame.prey {
        let at = Vec3::new(p.x as f32, p.y as f32, p.z as f32);
        if at.distance(eye.translation) > far {
            continue;
        }
        let key = Key::Prey(p.id);
        let speed = p.vx.hypot(p.vz) as f32;
        let mut place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(p.yaw as f32));
        if p.kind == PreyKind::Bird {
            if p.vy.abs() > 0.1 || p.y > 0.6 && p.fleeing {
                flying.push(key);
            } else {
                // Pecks at crumbs now and then.
                let peck = ((t * 0.7 + p.id as f32).sin() - 0.55).max(0.0) * 1.6;
                place.rotation *= Quat::from_rotation_x(peck * (0.7 + 0.3 * (t * 14.0).sin()));
            }
        } else if speed > 0.1 {
            place.translation.y += (t * 38.0).sin().abs() * 0.006;
        }
        stage.entry(key).or_insert_with(|| if p.kind == PreyKind::Bird { kit.bird() } else { kit.mouse() });
        wanted.insert(key, place);
    }
    for l in &frame.loot {
        let at = Vec3::new(l.x as f32, l.y as f32, l.z as f32);
        if at.distance(eye.translation) > far {
            continue;
        }
        let key = Key::Loot(l.id);
        let mut place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(l.id as f32 * 2.4));
        if matches!(l.kind, Food::Mouse | Food::Bird) {
            place.rotation *= Quat::from_rotation_z(1.5);
            place.translation.y += 0.02;
        }
        stage.entry(key).or_insert_with(|| kit.food(l.kind));
        wanted.insert(key, place);
    }
    for c in &frame.cats {
        let at = crate::actors::head_of(c);
        let Some(food) = c.carry.filter(|_| at.distance(eye.translation) < far) else {
            continue;
        };
        let key = Key::Carried(c.id * 4 + food as u32);
        let turn = Quat::from_rotation_y(c.yaw as f32);
        let ahead = turn * Vec3::Z * 0.07 * c.scale as f32;
        stage.entry(key).or_insert_with(|| kit.food(food));
        let across = turn * Quat::from_rotation_y(FRAC_PI_2);
        wanted.insert(key, Transform::from_translation(at + ahead - Vec3::Y * 0.065).with_rotation(across));
    }
    for c in &frame.traffic {
        let key = Key::Car(c.id);
        let place = Transform::from_xyz(c.x as f32, -0.1, c.z as f32).with_rotation(Quat::from_rotation_y(c.yaw as f32));
        stage.entry(key).or_insert_with(|| {
            if models.0.is_empty() {
                return kit.car(c.color);
            }
            let root = kit.root();
            for part in &models.0[c.color.unsigned_abs() as usize % models.0.len()] {
                let mut model = kit.commands.entity(*part);
                let mut twin = model.clone_and_spawn_with_opt_out(|b| {
                    #[cfg(feature = "town")]
                    b.deny::<catworld::place::ItemRef>();
                    let _ = b;
                });
                twin.insert((Transform::default(), Visibility::Inherited, ChildOf(root)));
            }
            root
        });
        wanted.insert(key, place);
    }

    stage.retain(|key, entity| {
        let Some(place) = wanted.get(key) else {
            commands.entity(*entity).despawn();
            return false;
        };
        if let Ok(mut p) = places.get_mut(*entity) {
            *p = *place;
        } else {
            commands.entity(*entity).insert(*place);
        }
        true
    });
    for (wing, parent, mut place) in &mut wings {
        let flies = flying.iter().any(|k| stage.get(k) == Some(&parent.0));
        let (up, fold) = if flies { ((t * 46.0).sin() * 1.0, 0.0) } else { (-0.25, 1.25) };
        place.rotation = Quat::from_rotation_y(fold * wing.0) * Quat::from_rotation_z(up * wing.0);
    }
}
