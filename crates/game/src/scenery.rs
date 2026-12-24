//! The town around the animals: the real one from `catworld`, or plain boxes. Also feeds it what the
//! simulation knows: hour, rain, who walks where, and what lies broken.

use crate::actors::Actor;
use crate::camera::Eye;
use crate::client::{Client, Streets};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use catsim::town::{ItemType, Town};
use catsim::world::GameEvent;
use std::sync::Arc;

/// Air as fur and smoke feel it.
#[derive(Resource, Default, Clone, Copy)]
pub struct Air {
    /// Metres per second.
    pub wind: Vec3,
    pub gust: f32,
}

/// 0 by day, 1 at night, for an hour of the day.
pub fn darkness(hour: f64) -> f32 {
    let from_noon = (hour - 13.0).abs() as f32;
    ((from_noon - 6.6) / 1.6).clamp(0.0, 1.0)
}

/// Whether the town is made of boxes.
#[derive(Resource, Clone, Copy)]
pub struct StandIns(pub bool);

/// What a parked car looks like, so that moving ones can borrow it. Each is one or more drawn parts.
#[derive(Resource, Default)]
pub struct CarModels(pub Vec<Vec<Entity>>);

/// Everything drawn for an item.
#[derive(Resource, Default)]
pub struct Drawn(HashMap<usize, Vec<Entity>>);

/// How an item stood before it fell over.
#[derive(Component)]
struct Stood(Transform);

pub fn install(app: &mut App, town: &Arc<Town>, quality: u8, stand_ins: bool) {
    app.init_resource::<Air>()
        .init_resource::<CarModels>()
        .init_resource::<Drawn>()
        .insert_resource(StandIns(stand_ins || cfg!(not(feature = "town"))));
    #[cfg(feature = "town")]
    if !stand_ins {
        real::install(app, town, quality);
        app.add_systems(Update, topple.after(crate::client::advance));
        return;
    }
    let _ = (town, quality);
    app.add_systems(Startup, plain::build)
        .add_systems(Update, (plain::sky, topple).after(crate::client::advance));
}

