//! Draws cats: skinned body with moving muscles, simulated fur, eyes, whiskers, teeth and claws.
//!
//! ```ignore
//! app.add_plugins(CatFurPlugin);
//! commands.spawn(Cat { frame, coat: Coat::from_seed(7), seed: 7, ..default() });
//! ```
//! Each frame write `frame` (from `catbody`), and `near`, `wet`, `scars` or `groom` when they change. The plugin moves the
//! entity's `Transform`, picks the level of detail, and skips cats that nobody sees. Wind and quality are in [`FurSettings`].
//!
//! Method: `sim.wesl` deforms the skin and simulates guide hairs, `fur.wesl` draws strands over a thin undercoat of shells.
pub mod coat;
pub mod compute;
pub mod gpu;
pub mod lod;
pub mod material;
pub mod mesh;
pub mod wet;

pub use coat::{Coat, Pattern};
pub use catbody::{DogShape, Shape};
pub use wet::{Region, Wetness};

use bevy::{
    asset::{RenderAssetUsages, embedded_asset}, camera::{primitives::Aabb, visibility::{NoAutoAabb, VisibilitySystems}}, image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster, mesh::{Indices, PrimitiveTopology}, platform::collections::HashMap, prelude::*,
    render::{render_resource::{BufferUsages, Extent3d, TextureDimension, TextureFormat}, storage::ShaderBuffer},
    shader::load_shader_library,
};
use catbody::CatFrame;
use gpu::{BodyCapsule, CatGpu, FLAG_SIM};
use lod::Budget;
use material::{ATTRIBUTE_ID, EYE_SHADER, FurKey, FurMaterial, Part};
use mesh::{CatMesh, Landmarks, Tier};

pub(crate) static CAT_BIN: &[u8] = include_bytes!("../../../assets/cat.bin");
static DOG_BIN: &[u8] = include_bytes!("../../../assets/dog.bin");

/// Species and proportions. Give the animator the same.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Body { Cat(Shape), Dog(DogShape) }
impl Default for Body { fn default() -> Self { Body::Cat(Shape::default()) } }
impl Body {
    pub fn is_dog(&self) -> bool { matches!(self, Body::Dog(_)) }
    pub fn age(&self) -> f32 { match self { Body::Cat(s) => s.age, Body::Dog(d) => d.age } }
    pub fn eye_scale(&self) -> f32 { match self { Body::Cat(s) => s.eye_scale(), Body::Dog(d) => d.eye_scale() } }
    fn morph(&self, p: Vec3) -> Vec3 { match self { Body::Cat(s) => s.morph(p), Body::Dog(d) => d.morph(p) } }
    /// Adult cats all share one set of vertices.
    fn plain(&self) -> bool { matches!(self, Body::Cat(s) if s.age >= 1.0) }
    fn plan(&self) -> &'static catbody::plan::Plan { if self.is_dog() { &catbody::plan::DOG } else { &catbody::plan::CAT } }
}

/// One cat to draw. Spawn as many as you like: far and hidden ones cost little.
#[derive(Component, Clone)]
#[require(Transform, Visibility, Snapped)]
pub struct Cat {
    /// Pose from the animator. `frame.root` places and scales the cat; do not set `Transform` yourself.
    pub frame: CatFrame,
    /// Cat or dog, and its proportions. A changed value uploads the vertices again, so let a kitten grow in steps, not every frame.
    pub body: Body,
    pub coat: Coat,
    /// Varies the pattern between cats of the same coat.
    pub seed: u32,
    pub wet: Wetness,
    pub groom: Groom,
    /// Extra thickness over the ribs and belly, metres, on top of `Shape::build`.
    pub girth: f32,
    /// How strongly muscles show, 1 = as the animator gives them.
    pub tone: f32,
    /// At most [`gpu::MAX_SCARS`] are drawn.
    pub scars: Vec<Scar>,
    /// What presses on or brushes the fur right now.
    pub near: Near,
    /// Overrides [`FurSettings::quality`], for the cat in a menu or a cutscene.
    pub quality: Option<usize>,
}
impl Default for Cat {
    fn default() -> Self { Self { frame: rest_frame(), body: default(), coat: Coat::brown_tabby(), seed: 0, wet: default(), groom: default(), girth: 0.0, tone: 1.0, scars: vec![], near: default(), quality: None } }
}
/// A cat standing still at the origin.
pub fn rest_frame() -> CatFrame {
    CatFrame { joints: vec![default(); catbody::anatomy::BONE_COUNT], lids: [0.9; 2], pupil: 0.25, ..default() }
}

