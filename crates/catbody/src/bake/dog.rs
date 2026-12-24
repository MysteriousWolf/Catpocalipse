//! The dog's skin, coat, teeth and claws.
use super::Recipe;
use super::body::{Coat, Sections, belly, mix, mm, nape, one, section, st, trunk};
use super::sdf::*;
use super::skeleton::Group;
use crate::anatomy::*;
use crate::dog::{JAW_OPEN, LIPS, head_mm as h};
use crate::plan::DOG;
use glam::{Vec3, vec3};
use std::sync::Arc;

/// z, centre height, half width, half height: a chest that reaches the elbows, a tucked-up belly.
const SEC: Sections = [
    [-0.160, 0.2300, 0.015, 0.018], [-0.146, 0.2310, 0.025, 0.026], [-0.122, 0.2310, 0.0335, 0.0335], [-0.092, 0.2300, 0.0355, 0.0370],
    [-0.058, 0.2235, 0.0385, 0.0435], [-0.018, 0.2130, 0.0415, 0.0520], [0.022, 0.2050, 0.0425, 0.0590], [0.060, 0.2010, 0.0405, 0.0600],
    [0.094, 0.2040, 0.0365, 0.0550], [0.118, 0.2140, 0.0320, 0.0400], [0.138, 0.2210, 0.026, 0.033], [0.152, 0.2270, 0.019, 0.022],
];
/// Trunk and neck skin follows the vertebrae above it, spread over a few of them.
fn vertebral() -> BoneFn {
    let mids: Vec<(usize, Vec3)> = (0..28).map(|i| (i, (DOG.bones[i].head + DOG.bones[i].tail) * 0.5)).collect();
    Arc::new(move |p| {
        let rise = st((p.z - 0.11) / 0.03) * 0.55; let near = |m: Vec3, wide: f32| { let (dz, dy) = (p.z - m.z, (p.y - m.y) * rise); (-(dz * dz + dy * dy) / (2.0 * wide * wide)).exp() };
        let mut w: Influence = mids.iter().map(|(b, m)| (*b, near(*m, 0.017))).collect();
        let sum: f32 = w.iter().map(|w| w.1).sum::<f32>().max(1e-9);
        // Throat and front of the chest: one loose sheet from the ribs to the upper neck.
        let a = st((p.z - 0.085) / 0.04) * st((0.225 - p.y) / 0.035) * (1.0 - st((p.z - 0.185) / 0.03));
        let far = [15, 18, 21, 25]; let f = [0.075f32, 0.108, 0.138, 0.170].map(|z| (-((p.z - z) / 0.022).powi(2) / 2.0).exp()); let s: f32 = f.iter().sum::<f32>().max(1e-9);
        for x in &mut w { x.1 *= (1.0 - a) / sum; }
        for k in 0..4 { w[far[k]].1 += a * f[k] / s; }
        nape(&mut w, p, vec3(0.0, 0.268, 0.070), h(0.0, 24.0, -10.0));
        w.sort_by(|a, b| b.1.total_cmp(&a.1)); w.truncate(4);
        let s: f32 = w.iter().map(|w| w.1).sum::<f32>().max(1e-9); for w in &mut w { w.1 /= s; }
        w
    })
}
/// Closed-jaw head millimetres to the slightly open modelling pose.
fn jaw(x: f32, y: f32, z: f32) -> Vec3 { let o = h(0.0, -6.0, 22.0); let q = h(x, y, z) - o; let (s, c) = JAW_OPEN.sin_cos(); o + vec3(q.x, q.y * c - q.z * s, q.y * s + q.z * c) }

