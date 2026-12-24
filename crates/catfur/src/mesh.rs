//! Reads the baked cat and prepares what the GPU needs: skin vertices, guide hairs, strands and whiskers per level of detail.
use crate::coat::Rng;
use bevy::math::{Vec2, Vec3, vec3};
use bytemuck::{Pod, Zeroable};
use catbody::asset::{Array, Pack};
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Lod { pub pos: Vec<Vec3>, pub nrm: Vec<[i8; 4]>, pub flow: Vec<[i8; 4]>, pub fur: Vec<[u8; 4]>, pub si: Vec<[u8; 4]>, pub sw: Vec<[u8; 4]>, pub mu: Vec<[u8; 4]>, pub idx: Vec<u32> }
#[derive(Clone, Default)]
pub struct Hard { pub pos: Vec<Vec3>, pub nrm: Vec<[i8; 4]>, pub bone: Vec<[u8; 4]>, pub idx: Vec<u32> }
#[derive(Clone, Default)]
pub struct CatMesh { pub lods: Vec<Lod>, pub hard: Hard }

impl CatMesh {
    pub fn from_bin(b: &[u8]) -> Result<Self, String> {
        let pack = Pack::from_bytes(b).ok_or("not a baked cat")?;
        let get = |k: &str| pack.get(k).ok_or(format!("{k} is missing"));
        let quad = |k: &str| match get(k)? { Array::U8(v) => Ok(v.as_chunks::<4>().0.to_vec()), _ => Err(format!("{k} has the wrong type")) };
        let sign = |k: &str| match get(k)? { Array::I8(v) => Ok(v.as_chunks::<4>().0.to_vec()), _ => Err(format!("{k} has the wrong type")) };
        let pos = |k: &str| match get(k)? { Array::F32(v) => Ok(v.chunks_exact(3).map(Vec3::from_slice).collect::<Vec<_>>()), _ => Err(format!("{k} has the wrong type")) };
        let idx = |k: &str| match get(k)? { Array::U16(v) => Ok(v.iter().map(|&i| i as u32).collect::<Vec<_>>()), Array::U32(v) => Ok(v.clone()), _ => Err(format!("{k} has the wrong type")) };
        let mut lods = Vec::new();
        for l in 0..4 {
            let k = |s: &str| format!("lod{l}.{s}");
            lods.push(Lod { pos: pos(&k("pos"))?, nrm: sign(&k("nrm"))?, flow: sign(&k("flow"))?, fur: quad(&k("fur"))?, si: quad(&k("si"))?, sw: quad(&k("sw"))?, mu: quad(&k("mu"))?, idx: idx(&k("idx"))? });
        }
        Ok(Self { lods, hard: Hard { pos: pos("hard.pos")?, nrm: sign("hard.nrm")?, bone: quad("hard.bone")?, idx: idx("hard.idx")? } })
    }
    pub fn steady_ears(&mut self, lm: &Landmarks) { for l in &mut self.lods { steady_ears(l, lm); } }
    /// The bone that moves most of the skin near a point of the rest pose.
    pub fn bone_at(&self, p: Vec3) -> usize {
        let l = &self.lods[1];
        let i = nearest(&l.pos, p);
        let k = (0..4).max_by_key(|&k| l.sw[i][k]).unwrap();
        l.si[i][k] as usize
    }
}
pub(crate) fn nearest(v: &[Vec3], p: Vec3) -> usize { (0..v.len()).min_by(|&a, &b| v[a].distance_squared(p).total_cmp(&v[b].distance_squared(p))).unwrap_or(0) }

/// Where things are in the rest pose.
#[derive(Clone, Copy, Debug)]
pub struct Landmarks { pub back: f32, pub belly: f32, pub head: Vec3, pub head_scale: f32, pub eye: Vec3, pub eye_axis: Vec3, pub eye_r: f32, pub skull: usize }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vert { pub pos: [f32; 3], pub fur: u32, pub nrm: u32, pub flow: u32, pub si: u32, pub sw: u32, pub mu: u32, pub g: [u32; 2], pub gw: u32 }
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Strand { pub ab: u32, pub c: u32, pub bary: u32, pub clump: u32, pub seed: u32, pub pos: [f32; 3] }

