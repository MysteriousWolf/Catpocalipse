//! The skin: muscle bellies, fat and bone cores blended as distance fields.
use super::sdf::*;
use crate::anatomy::*;
use crate::muscles::{MUSCLES, Muscle, profile};
use glam::{Vec3, vec3};
use std::sync::Arc;

pub(super) fn one(n: &str) -> BoneFn { let i = vec![(bone(n), 1.0)]; Arc::new(move |_| i.clone()) }
pub(super) fn mix(a: &str, b: &str, w: f32) -> BoneFn { let i = vec![(bone(a), w), (bone(b), 1.0 - w)]; Arc::new(move |_| i.clone()) }
/// Skin of the nape, from between the shoulder blades (`from`) to the back of the skull (`to`). The neck bends
/// mostly in its lowest joints. Skin that simply followed them would stretch in one short band and stand up
/// as a jagged crest, so here the whole nape shares the bend evenly.
pub(super) fn nape(w: &mut Influence, p: Vec3, from: Vec3, to: Vec3) {
    // Share of the neck's bend that has happened after T3, T2, T1, C7 ... C1, skull; see `CatRig::head`.
    const BENT: [f32; 11] = [-0.30, -0.16, -0.02, 0.24, 0.46, 0.63, 0.76, 0.86, 0.93, 0.98, 1.06];
    let l = to - from; let q = p - from; let u = q.dot(l) / l.length_squared(); let up = vec3(0.0, l.z, -l.y).normalize();
    let a = st((q.dot(up) + 0.036) / 0.030) * st((u + 0.42) / 0.36) * (1.0 - st((u - 1.0) / 0.25)); if a <= 0.0 { return; }
    let f = BENT.map(|b| (-((u - b) / 0.13).powi(2) / 2.0).exp()); let s = f.iter().sum::<f32>().max(1e-9);
    for x in w.iter_mut() { x.1 *= 1.0 - a; }
    for (k, f) in f.into_iter().enumerate() { let b = 18 + k; match w.iter_mut().find(|x| x.0 == b) { Some(x) => x.1 += a * f / s, None => w.push((b, a * f / s)) } }
}
/// Trunk skin follows the vertebrae above it, blended across a few segments.
fn vertebral() -> BoneFn {
    let mids: Vec<(usize, Vec3)> = (0..28).map(|i| (i, (BONES[i].head + BONES[i].tail) * 0.5)).collect();
    Arc::new(move |p| {
        // Mostly by z; the neck rises, so there y counts too.
        let near = |b: usize, p: Vec3, wide: f32| { let m = mids[b].1; let (dz, dy) = (p.z - m.z, if p.z > 0.13 { (p.y - m.y) * 0.55 } else { 0.0 }); (-(dz * dz + dy * dy) / (2.0 * wide * wide)).exp() };
        let mut w: Influence = (0..28).map(|b| (b, near(b, p, 0.017))).collect();
        let sum: f32 = w.iter().map(|w| w.1).sum::<f32>().max(1e-9);
        // The throat and the front of the chest are one loose sheet from the ribs to the upper neck:
        // spread over a few vertebrae far apart, so that it bends instead of creasing.
        let a = st((p.z - 0.085) / 0.04) * st((0.205 - p.y) / 0.035) * (1.0 - st((p.z - 0.175) / 0.03));
        if a > 0.0 {
            let far = [15, 18, 21, 25]; let at = [0.075f32, 0.108, 0.138, 0.170];
            let f = at.map(|z| (-((p.z - z) / 0.022).powi(2) / 2.0).exp()); let s: f32 = f.iter().sum::<f32>().max(1e-9);
            for x in &mut w { x.1 *= (1.0 - a) / sum; }
            for k in 0..4 { w[far[k]].1 += a * f[k] / s; }
        } else { for x in &mut w { x.1 /= sum; } }
        nape(&mut w, p, vec3(0.0, 0.248, 0.068), vec3(0.0, 0.290, 0.152));
        w.sort_by(|a, b| b.1.total_cmp(&a.1)); w.truncate(4);
        let s: f32 = w.iter().map(|w| w.1).sum::<f32>().max(1e-9);
        for w in &mut w { w.1 /= s; }
        w
    })
}
pub(super) type Sections = [[f32; 4]; 12];
/// Trunk cross-sections: z, centre height, half width, half height. Deeper than wide, as in life.
const SEC: Sections = [
    [-0.172, 0.209, 0.018, 0.022], [-0.155, 0.2085, 0.029, 0.034], [-0.125, 0.2060, 0.0365, 0.0440], [-0.095, 0.2050, 0.0390, 0.0490],
    [-0.060, 0.2020, 0.0425, 0.0535], [-0.020, 0.1960, 0.0460, 0.0580], [0.020, 0.189, 0.0475, 0.0610], [0.055, 0.1875, 0.0460, 0.0625],
    [0.085, 0.1900, 0.0430, 0.0615], [0.112, 0.1940, 0.0385, 0.0555], [0.135, 0.200, 0.0330, 0.0450], [0.152, 0.207, 0.026, 0.034],
];
pub(super) fn section(sec: &Sections, z: f32) -> [f32; 3] {
    let i = sec.iter().skip(1).take(10).filter(|s| s[0] < z).count();
    let t = ((z - sec[i][0]) / (sec[i + 1][0] - sec[i][0])).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t) * 0.35 + t * 0.65;
    std::array::from_fn(|k| sec[i][k + 1] + (sec[i + 1][k + 1] - sec[i][k + 1]) * t)
}
pub(super) fn st(v: f32) -> f32 { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) }
pub(super) fn belly(m: &'static Muscle) -> Prim {
    let (a, b) = (m.origin.1, m.insertion.1);
    let (d, l2, ten) = (b - a, a.distance_squared(b), (m.r * 0.35).min(0.0035));
    let at = move |p: Vec3| ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    Prim {
        k: (0.006 + m.r * 0.75).min(0.021), sub: false, c: (a + b) * 0.5, r: l2.sqrt() * 0.5 + m.r,
        d: Arc::new(move |p| { let t = at(p); let q = p - a - d * t; (vec3(q.x / m.flat, q.y, q.z).length() - ten - (m.r - ten) * profile(t, m.peak)) * m.flat }),
        bone: Arc::new(move |p| { let t = at(p); let (o, i) = (1.0 - st(t / 0.42), st((t - 0.62) / 0.38)); [(m.origin.0, o), (m.mid, 1.0 - o - i), (m.insertion.0, i)].into_iter().filter(|q| q.1 > 0.001).collect() }),
    }
}
pub(super) fn trunk(sec: &'static Sections, bone: BoneFn) -> Prim {
    Prim { k: 0.02, c: vec3(0.0, 0.2, -0.01), r: 0.19, sub: false, bone, d: Arc::new(move |p| {
        let zc = p.z.clamp(sec[0][0], sec[11][0]);
        let [cy, rx, ry] = section(sec, zc);
        let (x, y) = (p.x, p.y - cy);
        let (k0, k1) = ((x / rx).hypot(y / ry), (x / (rx * rx)).hypot(y / (ry * ry)));
        let d = if k1 < 1e-9 { -rx } else { k0 * (k0 - 1.0) / k1 };
        let dz = (p.z - zc).abs();
        if dz > 0.0 { d.max(0.0).hypot(dz) + d.min(0.0) * 0.2 } else { d }
    }) }
}
use raw_head as h;
/// Closed-jaw head millimetres to the slightly open modelling pose.
pub fn jaw(x: f32, y: f32, z: f32) -> Vec3 {
    let o = h(0.0, -7.0, 20.0); let q = h(x, y, z) - o; let (s, c) = JAW_REST_OPEN.sin_cos();
    o + vec3(q.x, q.y * c - q.z * s, q.y * s + q.z * c)
}
pub(super) fn mm(x: f32, y: f32, z: f32) -> Vec3 { vec3(x, y, z) / 1000.0 }