pub fn recipe() -> Recipe {
    Recipe { prims: skin(), hard: hard_parts(), lo: vec3(-0.09, -0.006, -0.35), hi: vec3(0.09, 0.40, 0.31), muscles: &DOG.muscles, coat, loose, face: |p| p.z > 0.205 && p.y > 0.25, face_z: 0.205, face_at: vec3(0.0, 0.325, 0.205), tris: [11000, 4200, 1300, 460], hard_ratio: 0.035, finish: |_| {} }
}
fn skin() -> Vec<Prim> {
    let vert = vertebral(); let bones = &DOG.bones;
    let mut p = vec![trunk(&SEC, vert.clone())];
    // Neck: long, deep where it leaves the chest.
    p.push(cone(vec3(0.0, 0.228, 0.110), h(0.0, 1.0, 6.0), 0.0385, 0.0265, 0.028, &vert));
    p.push(cone(vec3(0.0, 0.205, 0.120), h(0.0, -10.0, 14.0), 0.0300, 0.0200, 0.026, &vert));
    p.push(cone(vec3(0.0, 0.2560, 0.080), h(0.0, 15.0, -2.0), 0.0165, 0.0130, 0.030, &vert)); // nuchal muscles, withers to skull
    for i in 0..CAUDAL {
        let b = &bones[TAIL.start + i]; let r = |t: usize| 0.0118 - 0.0078 * (t as f32 / CAUDAL as f32).powf(0.9);
        p.push(cone(b.head, b.tail, r(i), r(i + 1), if i < 2 { 0.022 } else if i < 4 { 0.012 } else { 0.005 }, &one(&b.name)));
    }
    for (s, n) in SIDES {
        let v = |x: f32, y: f32, z: f32| vec3(s * x, y, z);
        let nm = |b: &str| format!("{b}{n}"); let b = |q: &str| &bones[bone(&nm(q))];
        let on = |q: &str| one(&nm(q)); let mx = |a: &str, c: &str, w: f32| mix(&nm(a), &nm(c), w);
        let shaft = |q: &str, ra: f32, rb: f32, k: f32| cone(b(q).head, b(q).tail, ra, rb, k, &on(q));
        // Forelimb: bone cores, muscles below.
        p.push(cone(b("scapula").head + v(0.0, -0.002, 0.001), b("scapula").tail, 0.0065, 0.0112, 0.024, &on("scapula")));
        p.push(shaft("humerus", 0.0122, 0.0090, 0.011));
        p.push(ell(b("radius").head + v(0.0, 0.0050, -0.0090), vec3(0.0066, 0.0085, 0.0064), 0.008, &mx("radius", "humerus", 0.75))); // elbow point
        p.push(shaft("radius", 0.0084, 0.0066, 0.008));
        p.push(ell(b("carpus").head, vec3(0.0078, 0.0070, 0.0074), 0.006, &mx("radius", "carpus", 0.5))); // wrist
        p.push(ell(b("carpus").head + v(0.0, -0.004, -0.0085), vec3(0.0036, 0.0046, 0.0036), 0.004, &on("carpus"))); // carpal pad
        p.push(shaft("carpus", 0.0070, 0.0082, 0.006));
        // Hindlimb.
        p.push(shaft("femur", 0.0165, 0.0125, 0.014));
        p.push(ell(b("tibia").head + v(0.0, 0.0010, 0.0035), vec3(0.0082, 0.0095, 0.0082), 0.01, &mx("femur", "tibia", 0.5))); // kneecap
        p.push(shaft("tibia", 0.0098, 0.0058, 0.009));
        p.push(cone(v(0.029, 0.190, -0.050), v(0.0400, 0.1600, -0.080), 0.0040, 0.0055, 0.020, &mix(&nm("femur"), "L5", 0.45))); // flank fold
        p.push(cone(v(0.0125, 0.2500, -0.105), v(0.0135, 0.2480, 0.040), 0.0110, 0.0096, 0.013, &vert)); // longissimus dorsi
        p.push(ell(b("tarsus").head + v(0.0, 0.0050, -0.0100), vec3(0.0050, 0.0080, 0.0056), 0.006, &on("tarsus"))); // heel bone
        p.push(cone(b("tibia").head.lerp(b("tibia").tail, 0.45) + v(0.0, 0.0, -0.013), b("tarsus").head + v(0.0, 0.0070, -0.0110), 0.0040, 0.0034, 0.006, &on("tibia"))); // Achilles tendon
        p.push(shaft("tarsus", 0.0076, 0.0076, 0.006));
        // Compact paws: arched toes close together, thick pads.
        for (foot, toe, toes) in [("carpus", "manus", [(-9.0, 0.0150), (-3.3, 0.0205), (3.3, 0.0205), (9.0, 0.0150)]), ("tarsus", "pes", [(-8.4, 0.0150), (-3.1, 0.0200), (3.1, 0.0200), (8.4, 0.0150)])] {
            let j = b(toe).head; let f = if toe == "pes" { 0.93 } else { 1.0 }; let o = |dx: f32, y: f32, z: f32| vec3(j.x + s * dx / 1000.0, y, j.z + z);
            p.push(ell(o(0.0, 0.0112, 0.0045), vec3(0.0118, 0.0096, 0.0125), 0.006, &mx(toe, foot, 0.6)));
            for (dx, z) in toes {
                p.push(ell_dir(o(dx, 0.0118, z - 0.0040), vec3(0.0044, 0.0060, 0.0078) * f, 0.0026, &on(toe), vec3(s * dx * 0.012, -0.45, 1.0))); // knuckle
                p.push(ell(o(dx * 1.03, 0.0056, z + 0.0015), vec3(0.0042, 0.0050, 0.0052) * f, 0.0024, &on(toe)));
            }
            p.push(ell(o(0.0, 0.0038, 0.0040), vec3(0.0086, 0.0034, 0.0068) * f, 0.003, &on(toe)));
        }
    }
    p.extend(DOG.muscles.iter().map(belly));
    head(&mut p);
    p
}
/// Share of the upper lip in the skin of the muzzle: strongest along its lower edge.
fn lip() -> BoneFn {
    Arc::new(|p| {
        let q = (p - h(0.0, 0.0, 0.0)) * 1000.0;
        let w = st((2.0 - q.y) / 10.0) * st((q.z - 46.0) / 14.0) * (1.0 - st((q.z - 97.0) / 9.0) * 0.6) * st((q.x.abs() - 0.5) / 5.0) * 0.96;
        vec![(LIPS[if p.x > 0.0 { 0 } else { 1 }], w), (SKULL, 1.0 - w)]
    })
}
fn head(p: &mut Vec<Prim>) {
    let (sk, jw, lp) = (one("skull"), one("mandible"), lip());
    p.push(ell(h(0.0, 14.5, 20.0), mm(24.5, 21.5, 29.0), 0.012, &sk)); // braincase
    p.push(cone(h(0.0, 27.0, -5.0), h(0.0, 32.0, 22.0), 0.0050, 0.0050, 0.010, &sk)); // sagittal crest
    p.push(ell(h(0.0, 22.0, 41.0), mm(18.5, 12.0, 17.0), 0.012, &sk)); // forehead
    p.push(cone(h(0.0, 16.5, 53.0), h(0.0, 9.5, 97.0), 0.0100, 0.0070, 0.008, &sk)); // bridge of the nose, below the stop
    p.push(cone(h(0.0, 5.0, 56.0), h(0.0, 3.0, 92.0), 0.0135, 0.0098, 0.009, &lp)); // upper jaw
    p.push(ell(h(0.0, 8.8, 103.5), mm(7.0, 5.6, 5.2), 0.0024, &sk)); // nose leather
    p.push(ell(h(0.0, -2.6, 91.0), mm(9.6, 8.2, 8.6), 0.004, &lp)); // front of the upper lip
    for (s, _) in SIDES {
        p.push(ell(h(s * 20.5, 5.0, 34.0), mm(11.0, 12.0, 19.0), 0.012, &sk)); // cheekbone
        p.push(ell(h(s * 18.5, -6.0, 27.0), mm(10.5, 14.0, 17.0), 0.012, &mix("skull", "mandible", 0.72))); // masseter
        p.push(ell_dir(h(s * 7.4, -4.6, 73.0), mm(5.6, 9.2, 28.0), 0.0045, &lp, vec3(-s * 0.07, 0.06, 1.0))); // flews
        p.push(ell(h(s * 13.8, 26.0, 48.5), mm(8.0, 4.4, 6.5), 0.007, &sk)); // brow
    }
    p.push(cone(jaw(0.0, -11.5, 32.0), jaw(0.0, -10.0, 86.0), 0.0090, 0.0068, 0.006, &jw));
    p.push(ell(jaw(0.0, -8.8, 89.6), mm(8.2, 5.0, 7.4), 0.005, &jw)); // broad enough to take in the upper canines
    for (k, (s, _)) in SIDES.iter().enumerate() {
        // Ear: a triangular leaf that stands out sideways, hollow side forward and down.
        let e = &DOG.bones[EARS[k]]; let (base, tip) = (e.head, e.tail); let l = base.distance(tip); let d = (tip - base) / l;
        let facing = vec3(s * 0.10, -0.42, 0.90).reject_from_normalized(d).normalize(); let across = d.cross(facing);
        let shape = move |p: Vec3, off: f32, shrink: f32, from: f32| {
            let q = p - base - facing * off; let (t, u, f) = (q.dot(d) / l, q.dot(across), q.dot(facing));
            let tc = t.clamp(from, 1.0); let taper = (1.0 - tc.max(0.0)).max(0.0).powf(0.62) * (0.86 + 0.14 * (tc * 3.0).min(1.0));
            let cup = (1.0 - tc).max(0.0); let (rx, ry) = (0.0162 * taper + 0.0020 - shrink, 0.0092 * taper * cup + 0.0022 - shrink);
            if rx < 0.0006 || ry < 0.0006 { return 0.01 + (t - tc).abs() * l; }
            let (k0, k1) = ((u / rx).hypot(f / ry), (u / (rx * rx)).hypot(f / (ry * ry)));
            let e = if k1 < 1e-9 { -ry } else { k0 * (k0 - 1.0) / k1 };
            e.max((t - tc).abs() * l - 0.001 - if t == tc { 1.0 } else { 0.0 })
        };
        let ear = EARS[k]; let bf: BoneFn = Arc::new(move |p| { let w = st(((p - base).dot(d) / l + 0.02) / 0.34); vec![(ear, w), (SKULL, 1.0 - w)] });
        let c = (base + tip) * 0.5;
        p.push(Prim { c, r: l / 2.0 + 0.02, k: 0.007, sub: false, bone: bf.clone(), d: Arc::new(move |p| shape(p, 0.0, 0.0, -0.10)) });
        p.push(Prim { c, r: l / 2.0 + 0.02, k: 0.0018, sub: true, bone: bf, d: Arc::new(move |p| shape(p, 0.0074, 0.0017, 0.20)) });
        // Eye opening: small, set at a slant.
        let s = *s; let o = DOG.face.eye[k] + DOG.face.eye_axis[k] * 0.0056; let (ax, x) = (DOG.face.eye_axis[k], Vec3::Y.cross(DOG.face.eye_axis[k]).normalize()); let y = ax.cross(x); let (sn, cs) = (s * 0.12).sin_cos();
        p.push(Prim { c: o, r: 0.011, k: 0.0014, sub: true, bone: sk.clone(), d: Arc::new(move |p| {
            let q = p - o; let (a, b) = (q.dot(x), q.dot(y)); let (u, v) = (a * cs + b * sn, -a * sn + b * cs);
            let a = u / 0.0070; let almond = (if v > 0.0 { 0.0042 } else { 0.0046 }) * (1.0 - 0.45 * a * a);
            (vec3(a, v / almond.max(0.0016), q.dot(ax) / 0.0095).length() - 1.0) * 0.0050
        }) });
        p.push(ell_dir(h(s * 3.4, 8.2, 107.0), mm(1.5, 1.2, 3.0), 0.0008, &sk, vec3(s * 0.7, -0.1, 1.0)).carve()); // nostril
    }
    p.push(cone(h(0.0, 5.0, 108.5), h(0.0, -6.0, 102.0), 0.0009, 0.0011, 0.0012, &sk).carve()); // groove under the nose
    p.push(ell_dir(h(0.0, -11.0, 73.0), mm(6.8, 3.6, 19.5), 0.003, &mix("skull", "mandible", 0.5), vec3(0.0, -0.10, 1.0)).carve()); // mouth
}