fn u8x4(v: [u8; 4]) -> u32 { u32::from_le_bytes(v) }
fn s8x4(v: [i8; 4]) -> u32 { u32::from_le_bytes(v.map(|x| x as u8)) }
pub(crate) fn v3(q: [i8; 4]) -> Vec3 { vec3(q[0] as f32, q[1] as f32, q[2] as f32) / 127.0 }
fn snorm(v: Vec3) -> u32 { let q = (v.normalize_or(Vec3::Y) * 127.0).round(); s8x4([q.x as i8, q.y as i8, q.z as i8, 0]) }

/// Static data of one level of detail. `verts` holds the skin, then guide roots, then whiskers, then teeth and claws.
pub struct Tier {
    pub verts: Vec<Vert>, pub skin: u32, pub guides: u32, pub whiskers: u32, pub hard: u32,
    pub strands: Vec<Strand>, pub idx: Vec<u32>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

struct Scatter<'a> { l: &'a Lod, cdf: Vec<f32>, area: f32 }
impl<'a> Scatter<'a> {
    fn new(l: &'a Lod, weight: impl Fn(f32, Vec3) -> f32) -> Self {
        let (mut cdf, mut sum, mut area) = (Vec::new(), 0.0, 0.0);
        for t in l.idx.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| l.pos[i as usize]);
            let s = (b - a).cross(c - a).length() * 0.5;
            let f = t.iter().map(|&i| { let f = l.fur[i as usize]; if f[1] > 60 { 0.0 } else { weight(f[0] as f32 / 255.0 * 0.03, l.pos[i as usize]) } }).sum::<f32>() / 3.0;
            sum += s * f; area += s; cdf.push(sum);
        }
        Self { l, cdf, area }
    }
    /// A triangle and barycentric coordinates.
    fn pick(&self, r: &mut Rng) -> ([usize; 3], Vec3) {
        let x = r.f() * self.cdf.last().unwrap();
        let t = self.cdf.partition_point(|&c| c < x).min(self.cdf.len() - 1);
        let (mut u, mut v) = (r.f(), r.f());
        if u + v > 1.0 { (u, v) = (1.0 - u, 1.0 - v); }
        ([0, 1, 2].map(|k| self.l.idx[t * 3 + k] as usize), vec3(1.0 - u - v, u, v))
    }
    fn at(&self, i: [usize; 3], b: Vec3) -> Vec3 { self.l.pos[i[0]] * b.x + self.l.pos[i[1]] * b.y + self.l.pos[i[2]] * b.z }
    fn normal(&self, i: [usize; 3], b: Vec3) -> Vec3 { v3(self.l.nrm[i[0]]) * b.x + v3(self.l.nrm[i[1]]) * b.y + v3(self.l.nrm[i[2]]) * b.z }
}

/// Hash grid over points, for near-neighbour queries.
struct Grid { cell: f32, map: HashMap<[i32; 3], Vec<u32>> }
impl Grid {
    fn key(&self, p: Vec3) -> [i32; 3] { (p / self.cell).floor().as_ivec3().to_array() }
    fn add(&mut self, p: Vec3, i: u32) { let k = self.key(p); self.map.entry(k).or_default().push(i); }
    fn near(&self, p: Vec3, rings: i32) -> impl Iterator<Item = u32> + '_ {
        let k = self.key(p);
        (-rings..=rings).flat_map(move |x| (-rings..=rings).flat_map(move |y| (-rings..=rings).filter_map(move |z| self.map.get(&[k[0] + x, k[1] + y, k[2] + z])))).flatten().copied()
    }
}

