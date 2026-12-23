use bevy::prelude::*;
use harness::{Args, View};

fn main() {
    let mut app = harness::app("Catpocalipse");
    app.add_systems(Startup, scene);
    app.run();
}

fn scene(mut c: Commands, a: Res<Args>, v: Res<View>, mut m: ResMut<Assets<Mesh>>, mut s: ResMut<Assets<StandardMaterial>>) {
    c.spawn((Camera3d::default(), v.target(), Transform::from_translation(a.vec3("cam", Vec3::new(1.2, 0.8, 1.6))).looking_at(Vec3::Y * 0.2, Vec3::Y)));
    c.spawn((DirectionalLight { shadow_maps_enabled: true, ..default() }, Transform::from_xyz(2.0, 3.0, 1.0).looking_at(Vec3::ZERO, Vec3::Y)));
    c.spawn((Mesh3d(m.add(Plane3d::default().mesh().size(6.0, 6.0))), MeshMaterial3d(s.add(Color::srgb(0.4, 0.45, 0.4)))));
    c.spawn((Mesh3d(m.add(Sphere::new(0.25).mesh().uv(48, 24))), MeshMaterial3d(s.add(StandardMaterial { base_color: Color::srgb(0.8, 0.5, 0.25), perceptual_roughness: 0.5, ..default() })), Transform::from_xyz(0.0, 0.25, 0.0)));
}