/// Hair tracts are those of the cat; the coat is short and tight, with a ruff and a brush.
fn coat(p: Vec3, n: Vec3, inf: &Influence) -> Coat {
    let q = (p - h(0.0, 0.0, 0.0)) * 1000.0; let (hx, hy, hz) = (q.x, q.y, q.z); let s = if p.x < 0.0 { -1.0 } else { 1.0 };
    let (mut flow, mut len, mut bare, mut inner) = (Vec3::ZERO, 0.0, 0.0f32, 0.0);
    for (b, w) in inf {
        let (f, l) = match DOG.bones[*b].name.trim_end_matches(['L', 'R']) {
            "skull" | "mandible" | "lip" => (vec3(hx, hy - 6.0, hz - 106.0).normalize_or_zero() + vec3(0.0, if hy > 14.0 { 0.1 } else { -0.25 }, 0.0), 0.0016 + 0.0075 * ((62.0 - hz) / 60.0).clamp(0.0, 1.0)),
            "ear" => (vec3(s, 0.45, -0.1), 0.0032),
            "scapula" => (vec3(0.0, -0.75, -0.7), 0.0105), "humerus" => (vec3(0.0, -0.9, -0.5), 0.0090), "radius" => (vec3(0.0, -1.0, -0.2), 0.0060),
            "carpus" => (vec3(0.0, -1.0, 0.25), 0.0036), "manus" | "pes" => (vec3(0.0, -0.45, 1.0), 0.0026),
            "femur" => (vec3(0.0, -0.75, -0.65), 0.0110), "tibia" => (vec3(0.0, -0.8, -0.6), 0.0070), "tarsus" => (vec3(0.0, -1.0, 0.1), 0.0036),
            _ if TAIL.contains(b) => (vec3(0.0, -0.1, -1.0), 0.0135), _ if NECK.contains(b) => (vec3(0.0, -0.75, -0.65), 0.0130),
            _ => (vec3(0.0, -0.22, -1.0), if n.y < -0.5 { 0.0090 } else { 0.0115 }),
        };
        flow += f * *w; len += l * w;
    }
    if p.y < 0.0056 && n.y < -0.45 { bare = 1.0; } // pads
    if hz > 101.0 && hy > 3.2 { bare = ((hz - 101.0) / 1.2).min(1.0); } // nose leather
    for e in DOG.face.eye { let d = p.distance(e) - EYE; if d < 0.0024 { bare = bare.max(1.0 - (d - 0.0010).max(0.0) / 0.0014); } }
    let up = inf[0].0 != MANDIBLE;
    if hz > 42.0 && hz < 89.0 && hx.abs() < 13.0 && hy < 0.0 && ((n.y > 0.35 && !up) || (n.y < -0.6 && up && hx.abs() < 7.5)) { bare = 1.0; } // inside of the mouth, not the furred rim of the lips
    if inf.iter().any(|(b, w)| EARS.contains(b) && *w > 0.05) && n.dot(vec3(s * 0.10, -0.42, 0.90)) > 0.2 { inner = 1.0; }
    Coat { flow, len: len * (1.0 - bare), bare, inner }
}
const EYE: f32 = crate::dog::EYE_R;
fn loose(p: Vec3, inf: &[(usize, f32)]) -> [(usize, f32); 3] {
    let trunk: f32 = inf.iter().filter(|i| i.0 < NECK.start).map(|i| i.1).sum(); let [cy, _, ry] = section(&SEC, p.z.clamp(-0.158, 0.15));
    let w = (1.0 - st((p.z + 0.055).abs() / 0.07)) * st((-0.35 - (p.y - cy) / ry) / 0.6) * 0.5;
    [(POUCH, w * trunk), (LIPS[0], 0.0), (LIPS[1], 0.0)]
}

