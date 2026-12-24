//! A small software rasteriser: draws the cat without a graphics card.
use catbody::{CatPose, CatRig, DogShape, DogSigns, Shape, anatomy::*, asset::{Pack, RigidMesh, SkinMesh}, demo};
use glam::{Mat3A, Vec3, Vec3A, vec3};

pub struct Img { pub w: usize, pub px: Vec<[f32; 3]>, pub z: Vec<f32> }
pub struct Cam { pub r: Vec3, pub u: Vec3, pub f: Vec3, pub at: Vec3, pub zoom: f32, pub ox: f32, pub oy: f32, pub x0: usize, pub y0: usize, pub w: usize, pub h: usize }
impl Cam { fn to(&self, p: Vec3) -> Vec3 { let d = p - self.at; vec3(self.ox + d.dot(self.r) * self.zoom, self.oy - d.dot(self.u) * self.zoom, d.dot(self.f)) } }
impl Img {
    fn tri(&mut self, c: &Cam, p: [Vec3; 3], col: [[f32; 3]; 3], bias: f32) {
        let q = p.map(|p| c.to(p));
        let area = (q[1].x - q[0].x) * (q[2].y - q[0].y) - (q[2].x - q[0].x) * (q[1].y - q[0].y);
        if area.abs() < 1e-6 { return; }
        let lo = |f: fn(&Vec3) -> f32, m: usize| (q.iter().map(f).fold(f32::MAX, f32::min).floor().max(m as f32)) as usize;
        let hi = |f: fn(&Vec3) -> f32, m: usize| (q.iter().map(f).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(m);
        for y in lo(|v| v.y, c.y0)..hi(|v| v.y, c.y0 + c.h) { for x in lo(|v| v.x, c.x0)..hi(|v| v.x, c.x0 + c.w) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let e = |a: Vec3, b: Vec3| ((b.x - a.x) * (py - a.y) - (px - a.x) * (b.y - a.y)) / area;
            let (a, b, d) = (e(q[1], q[2]), e(q[2], q[0]), e(q[0], q[1]));
            if a < 0.0 || b < 0.0 || d < 0.0 { continue; }
            let z = a * q[0].z + b * q[1].z + d * q[2].z + bias; let i = y * self.w + x;
            if z < self.z[i] { self.z[i] = z; self.px[i] = std::array::from_fn(|k| a * col[0][k] + b * col[1][k] + d * col[2][k]); }
        } }
    }
    fn line(&mut self, c: &Cam, a: Vec3, b: Vec3, r: f32, col: [f32; 3], bias: f32) {
        let n = c.f; let s = (b - a).cross(n).normalize_or(c.r) * r;
        self.tri(c, [a - s, a + s, b + s], [col; 3], bias); self.tri(c, [a - s, b + s, b - s], [col; 3], bias);
    }
}

pub const TAN: [f32; 3] = [0.62, 0.50, 0.36];
pub const GREY: [f32; 3] = [0.36, 0.38, 0.42];
/// The meshes, shaped for one age.
pub struct Body { pub skin: SkinMesh, pub hard: RigidMesh, pub skel: Option<RigidMesh> }
impl Body {
    /// The meshes that belong to this animal.
    pub fn load(rig: &CatRig, bones: bool) -> Body {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
        let load = |f: &str| Pack::from_bytes(&std::fs::read(format!("{root}{f}")).expect("run the bake first")).expect("damaged file");
        let cat = load(if rig.is_dog() { "dog.bin" } else { "cat.bin" }); let (mut skin, mut hard) = (cat.skin(0).unwrap(), cat.rigid("hard").unwrap());
        for p in skin.pos.iter_mut().chain(&mut hard.pos) { *p = rig.morph(*p); }
        Body { skin, hard, skel: (bones && !rig.is_dog()).then(|| load("skeleton.bin").rigid("bones").unwrap()) }
    }
}

