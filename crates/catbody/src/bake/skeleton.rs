//! Bone surfaces. Each group is rigid to one rig bone.
use super::body::jaw;
use super::sdf::*;
use crate::anatomy::{raw_head as h, *};
use glam::{Vec3, vec3};
use std::sync::Arc;

pub struct Group { pub bone: usize, pub prims: Vec<Prim>, pub mat: u8 }
fn none() -> BoneFn { Arc::new(|_| Vec::new()) }
fn mm(x: f32, y: f32, z: f32) -> Vec3 { vec3(x, y, z) / 1000.0 }
fn c(a: Vec3, b: Vec3, ra: f32, rb: f32, k: f32) -> Prim { cone(a, b, ra, rb, k, &none()) }
fn e(o: Vec3, r: Vec3, k: f32) -> Prim { ell(o, r, k, &none()) }
fn ed(o: Vec3, r: Vec3, k: f32, d: Vec3) -> Prim { ell_dir(o, r, k, &none(), d) }
fn long(a: Vec3, b: Vec3, shaft: f32, pa: f32, pb: f32) -> Vec<Prim> {
    let d = a.distance(b);
    vec![c(a, b, shaft, shaft * 0.92, 0.003), e(a.lerp(b, pa * 0.5 / d), vec3(pa * 1.15, pa * 0.9, pa), 0.004), e(b.lerp(a, pb * 0.5 / d), vec3(pb * 1.25, pb * 0.85, pb), 0.004)]
}