/// Whiskers: x y z in head millimetres (left side), direction, length and half width in metres.
fn whiskers() -> Vec<(Vec3, Vec3, f32, f32)> {
    let mut w = Vec::new();
    for s in [1.0f32, -1.0] {
        for row in 0..4 { for c in 0..4 {
            let (r, k) = (row as f32, c as f32);
            w.push((vec3(s * (12.5 - k * 1.7 + r * 0.3), -1.5 - r * 2.5, 71.0 + k * 2.7), vec3(s * (1.0 - k * 0.07), 0.2 - r * 0.15, -0.42 + k * 0.17), 0.028 + 0.034 * (1.0 - k / 3.5) * (1.0 - (r - 1.6).abs() * 0.14), 0.00014));
        } }
        for c in 0..4 { let k = c as f32; w.push((vec3(s * (12.0 + k * 3.0), 21.5 + (c % 2) as f32, 52.0 - k * 1.6), vec3(s * (0.25 + k * 0.13), 1.0, 0.12), 0.025, 0.00011)); }
        for c in 0..2 { let k = c as f32; w.push((vec3(s * (30.0 - k), 2.0 - k * 7.0, 36.0), vec3(s, 0.05 - k * 0.2, -0.3), 0.018, 0.0001)); }
    }
    w
}

/// Gives the inside of each ear the bone weights of the wall behind it, or the two would cross when the ear turns.
/// Moves no vertex.
fn steady_ears(l: &mut Lod, lm: &Landmarks) {
    let mm = lm.head_scale / 1000.0;
    for s in [1.0f32, -1.0] {
        let facing = vec3(s * 0.42, 0.0, 0.9).normalize();
        let base = lm.head + vec3(s * 21.5, 21.0, 15.0) * mm; let up = vec3(s * 11.5, 38.0, -1.0) * mm; let l2 = up.length_squared();
        let along = |p: Vec3| (p - base).dot(up) / l2;
        let on = |p: Vec3| p.x * s > 0.0 && (-0.1..1.1).contains(&along(p)) && p.distance(base + up * along(p)) < 0.026;
        let rear: Vec<usize> = l.idx.chunks_exact(3).filter(|t| t.iter().all(|&i| on(l.pos[i as usize]) && l.fur[i as usize][2] < 128)).flatten().map(|&i| i as usize).collect();
        let back: Vec<[Vec3; 3]> = l.idx.chunks_exact(3).filter(|t| t.iter().all(|&i| on(l.pos[i as usize]))).map(|t| [0, 1, 2].map(|k| l.pos[t[k] as usize])).filter(|t| (t[1] - t[0]).cross(t[2] - t[0]).dot(facing) < 0.0).collect();
        let mut moved = Vec::new();
        for i in 0..l.pos.len() {
            let p = l.pos[i];
            if l.fur[i][2] < 128 || !on(p) { continue; }
            let hit = back.iter().filter_map(|t| ray(p, -facing, t)).fold(f32::MAX, f32::min);
            if hit < 0.02 {
                let at = p - facing * hit;
                if let Some(&j) = rear.iter().min_by(|&&a, &&b| l.pos[a].distance_squared(at).total_cmp(&l.pos[b].distance_squared(at))) {
                    let w = blend((l.si[i], l.sw[i]), (l.si[j], l.sw[j]), smooth(-0.08, 0.12, along(p))); moved.push((i, w));
                }
            }
        }
        for (i, w) in moved { (l.si[i], l.sw[i]) = w; }
    }
}
/// Mixes two sets of bone weights and keeps the four strongest; the sum stays 255.
fn blend(a: ([u8; 4], [u8; 4]), b: ([u8; 4], [u8; 4]), t: f32) -> ([u8; 4], [u8; 4]) {
    let mut m: Vec<(u8, f32)> = Vec::new();
    for ((si, sw), k) in [(a, 1.0 - t), (b, t)] { for (j, w) in si.into_iter().zip(sw) { let w = w as f32 * k; match m.iter_mut().find(|x| x.0 == j) { Some(x) => x.1 += w, None => m.push((j, w)) } } }
    m.sort_by(|x, y| y.1.total_cmp(&x.1)); m.resize(4, (m[0].0, 0.0));
    let sum: f32 = m.iter().map(|x| x.1).sum::<f32>().max(1e-3); let mut w = [0u8; 4];
    for k in 1..4 { w[k] = (m[k].1 / sum * 255.0).round() as u8; }
    w[0] = 255 - w[1] - w[2] - w[3];
    ([0, 1, 2, 3].map(|k| m[k].0), w)
}
fn ray(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
    let (a, b) = (t[1] - t[0], t[2] - t[0]); let p = d.cross(b); let det = a.dot(p);
    if det.abs() < 1e-14 { return None; }
    let s = o - t[0]; let u = s.dot(p) / det; let q = s.cross(a); let v = d.dot(q) / det; let w = b.dot(q) / det;
    (u >= -0.01 && v >= -0.01 && u + v <= 1.01 && w > 1e-5).then_some(w)
}