pub fn skin() -> Vec<Prim> {
    let vert = vertebral();
    let mut p = vec![trunk(&SEC, vert.clone())];
    // Neck: cervical column plus splenius and sternocephalicus.
    p.push(cone(vec3(0.0, 0.209, 0.112), head_mm(0.0, 1.0, 6.0), 0.0405, 0.0315, 0.028, &vert));
    p.push(cone(vec3(0.0, 0.189, 0.130), head_mm(0.0, -9.0, 10.0), 0.0325, 0.025, 0.026, &vert));
    p.push(cone(vec3(0.0, 0.2335, 0.095), head_mm(0.0, 12.0, -2.0), 0.017, 0.015, 0.028, &vert)); // nuchal muscles, withers to skull
    for i in 0..CAUDAL {
        let b = &BONES[TAIL.start + i]; let r = |t: usize| 0.0122 - 0.0076 * (t as f32 / CAUDAL as f32);
        p.push(cone(b.head, b.tail, r(i), r(i + 1), if i < 2 { 0.026 } else if i < 4 { 0.014 } else { 0.005 }, &one(&b.name)));
    }
    for (s, n) in SIDES {
        let v = |x: f32, y: f32, z: f32| vec3(s * x, y, z);
        let nm = |b: &str| format!("{b}{n}");
        let b = |q: &str| &BONES[bone(&nm(q))];
        let on = |q: &str| one(&nm(q));
        let mx = |a: &str, c: &str, w: f32| mix(&nm(a), &nm(c), w);
        let shaft = |q: &str, ra: f32, rb: f32, k: f32| cone(b(q).head, b(q).tail, ra, rb, k, &on(q));
        // Shoulder and forelimb: bone cores here, muscles below.
        p.push(cone(v(0.0195, 0.243, 0.091), b("scapula").tail, 0.0065, 0.0105, 0.024, &on("scapula")));
        p.push(cone(v(0.0205, 0.242, 0.080), v(0.0205, 0.243, 0.102), 0.0050, 0.0050, 0.02, &on("scapula")));
        p.push(shaft("humerus", 0.0125, 0.0095, 0.011));
        p.push(ell(v(0.041, 0.1452, 0.0606), vec3(0.0068, 0.0078, 0.0068), 0.008, &mx("radius", "humerus", 0.75))); // elbow point
        p.push(shaft("radius", 0.0088, 0.0066, 0.008));
        p.push(shaft("carpus", 0.0080, 0.0092, 0.007));
        // Hip and hindlimb.
        p.push(shaft("femur", 0.0165, 0.0125, 0.014));
        p.push(ell(v(0.043, 0.1335, -0.0855), vec3(0.0085, 0.0095, 0.0085), 0.01, &mx("femur", "tibia", 0.5))); // kneecap
        p.push(shaft("tibia", 0.0095, 0.0064, 0.009));
        p.push(cone(v(0.031, 0.168, -0.058), v(0.0395, 0.1455, -0.087), 0.0045, 0.006, 0.02, &mix(&nm("femur"), "L5", 0.45))); // flank fold
        p.push(cone(v(0.0125, 0.2405, -0.12), v(0.0135, 0.237, 0.045), 0.0112, 0.0098, 0.013, &vert)); // longissimus dorsi
        p.push(ell(v(0.035, 0.0715, -0.1805), vec3(0.0058, 0.0078, 0.0060), 0.006, &on("tarsus"))); // heel bone
        p.push(shaft("tarsus", 0.0082, 0.0086, 0.007));
        // Paws: pad, four toes, metapodial pad.
        for (foot, toe, pad, z0, toes) in [("carpus", "manus", vec3(0.0128, 0.0095, 0.0145), 0.0985, [(-10.0, 0.109), (-3.7, 0.1155), (3.7, 0.1155), (10.0, 0.109)]), ("tarsus", "pes", vec3(0.0118, 0.0088, 0.0145), -0.1435, [(-9.2, -0.133), (-3.4, -0.1265), (3.4, -0.1265), (9.2, -0.133)])] {
            let f = if toe == "pes" { 0.93 } else { 1.0 };
            p.push(ell(v(0.034, 0.0102, z0 + 0.001), pad, 0.006, &mx(toe, foot, 0.6)));
            for (dx, z) in toes { p.push(ell_dir(v(0.034 + dx / 1000.0, 0.0077, z), vec3(0.0049, 0.0066, 0.0088) * f, 0.0028, &on(toe), vec3(s * dx * 0.012, -0.08, 1.0))); }
            p.push(ell(v(0.0345, 0.0035, z0), vec3(0.0082, 0.0032, 0.0062) * f, 0.003, &on(toe)));
        }
    }
    p.extend(MUSCLES.iter().map(belly));
    p.push(ell_dir(vec3(0.0, 0.1555, -0.075), vec3(0.020, 0.0115, 0.040), 0.022, &vert, vec3(0.0, -0.1, 1.0))); // belly pouch
    let start = p.len();
    head(&mut p);
    let tail = p.split_off(start);
    p.extend(tail.into_iter().map(|q| q.scaled(head_origin(), HEAD_SCALE)));
    p
}