/// Haircut. Values per [`Region`]: back, belly, head, tail, fore legs, hind legs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Groom { /// Hair length, 1 = as it grows.
    pub length: [f32; 6], /// Share of hairs left, 0..1.
    pub density: [f32; 6] }
impl Default for Groom { fn default() -> Self { Self { length: [1.0; 6], density: [1.0; 6] } } }
impl Groom {
    pub fn set(mut self, r: Region, length: f32, density: f32) -> Self { self.length[r as usize] = length; self.density[r as usize] = density; self }
    /// Shorn body with mane, boots and a tail tuft left standing.
    pub fn lion() -> Self { Self::default().set(Region::Back, 0.2, 1.0).set(Region::Belly, 0.2, 1.0).set(Region::HindLegs, 0.6, 1.0) }
}

/// A healed or fresh cut, in rest-pose metres; it is moved to the nearest skin. Hair grows on neither side of it and leans away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scar { pub pos: Vec3, pub dir: Vec3, pub len: f32, pub width: f32 }

/// World-space surfaces near a cat. Pass only what is within a few centimetres: there is room for 4 planes and about 4 capsules.
#[derive(Clone, Default, Debug)]
pub struct Near { pub planes: Vec<Plane>, pub capsules: Vec<Capsule> }
/// Points `p` with `normal·p + d >= 0` are free.
#[derive(Clone, Copy, Debug)]
pub struct Plane { pub normal: Vec3, pub d: f32 }
impl Plane {
    pub fn ground(y: f32) -> Self { Self { normal: Vec3::Y, d: -y } }
    pub fn through(p: Vec3, normal: Vec3) -> Self { Self { normal, d: -p.dot(normal) } }
}
/// Another cat's body, a branch, a hand of grass.
#[derive(Clone, Copy, Default, Debug)]
pub struct Capsule { pub a: Vec3, pub b: Vec3, pub ra: f32, pub rb: f32, /// Drags the hair along.
    pub vel: Vec3, /// 0 solid, 1 grass: brushes without leaving the fur flat.
    pub soft: f32 }

/// Shared by all cats.
#[derive(Resource, Clone, Debug)]
pub struct FurSettings {
    /// 0 phone, 1 laptop, 2 desktop. See [`lod::BUDGETS`].
    pub quality: usize,
    /// Metres per second.
    pub wind: Vec3,
    /// 0 steady air, 1 strong gusts.
    pub gust: f32,
    /// 0 day, 1 night: eyes give back light.
    pub night: f32,
}
impl Default for FurSettings { fn default() -> Self { Self { quality: 1, wind: Vec3::new(0.8, 0.0, 0.4), gust: 0.5, night: 0.0 } } }

pub struct CatFurPlugin;
impl Plugin for CatFurPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "shaders/common.wesl");
        load_shader_library!(app, "shaders/bind.wesl");
        load_shader_library!(app, "shaders/coat.wesl");
        load_shader_library!(app, "shaders/light.wesl");
        embedded_asset!(app, "shaders/sim.wesl");
        embedded_asset!(app, "shaders/fur.wesl");
        embedded_asset!(app, "shaders/shadow.wesl");
        embedded_asset!(app, "shaders/eye.wesl");
        app.add_plugins(MaterialPlugin::<FurMaterial>::default()).init_resource::<FurSettings>();
        let _ = EYE_SHADER.set(app.world().resource::<AssetServer>().load("embedded://catfur/shaders/eye.wesl"));
        app.add_systems(Startup, setup).add_systems(PostUpdate, update.before(TransformSystems::Propagate).before(VisibilitySystems::CalculateBounds));
        compute::install(app);
    }
}

