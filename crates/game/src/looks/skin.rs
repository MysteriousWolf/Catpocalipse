//! Animals drawn as skin over their bones, coloured per vertex: cheap and hairless. For `--plain`, and when
//! `catfur` is left out.

use crate::actors::{Actor, act};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use catbody::CatRig;
use catbody::anatomy::SKULL;
use catbody::asset::{Pack, SkinMesh};
use catsim::species::Species;

static DOG: &[u8] = include_bytes!("../../../../assets/dog.bin");
static CAT: &[u8] = include_bytes!("../../../../assets/cat.bin");

pub fn plugin(app: &mut App) {
    app.init_resource::<Wardrobe>()
        .add_systems(Update, (dress, wear).chain().after(act));
}

#[derive(Resource)]
struct Wardrobe {
    dog: Pack,
    cat: Pack,
    ball: Handle<Mesh>,
    coat: Handle<StandardMaterial>,
    /// Dog's eye, cat's eye, pupil.
    eyes: [Handle<StandardMaterial>; 3],
}

impl FromWorld for Wardrobe {
    fn from_world(world: &mut World) -> Self {
        let ball = world.resource_mut::<Assets<Mesh>>().add(Sphere::new(1.0).mesh().uv(16, 10));
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let mut paint = |c: u32, rough: f32, shine: f32| {
            materials.add(StandardMaterial { base_color: crate::style::rgb(c), perceptual_roughness: rough, reflectance: shine, ..default() })
        };
        Self {
            dog: Pack::from_bytes(DOG).expect("the baked dog"),
            cat: Pack::from_bytes(CAT).expect("the baked cat"),
            ball,
            coat: paint(0xff_ffff, 0.92, 0.18),
            eyes: [paint(0x4a_2a12, 0.12, 0.5), paint(0xb9_a83a, 0.12, 0.5), paint(0x03_0303, 0.1, 0.5)],
        }
    }
}

#[derive(Component)]
struct Bones {
    joints: Vec<Entity>,
    /// Eyeball and pupil, left then right.
    eyes: [Entity; 4],
}

/// Smooth blotches in space, 0..1.
fn blotch(p: Vec3, seed: u32) -> f32 {
    let s = seed as f32 * 1.7;
    let a = (p.x * 21.0 + s).sin() + (p.y * 17.0 - s * 0.6).sin() + (p.z * 15.0 + s * 1.3).sin();
    let b = (p.x * 9.0 - p.z * 13.0 + s * 2.1).sin() + (p.y * 11.0 + p.z * 7.0 - s).sin();
    (a + b) / 10.0 + 0.5
}

fn dog_coat(seed: u32, p: Vec3, n: Vec3) -> Vec3 {
    let mix = |a: Vec3, b: Vec3, t: f32| a.lerp(b, t.clamp(0.0, 1.0));
    let (tan, cream) = (Vec3::new(0.36, 0.17, 0.06), Vec3::new(0.62, 0.48, 0.32));
    let (black, brown) = (Vec3::new(0.025, 0.022, 0.021), Vec3::new(0.12, 0.055, 0.028));
    let white = Vec3::new(0.68, 0.64, 0.57);
    let below = (0.5 - n.y * 1.3 - p.y * 0.8).clamp(0.0, 1.0);
    match (seed / 3) % 4 {
        // Sandy with a pale belly.
        0 => mix(tan * 1.25, cream, below),
        // Black saddle over tan legs and face.
        1 => mix(tan, black, (p.y - 0.17) * 16.0 - (p.z - 0.16).max(0.0) * 9.0 + n.y * 0.5),
        // White with big patches.
        2 => mix(white, brown, (blotch(p, seed) - 0.52) * 16.0),
        // Dark with white chest and socks.
        _ => mix(mix(brown, black, 0.4), white, (0.055 - p.y) * 40.0 + (n.z - 0.55 - p.y).max(0.0) * 4.0 * below),
    }
}
fn cat_coat(seed: u32, p: Vec3) -> Vec3 {
    let seed = catsim::design::Design::read(seed).map_or(seed, |d| [1, 6, 5, 3, 2, 3, 5, 4][usize::from(d.coat) % 8]);
    let c = [0x8a_6a48, 0xc9_762f, 0x2a_2624, 0x8b_8f96, 0xe6_e0d4, 0x5d_4a3a, 0xb9_9b74][seed as usize % 7];
    let c = crate::style::rgb(c).to_linear().to_vec3();
    c * (0.8 + 0.35 * ((p.z * 120.0).sin() * 0.5 + 0.5))
}