/// Teeth, tongue and claws. mat: 0 enamel, 1 tongue, 2 claw.
fn hard_parts() -> Vec<Group> {
    let none: BoneFn = Arc::new(|_| Vec::new()); let c = |a: Vec3, b: Vec3, ra: f32, rb: f32| cone(a, b, ra, rb, 0.001, &none);
    let mut g = Vec::new(); let mut put = |bone: usize, mat: u8, prims: Vec<Prim>| g.push(Group { bone, mat, prims });
    for (k, (s, _)) in SIDES.iter().enumerate() {
        put(SKULL, 0, vec![c(h(s * 5.9, -2.0, 89.6), h(s * 5.8, -7.0, 89.4), 0.0021, 0.0016), c(h(s * 5.8, -7.0, 89.4), h(s * 5.5, -11.6, 87.4), 0.0016, 0.0005)]); // canines
        put(MANDIBLE, 0, vec![c(jaw(s * 4.8, -9.0, 85.5), jaw(s * 5.4, -3.5, 86.6), 0.0022, 0.0017), c(jaw(s * 5.4, -3.5, 86.6), jaw(s * 5.5, 1.6, 85.4), 0.0017, 0.0005)]);
        // Cheek teeth: small triangles, then the big shearing pair.
        for (i, big) in [(0, 0.8), (1, 0.9), (2, 1.3)] {
            let z = 82.0 - i as f32 * 8.4; let x = s * (6.2 + i as f32 * 0.35);
            put(SKULL, 0, vec![c(h(x, -4.0, z), h(x, -6.6 - 2.2 * big, z), 0.0016 * big, 0.0004), c(h(x, -5.0, z + 2.0 * big), h(x, -5.0, z - 2.0 * big), 0.0011, 0.0010)]);
            put(MANDIBLE, 0, vec![c(jaw(x * 0.86, -9.0, z - 3.5), jaw(x * 0.86, -7.4 + 2.2 * big, z - 3.5), 0.0015 * big, 0.0004), c(jaw(x * 0.86, -8.0, z - 3.5 + 2.0 * big), jaw(x * 0.86, -8.0, z - 3.5 - 2.0 * big), 0.0011, 0.0010)]);
        }
        // Blunt claws that never go in.
        for (b, f) in [(LIMB0[k] + 4, 1.0), (LIMB0[k] + 8, 0.93)] { let j = DOG.bones[b].head; for (dx, z) in [(-9.0, 0.0150), (-3.3, 0.0205), (3.3, 0.0205), (9.0, 0.0150)] {
            let v = |y: f32, dz: f32| vec3(j.x + s * dx * f / 1000.0, y, j.z + z + dz);
            put(b, 2, vec![c(v(0.0098, 0.0030), v(0.0072, 0.0082), 0.0015, 0.0012), c(v(0.0072, 0.0082), v(0.0028, 0.0104), 0.0012, 0.0005)]);
        } }
    }
    for i in 0..6 { let x = (i as f32 - 2.5) * 1.9; put(SKULL, 0, vec![c(h(x, -3.0, 95.0 - x.abs() * 0.35), h(x, -6.6, 95.4 - x.abs() * 0.35), 0.0011, 0.0007)]); put(MANDIBLE, 0, vec![c(jaw(x * 0.8, -7.0, 89.6 - x.abs() * 0.3), jaw(x * 0.8, -4.0, 90.2 - x.abs() * 0.3), 0.0010, 0.0006)]); }
    put(MANDIBLE, 1, vec![ell_dir(jaw(0.0, -7.8, 62.0), vec3(0.0070, 0.0016, 0.0255), 0.002, &none, vec3(0.0, -0.18, 1.0))]);
    g
}