fn measure(m: &CatMesh, plan: &catbody::plan::Plan, scale: f32) -> Landmarks {
    use catbody::anatomy::SKULL;
    let ys = || m.lods[0].pos.iter().filter(|p| p.z.abs() < 0.06 && p.x.abs() < 0.02).map(|p| p.y);
    Landmarks { back: ys().fold(f32::MIN, f32::max), belly: ys().fold(f32::MAX, f32::min), head: plan.bones[SKULL].head, head_scale: scale, eye: plan.face.eye[0], eye_axis: plan.face.eye_axis[0], eye_r: plan.face.eye_r, skull: SKULL }
}
#[cfg(test)]
pub(crate) fn landmarks(m: &CatMesh) -> Landmarks { measure(m, &catbody::plan::CAT, catbody::anatomy::HEAD_SCALE) }
#[cfg(test)]
pub(crate) fn body_capsules(m: &CatMesh, l: &Landmarks) -> Vec<BodyCapsule> { capsules(m, l, &catbody::plan::CAT) }
/// Rough body volumes that the animal's own fur must not enter: thighs, upper arms, trunk and head.
fn capsules(m: &CatMesh, l: &Landmarks, plan: &catbody::plan::Plan) -> Vec<BodyCapsule> {
    use catbody::anatomy::LIMB0;
    // The nearest vertebra of chest or loin (T.., L..), so that the trunk does not swing with the neck.
    let spine = |z: f32| (0..plan.bones.len()).filter(|&i| { let b = &plan.bones[i]; b.head.x.abs() < 1e-4 && b.name.len() <= 3 && b.name.starts_with(['T', 'L']) && b.name[1..].bytes().all(|c| c.is_ascii_digit()) })
        .min_by(|&i, &j| (plan.bones[i].head.z - z).abs().total_cmp(&(plan.bones[j].head.z - z).abs())).unwrap_or_else(|| m.bone_at(Vec3::new(0.0, l.back, z)));
    let mut o = Vec::new();
    let mid = (l.back + l.belly) * 0.5;
    for (z0, z1, y, r) in [(0.02, 0.09, mid, 0.043), (-0.11, -0.04, mid + 0.012, 0.037)] {
        let (a, b) = (Vec3::new(0.0, y, z0), Vec3::new(0.0, y, z1));
        o.push(BodyCapsule { bone: spine((z0 + z1) * 0.5), a, b, ra: r, rb: r });
    }
    let dog = plan.kind == catbody::plan::Kind::Dog;
    let h = l.head + if dog { Vec3::new(0.0, 0.012, 0.022) } else { Vec3::new(0.0, 0.004, 0.034) };
    o.push(BodyCapsule { bone: l.skull, a: h, b: h + Vec3::Z * if dog { 0.055 } else { 0.018 }, ra: if dog { 0.022 } else { 0.031 }, rb: if dog { 0.009 } else { 0.026 } });
    // humerus, radius, femur, tibia
    for s in LIMB0 { for (k, ra, rb) in [(1, 0.021, 0.014), (2, 0.012, 0.008), (5, 0.03, 0.02), (6, 0.017, 0.009)] {
        let b = &plan.bones[s + k]; o.push(BodyCapsule { bone: s + k, a: b.head, b: b.tail, ra, rb });
    } }
    o
}

struct TierAssets { cpu: Vec<mesh::Vert>, verts: Handle<ShaderBuffer>, strands: Handle<ShaderBuffer>, skin: Handle<Mesh>, shells: Option<Handle<Mesh>>, hairs: Option<Handle<Mesh>>, whiskers: Option<Handle<Mesh>>, hard: Option<Handle<Mesh>>, count: [u32; 4] }
/// One species as baked.
struct Species { mesh: CatMesh, lm: Landmarks, own: Vec<BodyCapsule>, tiers: HashMap<(usize, usize), TierAssets>, joints: usize, muscles: usize }
impl Species {
    fn load(bin: &[u8], plan: &catbody::plan::Plan, scale: f32) -> Self {
        let mut mesh = CatMesh::from_bin(bin).expect("the baked animals are built into the program");
        let lm = measure(&mesh, plan, scale); if plan.kind == catbody::plan::Kind::Cat { mesh.steady_ears(&lm); }
        let own = capsules(&mesh, &lm, plan);
        let top = |f: &dyn Fn(&mesh::Lod) -> u8| mesh.lods.iter().map(f).max().unwrap_or(0) as usize + 1;
        let joints = top(&|l| l.si.iter().flatten().copied().max().unwrap_or(0)).max(plan.bones.len());
        let muscles = top(&|l| l.mu.iter().flat_map(|m| [m[0], m[1]]).max().unwrap_or(0));
        Self { mesh, lm, own, tiers: default(), joints, muscles }
    }
}
#[derive(Resource)]
struct FurAssets { cat: Species, dog: Option<Species>, eyes: Handle<Mesh>, lids: Handle<Mesh>, noise: Handle<Image> }