/// One scene, of cats or dogs, ready to play.
pub struct Take { pub warm: f32, pub dur: f32, pub ground: fn(f32, f32, f32) -> f32, cat: Option<fn(f32) -> CatPose>, dog: Option<fn(f32) -> (CatPose, DogSigns)>, pub friend: Option<fn(f32) -> CatPose> }
impl Take {
    pub fn find(name: &str, dog: bool) -> Take {
        if dog && let Some(s) = demo::dogs::scene(name) { return Take { warm: s.warm, dur: s.dur, ground: s.ground, cat: None, dog: Some(s.pose), friend: None }; }
        let s = demo::scene(name).unwrap_or_else(|| panic!("no scene {name}")); Take { warm: s.warm, dur: s.dur, ground: s.ground, cat: Some(s.pose), dog: None, friend: demo::friend(name) }
    }
    pub fn play(&self, rig: &mut CatRig, t: f32, dt: f32) {
        let p = if let Some(f) = self.dog { let (p, d) = f(t); rig.dog = d; p } else { (self.cat.unwrap())(t) }; rig.update(&p, dt, &self.ground);
    }
}
/// A dog by name, or a number for a seed.
pub fn dog(name: &str) -> DogShape { match name { "terrier" => DogShape::terrier(), "guard" => DogShape::guard(), "mongrel" => DogShape::mongrel(), "fox" => DogShape::fox(), n => DogShape::from_seed(n.parse().expect("terrier, mongrel, guard or a number")) } }
pub fn new_rig(dog: Option<DogShape>, shape: Shape, seed: u32) -> CatRig { match dog { Some(d) => CatRig::new_dog(d, seed), None => { let mut r = CatRig::new(shape, seed); r.scale = shape.size(); r } } }

pub fn floor(img: &mut Img, c: &Cam, rig: &CatRig, ground: &dyn Fn(f32, f32, f32) -> f32, wide: f32) {
    let fr = &rig.frame;
    // Ground: 10 cm tiles that stay in the world, with a soft shadow of the paws' height.
    let o = rig.pos; let q = 0.05f32; let r = (wide / q) as i32;
    let climbing = fr.root.matrix3.y_axis.normalize().y < 0.5;
    if !climbing { for i in -r..=r { for j in -r..=r {
        let (x, z) = (((o.x / q).floor() + i as f32) * q, ((o.z / q).floor() + j as f32) * q);
        let y = ground(x + q * 0.5, z + q * 0.5, o.y + 0.02); let odd = ((x / 0.1 + 0.01).floor() + (z / 0.1 + 0.01).floor()) as i32 & 1 == 0;
        let g = if odd { [0.42, 0.44, 0.42] } else { [0.50, 0.52, 0.49] };
        let p = [vec3(x, y, z), vec3(x + q, y, z), vec3(x + q, y, z + q), vec3(x, y, z + q)];
        img.tri(c, [p[0], p[1], p[2]], [g; 3], 0.0); img.tri(c, [p[0], p[2], p[3]], [g; 3], 0.0);
        let y2 = ground(x + q * 0.5, z + q * 1.5, o.y + 0.02); if (y2 - y).abs() > 0.01 { let k = [0.33, 0.33, 0.32]; let a = [vec3(x, y, z + q), vec3(x + q, y, z + q), vec3(x + q, y2, z + q), vec3(x, y2, z + q)]; img.tri(c, [a[0], a[1], a[2]], [k; 3], 0.0); img.tri(c, [a[0], a[2], a[3]], [k; 3], 0.0); }
    } } } else { let n = fr.root.matrix3.y_axis.normalize(); let (a, b) = (fr.root.matrix3.x_axis.normalize(), fr.root.matrix3.z_axis.normalize()); let o = Vec3A::from(o) - n * 0.001; let p = [(-0.3, -0.4), (0.3, -0.4), (0.3, 0.5), (-0.3, 0.5)].map(|(x, y)| Vec3::from(o + a * x + b * y)); img.tri(c, [p[0], p[1], p[2]], [[0.45, 0.42, 0.38]; 3], 0.0); img.tri(c, [p[0], p[2], p[3]], [[0.45, 0.42, 0.38]; 3], 0.0); }
}