/// Everything rides the same bones: skin, then teeth, tongue and claws.
fn tailor(pack: &Pack, rig: &CatRig, seed: u32, lod: usize) -> Option<Mesh> {
    let mut skin: SkinMesh = pack.skin(lod)?;
    let dog = rig.is_dog();
    let nose = rig.plan.face.eye[0].z + 0.04;
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(skin.pos.len());
    for (i, p) in skin.pos.iter().enumerate() {
        let [_, bare, ear, light] = skin.fur[i];
        let coat = if dog { dog_coat(seed, *p, skin.nrm[i]) } else { cat_coat(seed, *p) };
        let leather = if dog && (p.y < 0.05 || p.z > nose) { Vec3::new(0.018, 0.015, 0.017) } else { Vec3::new(0.3, 0.13, 0.11) };
        let c = coat.lerp(Vec3::new(0.32, 0.17, 0.14), ear * 0.6).lerp(leather, bare) * (0.4 + 0.6 * light);
        colors.push(c.extend(1.0).to_array());
    }
    if let Some(hard) = pack.rigid("hard") {
        let first = skin.pos.len() as u32;
        let paints = [Vec3::new(0.7, 0.65, 0.52), Vec3::new(0.5, 0.12, 0.12), Vec3::new(0.06, 0.05, 0.045)];
        skin.pos.extend(&hard.pos);
        skin.nrm.extend(&hard.nrm);
        skin.bones.extend(hard.bone.iter().map(|b| [*b, 0, 0, 0]));
        skin.weights.extend(hard.bone.iter().map(|_| [1.0, 0.0, 0.0, 0.0]));
        colors.extend(hard.mat.iter().map(|m| paints[*m as usize % 3].extend(1.0).to_array()));
        skin.idx.extend(hard.idx.iter().map(|i| i + first));
    }
    let plain = |v: &[Vec3]| v.iter().map(|p| p.to_array()).collect::<Vec<_>>();
    let shaped: Vec<_> = skin.pos.iter().map(|p| rig.morph(*p)).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; shaped.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, plain(&shaped));
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, plain(&skin.nrm));
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    let bones = skin.bones.iter().map(|b| b.map(u16::from)).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(bones));
    mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, skin.weights);
    mesh.insert_indices(Indices::U32(skin.idx));
    Some(mesh)
}

fn dress(
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    settings: Res<crate::settings::Settings>,
    new: Query<(Entity, &Actor), Without<Bones>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    for (entity, actor) in &new {
        let dog = actor.view.species == Species::Dog;
        let pack = if dog { &wardrobe.dog } else { &wardrobe.cat };
        let Some(rig) = &actor.rig else { continue };
        let lod = [2, 1, 0][settings.quality.min(2) as usize];
        // Bodies are posed in the same frame they appear, or there is nothing to draw yet.
        if rig.frame.joints.is_empty() {
            continue;
        }
        let Some(mesh) = tailor(pack, rig, actor.view.seed, lod) else { continue };
        let count = rig.frame.joints.len();
        // The bones place themselves in the world, so this child must not move with its parent.
        let joints: Vec<_> = (0..count).map(|_| commands.spawn((GlobalTransform::default(), ChildOf(entity))).id()).collect();
        let eyes = [0, 1, 2, 3].map(|k| {
            let paint = if k % 2 == 1 { 2 } else { usize::from(!dog) };
            commands.spawn((Mesh3d(wardrobe.ball.clone()), MeshMaterial3d(wardrobe.eyes[paint].clone()), Transform::default(), ChildOf(entity))).id()
        });
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(wardrobe.coat.clone()),
            // The animator already gives rest-to-posed matrices.
            SkinnedMesh { inverse_bindposes: binds.add(vec![Mat4::IDENTITY; count]), joints: joints.clone() },
            NoFrustumCulling,
            Transform::default(),
            ChildOf(entity),
        ));
        commands.entity(entity).insert(Bones { joints, eyes });
    }
}

fn wear(animals: Query<(Ref<Actor>, Ref<Bones>)>, mut places: Query<&mut GlobalTransform, Without<Transform>>, mut eyes: Query<&mut Transform>) {
    for (actor, bones) in &animals {
        let Some(rig) = actor.rig.as_ref().filter(|_| actor.is_changed() || bones.is_changed()) else { continue };
        let f = &rig.frame;
        for (entity, joint) in bones.joints.iter().zip(&f.joints) {
            if let Ok(mut place) = places.get_mut(*entity) {
                *place = GlobalTransform::from(f.root * *joint);
            }
        }
        let Some(skull) = f.joints.get(SKULL) else { continue };
        let head = Mat4::from(f.root * *skull);
        for (k, entity) in bones.eyes.iter().enumerate() {
            let (centre, axis, r) = rig.eye(k / 2);
            let (at, size) = if k % 2 == 1 { (centre + axis * r * 0.62, r * 0.46) } else { (centre, r) };
            if let Ok(mut t) = eyes.get_mut(*entity) {
                *t = Transform::from_matrix(head * Mat4::from_translation(rig.morph(at)) * Mat4::from_scale(Vec3::splat(size)));
            }
        }
    }
}
