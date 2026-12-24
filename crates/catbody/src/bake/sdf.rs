//! Signed distance primitives and a narrow-band surface-nets mesher.
use glam::{Vec3, vec3};
use std::sync::Arc;

pub type Influence = Vec<(usize, f32)>;
type Dist = Arc<dyn Fn(Vec3) -> f32 + Send + Sync>;
pub type BoneFn = Arc<dyn Fn(Vec3) -> Influence + Send + Sync>;
#[derive(Clone)]
pub struct Prim {
    pub d: Dist,
    /// Bounding sphere, for culling.
    pub c: Vec3,
    pub r: f32,
    /// Blend radius.
    pub k: f32,
    /// Carve instead of add.
    pub sub: bool,
    pub bone: BoneFn,
}
impl Prim {
    pub fn carve(mut self) -> Self { self.sub = true; self }
    /// Uniformly scales a primitive about a point.
    pub fn scaled(self, o: Vec3, s: f32) -> Self {
        let (d, bone) = (self.d, self.bone);
        Prim { c: o + (self.c - o) * s, r: self.r * s, k: self.k * s, sub: self.sub, d: Arc::new(move |p| s * d(o + (p - o) / s)), bone: Arc::new(move |p| bone(o + (p - o) / s)) }
    }
}
pub fn cone(a: Vec3, b: Vec3, ra: f32, rb: f32, k: f32, bone: &BoneFn) -> Prim {
    let (d, l2) = (b - a, a.distance_squared(b));
    Prim { k, sub: false, bone: bone.clone(), c: (a + b) * 0.5, r: l2.sqrt() * 0.5 + ra.max(rb), d: Arc::new(move |p| { let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0); (p - a - d * t).length() - (ra + (rb - ra) * t) }) }
}
/// Ellipsoid whose local Z runs along `dir`, with local Y as close to up as possible.
pub fn ell_dir(c: Vec3, r: Vec3, k: f32, bone: &BoneFn, dir: Vec3) -> Prim {
    let f = dir.normalize();
    let s = (if f.y.abs() > 0.98 { Vec3::Z } else { Vec3::Y }).cross(f).normalize();
    let u = f.cross(s);
    Prim { k, sub: false, bone: bone.clone(), c, r: r.max_element(), d: Arc::new(move |p| {
        let q = p - c; let q = vec3(q.dot(s), q.dot(u), q.dot(f));
        let (k0, k1) = ((q / r).length(), (q / (r * r)).length());
        if k1 < 1e-9 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
    }) }
}
pub fn ell(c: Vec3, r: Vec3, k: f32, bone: &BoneFn) -> Prim { ell_dir(c, r, k, bone, Vec3::Z) }

fn smin(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.min(b) - h * h * k * 0.25 }
pub fn evaluate(prims: &[&Prim], p: Vec3) -> f32 {
    let mut d = 1.0f32;
    for q in prims.iter().filter(|q| !q.sub) { d = smin(d, (q.d)(p), q.k); }
    for q in prims.iter().filter(|q| q.sub) { d = -smin(-d, (q.d)(p), q.k); }
    d
}
pub fn near(prims: &[Prim], c: Vec3, pad: f32) -> Vec<&Prim> { prims.iter().filter(|p| c.distance(p.c) - p.r < pad + p.k + 0.012).collect() }

/// Runs `f` over 0..n on all cores and keeps the order.
pub fn par<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut parts: Vec<(usize, Vec<T>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads).map(|_| s.spawn(|| {
            let mut out = Vec::new();
            loop {
                let a = next.fetch_add(64, std::sync::atomic::Ordering::Relaxed);
                if a >= n { return out; }
                out.push((a, (a..(a + 64).min(n)).map(&f).collect::<Vec<T>>()));
            }
        })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    parts.sort_by_key(|p| p.0);
    parts.into_iter().flat_map(|p| p.1).collect()
}

#[derive(Default)]
pub struct Mesh { pub pos: Vec<Vec3>, pub nrm: Vec<Vec3>, pub idx: Vec<u32> }