pub fn cat(img: &mut Img, c: &Cam, rig: &CatRig, b: &Body, coat: [f32; 3]) {
    let (skin, hard, skel) = (&b.skin, &b.hard, b.skel.as_ref());
    let fr = &rig.frame; let sun = vec3(0.45, 0.8, 0.35).normalize();
    let shade = |n: Vec3, base: [f32; 3], ao: f32| { let d = n.dot(sun).max(0.0) * 0.85; let s = (0.5 + 0.5 * n.y) * 0.45 * (0.35 + 0.65 * ao); base.map(|b| b * (d + s + 0.08)) };
    let ghost = skel.is_some();
    let v: Vec<(Vec3, [f32; 3])> = (0..skin.pos.len()).map(|i| {
        let mut p = skin.pos[i]; let n0 = skin.nrm[i];
        for k in 0..2 { p += n0 * fr.muscles[skin.muscles[i][k] as usize] * skin.muscle_weights[i][k]; }
        let (mut q, mut n) = (Vec3A::ZERO, Vec3A::ZERO);
        for k in 0..4 { let w = skin.weights[i][k]; if w > 0.0 { let m = &fr.joints[skin.bones[i][k] as usize]; q += m.transform_point3a(p.into()) * w; n += normal(&m.matrix3) * Vec3A::from(n0) * w; } }
        let n = Vec3::from((Mat3A::from_quat(rig.rot) * n).normalize_or_zero());
        let base = if skin.fur[i][1] > 0.5 { if rig.is_dog() && (skin.pos[i].y < 0.05 || skin.pos[i].z > rig.plan.face.eye[0].z + 0.04) { [0.05, 0.045, 0.05] } else { [0.45, 0.24, 0.22] } } else { coat };
        (fr.root.transform_point3(q.into()), shade(n, base, skin.fur[i][3]))
    }).collect();
    if !ghost { for t in skin.idx.chunks(3) { let t = [t[0] as usize, t[1] as usize, t[2] as usize]; img.tri(c, t.map(|i| v[i].0), t.map(|i| v[i].1), 0.0); } }
    let mut rigid = |m: &catbody::asset::RigidMesh, cols: [[f32; 3]; 3], bias: f32| {
        let v: Vec<(Vec3, [f32; 3])> = (0..m.pos.len()).map(|i| { let j = &fr.joints[m.bone[i] as usize]; let n = Mat3A::from_quat(rig.rot) * normal(&j.matrix3) * Vec3A::from(m.nrm[i]); let lick = if m.mat[i] == 1 { vec3(0.0, 0.002, 0.016) * fr.tongue } else { Vec3::ZERO }; (fr.root.transform_point3(j.transform_point3(m.pos[i] + lick)), shade(n.normalize_or_zero().into(), cols[m.mat[i] as usize], 1.0)) }).collect();
        for t in m.idx.chunks(3) { let t = [t[0] as usize, t[1] as usize, t[2] as usize]; img.tri(c, t.map(|i| v[i].0), t.map(|i| v[i].1), bias); }
    };
    rigid(hard, [[0.85, 0.82, 0.74], [0.75, 0.35, 0.35], [0.35, 0.30, 0.25]], 0.0);
    if let Some(m) = skel { rigid(m, [[0.88, 0.85, 0.76]; 3], 0.0); }
    if !ghost { face(img, c, rig, coat, &shade); }
    if ghost { // outline of the skin: only surfaces that turn away
        for t in skin.idx.chunks(3) { let p = [0, 1, 2].map(|k| v[t[k] as usize].0); let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero(); if n.dot(c.f).abs() < 0.22 { img.line(c, p[0], p[1], 0.0006, [0.35, 0.42, 0.5], 0.0); } }
        for i in 0..4 { let (p, on, load) = rig.paw(i); let col = if on { [0.1, 0.5 * load + 0.2, 0.1] } else { [0.8, 0.2, 0.1] }; img.line(c, p - c.r * 0.006, p + c.r * 0.006, 0.006, col, -1.0); }
    }
}