/// What the plugin built for a cat.
#[derive(Component)]
struct CatGfx { level: usize, quality: usize, animal: Body, parts: Vec<Entity> }
/// Scars as given, and the same on the skin.
#[derive(Component, Default)]
struct Snapped(Vec<Scar>, Vec<Scar>);

fn snap(m: &CatMesh, s: &Scar) -> Scar {
    let l = &m.lods[0]; let i = mesh::nearest(&l.pos, s.pos); let n = mesh::v3(l.nrm[i]).normalize_or(Vec3::Y);
    Scar { pos: s.pos - n * (s.pos - l.pos[i]).dot(n), dir: s.dir.reject_from(n), ..*s }
}
/// This frame's data on its way to the render world.
#[derive(Component)]
pub struct CatDraw { pub(crate) gpu: Box<CatGpu>, pub(crate) pose: Vec<[f32; 4]>, pub(crate) buf: compute::Buffers, pub(crate) body: Entity }

fn id_mesh(pos: Option<Vec<Vec3>>, id: Vec<u32>, idx: Vec<u32>) -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(ATTRIBUTE_ID, id).with_inserted_indices(Indices::U32(idx));
    if let Some(p) = pos { m.insert_attribute(Mesh::ATTRIBUTE_POSITION, p); }
    m
}
fn ribbon(segments: u32, base: u32, idx: &mut Vec<u32>) { for k in 0..segments { let a = base + k * 2; idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]); } }

/// A tiling volume: r nearness to the closest of many strands, g its length, b its tint, a smooth noise.
fn strand_volume() -> Image {
    const S: usize = 64; const C: i32 = 9; const G: i32 = 5;
    let mut r = coat::Rng(1337);
    let pt: Vec<[f32; 5]> = (0..C * C * C).map(|_| [r.f(), r.f(), r.f(), r.f(), r.f()]).collect();
    let lat: Vec<f32> = (0..G * G * G).map(|_| r.f()).collect();
    let at = |x: i32, y: i32, z: i32, n: i32| (x.rem_euclid(n) + n * (y.rem_euclid(n) + n * z.rem_euclid(n))) as usize;
    let mut data = vec![0u8; S * S * S * 4];
    let sm = |t: f32| t * t * (3.0 - 2.0 * t);
    for z in 0..S { for y in 0..S { for x in 0..S {
        let q = (Vec3::new(x as f32, y as f32, z as f32) + 0.5) / S as f32;
        let p = q * C as f32; let c = p.floor().as_ivec3();
        let (mut best, mut hit) = (9.0f32, 0);
        for k in -1..=1 { for j in -1..=1 { for i in -1..=1 {
            let n = at(c.x + i, c.y + j, c.z + k, C); let o = &pt[n];
            let d = (Vec3::new((c.x + i) as f32 + o[0], (c.y + j) as f32 + o[1], (c.z + k) as f32 + o[2]) - p).length_squared();
            if d < best { best = d; hit = n; }
        } } }
        let g = q * G as f32; let f = g.floor().as_ivec3(); let u = (g - g.floor()).map(sm);
        let mut n = 0.0;
        for k in 0..8 { let b = IVec3::new(k & 1, k >> 1 & 1, k >> 2); let w = |a: f32, s: i32| if s == 1 { a } else { 1.0 - a }; n += lat[at(f.x + b.x, f.y + b.y, f.z + b.z, G)] * w(u.x, b.x) * w(u.y, b.y) * w(u.z, b.z); }
        let o = (x + S * (y + S * z)) * 4;
        for (k, v) in [(1.0 - best.sqrt() / 0.78).max(0.0), pt[hit][3], pt[hit][4], n].into_iter().enumerate() { data[o + k] = (v * 255.0) as u8; }
    } } }
    // Mip levels by averaging, so that distant fur does not sparkle.
    let (mut level, mut s, mut mips) = (data.clone(), S, 1);
    while s > 1 {
        let h = s / 2; let mut next = vec![0u8; h * h * h * 4];
        for z in 0..h { for y in 0..h { for x in 0..h { for c in 0..4 {
            let sum: u32 = (0..8).map(|k| level[((x * 2 + (k & 1)) + s * ((y * 2 + (k >> 1 & 1)) + s * (z * 2 + (k >> 2)))) * 4 + c] as u32).sum();
            next[(x + h * (y + h * z)) * 4 + c] = (sum / 8) as u8;
        } } } }
        data.extend(&next); level = next; s = h; mips += 1;
    }
    let mut im = Image::new_uninit(Extent3d { width: S as u32, height: S as u32, depth_or_array_layers: S as u32 }, TextureDimension::D3, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    im.texture_descriptor.mip_level_count = mips; im.data = Some(data);
    let (w, f) = (ImageAddressMode::Repeat, ImageFilterMode::Linear);
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: w, address_mode_v: w, address_mode_w: w, mag_filter: f, min_filter: f, mipmap_filter: f, ..default() });
    im
}

