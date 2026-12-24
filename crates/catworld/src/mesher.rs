//! Collects triangles for the surface shader. Texture coordinates are always in metres.
use bevy::{asset::RenderAssetUsages, math::Affine3A, mesh::{Indices, PrimitiveTopology}, prelude::*};

#[derive(Clone, Copy)]
pub struct V { pub p: Vec3, pub n: Vec3, pub uv: Vec2 }

/// What a face is made of: layer, tint (the colour you want to see for neutral layers), wear 0..1 and baked occlusion.
#[derive(Clone, Copy, Debug)]
pub struct Mat { pub layer: u32, pub tint: Vec3, pub wear: f32, pub ao: f32 }
impl Mat {
    pub fn new(layer: u32, tint: Vec3, wear: f32) -> Self { Self { layer, tint, wear, ao: 1.0 } }
    pub fn ao(self, ao: f32) -> Self { Self { ao: self.ao * ao, ..self } }
    pub fn wear(self, wear: f32) -> Self { Self { wear, ..self } }
}
pub fn rgb(h: u32) -> Vec3 { let c = Color::srgb_u8((h >> 16) as u8, (h >> 8) as u8, h as u8).to_linear(); Vec3::new(c.red, c.green, c.blue) }

#[derive(Default, Clone)]
pub struct Builder { pub pos: Vec<[f32; 3]>, nrm: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, uvb: Vec<[f32; 2]>, col: Vec<[f32; 4]>, pub idx: Vec<u32>, pub at: Affine3A }
impl Builder {
    pub fn new() -> Self { Self::default() }
    pub fn is_empty(&self) -> bool { self.idx.is_empty() }
    pub fn vertex(&mut self, v: V, b: Vec2, c: Vec4) -> u32 {
        let p = self.at.transform_point3(v.p); let n = self.at.transform_vector3(v.n).normalize_or(Vec3::Y);
        self.pos.push(p.into()); self.nrm.push(n.into()); self.uv.push(v.uv.into()); self.uvb.push(b.into()); self.col.push(c.into()); self.pos.len() as u32 - 1
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) { self.idx.extend([a, b, c]); }
    /// Runs `f` with an extra local transform.
    pub fn with<R>(&mut self, t: Affine3A, f: impl FnOnce(&mut Self) -> R) -> R { let o = self.at; self.at = o * t; let r = f(self); self.at = o; r }
    pub fn moved<R>(&mut self, p: Vec3, yaw: f32, f: impl FnOnce(&mut Self) -> R) -> R { self.with(Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), p), f) }

    /// Four corners counter-clockwise seen from outside, with their texture coordinates and occlusion.
    pub fn quad_ao(&mut self, p: [Vec3; 4], uv: [Vec2; 4], m: Mat, ao: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or((p[2] - p[1]).cross(p[0] - p[1]).normalize_or(Vec3::Y)); let b = Vec2::new(m.layer as f32, m.wear);
        let i: [u32; 4] = std::array::from_fn(|k| self.vertex(V { p: p[k], n, uv: uv[k] }, b, m.tint.extend(m.ao * ao[k]))); self.idx.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    pub fn quad(&mut self, p: [Vec3; 4], uv: [Vec2; 4], m: Mat) { self.quad_ao(p, uv, m, [1.0; 4]); }
    /// A quad whose texture runs along its first edge, starting at `o` metres.
    pub fn face(&mut self, p: [Vec3; 4], o: Vec2, m: Mat) {
        let e = p[1] - p[0]; let x = e.normalize_or(Vec3::X); let n = e.cross(p[3] - p[0]).normalize_or(Vec3::Y); let y = n.cross(x);
        let uv = p.map(|q| { let d = q - p[0]; o + Vec2::new(d.dot(x), -d.dot(y)) }); self.quad(p, uv, m);
    }
    /// A box from `a` to `b`. Grain runs along the longest side; `bevel` cuts the edges and wears them.
    pub fn cuboid(&mut self, a: Vec3, b: Vec3, bevel: f32, m: Mat) { self.cuboid_uv(a, b, bevel, m, Vec2::new(a.x * 3.7 + a.z * 5.3 + a.y, a.z * 7.9 + a.x * 2.3)); }
    pub fn cuboid_uv(&mut self, a: Vec3, b: Vec3, bevel: f32, m: Mat, o: Vec2) {
        let s = b - a; let c = (a + b) * 0.5; let h = s * 0.5; let e = bevel.min(h.min_element() * 0.6); let long = if s.x >= s.y && s.x >= s.z { 0 } else if s.y >= s.z { 1 } else { 2 };
        for ax in 0..3 { for sg in [1.0f32, -1.0] {
            let mut n = Vec3::ZERO; n[ax] = sg; let (mut u, mut v) = ((ax + 1) % 3, (ax + 2) % 3); if v == long { std::mem::swap(&mut u, &mut v); }
            let mut uu = Vec3::ZERO; uu[u] = 1.0; let mut vv = n.cross(uu); if vv[v] == 0.0 { vv = Vec3::ZERO; vv[v] = 1.0; }
            let (hu, hv) = (h[u] - e, h[v] - e); let q = |i: f32, j: f32| c + n * h[ax] + uu * hu * i + vv * hv * j;
            self.face([q(-1.0, -1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)], o + Vec2::new(ax as f32 * 0.37, ax as f32 * 0.21 + if sg > 0.0 { 0.0 } else { 0.13 }), m);
        } }
        if e <= 0.0 { return; }
        let w = Mat { wear: (m.wear + 0.35).min(1.0), ..m };
        for ax in 0..3 { let (u, v) = ((ax + 1) % 3, (ax + 2) % 3); for su in [1.0f32, -1.0] { for sv in [1.0f32, -1.0] {
            let mk = |i: f32, du: f32, dv: f32| { let mut p = c; p[ax] += i * (h[ax] - e); p[u] += su * (h[u] - du); p[v] += sv * (h[v] - dv); p }; let (p0, p1, p2, p3) = (mk(-1.0, 0.0, e), mk(1.0, 0.0, e), mk(1.0, e, 0.0), mk(-1.0, e, 0.0));
            let mut out = Vec3::ZERO; out[u] = su; out[v] = sv; if (p1 - p0).cross(p3 - p0).dot(out) > 0.0 { self.face([p0, p1, p2, p3], o, w) } else { self.face([p1, p0, p3, p2], o, w) }
        } } }
    }
    /// A round bar through points with a radius at each. `sides` corners; texture in metres around and along.
    pub fn tube(&mut self, pts: &[Vec3], rad: &[f32], sides: usize, m: Mat, flex: Option<&[f32]>, caps: bool) {
        if pts.len() < 2 { return; }
        let mut x = (pts[1] - pts[0]).any_orthonormal_vector(); let mut run = 0.0; let start = self.pos.len() as u32; let girth = rad[0] * std::f32::consts::TAU; let reps = (girth / 1.0).max(0.1); let k = sides as u32 + 1;
        for i in 0..pts.len() {
            let d = (pts[(i + 1).min(pts.len() - 1)] - pts[i.max(1) - 1]).normalize_or(Vec3::Y); x = (x - d * x.dot(d)).normalize_or(d.any_orthonormal_vector()); let y = d.cross(x); if i > 0 { run += pts[i].distance(pts[i - 1]); }
            for s in 0..=sides { let a = s as f32 / sides as f32; let (q, c) = (a * std::f32::consts::TAU).sin_cos(); let n = x * c + y * q; self.vertex(V { p: pts[i] + n * rad[i], n, uv: Vec2::new(a * reps, -run) }, Vec2::new(m.layer as f32, flex.map_or(m.wear, |f| f[i])), m.tint.extend(m.ao)); }
            if i > 0 { let (a, b) = (start + (i as u32 - 1) * k, start + i as u32 * k); for s in 0..sides as u32 { self.idx.extend([a + s, a + s + 1, b + s + 1, a + s, b + s + 1, b + s]); } }
        }
        if caps { for (i, sg) in [(0, -1.0), (pts.len() - 1, 1.0f32)] {
            let d = if i == 0 { pts[1] - pts[0] } else { pts[i] - pts[i - 1] }.normalize_or(Vec3::Y) * sg; let q = d.any_orthonormal_vector(); let r = d.cross(q); let b = Vec2::new(m.layer as f32, flex.map_or(m.wear, |f| f[i])); let col = m.tint.extend(m.ao);
            let c = self.vertex(V { p: pts[i], n: d, uv: Vec2::ZERO }, b, col); let f = self.pos.len() as u32; for s in 0..=sides { let a = s as f32 / sides as f32 * std::f32::consts::TAU; let e = q * a.cos() + r * a.sin(); self.vertex(V { p: pts[i] + e * rad[i], n: d, uv: Vec2::new(a.cos(), a.sin()) * rad[i] }, b, col); } for s in 0..sides as u32 { self.idx.extend([c, f + s, f + s + 1]); }
        } }
    }
    /// Turns a profile (radius, height) around the y axis. Winding expects the profile to run from bottom to top.
    pub fn lathe(&mut self, prof: &[Vec2], sides: usize, m: Mat) {
        let start = self.pos.len() as u32; let k = sides as u32 + 1; let mut run = 0.0;
        for i in 0..prof.len() {
            let d = (prof[(i + 1).min(prof.len() - 1)] - prof[i.max(1) - 1]).normalize_or(Vec2::Y); if i > 0 { run += prof[i].distance(prof[i - 1]); }
            for s in 0..=sides { let a = s as f32 / sides as f32 * std::f32::consts::TAU; let e = Vec3::new(a.cos(), 0.0, -a.sin()); self.vertex(V { p: e * prof[i].x + Vec3::Y * prof[i].y, n: e * d.y - Vec3::Y * d.x, uv: Vec2::new(a * prof[i].x.max(0.02), -run) }, Vec2::new(m.layer as f32, m.wear), m.tint.extend(m.ao)); }
            if i > 0 { let (a, b) = (start + (i as u32 - 1) * k, start + i as u32 * k); for s in 0..sides as u32 { self.idx.extend([a + s, a + s + 1, b + s + 1, a + s, b + s + 1, b + s]); } }
        }
    }
    /// A leaf card: `base` is where the twig is attached, `up` its length direction, `side` half its width. `cell` picks one of four pictures.
    #[allow(clippy::too_many_arguments)]
    pub fn card(&mut self, base: Vec3, up: Vec3, side: Vec3, normal: Vec3, layer: u32, cell: u32, tint: Vec3, ao: f32, flex: f32, curl: f32) {
        let (cx, cy) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5); let b = Vec2::new(layer as f32, flex); let c = tint.extend(ao); let (e, f) = (0.004, 0.496); let out = up.cross(side).normalize_or(Vec3::Y); let out = if out.dot(normal) < 0.0 { -out } else { out };
        let row: [f32; 3] = [0.0, 0.55, 1.0]; let s = self.pos.len() as u32;
        for t in row { let bend = out * (-curl * t * t * up.length()); for x in [-1.0f32, 1.0] { let n = (normal + side.normalize_or(Vec3::X) * x * 0.35 + up.normalize_or(Vec3::Y) * curl * t).normalize_or(Vec3::Y); self.vertex(V { p: base + up * t + side * x + bend, n, uv: Vec2::new(cx + if x < 0.0 { e } else { f }, cy + f - (f - e) * t) }, b, c); } }
        self.idx.extend([s, s + 1, s + 3, s, s + 3, s + 2, s + 2, s + 3, s + 5, s + 2, s + 5, s + 4]);
    }
    /// Two triangles, for leaves seen from further away.
    #[allow(clippy::too_many_arguments)]
    pub fn flat_card(&mut self, base: Vec3, up: Vec3, side: Vec3, normal: Vec3, layer: u32, cell: u32, tint: Vec3, ao: f32, flex: f32) {
        let (cx, cy) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5); let (e, f) = (0.004, 0.496); let s = self.pos.len() as u32;
        for t in [0.0f32, 1.0] { for x in [-1.0f32, 1.0] { let n = (normal + side.normalize_or(Vec3::X) * x * 0.35).normalize_or(Vec3::Y); self.vertex(V { p: base + up * t + side * x, n, uv: Vec2::new(cx + if x < 0.0 { e } else { f }, cy + f - (f - e) * t) }, Vec2::new(layer as f32, flex), tint.extend(ao)); } }
        self.idx.extend([s, s + 1, s + 3, s, s + 3, s + 2]);
    }
    pub fn build(mut self) -> Mesh {
        if self.pos.is_empty() { self.vertex(V { p: Vec3::ZERO, n: Vec3::Y, uv: Vec2::ZERO }, Vec2::ZERO, Vec4::ZERO); self.idx.extend([0; 3]); } // an empty mesh is not allowed
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos); m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm); m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv); m.insert_attribute(Mesh::ATTRIBUTE_UV_1, self.uvb); m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col); m.insert_indices(Indices::U32(self.idx)); m
    }
}