/// For every claw vertex the middle of its claw's root, where it draws back into.
fn claw_roots(h: &Hard) -> Vec<Option<Vec3>> {
    // One claw is one connected piece; vertices at the same place count as joined.
    let mut own: Vec<usize> = (0..h.pos.len()).collect();
    fn top(o: &mut [usize], mut i: usize) -> usize { while o[i] != i { o[i] = o[o[i]]; i = o[i]; } i }
    let mut at: HashMap<[i32; 3], usize> = HashMap::new();
    for i in 0..h.pos.len() { let j = *at.entry((h.pos[i] * 2e5).round().as_ivec3().to_array()).or_insert(i); let (a, b) = (top(&mut own, i), top(&mut own, j)); own[a] = b; }
    for t in h.idx.chunks_exact(3) { for k in 1..3 { let (a, b) = (top(&mut own, t[0] as usize), top(&mut own, t[k] as usize)); own[a] = b; } }
    let mut parts: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..h.pos.len() { if h.bone[i][1] == 2 { let r = top(&mut own, i); parts.entry(r).or_default().push(i); } }
    let mut out = vec![None; h.pos.len()];
    for v in parts.values_mut() {
        v.sort_by(|&a, &b| h.pos[a].z.total_cmp(&h.pos[b].z));
        let n = (v.len() / 5).max(1); let root = v[..n].iter().map(|&i| h.pos[i]).sum::<Vec3>() / n as f32;
        for &i in v.iter() { out[i] = Some(root); }
    }
    out
}