/// Wall of the cat's ear as meshed, before `HEAD_SCALE`; `thin_ears` makes it 2 mm afterwards. How far its sides curl forward.
const EAR_WALL: f32 = 0.0030;
const EAR_RIM: f32 = 0.0030;
/// Moves the inside of each ear back until its wall is 2 mm thick, which is thinner than the mesher can go.
pub fn thin_ears(m: &mut Mesh) {
    // Ears are measured, not assumed: how much skin lies behind each point of the hollow.
    let near: Vec<[Vec3; 3]> = m.idx.chunks(3).map(|t| [0, 1, 2].map(|k| m.pos[t[k] as usize])).filter(|t| t.iter().any(|p| [1.0, -1.0].iter().any(|s| p.distance(head_mm(s * 27.0, 40.0, 14.5)) < 0.045))).collect();
    let wall = |p: Vec3, n: Vec3| near.iter().filter_map(|t| {
        let (a, b, d) = (t[1] - t[0], t[2] - t[0], -n); let q = d.cross(b); let det = a.dot(q); if det.abs() < 1e-14 { return None; }
        let s = p - t[0]; let u = s.dot(q) / det; let r = s.cross(a); let v = d.dot(r) / det; let x = b.dot(r) / det;
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && x > 2e-4).then_some(x)
    }).fold(0.02f32, f32::min);
    for i in 0..m.pos.len() {
        let (p, n) = (m.pos[i], m.nrm[i]); let s = if p.x < 0.0 { -1.0 } else { 1.0 };
        let (base, tip) = (head_mm(s * 21.5, 21.0, 15.0), head_mm(s * 33.0, 59.0, 14.0)); let l = tip - base; let t = (p - base).dot(l) / l.length_squared();
        if !(0.0..1.05).contains(&t) || p.distance(base + l * t) > 0.030 { continue; }
        let d = l.normalize(); let facing = vec3(s * 0.42, 0.0, 0.9); let across = d.cross(facing); let q = (p - base) / HEAD_SCALE; let taper = (1.0 - t).max(0.0).powf(0.72);
        let (f, u) = (q.dot(facing), q.dot(across)); let (rx, ry) = (0.0195 * taper + 0.0022 - EAR_WALL, 0.0118 * taper + 0.002 - EAR_WALL);
        // On the wall of the hollow, not on its rim or on the back of the ear.
        if rx < 0.001 || ry < 0.001 { continue; }
        let off = ((u / rx).hypot(f / ry) - 1.0).abs() * ry; let inward = n.dot((-across * (u / rx) - facing * (f / ry)).normalize_or_zero());
        let on = st(t / 0.22) * st((0.0022 - off) / 0.0010) * st(inward / 0.5) * st((EAR_RIM * (1.0 - t) - f) / 0.0025);
        if on > 0.0 { m.pos[i] = p - n * (wall(p, n) - 0.002).clamp(0.0, 0.0035) * on; }
    }
}
fn smax(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.max(b) + h * h * k * 0.25 }
fn head(p: &mut Vec<Prim>) {
    let (sk, jw) = (one("skull"), one("mandible"));
    p.push(ell(h(0.0, 12.0, 20.0), mm(30.0, 25.0, 31.0), 0.012, &sk)); // braincase
    p.push(ell(h(0.0, 16.0, 41.0), mm(21.0, 15.0, 19.0), 0.012, &sk)); // forehead
    p.push(cone(h(0.0, 11.0, 50.0), h(0.0, 2.4, 77.0), 0.0125, 0.007, 0.009, &sk)); // bridge of the nose
    p.push(ell(h(0.0, -3.0, 62.0), mm(15.5, 9.0, 18.0), 0.009, &sk)); // upper jaw
    p.push(ell(h(0.0, 1.6, 83.0), mm(4.2, 3.1, 3.8), 0.0022, &sk)); // nose leather
    for (s, _) in SIDES {
        p.push(ell(h(s * 22.5, 0.0, 32.0), mm(15.5, 16.0, 19.0), 0.012, &sk)); // cheekbone
        p.push(ell(h(s * 20.5, -9.0, 26.0), mm(13.0, 13.0, 17.0), 0.012, &mix("skull", "mandible", 0.72))); // masseter
        p.push(ell(h(s * 7.4, -4.6, 74.2), mm(8.6, 8.2, 9.8), 0.0032, &sk)); // whisker pad
        p.push(ell(h(s * 13.0, -1.8, 56.0), mm(8.0, 7.6, 12.0), 0.010, &sk)); // cheek, from the pad to the jaw muscle
        p.push(ell(h(s * 17.5, 21.0, 46.5), mm(10.5, 4.2, 6.0), 0.008, &sk)); // brow
    }
    p.push(cone(jaw(0.0, -13.0, 30.0), jaw(0.0, -12.6, 66.0), 0.0100, 0.0070, 0.008, &jw));
    p.push(ell(jaw(0.0, -11.9, 68.0), mm(7.8, 5.6, 6.6), 0.007, &jw)); // chin, tucked in behind the upper lip
    for (s, n) in SIDES {
        // Pinna: a cone with its hollow carved out.
        let (base, tip) = (h(s * 21.5, 21.0, 15.0), h(s * 33.0, 59.0, 14.0));
        let l = base.distance(tip); let d = (tip - base) / l;
        let facing = vec3(s * 0.42, 0.0, 0.9); let across = d.cross(facing);
        let shape = move |p: Vec3, open: bool, shrink: f32| {
            let q = p - base; let (t, u) = (q.dot(d) / l, q.dot(across));
            // The hollow is the ear itself, a wall smaller, and open to the front.
            let f = if open { q.dot(facing).min(EAR_RIM * (1.0 - t).clamp(0.0, 1.0)) } else { q.dot(facing) };
            let tc = t.clamp(if open { -0.05 } else { -0.12 }, 1.0); let taper = (1.0 - tc.max(0.0)).max(0.0).powf(0.72);
            let (rx, ry) = (0.0195 * taper + 0.0022 - shrink, 0.0118 * taper + 0.002 - shrink);
            if rx < 0.0006 || ry < 0.0006 { return 0.01 + (t - tc).abs() * l; }
            let (k0, k1) = ((u / rx).hypot(f / ry), (u / (rx * rx)).hypot(f / (ry * ry)));
            let e = if k1 < 1e-9 { -ry } else { k0 * (k0 - 1.0) / k1 };
            let e = e.max((t - tc).abs() * l - 0.001 - if t == tc { 1.0 } else { 0.0 });
            if open { smax(smax(e, q.dot(facing) - 0.0118 * taper - 0.0035, 0.006), (0.05 - t) * l, 0.006) } else { e }
        };
        let ear = bone(&format!("ear{n}"));
        let bf: BoneFn = Arc::new(move |p| { let w = (((p - base).dot(d) / l * 28.0 - 1.0).round() / 10.0).clamp(0.0, 1.0); vec![(ear, w), (SKULL, 1.0 - w)] });
        let c = (base + tip) * 0.5;
        p.push(Prim { c, r: l / 2.0 + 0.02, k: 0.007, sub: false, bone: bf.clone(), d: Arc::new(move |p| shape(p, false, 0.0)) });
        p.push(Prim { c, r: l / 2.0 + 0.02, k: 0.0018, sub: true, bone: bf, d: Arc::new(move |p| shape(p, true, EAR_WALL)) });
        // Eye opening: an almond whose outer corner sits higher than the inner one.
        let o = raw_eye(s) + eye_axis(s) * 0.0095; let (sn, cs) = (s * 0.13).sin_cos();
        p.push(Prim { c: o, r: 0.013, k: 0.0014, sub: true, bone: sk.clone(), d: Arc::new(move |p| {
            let q = p - o; let (u, v) = (q.x * cs + q.y * sn, -q.x * sn + q.y * cs);
            let a = u / 0.0091; let almond = if v > 0.0 { 0.0066 * (1.0 - 0.3 * a * a) } else { 0.0058 * (1.0 - 0.45 * a * a) };
            (vec3(a, v / almond.max(0.002), q.z / 0.013).length() - 1.0) * 0.0068
        }) });
        p.push(ell_dir(h(s * 2.5, 0.8, 87.0), mm(1.25, 0.95, 2.4), 0.0008, &sk, vec3(s * 0.5, -0.1, 1.0)).carve()); // nostril
    }
    p.push(cone(h(0.0, -1.6, 88.0), h(0.0, -10.0, 85.5), 0.0009, 0.0011, 0.0012, &sk).carve()); // groove under the nose
    p.push(ell_dir(h(0.0, -14.5, 60.0), mm(9.5, 3.8, 19.0), 0.003, &mix("skull", "mandible", 0.5), vec3(0.0, -0.16, 1.0)).carve()); // mouth
}