pub fn groups() -> Vec<Group> {
    let mut g: Vec<Group> = Vec::new();
    let mut put = |n: &str, prims: Vec<Prim>| g.push(Group { bone: bone(n), prims, mat: 0 });
    for b in BONES[1..28].iter() {
        let kind = &b.name[..1]; let i: f32 = b.name[1..].parse().unwrap();
        let o = b.head.lerp(b.tail, 0.5); let l = b.head.distance(b.tail);
        let f = (b.tail - b.head) / l; let u = vec3(0.0, f.z, -f.y);
        let at = |x: f32, up: f32, fw: f32| o + vec3(x, 0.0, 0.0) + u * up + f * fw;
        let w = match kind { "L" => 0.0052, "T" => 0.0042, _ => 0.0045 };
        let mut p = vec![c(o.lerp(b.head, 0.72), o.lerp(b.tail, 0.72), w * 0.82, w * 0.82, 0.002), ed(at(0.0, w * 1.35, 0.0), vec3(w * 0.95, w * 0.8, l * 0.42), 0.002, f)];
        match kind {
            "T" => {
                // Tall backward-leaning spines to T10, upright T11, then forward-leaning ones.
                let tall = i <= 10.0;
                p.push(c(at(0.0, w, 0.0), at(0.0, w + if tall { 0.017 - i * 0.0008 } else { 0.0075 }, if tall { -0.009 } else if i == 11.0 { 0.0 } else { 0.003 }), 0.0017, 0.0012, 0.002));
                for (s, _) in SIDES {
                    let len = if i < 9.0 { 0.6 + i * 0.045 } else { 1.0 - (i - 9.0) * 0.13 };
                    let (rx, drop) = (0.021 + 0.0165 * ((i / 10.0).min(1.0) * 1.6).sin(), 0.03 + 0.062 * len);
                    let mut a = at(s * 0.005, 0.003, 0.004);
                    for k in 1..=9 {
                        let t = k as f32 / 9.0; let r = t * std::f32::consts::PI * 0.84;
                        let q = vec3(s * (0.005 * (1.0 - t) + r.sin() * rx + t * if i < 10.0 { 0.003 } else { 0.012 }), o.y + 0.004 - (1.0 - r.cos()) * 0.5 * drop, o.z - (t * 2.4).sin() * 0.016 * (0.6 + i / 16.0) + if i < 10.0 { t * t * 0.016 } else { 0.0 });
                        p.push(c(a, q, 0.00125, 0.0012, 0.0008)); a = q;
                    }
                }
            }
            "L" => {
                p.push(c(at(0.0, w, -0.003), at(0.0, w + 0.0085, 0.003), 0.0024, 0.0016, 0.002));
                for (s, _) in SIDES { p.push(c(at(s * 0.004, 0.0, 0.0), at(s * (0.013 + (7.0 - i) * 0.0005), -0.0055, 0.0125), 0.0021, 0.001, 0.002)); }
            }
            _ => {
                p.push(if i == 2.0 { c(at(0.0, 0.0075, -0.006), at(0.0, 0.0095, 0.009), 0.0015, 0.0018, 0.003) } else { c(at(0.0, w, 0.0), at(0.0, w + if i == 7.0 { 0.009 } else { 0.004 }, 0.0), 0.0013, 0.001, 0.002) });
                for (s, _) in SIDES { p.push(if i == 1.0 { ed(at(s * 0.0115, 0.0, 0.0), vec3(0.0075, 0.0014, 0.005), 0.002, f) } else { c(at(s * 0.004, -0.001, 0.0), at(s * 0.0105, -0.003, -0.003), 0.0017, 0.001, 0.002) }); }
            }
        }
        put(&b.name, p);
    }
    for i in 0..CAUDAL { let b = &BONES[TAIL.start + i]; let r = 0.0034 - (i + 1) as f32 * 0.00012; put(&b.name, vec![c(b.head, b.tail, r * 0.6, r * 0.6, 0.001), e(b.head.lerp(b.tail, 0.12), vec3(r, r, r * 0.8), 0.001), e(b.head.lerp(b.tail, 0.88), vec3(r, r, r * 0.8), 0.001)]); }
    put("T6", (0..8).map(|i| { let f = i as f32; let y = |lift: f32| 0.137 + lift - f * 0.0008; c(vec3(0.0, y((2.0 - f).max(0.0) * 0.006), 0.128 - f * 0.0125), vec3(0.0, y((1.0 - f).max(0.0) * 0.006), 0.12 - f * 0.0125), 0.0022, 0.0022, 0.001) }).collect());
    let mut p = vec![c(vec3(0.0, 0.241, -0.12), vec3(0.0, 0.231, -0.153), 0.0062, 0.004, 0.003), c(vec3(0.0, 0.2475, -0.124), vec3(0.0, 0.240, -0.146), 0.0018, 0.0012, 0.003)];
    for (s, _) in SIDES {
        let v = |x: f32, y: f32, z: f32| vec3(s * x, y + 0.02, z);
        p.extend([ed(v(0.0165, 0.216, -0.121), vec3(0.0022, 0.0095, 0.021), 0.005, vec3(s * 0.12, 0.35, 1.0)), c(v(0.018, 0.209, -0.132), v(0.022, 0.197, -0.145), 0.004, 0.0062, 0.004), c(v(0.021, 0.196, -0.147), v(0.0195, 0.192, -0.171), 0.0038, 0.0045, 0.004), c(v(0.021, 0.194, -0.144), v(0.003, 0.178, -0.148), 0.0026, 0.0024, 0.003), c(v(0.0195, 0.19, -0.17), v(0.003, 0.177, -0.158), 0.0024, 0.0022, 0.003), e(v(0.026, 0.196, -0.1445), vec3(0.0032, 0.0052, 0.0052), 0.0015).carve()]);
    }
    put("sacrum", p);
    for (s, n) in SIDES {
        let b = |q: &str| &BONES[bone(&format!("{q}{n}"))];
        let sc = b("scapula"); let d = sc.tail - sc.head;
        put(&sc.name, vec![ed(sc.head.lerp(sc.tail, 0.36), vec3(0.0016, 0.0185, 0.031), 0.004, d), c(sc.head.lerp(sc.tail, 0.72), sc.tail, 0.0042, 0.0056, 0.005), c(sc.head + vec3(s * 0.0035, -0.004, 0.003), sc.tail + vec3(s * 0.0065, 0.006, -0.004), 0.0011, 0.0019, 0.003)]);
        let q = b("humerus"); put(&q.name, long(q.head, q.tail, 0.0033, 0.0072, 0.0062));
        let q = b("radius"); let mut p = long(q.head, q.tail, 0.0024, 0.0042, 0.0045); p.push(c(q.head + vec3(s * 0.002, 0.0095, -0.0085), q.tail + vec3(s * 0.004, 0.001, -0.004), 0.0028, 0.0018, 0.002)); put(&q.name, p);
        let q = b("femur"); let mut p = long(q.head, q.tail, 0.0035, 0.0052, 0.0072); p.extend([e(vec3(s * 0.0404, 0.2164, -0.1472), vec3(0.004, 0.006, 0.005), 0.003), e(q.tail + vec3(0.0, 0.004, 0.0092), vec3(0.0032, 0.0048, 0.0024), 0.0008)]); put(&q.name, p);
        let q = b("tibia"); let mut p = long(q.head, q.tail, 0.0031, 0.0067, 0.0048); p.push(c(q.head + vec3(s * 0.0065, -0.004, -0.004), q.tail + vec3(s * 0.0045, 0.002, 0.001), 0.0011, 0.0011, 0.001)); put(&q.name, p);
        for (foot, toe) in [("carpus", "manus"), ("tarsus", "pes")] {
            let (f, m) = (b(foot), b(toe));
            let (mut p, mut t) = (vec![e(f.head.lerp(f.tail, 0.08), vec3(0.0068, 0.0045, 0.0045), 0.002)], Vec::new());
            if foot == "tarsus" { p.push(c(f.head + vec3(0.0, -0.004, 0.002), f.head + vec3(0.0, 0.006, -0.011), 0.0036, 0.0032, 0.003)); }
            for k in [-1.5f32, -0.5, 0.5, 1.5] {
                let (x, z, tz) = (k * 0.0036, m.head.z - k.abs() * 0.0025, if k.abs() > 1.0 { 0.0145 } else { 0.0195 });
                p.extend(long(f.head + vec3(x * 0.65, -0.004, 0.002), vec3(m.head.x + x * 1.5, m.head.y, z), 0.0013, 0.0018, 0.0021));
                let a = vec3(m.head.x + x * 1.55, m.head.y + 0.001, z + 0.001);
                let q = vec3(a.x + x * 0.2, 0.0118, z + tz * 0.5); let r = vec3(q.x + x * 0.1, 0.0062, z + tz * 0.86); let u = r + vec3(0.0, 0.0028, 0.004);
                t.extend(long(a, q, 0.0011, 0.0015, 0.0015)); t.extend(long(q, r, 0.001, 0.0014, 0.0013)); t.extend([c(r, u, 0.0015, 0.0006, 0.001), c(u, r + vec3(0.0, -0.0005, 0.0072), 0.0009, 0.0003, 0.0008)]);
            }
            put(&f.name, p); put(&m.name, t);
        }
    }
    // Skull: domed cranium, huge orbits, short muzzle, wide cheekbones.
    let mut k = vec![e(h(0.0, 10.0, 17.0), mm(20.5, 17.0, 24.0), 0.005), e(h(0.0, 14.0, 40.0), mm(14.0, 9.0, 15.0), 0.006), c(h(0.0, 9.0, 48.0), h(0.0, 1.5, 74.0), 0.0085, 0.0062, 0.005), e(h(0.0, -3.5, 60.0), mm(12.5, 5.0, 17.0), 0.004), e(h(0.0, 3.0, 81.0), mm(4.2, 3.6, 5.0), 0.0012).carve(), c(h(0.0, 22.0, -4.0), h(0.0, 25.0, 20.0), 0.0011, 0.0009, 0.004)];
    let mut m = Vec::new();
    for (s, _) in SIDES {
        k.extend([c(h(s * 16.0, -3.0, 56.0), h(s * 28.0, -1.5, 40.0), 0.0028, 0.0024, 0.003), c(h(s * 28.0, -1.5, 40.0), h(s * 20.0, -2.0, 18.0), 0.0024, 0.0026, 0.002), c(h(s * 15.5, 17.5, 43.0), h(s * 21.0, 12.0, 35.0), 0.0024, 0.0012, 0.002), e(h(s * 11.5, -8.0, 9.0), mm(6.5, 6.5, 10.0), 0.002)]);
        k.push(ed(raw_eye(s) + eye_axis(s) * 0.002 - vec3(0.0, 0.001, 0.0), vec3(0.0118, 0.0118, 0.0125), 0.0015, eye_axis(s)).carve());
        k.extend([c(h(s * 6.2, -6.0, 72.5), h(s * 6.4, -17.0, 72.0), 0.002, 0.0005, 0.001), c(h(s * 11.0, -7.0, 58.0), h(s * 11.5, -12.0, 57.0), 0.002, 0.0009, 0.001), c(h(s * 13.5, -6.5, 51.0), h(s * 13.7, -13.0, 51.0), 0.0026, 0.0009, 0.001)]);
        for i in 0..3 { let x = s * (1.0 + i as f32 * 1.6); let z = 77.0 - i as f32 * 0.6; k.push(c(h(x, -6.0, z), h(x, -9.0, z), 0.0008, 0.0006, 0.0008)); }
        m.extend([c(jaw(s * 18.0, -11.0, 24.0), jaw(s * 4.0, -14.5, 69.0), 0.0036, 0.0034, 0.004), c(jaw(s * 18.5, -11.0, 24.0), jaw(s * 19.0, 4.0, 27.0), 0.0024, 0.0016, 0.004), c(jaw(s * 18.0, -7.0, 20.0), jaw(s * 14.0, -7.0, 20.0), 0.0022, 0.0022, 0.002), c(jaw(s * 4.9, -12.0, 69.5), jaw(s * 5.4, -3.5, 70.5), 0.0018, 0.0005, 0.001), c(jaw(s * 11.0, -11.5, 50.0), jaw(s * 11.0, -6.5, 50.0), 0.0022, 0.0008, 0.001), c(jaw(s * 8.6, -11.5, 58.0), jaw(s * 8.6, -7.5, 58.0), 0.0018, 0.0008, 0.001)]);
    }
    let sc = |v: Vec<Prim>| v.into_iter().map(|p| p.scaled(head_origin(), HEAD_SCALE)).collect::<Vec<_>>();
    put("skull", sc(k)); put("mandible", sc(m));
    g
}