impl Tier {
    pub fn build(m: &CatMesh, lod: usize, guides: usize, strands: usize, lm: &Landmarks, whiskered: bool) -> Self {
        let l = &m.lods[lod];
        let mut r = Rng(0x5eed + lod as u32);
        let mut verts: Vec<Vert> = (0..l.pos.len()).map(|i| Vert { pos: l.pos[i].into(), fur: u8x4(l.fur[i]), nrm: s8x4(l.nrm[i]), flow: s8x4(l.flow[i]), si: u8x4(l.si[i]), sw: u8x4(l.sw[i]), mu: u8x4(l.mu[i]), g: [0; 2], gw: 0 }).collect();
        // Guide roots: spread evenly by throwing darts with a shrinking radius.
        let mut roots: Vec<(Vec3, Vec3)> = Vec::new();
        if guides > 0 {
            let s = Scatter::new(l, |h, _| 1.0 / (0.012 + h));
            let mut rad = (s.area / guides as f32).sqrt() * 1.05;
            let mut g = Grid { cell: rad, map: HashMap::new() };
            let mut miss = 0;
            while roots.len() < guides {
                let (t, b) = s.pick(&mut r);
                let (p, n) = (s.at(t, b), s.normal(t, b).normalize_or(Vec3::Y));
                if g.near(p, 1).any(|j| roots[j as usize].0.distance(p) < rad && roots[j as usize].1.dot(n) > 0.0) { miss += 1; if miss > 400 { miss = 0; rad *= 0.93; } continue; }
                g.add(p, roots.len() as u32); roots.push((p, n));
                let k = t[(0..3).max_by(|&a, &c| b[a].total_cmp(&b[c])).unwrap()];
                let mut w: HashMap<u8, f32> = HashMap::new();
                for c in 0..3 { for q in 0..4 { *w.entry(l.si[t[c]][q]).or_default() += l.sw[t[c]][q] as f32 * b[c]; } }
                let mut w: Vec<_> = w.into_iter().collect(); w.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0))); w.resize(4, (0, 0.0));
                let sum: f32 = w.iter().take(4).map(|x| x.1).sum();
                let mix = |a: &[[u8; 4]]| [0, 1, 2, 3].map(|q| (0..3).map(|c| a[t[c]][q] as f32 * b[c]).sum::<f32>().round() as u8);
                verts.push(Vert { pos: p.into(), fur: u8x4(mix(&l.fur)), nrm: snorm(n), flow: snorm((0..3).map(|c| v3(l.flow[t[c]]) * b[c]).sum()), si: u8x4([0, 1, 2, 3].map(|q| w[q].0)), sw: u8x4([0, 1, 2, 3].map(|q| (w[q].1 / sum * 255.0).round() as u8)), mu: u8x4(l.mu[k]), g: [0; 2], gw: 0 });
            }
            for i in 0..l.pos.len() {
                let (p, n) = (l.pos[i], v3(l.nrm[i]));
                let mut best = [(f32::MAX, 0u32); 5];
                for ring in [2, 5, 12] {
                    best = [(f32::MAX, 0); 5];
                    for j in g.near(p, ring) {
                        let (q, m) = roots[j as usize]; let c = n.dot(m);
                        if c < -0.2 { continue; }
                        let d = q.distance(p) * (1.0 + 1.5 * (1.0 - c));
                        if d < best[4].0 { best[4] = (d, j); best.sort_by(|a, b| a.0.total_cmp(&b.0)); }
                    }
                    if best[1].0 < f32::MAX { break; }
                }
                // Falls to nothing where the fifth neighbour takes over, so the coat has no seams.
                let far = best[4].0.min(best[3].0 * 2.0 + 1e-4).min(1.0);
                let w: Vec<f32> = best[..4].iter().map(|b| if b.0 < far { (1.0 / (b.0 + 1e-4) - 1.0 / (far + 1e-4)).powi(2) } else { 0.0 }).collect();
                let sum: f32 = w.iter().sum::<f32>().max(1e-9);
                let ix = |k: usize| if best[k].0 < f32::MAX { best[k].1 } else { best[0].1 };
                verts[i].g = [ix(0) | ix(1) << 16, ix(2) | ix(3) << 16];
                let q: Vec<u8> = w.iter().map(|w| (w / sum * 255.0).round() as u8).collect();
                verts[i].gw = u8x4([q[0].max(1), q[1], q[2], q[3]]);
            }
        }
        // Strands. Short hair needs more of them; the first ones are the centres of the locks.
        let mut st = Vec::with_capacity(strands);
        if strands > 0 {
            let s = Scatter::new(l, |h, p| if h < 0.0008 { 0.0 } else { (1.0 + 2.0 * smooth(lm.head.z - 0.02, lm.head.z + 0.01, p.z)) / (0.0028 + h) });
            let centres = (strands / 9).max(8); let locks = (centres / 7).max(2);
            let mut pts: Vec<(Vec3, Vec3)> = Vec::with_capacity(strands);
            let mut a = Grid { cell: 0.004, map: HashMap::new() }; let mut b = Grid { cell: 0.009, map: HashMap::new() };
            for i in 0..strands {
                let (t, w) = s.pick(&mut r); let (p, n) = (s.at(t, w), s.normal(t, w));
                pts.push((p, n));
                if i < centres { a.add(p, i as u32); } if i < locks { b.add(p, i as u32); }
                let q = |x: f32| (x * 65535.0).round() as u32;
                st.push(Strand { ab: t[0] as u32 | (t[1] as u32) << 16, c: t[2] as u32, bary: q(w.y) | q(w.z) << 16, clump: i as u32, seed: u8x4([0; 4].map(|_| (r.f() * 255.9) as u8)), pos: p.into() });
            }
            let find = |g: &Grid, i: usize| (1..4).find_map(|ring| g.near(pts[i].0, ring).filter(|&j| pts[j as usize].1.dot(pts[i].1) > 0.0).min_by(|&x, &y| pts[x as usize].0.distance_squared(pts[i].0).total_cmp(&pts[y as usize].0.distance_squared(pts[i].0)))).unwrap_or(i as u32);
            for i in 0..strands { st[i].clump = if i < centres { find(&b, i) } else { find(&a, i) }; }
        }
        let skin = l.pos.len() as u32;
        let mut n_whisk = 0;
        if lod < 2 {
            for (p, d, len, w) in whiskers().into_iter().filter(|_| whiskered) {
                let z = if p.z > 45.0 { 45.0 + (p.z - 45.0) * 0.8 } else { p.z };
                let at = lm.head + vec3(p.x, p.y, z) * lm.head_scale / 1000.0;
                let i = nearest(&l.pos, at);
                // Planted on the skin next to the intended spot.
                let n = v3(l.nrm[i]); let at = at - n * (at - l.pos[i]).dot(n);
                verts.push(Vert { pos: at.into(), fur: 0, nrm: snorm(Vec3::Y), flow: snorm(d), si: u8x4(l.si[i]), sw: u8x4(l.sw[i]), mu: 0, g: [len.to_bits(), w.to_bits()], gw: 0 });
                n_whisk += 1;
            }
            let base = claw_roots(&m.hard);
            for i in 0..m.hard.pos.len() {
                let back = base[i].map_or(Vec3::ZERO, |b| b - m.hard.pos[i]);
                verts.push(Vert { pos: m.hard.pos[i].into(), fur: 0, nrm: s8x4(m.hard.nrm[i]), flow: snorm(back.normalize_or(Vec3::Z)), si: m.hard.bone[i][0] as u32, sw: 255, mu: if base[i].is_some() { 1 } else if m.hard.bone[i][1] == 1 { 2 } else { 0 }, g: [back.length().to_bits(), 0], gw: 0 });
            }
        }
        let hard = verts.len() as u32 - skin - guides as u32 - n_whisk;
        Self { verts, skin, guides: guides as u32, whiskers: n_whisk, hard, strands: st, idx: l.idx.clone() }
    }
}