/// Puts the eye into the world.
pub fn open_eye(mut commands: Commands, view: Res<harness::View>, stand_ins: Res<StandIns>, settings: Res<crate::settings::Settings>) {
    let lens = PerspectiveProjection { near: 0.02, far: 400.0, ..default() };
    let mut eye = commands.spawn((
        Eye,
        Camera3d::default(),
        view.target(),
        Projection::from(lens),
        Transform::from_xyz(0.0, 2.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        bevy::core_pipeline::tonemapping::Tonemapping::AgX,
        IsDefaultUiCamera,
    ));
    if settings.quality == 0 {
        eye.insert(Msaa::Off);
    }
    #[cfg(feature = "town")]
    if !stand_ins.0 {
        use bevy::post_process::bloom::Bloom;
        eye.insert((
            catworld::WorldCamera,
            bevy::camera::ShadowLodOrigin,
            bevy::camera::Hdr,
            Bloom { intensity: 0.06, ..Bloom::NATURAL },
        ));
        return;
    }
    let _ = stand_ins;
    eye.insert(bevy::camera::Exposure { ev100: 12.5 });
}

/// Hides small things and leaves that got between the eye and the player's cat. The camera itself stays
/// out of everything bigger.
pub fn uncover(
    client: Res<Client>,
    streets: Res<Streets>,
    drawn: Res<Drawn>,
    eye: Query<&Transform, With<Eye>>,
    mut places: Query<&mut Visibility>,
    mut away: Local<Vec<usize>>,
) {
    let (Some(me), Ok(eye)) = (client.me(), eye.single()) else { return };
    let cat = crate::actors::place_of(me) + Vec3::Y * 0.16;
    let from = eye.translation;
    let blocks = |i: &catsim::town::Item| {
        let leafy = matches!(i.kind, ItemType::Bush | ItemType::Hedge);
        (leafy || crate::camera::is_slim(i.kind)) && !i.broken && in_between(i, from, cat, if leafy { 0.1 } else { 0.03 })
    };
    let near = streets.0.items.iter().enumerate().filter(|(_, i)| (i.x - me.x).abs() < 6.0 && (i.z - me.z).abs() < 6.0);
    let now: Vec<usize> = near.filter(|(_, i)| blocks(i)).map(|(k, _)| k).collect();
    let mut set = |item: usize, to: Visibility| {
        for e in drawn.0.get(&item).into_iter().flatten() {
            if let Ok(mut v) = places.get_mut(*e) {
                v.set_if_neq(to);
            }
        }
    };
    for k in away.iter().filter(|k| !now.contains(k) && !streets.0.items[**k].broken) {
        set(*k, Visibility::Inherited);
    }
    for k in &now {
        set(*k, Visibility::Hidden);
    }
    *away = now;
}

/// Whether the line from `a` to `b` passes through an item, give or take a margin.
fn in_between(item: &catsim::town::Item, a: Vec3, b: Vec3, margin: f32) -> bool {
    let turn = Quat::from_rotation_y(-item.yaw as f32);
    let middle = item.position() + Vec3::Y * item.h as f32 * 0.5;
    let half = item.size() * 0.5 + Vec3::splat(margin);
    let (a, way) = (turn * (a - middle), turn * (b - a));
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for k in 0..3 {
        if way[k].abs() < 1e-5 {
            if a[k].abs() > half[k] {
                return false;
            }
            continue;
        }
        let (s, t) = ((-half[k] - a[k]) / way[k], (half[k] - a[k]) / way[k]);
        enter = enter.max(s.min(t));
        leave = leave.min(s.max(t));
    }
    enter < leave
}

/// Hides what broke, lays down what toppled, and puts it all back later.
fn topple(
    mut commands: Commands,
    client: Res<Client>,
    streets: Res<Streets>,
    drawn: Res<Drawn>,
    mut places: Query<(&mut Transform, &mut Visibility, Option<&Stood>)>,
) {
    for event in &client.news {
        let (item, fall) = match event {
            GameEvent::Break { item, dx, dz, tip, .. } => (*item, Some((*dx as f32, *dz as f32, *tip))),
            GameEvent::Restore { item } => (*item, None),
            _ => continue,
        };
        let thing = &streets.0.items[item as usize];
        for entity in drawn.0.get(&(item as usize)).into_iter().flatten() {
            let Ok((mut place, mut seen, stood)) = places.get_mut(*entity) else {
                continue;
            };
            match fall {
                None => {
                    if let Some(stood) = stood {
                        *place = stood.0;
                    }
                    *seen = Visibility::Inherited;
                }
                Some((dx, dz, true)) => {
                    commands.entity(*entity).try_insert(Stood(*place));
                    let away = Vec3::new(dx, 0.0, dz).try_normalize().unwrap_or(Vec3::X);
                    let size = thing.size();
                    let lay = Quat::from_axis_angle(Vec3::Y.cross(away), 1.5);
                    place.rotation = lay * place.rotation;
                    let foot = streets.0.collision.terrain.height(thing.x, thing.z) as f32;
                    place.translation = Vec3::new(place.translation.x, foot + size.x.min(size.z) * 0.5, place.translation.z) + away * size.x * 0.3;
                }
                Some(_) => *seen = Visibility::Hidden,
            }
        }
    }
}

#[cfg(feature = "town")]
mod real {
    use super::*;
    use catworld::place::ItemRef;
    use catworld::{CatWorldPlugin, Ripples, TimeOfDay, Walkers, Weather, Wind};

    pub fn install(app: &mut App, town: &Arc<Town>, quality: u8) {
        app.add_plugins(CatWorldPlugin { quality, town: town.clone() })
            .add_systems(Update, (remember, (weather, walkers, ripples).run_if(filming_is_over)).after(crate::actors::act));
    }

    /// The title screen has a sky of its own.
    #[cfg(feature = "fur")]
    use crate::stage::is_off as filming_is_over;
    #[cfg(not(feature = "fur"))]
    fn filming_is_over() -> bool {
        true
    }

    fn remember(mut drawn: ResMut<Drawn>, mut cars: ResMut<CarModels>, streets: Res<Streets>, new: Query<(Entity, &ItemRef), Added<ItemRef>>) {
        for (entity, item) in &new {
            drawn.0.entry(item.0).or_default().push(entity);
        }
        if cars.0.is_empty() && !drawn.0.is_empty() {
            let parked = streets.0.items.iter().enumerate().filter(|(_, i)| i.kind == ItemType::Car);
            cars.0 = parked.filter_map(|(id, _)| drawn.0.get(&id).cloned()).take(12).collect();
        }
    }

    fn weather(time: Res<Time>, client: Res<Client>, mut weather: ResMut<Weather>, mut hour: ResMut<TimeOfDay>, mut wind: ResMut<Wind>, mut air: ResMut<Air>, eye: Query<&Transform, With<Eye>>) {
        let Some(frame) = &client.frame else { return };
        let rain = frame.rain as f32;
        let k = (time.delta_secs() * 0.25).min(1.0);
        // Clouds gather before the first drop and leave after the last.
        let cloud = if rain > 0.0 { 0.72 + 0.28 * rain } else { 0.3 + 0.2 * (frame.time as f32 * 1.7).sin() };
        weather.rain = rain;
        weather.cloud += (cloud - weather.cloud) * k;
        let dawn = (1.0 - (frame.time as f32 - 6.3).abs() / 1.8).max(0.0);
        weather.fog += (0.3 * dawn + 0.05 * rain - weather.fog) * k;
        weather.haze += (0.15 + 0.15 * rain - weather.haze) * k;
        hour.hour = frame.time as f32;
        hour.rate = 0.0;
        let speed = 1.8 + 4.5 * rain + 0.8 * (frame.time as f32 * 2.3).sin();
        wind.speed += (speed - wind.speed) * k;
        air.gust = wind.gust;
        if let Ok(eye) = eye.single() {
            air.wind = wind.at(eye.translation);
        }
    }

    fn walkers(client: Res<Client>, actors: Query<&Actor>, eye: Query<&Transform, With<Eye>>, mut out: ResMut<Walkers>) {
        out.0.clear();
        // The grass between the eye and the cat lies down too, or it would be all one sees.
        if let (Some(me), Ok(eye)) = (client.me(), eye.single()) {
            let cat = crate::actors::place_of(me);
            let from = eye.translation.with_y(cat.y);
            if from.distance(cat) < 1.8 {
                out.0.extend([0.0, 0.25, 0.5, 0.75].map(|t| (from.lerp(cat, t) + Vec3::Y * 0.05, 0.17)));
            }
        }
        for a in actors.iter().filter(|a| a.distance < 25.0) {
            let (s, c) = (a.view.yaw as f32).sin_cos();
            let along = Vec3::new(s, 0.0, c) * 0.09 * a.view.scale as f32;
            let at = crate::actors::place_of(&a.view) + Vec3::Y * 0.05;
            out.0.push((at + along, 0.10));
            out.0.push((at - along, 0.09));
        }
    }

    fn ripples(time: Res<Time>, streets: Res<Streets>, actors: Query<&Actor>, mut out: ResMut<Ripples>, mut wait: Local<f32>) {
        *wait -= time.delta_secs();
        if *wait > 0.0 {
            return;
        }
        *wait = 0.22;
        let ponds: Vec<_> = streets.0.items.iter().filter(|i| i.kind == ItemType::Pond).collect();
        for a in actors.iter().filter(|a| a.distance < 20.0) {
            let v = &a.view;
            let wades = ponds.iter().any(|p| (v.x - p.x).abs() < p.w * 0.5 && (v.z - p.z).abs() < p.d * 0.5);
            let speed = v.vx.hypot(v.vz) as f32;
            if wades && speed > 0.2 && v.y < 0.4 {
                out.add(Vec2::new(v.x as f32, v.z as f32), (0.3 + speed * 0.2).min(1.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bush_hides_the_cat_only_from_the_other_side() {
        let town = Town::first(Town::DEFAULT_SEED);
        let bush = town.items.iter().find(|i| i.kind == ItemType::Bush).expect("a bush");
        let at = bush.position() + Vec3::Y * 0.2;
        let (a, b) = (at - Vec3::X * 2.0, at + Vec3::X * 2.0);
        assert!(in_between(bush, a, b, 0.0));
        assert!(!in_between(bush, a, a + Vec3::X * 0.5, 0.0));
        assert!(!in_between(bush, a + Vec3::Y * 4.0, b + Vec3::Y * 4.0, 0.0));
    }
}

mod plain {
    use super::*;
    use bevy::camera::visibility::VisibilityRange;

    fn color(kind: ItemType, seed: f32) -> Color {
        use ItemType::*;
        let shade = 0.85 + 0.3 * seed;
        let [r, g, b] = match kind {
            House | Extension | Flats => [0.72, 0.6, 0.48],
            Shop | Stall | Awning => [0.62, 0.36, 0.3],
            Tree | Hedge | Bush | Bough | Trellis | Planter => [0.2, 0.36, 0.13],
            Fence | Picket | Shed | Crate | Pallet | Porch | Gazebo | Bench | Table => [0.42, 0.3, 0.19],
            Pond => [0.1, 0.2, 0.26],
            Car | Container | Bin | Dumpster => [0.24, 0.32, 0.4],
            Post => [0.85, 0.6, 0.2],
            _ => [0.5, 0.5, 0.5],
        };
        Color::linear_rgb(r * r * shade, g * g * shade, b * b * shade)
    }

    pub fn build(mut commands: Commands, streets: Res<Streets>, mut drawn: ResMut<Drawn>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
        let cube = meshes.add(Cuboid::from_length(1.0));
        let ball = meshes.add(Sphere::new(0.5).mesh().ico(2).expect("a small sphere"));
        let mut paint = |c: Color| materials.add(StandardMaterial { base_color: c, perceptual_roughness: 0.92, ..default() });
        let mut known: HashMap<(ItemType, u8), Handle<StandardMaterial>> = HashMap::default();
        for (id, item) in streets.0.items.iter().enumerate() {
            let size = item.size().max(Vec3::splat(0.02));
            let shade = (item.seed * 4.0) as u8;
            let material = known.entry((item.kind, shade)).or_insert_with(|| paint(color(item.kind, f32::from(shade) / 4.0))).clone();
            let round = matches!(item.kind, ItemType::Tree | ItemType::Bush);
            let far = (size.max_element() * 70.0).clamp(12.0, 400.0);
            let mut place = Transform::from_translation(item.position() + Vec3::Y * size.y * 0.5)
                .with_rotation(Quat::from_rotation_y(item.yaw as f32))
                .with_scale(size);
            let mut parts = Vec::new();
            if item.kind == ItemType::Tree {
                let trunk = Transform::from_translation(item.position() + Vec3::Y * size.y * 0.25).with_scale(Vec3::new(0.3, size.y * 0.5, 0.3));
                parts.push(commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(material.clone()), trunk)).id());
                place = Transform::from_translation(item.position() + Vec3::Y * size.y * 0.7).with_scale(Vec3::new(3.0, size.y * 0.6, 3.0));
            }
            let mesh = if round { &ball } else { &cube };
            let range = VisibilityRange { start_margin: 0.0..0.0, end_margin: far * 0.9..far, use_aabb: false };
            parts.push(commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material), place, range)).id());
            drawn.0.insert(id, parts);
        }
        // Ground: one slab per block on a road.
        let grid = &streets.0.grid;
        let road = paint(Color::srgb(0.27, 0.27, 0.29));
        let lawn = paint(Color::srgb(0.3, 0.38, 0.22));
        let (x, z) = (grid.limit_x() as f32 * 2.0 + 60.0, grid.limit_z() as f32 * 2.0 + 60.0);
        commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(road), Transform::from_xyz(0.0, -0.2, 0.0).with_scale(Vec3::new(x, 0.2, z))));
        for b in &streets.0.blocks {
            let side = catsim::town::BLOCK as f32 + 3.4;
            commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(lawn.clone()), Transform::from_xyz(b.x as f32, -0.06, b.z as f32).with_scale(Vec3::new(side, 0.12, side))));
        }
        commands.spawn((
            DirectionalLight { shadow_maps_enabled: true, ..default() },
            bevy::light::CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: 6.0, maximum_distance: 40.0, ..default() }.build(),
            Transform::default(),
        ));
    }

    pub fn sky(client: Res<Client>, mut air: ResMut<Air>, mut light: Query<(&mut DirectionalLight, &mut Transform)>, mut ambient: ResMut<GlobalAmbientLight>, mut clear: ResMut<ClearColor>) {
        let Some(frame) = &client.frame else { return };
        let dark = darkness(frame.time);
        let rain = frame.rain as f32;
        air.wind = Vec3::new(1.5 + 3.0 * rain, 0.0, 1.0);
        air.gust = 0.5;
        let day = 1.0 - dark;
        let angle = ((frame.time as f32 - 13.0) / 7.5).clamp(-0.9, 0.9);
        for (mut l, mut t) in &mut light {
            l.illuminance = (14_000.0 * day * (1.0 - 0.8 * rain)).max(900.0);
            l.color = Color::srgb(1.0, 0.95 - 0.1 * angle.abs(), 0.88 - 0.25 * angle.abs()).mix(&Color::srgb(0.6, 0.7, 1.0), dark);
            *t = Transform::default().looking_to(Vec3::new(angle, -1.0 + 0.5 * angle.abs(), -0.5), Vec3::Y);
        }
        ambient.brightness = 900.0 + 3600.0 * day;
        clear.0 = Color::srgb(0.55, 0.68, 0.82).mix(&Color::srgb(0.5, 0.52, 0.55), rain).mix(&Color::srgb(0.05, 0.06, 0.11), dark);
    }
}