/// Eyeballs, lids and whiskers, which the baked mesh leaves to the renderer.
fn face(img: &mut Img, c: &Cam, rig: &CatRig, coat: [f32; 3], shade: &dyn Fn(Vec3, [f32; 3], f32) -> [f32; 3]) {
    let fr = &rig.frame; let m = fr.root * fr.joints[SKULL]; let size = m.matrix3.x_axis.length();
    let flip = Mat3A::from_quat(rig.rot);
    for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
        let (o, ax, r) = rig.eye(k); let x = Vec3::Y.cross(ax).normalize(); let y = ax.cross(x);
        let gaze = (ax + x * fr.gaze.x * 0.5 + y * fr.gaze.y * 0.5).normalize(); let gx = Vec3::Y.cross(gaze).normalize(); let gy = gaze.cross(gx);
        let dir = |lon: f32, lat: f32| x * lon.sin() * lat.cos() + y * lat.sin() + ax * lon.cos() * lat.cos();
        let mut patch = |lo: &dyn Fn(f32) -> f32, hi: &dyn Fn(f32) -> f32, n: i32, rad: f32, col: &dyn Fn(Vec3) -> [f32; 3]| { for i in 0..n { for j in 0..n {
            let p = |i: i32, j: i32| { let lon = (i as f32 / n as f32 - 0.5) * 2.8; dir(lon, lo(lon) + (hi(lon) - lo(lon)) * j as f32 / n as f32) };
            let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]; let cl = col((q[0] + q[2]).normalize()); let w = q.map(|d| m.transform_point3(o + d * r * rad));
            img.tri(c, [w[0], w[1], w[2]], [cl; 3], 0.0); img.tri(c, [w[0], w[2], w[3]], [cl; 3], 0.0);
        } } };
        patch(&|_| -1.2, &|_| 1.2, 40, 0.97, &|d| {
            let (a, b) = (d.dot(gx), d.dot(gy)); let slit = 0.10 + 0.42 * fr.pupil; let dog = rig.is_dog();
            let glint = (d - (ax + y * 0.42 - x * 0.25).normalize()).length() < 0.10;
            if glint { [0.95; 3] } else if (a / slit).hypot(b / if dog { slit } else { 0.60 }) < 1.0 { [0.01; 3] } else if dog && a.hypot(b) < 0.80 { [0.13, 0.060, 0.022] } else if a.hypot(b) < 0.80 { let t = a.hypot(b); [0.30 + 0.25 * t, 0.42 + 0.05 * t, 0.10] } else { [0.05, 0.04, 0.03] }
        });
        let lid = fr.lids[k]; let skin = |d: Vec3| shade((flip * fr.joints[SKULL].matrix3 * glam::Vec3A::from(d)).normalize().into(), coat.map(|c| c * 0.85), 0.8);
        // Both lids hang on the corners of the eye and meet a little below its middle.
        let open = |lon: f32| (1.0 - (lon / 1.25).powi(2)).max(0.0).sqrt();
        patch(&|lon| -0.30 + 1.05 * lid * open(lon), &|_| 1.35, 14, 1.04, &skin); patch(&|_| -1.35, &|lon| -0.30 - 0.42 * lid * open(lon), 14, 1.035, &skin);
        if rig.is_dog() { continue; }
        for j in 0..7 {
            let f = j as f32 / 6.0; let root = head_mm(s * (10.0 + 4.5 * (j % 2) as f32), -2.5 - 7.0 * f, 77.0 - 5.0 * (j % 3) as f32); let root = rig.shape().morph(root);
            let swing = fr.whiskers[k] + (f - 0.5) * 0.12; let len = (0.052 + 0.016 * (j % 3) as f32) / size.max(0.3) * size.powf(0.8);
            let base = vec3(s * 0.92, 0.30 - 0.62 * f, -0.05); let out = glam::Quat::from_rotation_y(-s * swing) * base.normalize(); let mut a = root;
            for q in 1..=5 { let t = q as f32 / 5.0; let b = root + out * len * t - vec3(0.0, 0.007, 0.008) * t * t; img.line(c, m.transform_point3(a), m.transform_point3(b), 0.00045 * (1.15 - t) * size, [0.93, 0.92, 0.88], -0.0005); a = b; }
        }
    }
}
fn normal(m: &Mat3A) -> Mat3A { m.inverse().transpose() }