/// Eyeball: a unit sphere with a corneal dome, pole along +Z.
pub fn eyeball(rings: u32, segs: u32) -> (Vec<Vec3>, Vec<u32>) {
    let (mut p, mut idx) = (Vec::new(), Vec::new());
    for i in 0..=rings { for j in 0..=segs {
        let (a, b) = (std::f32::consts::PI * (i as f32 / rings as f32).powf(1.35), std::f32::consts::TAU * j as f32 / segs as f32);
        let r = a.sin(); let mut v = vec3(r * b.cos(), r * b.sin(), a.cos());
        if v.z > 0.0 { v.z += 0.13 * (1.0 - (Vec2::new(v.x, v.y).length() / 0.8).powi(2)).max(0.0); }
        p.push(v);
        if i < rings && j < segs { let k = i * (segs + 1) + j; idx.extend([k, k + segs + 1, k + 1, k + 1, k + segs + 1, k + segs + 2]); }
    } }
    (p, idx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn claws_draw_back_into_their_toes() {
        let (m, _) = mesh(); let r = claw_roots(&m.hard);
        assert!(r.iter().any(|x| x.is_some()));
        for (p, r) in m.hard.pos.iter().zip(&r) { if let Some(r) = r { assert!(p.distance(*r) < 0.015, "{p} {r}"); } }
    }
    fn mesh() -> (CatMesh, Landmarks) { let m = CatMesh::from_bin(crate::CAT_BIN).unwrap(); let l = crate::landmarks(&m); (m, l) }
    #[test]
    fn reads_the_baked_cat() {
        let (m, l) = mesh();
        assert_eq!(m.lods.len(), 4);
        for x in &m.lods { assert!(x.idx.iter().all(|&i| (i as usize) < x.pos.len())); assert_eq!(x.pos.len(), x.mu.len()); }
        assert!(l.back > l.belly && l.eye.z > l.head.z, "{l:?}");
        assert!(CatMesh::from_bin(&[1, 2]).is_err() && CatMesh::from_bin(&[255; 64]).is_err());
    }
    #[test]
    fn guides_cover_the_body() {
        let (m, l) = mesh();
        let t = Tier::build(&m, 1, 600, 3000, &l, true);
        assert_eq!((t.guides, t.strands.len()), (600, 3000));
        assert_eq!(t.verts.len() as u32, t.skin + t.guides + t.whiskers + t.hard);
        for i in 0..t.skin as usize {
            let v = &t.verts[i]; let w = v.gw.to_le_bytes(); let sum: u32 = w.iter().map(|&x| x as u32).sum();
            assert!((240..=262).contains(&sum), "weights {w:?}");
            let g = v.g[0] & 0xffff; assert!(g < t.guides);
            let q = t.verts[(t.skin + g) as usize].pos;
// Bare skin, such as the rims of the eyes, has no hair to guide.
            if v.fur.to_le_bytes()[0] > 0 { assert!(Vec3::from(q).distance(Vec3::from(v.pos)) < 0.05); }
        }
        // Skin weights of the guides still add up.
        for v in &t.verts[t.skin as usize..(t.skin + t.guides) as usize] { let s: u32 = v.sw.to_le_bytes().iter().map(|&x| x as u32).sum(); assert!((250..=258).contains(&s)); }
    }
    #[test]
    fn locks_are_local() {
        let (m, l) = mesh();
        // The near budget of quality 1. Where hairs are sparser the shader fades clumping out with distance.
        let n = 48_000; let t = Tier::build(&m, 0, 64, n, &l, true);
        // Hairs follow a centre close by; centres follow a lock, and those are spread wider.
        let centres = n / 9;
        let far = |r: std::ops::Range<usize>, d: f32| t.strands[r].iter().filter(|s| Vec3::from(s.pos).distance(Vec3::from(t.strands[s.clump as usize].pos)) > d).count();
        let (hairs, locks) = (far(centres..n, 0.012), far(0..centres, 0.03));
        assert!(hairs < n / 200 && locks < centres / 100, "{hairs} hairs and {locks} centres are far from what they follow");
    }

    #[test]
    fn blended_weights_add_up() {
        let (a, b) = (([1, 2, 3, 4], [100, 80, 50, 25]), ([3, 9, 0, 0], [200, 55, 0, 0]));
        for k in 0..=10 { let (_, w) = blend(a, b, k as f32 / 10.0); assert_eq!(w.iter().map(|&x| x as u32).sum::<u32>(), 255); }
        assert_eq!(blend(a, b, 0.0).0[0], 1); assert_eq!(blend(a, b, 1.0).0[0], 3);
    }
    #[test]
    fn dog_builds() {
        let m = CatMesh::from_bin(crate::DOG_BIN).unwrap(); let l = crate::measure(&m, &catbody::plan::DOG, 1.0);
        assert!(l.back > l.belly && l.eye_r < 0.01);
        let t = Tier::build(&m, 1, 600, 4000, &l, false);
        assert_eq!(t.whiskers, 0); assert!(t.strands.len() > 3000); assert!(t.strands.iter().all(|s| (s.c & 0xffff) < t.verts.len() as u32));
    }

    /// The trunk's capsules hang on the spine, not on the head or a shoulder.
    #[test]
    fn trunk_rides_the_spine() {
        for (bin, plan) in [(crate::CAT_BIN, &catbody::plan::CAT), (crate::DOG_BIN, &catbody::plan::DOG)] {
            let m = CatMesh::from_bin(bin).unwrap(); let l = crate::measure(&m, plan, 1.0);
            for c in &crate::capsules(&m, &l, plan)[..2] {
                let b = &plan.bones[c.bone]; let mid = (c.a + c.b) * 0.5;
                println!("{:?} bone {} {:?} head {:?} mid {:?}", plan.kind, c.bone, b.name, b.head, mid);
                assert!(b.head.x.abs() < 1e-4 && (b.head.z - mid.z).abs() < 0.06, "bone {}", c.bone);
            }
        }
    }

    /// The bake makes the ears thin; here they keep their shape and only follow the bones differently.
    #[test]
    fn thin_ears_stay_thin() {
        let mut m = CatMesh::from_bin(crate::CAT_BIN).unwrap(); let l = crate::landmarks(&m); let once = m.lods[0].pos.clone(); m.steady_ears(&l);
        let most = once.iter().zip(&m.lods[0].pos).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
        assert!(m.lods[0].pos.iter().all(|p| p.is_finite()) && most < 0.0015, "moved {most}");
        assert!(m.lods.iter().all(|l| l.sw.iter().all(|w| (250..=260).contains(&w.iter().map(|&x| x as u32).sum::<u32>()))));
    }

    /// Nothing of a posed animal sticks out of the box that decides whether it is drawn.
    #[test]
    fn bounds_hold_every_pose() {
        use crate::{Body, Cat, DogShape, Shape}; use catbody::{CatRig, demo};
        let cat = CatMesh::from_bin(crate::CAT_BIN).unwrap(); let dog = CatMesh::from_bin(crate::DOG_BIN).unwrap();
        let bodies = [Body::Cat(Shape::default()), Body::Cat(Shape { age: 0.0, build: 0.0 }), Body::Dog(DogShape::terrier()), Body::Dog(DogShape::mongrel()), Body::Dog(DogShape::guard())];
        for body in bodies { for name in ["stand", "gallop", "sit", "sleep", "bow", "rear", "leap", "swipe", "hiss"] {
            let (mut rig, m) = match body { Body::Cat(s) => { let mut r = CatRig::new(s, 1); r.scale = s.size(); (r, &cat) } Body::Dog(d) => (CatRig::new_dog(d, 1), &dog) };
            for i in 0..150 {
                let t = i as f32 / 60.0;
                if let (true, Some(s)) = (body.is_dog(), demo::dogs::scene(name)) { let (p, d) = (s.pose)(t); rig.dog = d; rig.update(&p, 1.0 / 60.0, &s.ground); }
                else if let Some(s) = demo::scene(name) { rig.update(&(s.pose)(t), 1.0 / 60.0, &s.ground); } else { break; }
                if i % 30 != 0 { continue; }
                let k = Cat { frame: rig.frame.clone(), body, ..Default::default() }; let b = crate::bounds(&k); let l = &m.lods[2];
                for v in 0..l.pos.len() {
                    let p = body.morph(l.pos[v]); let mut q = Vec3::ZERO;
                    for j in 0..4 { q += Vec3::from(k.frame.joints[l.si[v][j] as usize].transform_point3a(p.into())) * (l.sw[v][j] as f32 / 255.0); }
                    let q = Vec3::from(k.frame.root.transform_vector3a(q.into()));
                    // Room is left for the hair.
                    let room = (Vec3::from(b.half_extents) - (q - Vec3::from(b.center)).abs()).min_element();
                    assert!(room > 0.02 * k.frame.root.matrix3.x_axis.length(), "{body:?} {name} {t}: vertex {v} at {q} leaves {room}");
                }
            }
        } }
    }
}