/// Teeth, tongue and claws. mat: 0 enamel, 1 tongue, 2 claw.
pub fn hard_parts() -> Vec<Group> {
    let mut g = Vec::new();
    let head = |bone: usize, mat: u8, p: Prim| Group { bone, mat, prims: vec![p.scaled(head_origin(), HEAD_SCALE)] };
    for (k, (s, _)) in SIDES.iter().enumerate() {
        g.push(head(SKULL, 0, c(h(s * 6.0, -6.0, 72.5), h(s * 5.6, -15.4, 70.2), 0.0019, 0.0004, 0.001)));
        g.push(head(MANDIBLE, 0, c(jaw(s * 4.7, -11.0, 70.0), jaw(s * 5.1, -2.6, 71.4), 0.0016, 0.0004, 0.001)));
        for (b, z) in [(LIMB0[k] + 4, [0.1165, 0.1232]), (LIMB0[k] + 8, [-0.1255, -0.119])] { for (dx, o) in [(-10.0, 0), (-3.7, 1), (3.7, 1), (10.0, 0)] {
            let v = |y: f32, dz: f32| vec3(s * (0.034 + dx / 1000.0), y, z[o] + dz);
            g.push(Group { bone: b, mat: 2, prims: vec![c(v(0.0098, 0.0), v(0.0088, 0.0035), 0.0011, 0.0009, 0.001), c(v(0.0088, 0.0035), v(0.005, 0.0062), 0.0009, 0.0002, 0.001)] });
        } }
    }
    for i in -2..=2 { let i = i as f32; g.push(head(SKULL, 0, e(h(i * 1.5, -8.0, 78.0 - i.abs() * 0.5), vec3(0.0008, 0.0018, 0.0007), 0.001))); }
    g.push(head(MANDIBLE, 1, ed(jaw(0.0, -9.6, 52.0), vec3(0.0062, 0.0017, 0.0165), 0.002, vec3(0.0, -0.2, 1.0))));
    g
}
