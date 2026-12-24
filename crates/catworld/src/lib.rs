//! Draws the neighbourhood: ground, plants, buildings, sky, weather and water.
//!
//! Add [`CatWorldPlugin`] with the simulation's town, and put [`WorldCamera`] on the camera. Then steer it with the
//! resources [`Weather`], [`TimeOfDay`], [`Wind`], [`Walkers`] and [`Ripples`]; read [`DayLight`] and [`Wind`] from
//! other crates (fur, eyes) so that everything shares one light and one wind.
use bevy::{light::NotShadowCaster, prelude::*, render::view::{ColorGrading, ColorGradingGlobal}};

pub mod ground;
pub mod house;
pub mod layout;
pub mod material;
pub mod mesher;
pub mod place;
pub mod plants;
pub mod props;
pub mod region;
pub mod rng;
pub mod sky;
pub mod textures;
pub mod town_props;
pub mod trees;
pub mod clutter;
pub mod weather;
pub mod wind;

pub use region::{Look, Regions};
pub use sky::{DayLight, TimeOfDay};
pub use weather::{Ripples, Walkers, Weather};
pub use wind::Wind;

/// 0 phone, 1 laptop, 2 desktop.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality(pub u8);
/// Marks the camera the world is drawn for. Exposure, fog, sky light and grading are added to it.
#[derive(Component, Clone, Copy, Default)]
#[require(bevy::pbr::ScreenSpaceTransmission)]
pub struct WorldCamera;

/// Handles shared by all builders.
#[derive(Resource, Clone)]
pub struct Shared { pub solid: Handle<material::SurfaceMaterial>, pub bark: Handle<material::SurfaceMaterial>, pub leaf: Handle<material::SurfaceMaterial>, pub grass: Handle<material::SurfaceMaterial>, pub ground: Handle<material::SurfaceMaterial>, pub map: Handle<Image>, pub min: Vec2, pub size: f32, pub pond: Option<Vec4> }

pub struct CatWorldPlugin { pub quality: u8, pub town: std::sync::Arc<catsim::town::Town> }
impl Plugin for CatWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(material::plugin).insert_resource(Quality(self.quality)).insert_resource(Plan(layout::Layout::new(self.town.clone()))).insert_resource(Regions::from_town(&self.town)).insert_resource(ClearColor(Color::BLACK));
        app.insert_resource(bevy::light::GlobalAmbientLight { brightness: 0.0, ..default() });
        app.init_resource::<Look>().init_resource::<TimeOfDay>().init_resource::<DayLight>().init_resource::<Weather>().init_resource::<Wind>().init_resource::<Walkers>().init_resource::<Ripples>();
        app.add_systems(Startup, (build, (sky::setup, weather::setup)).chain()).add_systems(Update, (look, sky::update, weather::update, ground::follow_grass, place::stream, place::lamps, clutter::birds).chain());
    }
}
/// The town as it is drawn.
#[derive(Resource)] pub struct Plan(pub layout::Layout);

fn build(mut c: Commands, plan: Res<Plan>, regions: Res<Regions>, q: Res<Quality>, mut me: ResMut<Assets<Mesh>>, mut im: ResMut<Assets<Image>>, mut ma: ResMut<Assets<material::SurfaceMaterial>>, mut wa: ResMut<Assets<material::WaterMaterial>>) {
    let l = &plan.0; let t0 = bevy::platform::time::Instant::now(); let mut marks = String::new(); let mut mark = |n: &str| marks += &format!("{n} {:.1} ", t0.elapsed().as_secs_f32()); let (col, nrm) = textures::load(q.0); let (col, nrm) = (im.add(col), im.add(nrm)); mark("textures"); let map = im.add(ground::map(l, &regions, [1024, 1536, 2048][q.0.min(2) as usize]));
    mark("map"); let mut mat = |kind| ma.add(material::SurfaceMaterial { world: default(), col: col.clone(), nrm: nrm.clone(), map: map.clone(), kind }); use material::Kind::*;
    let s = Shared { solid: mat(Solid), bark: mat(Bark), leaf: mat(Leaf), grass: mat(Grass), ground: mat(Ground), map: map.clone(), min: l.min, size: l.size, pond: l.ponds().next().map(|p| Vec4::new(p.x, p.z, p.w * 0.5, p.d * 0.5)) };
    for m in ground::terrain(l) { c.spawn((Mesh3d(me.add(m)), MeshMaterial3d(s.ground.clone()), NotShadowCaster, Transform::default())); }
    for m in ground::kerbs(l) { c.spawn((Mesh3d(me.add(m)), MeshMaterial3d(s.solid.clone()), Transform::default())); }
    if l.ponds().next().is_some() { let w = wa.add(material::WaterMaterial { world: default(), map }); for p in l.ponds() { c.spawn((Mesh3d(me.add(ground::water(l, p))), MeshMaterial3d(w.clone()), NotShadowCaster, Transform::default())); } }
    mark("ground"); ground::spawn_grass(&mut c, &mut me, s.grass.clone(), q.0);
    mark("grass"); place::items(&mut c, &mut me, l, &regions, &s, *q);
    info!("world built in {:.1} s ({})", t0.elapsed().as_secs_f32(), marks); c.insert_resource(s);
}

/// Blends the look of the districts around the camera.
fn look(regions: Res<Regions>, mut look: ResMut<Look>, mut q: Query<(Entity, &GlobalTransform, Option<&mut ColorGrading>), With<WorldCamera>>, mut c: Commands) {
    for (e, t, g) in &mut q {
        let p = t.translation(); if regions.0.len() > 1 || regions.is_changed() { look.0 = regions.at(Vec2::new(p.x, p.z)); } let l = &look.0;
        let mut n = ColorGrading { global: ColorGradingGlobal { temperature: l.temperature, tint: l.tint, post_saturation: l.saturation, ..default() }, ..default() }; for s in n.all_sections_mut() { s.contrast = l.contrast; }
        if let Some(mut g) = g { *g = n; } else { c.entity(e).insert(n); }
    }
}