pub fn mesh(prims: &[Prim], min: Vec3, max: Vec3, cell: f32) -> Mesh {
    const B: usize = 8;
    let nb = [0, 1, 2].map(|i| ((max[i] - min[i]) / (cell * B as f32)).ceil() as usize);
    let n = nb.map(|n| n * B + 1);
    let at = |i: usize, j: usize, k: usize| i + n[0] * (j + n[1] * k);
    let half = cell * B as f32 * 0.5;
    let blocks = par(nb[0] * nb[1] * nb[2], |b| {
        let b = [b % nb[0], b / nb[0] % nb[1], b / nb[0] / nb[1]];
        let o = min + vec3(b[0] as f32, b[1] as f32, b[2] as f32) * (B as f32 * cell);
        let loc = near(prims, o + half, half * 1.74);
        if loc.iter().all(|p| p.sub) { return None; }
        let mut v = Vec::with_capacity((B + 1).pow(3));
        for k in 0..=B { for j in 0..=B { for i in 0..=B { v.push(evaluate(&loc, o + vec3(i as f32, j as f32, k as f32) * cell)); } } }
        Some((b, v))
    });
    let mut field = vec![1.0f32; n[0] * n[1] * n[2]];
    for (b, v) in blocks.into_iter().flatten() {
        let mut it = v.into_iter();
        for k in 0..=B { for j in 0..=B { for i in 0..=B { field[at(b[0] * B + i, b[1] * B + j, b[2] * B + k)] = it.next().unwrap(); } } }
    }
    let mut vid = vec![u32::MAX; field.len()];
    let mut m = Mesh::default();
    const E: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    let corner = |c: usize| [c & 1, c >> 1 & 1, c >> 2 & 1];
    for k in 0..n[2] - 1 { for j in 0..n[1] - 1 { for i in 0..n[0] - 1 {
        let v: [f32; 8] = std::array::from_fn(|c| { let o = corner(c); field[at(i + o[0], j + o[1], k + o[2])] });
        let inside = v.iter().filter(|v| **v < 0.0).count();
        if inside == 0 || inside == 8 { continue; }
        let (mut p, mut q) = (Vec3::ZERO, 0.0);
        for (a, b) in E { if (v[a] < 0.0) != (v[b] < 0.0) {
            let f = |c: usize| { let o = corner(c); vec3(o[0] as f32, o[1] as f32, o[2] as f32) };
            p += f(a).lerp(f(b), v[a] / (v[a] - v[b])); q += 1.0;
        } }
        vid[at(i, j, k)] = m.pos.len() as u32;
        m.pos.push(min + (vec3(i as f32, j as f32, k as f32) + p / q) * cell);
    } } }
    let mut quad = |q: [u32; 4], flip: bool| {
        if q.contains(&u32::MAX) { return; }
        let [a, b, c, d] = q;
        m.idx.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
    };
    for k in 1..n[2] - 1 { for j in 1..n[1] - 1 { for i in 1..n[0] - 1 {
        let s = field[at(i, j, k)] < 0.0;
        if s != (field[at(i + 1, j, k)] < 0.0) { quad([vid[at(i, j - 1, k - 1)], vid[at(i, j, k - 1)], vid[at(i, j, k)], vid[at(i, j - 1, k)]], !s); }
        if s != (field[at(i, j + 1, k)] < 0.0) { quad([vid[at(i - 1, j, k - 1)], vid[at(i - 1, j, k)], vid[at(i, j, k)], vid[at(i, j, k - 1)]], !s); }
        if s != (field[at(i, j, k + 1)] < 0.0) { quad([vid[at(i - 1, j - 1, k)], vid[at(i, j - 1, k)], vid[at(i, j, k)], vid[at(i - 1, j, k)]], !s); }
    } } }
    let e = cell * 0.7;
    m.nrm = par(m.pos.len(), |i| {
        let p = m.pos[i]; let loc = near(prims, p, 0.004);
        let g = |a: Vec3| evaluate(&loc, p + a * e) - evaluate(&loc, p - a * e);
        vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Y)
    });
    m
}