pub struct Coat { pub flow: Vec3, pub len: f32, pub bare: f32, pub inner: f32 }
/// Direction the coat lies and strand length, from the usual feline hair tracts.
pub fn coat(p: Vec3, n: Vec3, inf: &Influence) -> Coat {
    let k = 1000.0 / HEAD_SCALE; let q = (p - head_origin()) * k;
    let (hx, hy, mut hz) = (q.x, q.y, q.z);
    if hz > 45.0 { hz = 45.0 + (hz - 45.0) / 0.8; }
    let s = if p.x < 0.0 { -1.0 } else { 1.0 };
    let (mut flow, mut len, mut bare, mut inner) = (Vec3::ZERO, 0.0, 0.0f32, 0.0);
    for (b, w) in inf {
        let name = BONES[*b].name.trim_end_matches(['L', 'R']);
        let (f, l) = match name {
            "skull" | "mandible" => {
                let v = vec3(hx, hy - 1.0, hz - 84.0).normalize_or_zero();
                let mut l = 0.0022 + 0.0125 * ((76.0 - hz) / 62.0).clamp(0.0, 1.0).powf(1.5);
                if hy < 2.0 && hz < 45.0 { l += 0.006; } // cheek ruff
                if hz > 40.0 && hy > 0.0 { l *= 0.62; }
                (v + vec3(0.0, if hy > 8.0 { 0.1 } else { -0.25 }, 0.0), l)
            }
            "ear" => (vec3(s * 0.25, 1.0, 0.0), 0.0035),
            "scapula" => (vec3(0.0, -0.75, -0.7), 0.017),
            "humerus" => (vec3(0.0, -0.9, -0.5), 0.014),
            "radius" => (vec3(0.0, -1.0, -0.16), 0.0095),
            "carpus" => (vec3(0.0, -0.9, 0.4), 0.0055),
            "manus" | "pes" => (vec3(0.0, -0.35, 1.0), 0.0038),
            "femur" => (vec3(0.0, -0.75, -0.65), 0.0165),
            "tibia" => (vec3(0.0, -0.75, -0.7), 0.012),
            "tarsus" => (vec3(0.0, -1.0, 0.2), 0.0055),
            _ if TAIL.contains(b) => { let i = b - TAIL.start + 1; (vec3(0.0, 0.0, -1.0), if i < 3 { 0.018 } else { 0.021 - i as f32 / CAUDAL as f32 * 0.004 }) }
            _ if NECK.contains(b) => (vec3(0.0, -0.62, -0.8), 0.018),
            _ => (vec3(0.0, -0.22, -1.0), if n.y < -0.5 { 0.022 } else { 0.019 }),
        };
        flow += f * *w; len += l * w;
    }
    if p.y < 0.0062 && n.y < -0.45 { bare = 1.0; } // paw pads
    if hz > 80.2 && hx.abs() < 2.4 + (hy + 1.0).max(0.0) * 0.62 && hy > -2.2 && hy < 4.4 { bare = ((hz - 80.2) / 1.2).min(1.0); } // nose leather
    for (e, _) in SIDES { // eyelid margins
        let d = p.distance(eye_centre(e)) / HEAD_SCALE - 0.0104;
        if d < 0.0028 { bare = bare.max(1.0 - (d - 0.0013).max(0.0) / 0.0015); }
    }
    let first = inf[0].0;
    if hz > 40.0 && hz < 76.0 && hx.abs() < 11.0 && hy < -8.0 && hy > -27.0 && ((n.y > 0.35 && first == MANDIBLE) || (n.y < -0.6 && first == SKULL && hx.abs() < 7.0)) { bare = 1.0; } // mouth
    if inf.iter().any(|(b, w)| EARS.contains(b) && *w > 0.05) && n.z * 0.92 + n.x * s * 0.38 > 0.15 { inner = 1.0; }
    Coat { flow, len: len * (1.0 - bare), bare, inner }
}
/// The two muscles that move this point of skin most, with how strongly each does.
pub fn muscle_skin(muscles: &[Muscle], p: Vec3) -> [(usize, f32); 2] {
    let mut top = [(0, 0.0f32); 2];
    for (i, m) in muscles.iter().enumerate() {
        let (a, d) = (m.origin.1, m.insertion.1 - m.origin.1);
        let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0); let pr = profile(t, m.peak);
        let q = p - a - d * t; let out = (vec3(q.x / m.flat, q.y, q.z).length() - m.r * pr) * m.flat;
        let w = pr * (-(out.max(0.0) / 0.0045).powi(2)).exp();
        if w > top[0].1 { top = [(i, w), top[0]]; } else if w > top[1].1 { top[1] = (i, w); }
    }
    top
}
/// How much this point of skin hangs loose: belly pouch, left flank, right flank.
pub fn loose(p: Vec3, inf: &[(usize, f32)]) -> [(usize, f32); 3] {
    let trunk: f32 = inf.iter().filter(|i| i.0 < NECK.start).map(|i| i.1).sum();
    let [cy, rx, ry] = section(&SEC, p.z.clamp(-0.17, 0.15));
    let z = |c: f32, w: f32| 1.0 - st((p.z - c).abs() / w);
    let (up, side) = ((p.y - cy) / ry, p.x / rx);
    let pouch = z(-0.055, 0.085) * st((-0.25 - up) / 0.6) * 0.75;
    let flank = |s: f32| z(-0.045, 0.08) * st((side * s - 0.45) / 0.45) * (1.0 - st((up.abs() - 0.35) / 0.45)) * 0.6;
    [(POUCH, pouch * trunk), (FLANKS[0], flank(1.0) * trunk), (FLANKS[1], flank(-1.0) * trunk)]
}