fn setup(mut c: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>) {
    let cat = Species::load(CAT_BIN, &catbody::plan::CAT, catbody::anatomy::HEAD_SCALE);
    let (p, idx) = mesh::eyeball(20, 28); let n = p.len() as u32;
    let eyes = meshes.add(id_mesh(Some(p.iter().chain(&p).copied().collect()), (0..2).flat_map(|e| std::iter::repeat_n(e, n as usize)).collect(), idx.iter().copied().chain(idx.iter().map(|i| i + n)).collect()));
    // Lids: a strip from the margin back over the ball, for left and right, upper and lower.
    let (mut lp, mut li, mut lx) = (vec![], vec![], vec![]);
    for id in 0..4u32 { let base = lp.len() as u32; for j in 0..=8u32 { for i in 0..=20u32 {
        lp.push(Vec3::new((i as f32 / 10.0 - 1.0) * (1.0 - 0.0001), (j as f32 / 8.0).powf(1.5), 0.0)); li.push(id);
        if i < 20 && j < 8 { let a = base + j * 21 + i; lx.extend([a, a + 1, a + 21, a + 21, a + 1, a + 22]); }
    } } }
    let lids = meshes.add(id_mesh(Some(lp), li, lx));
    c.insert_resource(FurAssets { cat, dog: None, eyes, lids, noise: images.add(strand_volume()) });
}

fn buffer(data: Vec<u8>) -> ShaderBuffer { let mut b = ShaderBuffer::new(data, RenderAssetUsages::RENDER_WORLD); b.buffer_usage = BufferUsages::STORAGE | BufferUsages::COPY_DST; b }

/// Box around the posed animal and its fur, relative to its origin. The GPU moves the vertices, so Bevy cannot know it: the box
/// of the rest mesh is that of a small animal standing still, and a large dog would vanish while in full view.
pub(crate) fn bounds(cat: &Cat) -> Aabb {
    let f = &cat.frame; let scale = f.root.matrix3.x_axis.length(); let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (b, j) in cat.body.plan().bones.iter().zip(&f.joints) {
        for p in [b.head, b.tail] { let p = Vec3::from(f.root.transform_vector3a(j.transform_point3a(p.into()))); lo = lo.min(p); hi = hi.max(p); }
    }
    if lo.x > hi.x { (lo, hi) = (Vec3::splat(-0.5) * scale, Vec3::splat(0.5) * scale); }
    // Flesh around the bones, then the hair or the whiskers, whichever is longer.
    let m = Vec3::splat(scale * (0.055 + (0.045 * cat.coat.length).max(0.06)));
    Aabb::from_min_max(lo - m, hi + m)
}

