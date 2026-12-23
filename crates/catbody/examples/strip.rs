//! Film strips of the cat, drawn in software so that they take a second and need no graphics card.
//!
//!     cargo run --release -p catbody --example strip -- walk --view side,front,quarter --out /tmp/walk.png
//!     cargo run --release -p catbody --example strip -- gallop --skeleton --frames 10
//!
//! Options: --view side|front|back|quarter|top  --frames N  --size PX  --skeleton (bones inside a
//! ghost of the skin)  --age 0..1  --build -1..1  --zoom Z  --hz FRAMES_PER_SECOND  --out FILE
use catbody::{CatRig, Shape, anatomy::*, asset::Pack, demo};
use glam::{Mat3A, Vec3, Vec3A, vec3};

struct Img { w: usize, px: Vec<[f32; 3]>, z: Vec<f32> }
struct Cam { r: Vec3, u: Vec3, f: Vec3, at: Vec3, zoom: f32, ox: f32, oy: f32, x0: usize, y0: usize, w: usize, h: usize }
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
fn arg(n: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == n).and_then(|i| a.get(i + 1).cloned()) }
fn num(n: &str, d: f32) -> f32 { arg(n).and_then(|s| s.parse().ok()).unwrap_or(d) }

fn main() {
    let names = std::env::args().nth(1).expect("which scene? see src/demo.rs");
    let views = arg("--view").unwrap_or("side".into()); let views: Vec<&str> = views.split(',').collect();
    let frames = num("--frames", 8.0) as usize; let bones_on = std::env::args().any(|a| a == "--skeleton");
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
    let load = |f: &str| Pack::from_bytes(&std::fs::read(format!("{root}{f}")).expect("run the bake first")).expect("damaged file");
    let cat = load("cat.bin"); let (mut skin, mut hard) = (cat.skin(0).unwrap(), cat.rigid("hard").unwrap());
    let skel = bones_on.then(|| load("skeleton.bin").rigid("bones").unwrap());
    let shape = Shape { age: num("--age", 1.0), build: num("--build", 0.0) };
    for p in skin.pos.iter_mut().chain(&mut hard.pos) { *p = shape.morph(*p); }
    let (cw, ch) = { let s = num("--size", 300.0); (s as usize, (s * 0.72) as usize) };
    let scenes: Vec<&str> = names.split(',').collect();
    let rows = scenes.len() * views.len(); let (w, h) = (cw * frames, ch * rows);
    let mut img = Img { w, px: vec![[0.80, 0.83, 0.86]; w * h], z: vec![1e9; w * h] };
    for (sn, name) in scenes.iter().enumerate() {
        let sc = demo::scene(name).unwrap_or_else(|| panic!("no scene {name}"));
        let mut rig = CatRig::new(shape, 7); rig.scale = shape.size();
        let hz = num("--hz", 60.0); let dt = 1.0 / hz; let warm = num("--from", sc.warm); let dur = num("--dur", sc.dur);
        let mut n = 0u32;
        for k in 0..frames {
            let t = warm + dur * k as f32 / frames as f32;
            while n as f32 * dt <= t { rig.update(&(sc.pose)(n as f32 * dt), dt, &sc.ground); n += 1; }
            for (vn, view) in views.iter().enumerate() {
                let (x0, y0) = (k * cw, (sn * views.len() + vn) * ch);
                let zoom = num("--zoom", 1.0) * cw as f32 / 0.80 / rig.scale;
                let dir = match *view { "side" => vec3(-1.0, -0.10, 0.0), "left" => vec3(1.0, -0.1, 0.0), "front" => vec3(0.0, -0.12, -1.0), "back" => vec3(0.0, -0.2, 1.0), "top" => vec3(-0.01, -1.0, 0.0), _ => vec3(-0.75, -0.35, -0.75) }.normalize();
                // Cameras follow the root over the ground, but not the bob.
                let turned = !matches!(*name, "turn"); let yaw = if turned { rig.rot.to_euler(glam::EulerRot::YXZ).0 } else { 0.0 };
                let yaw = if *name == "climb" { 0.0 } else { yaw };
                let rot = glam::Quat::from_rotation_y(yaw); let f = rot * dir; let r = f.cross(Vec3::Y).normalize(); let u = r.cross(f);
                let c = Cam { r, u, f, at: rig.pos, zoom, ox: x0 as f32 + cw as f32 * if *view == "side" { 0.55 } else { 0.5 }, oy: y0 as f32 + ch as f32 * if *view == "top" { 0.5 } else { 0.86 }, x0, y0, w: cw, h: ch };
                draw(&mut img, &c, &rig, &skin, &hard, skel.as_ref(), &sc.ground);
                for y in y0..y0 + ch { img.px[y * w + x0] = [0.3; 3]; } for x in x0..x0 + cw { img.px[y0 * w + x] = [0.3; 3]; }
            }
        }
    }
    let out = arg("--out").unwrap_or("strip.png".into());
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&out).unwrap()), w as u32, h as u32); e.set_color(png::ColorType::Rgb);
    let b: Vec<u8> = img.px.iter().flatten().map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8).collect();
    e.write_header().unwrap().write_image_data(&b).unwrap(); println!("{out} {w}x{h}");
}