fn build_tier(a: &Species, dog: bool, b: &Budget, meshes: &mut Assets<Mesh>, buffers: &mut Assets<ShaderBuffer>) -> TierAssets {
    let t = Tier::build(&a.mesh, b.skin, b.guides, b.strands, &a.lm, !dog);
    let pos: Vec<Vec3> = t.verts[..t.skin as usize].iter().map(|v| v.pos.into()).collect();
    let skin = meshes.add(id_mesh(Some(pos.clone()), (0..t.skin).collect(), t.idx.clone()));
    let shells = (b.shells > 0).then(|| {
        let (mut p, mut id, mut idx) = (vec![], vec![], vec![]);
        for l in (1..=b.shells).rev() {                            // outermost first: what it covers is never shaded
            let base = p.len() as u32; let h = l as f32 / b.shells as f32;
            p.extend(&pos); id.extend((0..t.skin).map(|i| i | ((h * 65535.0) as u32) << 16)); idx.extend(t.idx.iter().map(|i| i + base));
        }
        meshes.add(id_mesh(Some(p), id, idx))
    });
    let hairs = (b.strands > 0).then(|| {
        let (mut id, mut idx) = (vec![], vec![]);
        for s in 0..b.strands as u32 { ribbon(b.segments, id.len() as u32, &mut idx); id.extend((0..(b.segments + 1) * 2).map(|k| s << 4 | k)); }
        meshes.add(id_mesh(None, id, idx))
    });
    let first = t.skin + t.guides;
    let whiskers = (t.whiskers > 0).then(|| {
        let (mut id, mut idx) = (vec![], vec![]);
        for w in 0..t.whiskers { ribbon(7, id.len() as u32, &mut idx); id.extend((0..16).map(|k| (first + w) << 8 | k)); }
        meshes.add(id_mesh(None, id, idx))
    });
    let hard = (t.hard > 0).then(|| { let h = &a.mesh.hard; let o = first + t.whiskers; meshes.add(id_mesh(Some(h.pos.clone()), (0..t.hard).map(|i| o + i | (h.bone[i as usize][1] as u32) << 16).collect(), h.idx.clone())) });
    let mut strands: Vec<u8> = bytemuck::cast_slice(&t.strands).to_vec(); strands.resize(strands.len().max(32), 0);
    TierAssets { verts: buffers.add(buffer(bytemuck::cast_slice(&t.verts).to_vec())), strands: buffers.add(buffer(strands)), skin, shells, hairs, whiskers, hard, count: [t.skin, t.guides, t.verts.len() as u32, a.joints as u32], cpu: t.verts }
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut c: Commands, time: Res<Time>, set: Res<FurSettings>, a: Option<ResMut<FurAssets>>,
    mut cats: Query<(Entity, &Cat, &mut Transform, Option<&mut CatGfx>, Option<&mut CatDraw>, &mut Snapped)>,
    cams: Query<(&GlobalTransform, &Projection, &Camera), With<Camera3d>>,
    mut boxes: Query<&mut Aabb, With<NoAutoAabb>>,
    mut meshes: ResMut<Assets<Mesh>>, mut buffers: ResMut<Assets<ShaderBuffer>>, mut mats: ResMut<Assets<FurMaterial>>,
) {
    let Some(mut a) = a else { return };
    let a = &mut *a;
    // The closest cats get the good fur.
    let mut order: Vec<(Entity, f32)> = cats.iter().map(|(e, k, ..)| {
        let at = Vec3::from(k.frame.root.translation) + Vec3::Y * 0.15; let s = k.frame.root.matrix3.x_axis.length();
        let cover = cams.iter().filter(|c| c.2.is_active).map(|(t, p, _)| match p { Projection::Perspective(p) => lod::cover(t.translation().distance(at), s, (p.fov * 0.5).tan()), Projection::Orthographic(o) => 0.5 * s / o.area.height().max(0.01), _ => 0.2 }).fold(0.0, f32::max);
        (e, cover)
    }).collect();
    order.sort_by(|x, y| y.1.total_cmp(&x.1));
    let (mut near, mut sim) = (0, 0);
    for (e, cover) in order {
        let Ok((_, cat, mut tf, gfx, draw, mut scars)) = cats.get_mut(e) else { continue };
        let q = cat.quality.unwrap_or(set.quality).min(2);
        let mut level = lod::level(cover, q, gfx.as_ref().filter(|g| g.quality == q).map(|g| g.level));
        if level == lod::NEAR && near >= lod::MAX_NEAR[q] { level = lod::MID; }
        if level <= lod::MID && sim >= lod::MAX_SIMULATED[q] { level = lod::FAR; }
        near += (level == lod::NEAR) as usize; sim += (level <= lod::MID) as usize;
        let b = lod::BUDGETS[q][level];
        let origin = Vec3::from(cat.frame.root.translation);
        *tf = Transform::from_translation(origin);
        let world = gpu::World { origin, last: None, dt: time.delta_secs().clamp(1e-3, 0.05), wind: set.wind, gust: set.gust, time: time.elapsed_secs_wrapped(), night: set.night };
        let width = if b.strands > 0 { (48_000.0 / b.strands as f32).powf(0.45) } else { 1.0 };
        let dog = cat.body.is_dog();
        let sp = if dog { a.dog.get_or_insert_with(|| Species::load(DOG_BIN, cat.body.plan(), 1.0)) } else { &mut a.cat };
        if scars.0 != cat.scars { scars.0 = cat.scars.clone(); scars.1 = cat.scars.iter().map(|s| snap(&sp.mesh, s)).collect(); }
        let mut g = Box::new(gpu::pack(cat, &scars.1, &sp.lm, &sp.own, &world, width));
        if b.guides > 0 { g.mode[0] |= FLAG_SIM; }
        let pose = gpu::pose(cat, sp.joints, sp.muscles);
        let bounds = bounds(cat);
        if let (Some(x), Some(mut d)) = (gfx.as_ref(), draw) && x.level == level && x.quality == q && x.animal == cat.body {
            let t = &sp.tiers[&(q, level)];
            g.count = t.count; d.gpu = g; d.pose = pose;
            for &p in &x.parts { if let Ok(mut b) = boxes.get_mut(p) { *b = bounds; } }
            continue;
        }
        // First sight of this cat at this level: make its buffers and parts.
        if !sp.tiers.contains_key(&(q, level)) { let t = build_tier(sp, dog, &b, &mut meshes, &mut buffers); sp.tiers.insert((q, level), t); }
        let t = &sp.tiers[&(q, level)];
        g.count = t.count;
        let verts = if cat.body.plain() { t.verts.clone() } else {
            let mut v = t.cpu.clone(); for x in &mut v { x.pos = cat.body.morph(x.pos.into()).into(); }
            buffers.add(buffer(bytemuck::cast_slice(&v).to_vec()))
        };
        let mut own = |n: u64| { let mut b = ShaderBuffer::with_size(n.max(16), RenderAssetUsages::RENDER_WORLD); b.buffer_usage = BufferUsages::STORAGE | BufferUsages::COPY_DST; buffers.add(b) };
        let buf = compute::Buffers { cat: own(size_of::<CatGpu>() as u64), pose: own(pose.len() as u64 * 16), verts, guides: own(t.count[1].max(1) as u64 * 192), skin: own(t.count[2] as u64 * 80) };
        if let Some(g) = gfx.as_ref() { for &p in &g.parts { c.entity(p).despawn(); } }
        let mut list = vec![(Part::Skin, t.skin.clone())];
        for (p, m) in [(Part::Shell, &t.shells), (Part::Strand, &t.hairs), (Part::Whisker, &t.whiskers), (Part::Hard, &t.hard)] { if let Some(m) = m { list.push((p, m.clone())); } }
        if level < lod::TINY { list.push((Part::Eye, a.eyes.clone())); }
        if level < lod::FAR { list.push((Part::Lid, a.lids.clone())); }
        let parts: Vec<Entity> = list.into_iter().map(|(part, m)| {
            let mat = mats.add(FurMaterial { cat: buf.cat.clone(), skin: buf.skin.clone(), strands: t.strands.clone(), noise: a.noise.clone(), key: FurKey { part, segments: b.segments } });
            let mut n = c.spawn((Mesh3d(m), MeshMaterial3d(mat), bounds, NoAutoAabb, ChildOf(e)));
            if part != Part::Skin { n.insert(NotShadowCaster); }
            n.id()
        }).collect();
        c.entity(e).insert((CatDraw { gpu: g, pose, buf, body: parts[0] }, CatGfx { level, quality: q, animal: cat.body, parts }));
    }
}