fn draw(img: &mut Img, c: &Cam, rig: &CatRig, skin: &catbody::asset::SkinMesh, hard: &catbody::asset::RigidMesh, skel: Option<&catbody::asset::RigidMesh>, ground: &dyn Fn(f32, f32, f32) -> f32) {
    let fr = &rig.frame; let sun = vec3(0.45, 0.8, 0.35).normalize();
    let shade = |n: Vec3, base: [f32; 3], ao: f32| { let d = n.dot(sun).max(0.0) * 0.85; let s = (0.5 + 0.5 * n.y) * 0.45 * (0.35 + 0.65 * ao); base.map(|b| b * (d + s + 0.08)) };
    // Ground: 10 cm tiles that stay in the world, with a soft shadow of the paws' height.
    let o = rig.pos; let q = 0.05f32; let r = if rig.scale < 0.7 { 10 } else { 16 };
    let climbing = fr.root.matrix3.y_axis.normalize().y < 0.5;
    if !climbing { for i in -r..=r { for j in -r..=r {
        let (x, z) = (((o.x / q).floor() + i as f32) * q, ((o.z / q).floor() + j as f32) * q);
        let y = ground(x + q * 0.5, z + q * 0.5, o.y + 0.02); let odd = ((x / 0.1 + 0.01).floor() + (z / 0.1 + 0.01).floor()) as i32 & 1 == 0;
        let g = if odd { [0.42, 0.44, 0.42] } else { [0.50, 0.52, 0.49] };
        let p = [vec3(x, y, z), vec3(x + q, y, z), vec3(x + q, y, z + q), vec3(x, y, z + q)];
        img.tri(c, [p[0], p[1], p[2]], [g; 3], 0.0); img.tri(c, [p[0], p[2], p[3]], [g; 3], 0.0);
        let y2 = ground(x + q * 0.5, z + q * 1.5, o.y + 0.02); if (y2 - y).abs() > 0.01 { let k = [0.33, 0.33, 0.32]; let a = [vec3(x, y, z + q), vec3(x + q, y, z + q), vec3(x + q, y2, z + q), vec3(x, y2, z + q)]; img.tri(c, [a[0], a[1], a[2]], [k; 3], 0.0); img.tri(c, [a[0], a[2], a[3]], [k; 3], 0.0); }
    } } } else { let n = fr.root.matrix3.y_axis.normalize(); let (a, b) = (fr.root.matrix3.x_axis.normalize(), fr.root.matrix3.z_axis.normalize()); let o = Vec3A::from(o) - n * 0.001; let p = [(-0.3, -0.4), (0.3, -0.4), (0.3, 0.5), (-0.3, 0.5)].map(|(x, y)| Vec3::from(o + a * x + b * y)); img.tri(c, [p[0], p[1], p[2]], [[0.45, 0.42, 0.38]; 3], 0.0); img.tri(c, [p[0], p[2], p[3]], [[0.45, 0.42, 0.38]; 3], 0.0); }
    let ghost = skel.is_some();
    let v: Vec<(Vec3, [f32; 3])> = (0..skin.pos.len()).map(|i| {
        let mut p = skin.pos[i]; let n0 = skin.nrm[i];
        for k in 0..2 { p += n0 * fr.muscles[skin.muscles[i][k] as usize] * skin.muscle_weights[i][k]; }
        let (mut q, mut n) = (Vec3A::ZERO, Vec3A::ZERO);
        for k in 0..4 { let w = skin.weights[i][k]; if w > 0.0 { let m = &fr.joints[skin.bones[i][k] as usize]; q += m.transform_point3a(p.into()) * w; n += normal(&m.matrix3) * Vec3A::from(n0) * w; } }
        let n = Vec3::from((Mat3A::from_quat(rig.rot) * n).normalize_or_zero());
        let base = if skin.fur[i][1] > 0.5 { [0.55, 0.30, 0.28] } else { [0.62, 0.50, 0.36] };
        (fr.root.transform_point3(q.into()), shade(n, base, skin.fur[i][3]))
    }).collect();
    if !ghost { for t in skin.idx.chunks(3) { let t = [t[0] as usize, t[1] as usize, t[2] as usize]; img.tri(c, t.map(|i| v[i].0), t.map(|i| v[i].1), 0.0); } }
    let mut rigid = |m: &catbody::asset::RigidMesh, cols: [[f32; 3]; 3], bias: f32| {
        let v: Vec<(Vec3, [f32; 3])> = (0..m.pos.len()).map(|i| { let j = &fr.joints[m.bone[i] as usize]; let n = Mat3A::from_quat(rig.rot) * normal(&j.matrix3) * Vec3A::from(m.nrm[i]); (fr.root.transform_point3(j.transform_point3(m.pos[i])), shade(n.normalize_or_zero().into(), cols[m.mat[i] as usize], 1.0)) }).collect();
        for t in m.idx.chunks(3) { let t = [t[0] as usize, t[1] as usize, t[2] as usize]; img.tri(c, t.map(|i| v[i].0), t.map(|i| v[i].1), bias); }
    };
    rigid(hard, [[0.85, 0.82, 0.74], [0.75, 0.35, 0.35], [0.35, 0.30, 0.25]], 0.0);
    if let Some(m) = skel { rigid(m, [[0.88, 0.85, 0.76]; 3], 0.0); }
    // Eyes: a disc on the eyeball, dark slit in the middle.
    if !ghost { for (k, s) in [1.0f32, -1.0].iter().enumerate() {
        let m = fr.root * fr.joints[SKULL]; let e = m.transform_point3(eye_centre(*s)); let rad = EYE_R * rig.shape().eye_scale() * m.matrix3.x_axis.length(); let ax = m.transform_vector3(eye_axis(*s)).normalize();
        let (a, b) = ax.any_orthonormal_pair(); let _ = k;
        for (r0, off, col) in [(0.95, 0.30, [0.25, 0.42, 0.10]), (0.42, 0.92, [0.01; 3])] { let o = e + ax * rad * off; for q in 0..12 { let f = |q: i32| { let t = q as f32 / 12.0 * std::f32::consts::TAU; o + (a * t.cos() + b * t.sin()) * rad * r0 }; img.tri(c, [o, f(q), f(q + 1)], [col; 3], 0.0); } }
    } }
    if ghost { // outline of the skin: only surfaces that turn away
        for t in skin.idx.chunks(3) { let p = [0, 1, 2].map(|k| v[t[k] as usize].0); let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero(); if n.dot(c.f).abs() < 0.22 { img.line(c, p[0], p[1], 0.0006, [0.35, 0.42, 0.5], 0.0); } }
        for i in 0..4 { let (p, on, load) = rig.paw(i); let col = if on { [0.1, 0.5 * load + 0.2, 0.1] } else { [0.8, 0.2, 0.1] }; img.line(c, p - c.r * 0.006, p + c.r * 0.006, 0.006, col, -1.0); }
    }
}
fn normal(m: &Mat3A) -> Mat3A { m.inverse().transpose() }
