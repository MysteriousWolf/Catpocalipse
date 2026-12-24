//! Terrain, the ground map that every shader reads, kerbs, grass patches and the pond surface.
use bevy::{asset::RenderAssetUsages, camera::primitives::Aabb, math::Vec3A, image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor}, light::NotShadowCaster, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension}};
use crate::{WorldCamera, layout::*, material::*, mesher::*, region::Regions, rng::{Rng, noise, smooth}, textures::*};

fn seg(p: Vec2, a: Vec2, b: Vec2) -> f32 { let (d, e) = (p - a, b - a); (d - e * (d.dot(e) / e.length_squared().max(1e-6)).clamp(0.0, 1.0)).length() }
/// Distance to a worn trail, rounded at the corners by sampling a spline.
fn spline(pts: &[Vec2]) -> Vec<Vec2> { let n = pts.len(); let mut o = Vec::new(); for i in 0..n - 1 { let (a, b, c, d) = (pts[i.max(1) - 1], pts[i], pts[i + 1], pts[(i + 2).min(n - 1)]); for k in 0..3 { let t = k as f32 / 3.0; o.push(0.5 * ((2.0 * b) + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)); } } o.push(pts[n - 1]); o }

/// Distance from each texel to the nearest item footprints and trails is all the ground needs to know; both are sorted into cells first.
struct Cells { n: usize, size: f32, min: Vec2, v: Vec<Vec<u32>> }
impl Cells {
    fn new(l: &Layout, size: f32) -> Self { let n = (l.size / size).ceil() as usize; Self { n, size, min: l.min, v: vec![vec![]; n * n] } }
    fn cell(&self, p: Vec2) -> (usize, usize) { let q = ((p - self.min) / self.size).floor().clamp(Vec2::ZERO, Vec2::splat(self.n as f32 - 1.0)); (q.x as usize, q.y as usize) }
    fn add(&mut self, a: Vec2, b: Vec2, id: u32) { let ((x0, y0), (x1, y1)) = (self.cell(a), self.cell(b)); for y in y0..=y1 { for x in x0..=x1 { self.v[y * self.n + x].push(id); } } }
    fn at(&self, p: Vec2) -> &[u32] { let (x, y) = self.cell(p); &self.v[y * self.n + x] }
}

/// Four layers over the layout's square:
/// 0 grass cover, grass height / 0.64 m, trodden, spare;  1 asphalt, open sky, hollows, height;  2 grass colour (square root);  3 height of cover / 16 m, -, setts, slabs
pub fn map(l: &Layout, regions: &Regions, res: usize) -> Image {
    use catsim::town::{BlockKind, Cover}; use ItemKind::*;
    let step = l.size / res as f32; let mut near = Cells::new(l, 2.0); let mut rects = Cells::new(l, 2.0); let mut worn = Cells::new(l, 2.0);
    for (i, it) in l.items.iter().enumerate() { if matches!(it.kind, Trellis | Drainpipe | Bough | Pond | Ac | Balcony | Escape | Lamp) || it.y > 2.6 { continue; } let r = Vec2::new(it.w, it.d).length() * 0.5 + match it.kind { Tree => 3.4, House | Extension | Shop | Flats | Fence | Wall | Hedge | Picket | Shed => 1.5, _ => 0.4 }; near.add(it.xz() - r, it.xz() + r, i as u32); }
    for (i, (a, b, _)) in l.paving.iter().enumerate() { rects.add(*a - 0.5, *b + 0.5, i as u32); }
    let mut legs: Vec<(Vec2, Vec2)> = Vec::new(); for t in &l.trails { if t.len() < 2 { continue; } let t: Vec<Vec2> = t.iter().enumerate().filter(|(i, _)| i % 2 == 0 || *i == t.len() - 1).map(|x| *x.1).collect(); if t.len() < 2 { continue; } let s = spline(&t); for k in s.windows(2) { let (a, b) = (k[0], k[1]); if a.distance_squared(b) < 1e-6 || worn.at(a).iter().any(|i| seg(a, legs[*i as usize].0, legs[*i as usize].1) < 0.12 && seg(b, legs[*i as usize].0, legs[*i as usize].1) < 0.12) { continue; } worn.add(a.min(b) - 0.8, a.max(b) + 0.8, legs.len() as u32); legs.push((a, b)); } }
    
    let ponds: Vec<&Item> = l.ponds().collect(); let u = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; let layer = res * res * 4;
    // The district's colours change slowly, the town's cover comes in half-metre cells: read both on a coarse grid.
    let looks: Vec<(f32, f32, Vec3)> = { let n = res / 32 + 1; (0..n * n).map(|i| { let q = regions.at(l.min + Vec2::new((i % n) as f32, (i / n) as f32) * 32.0 * step); (q.lawn, q.rough_grass, q.grass) }).collect() }; let ln = res / 32 + 1;
    let kinds = |p: Vec2| -> [f32; 5] { // tall, setts, asphalt, soil, gravel
        let c = l.town.footing(f64::from(p.x), f64::from(p.y)).cover; let b = l.town.block_at(f64::from(p.x), f64::from(p.y)).map(|b| b.kind); let mut o = [0.0; 5]; match c { Cover::TallGrass => o[0] = 1.0, Cover::Paving if b == Some(BlockKind::Flats) => o[2] = 1.0, Cover::Paving => o[1] = 1.0, Cover::Soil => o[3] = 1.0, Cover::Gravel => o[4] = 1.0, _ => {} } o
    };
    let texel = |x: usize, y: usize| -> [[u8; 4]; 4] {
        let p = l.min + (Vec2::new(x as f32, y as f32) + 0.5) * step; let (lawn, rough, tint) = looks[(y / 32) * ln + x / 32]; let road = l.road(p); let in_town = l.town.block_at(f64::from(p.x), f64::from(p.y)).is_some() || road < 5.0;
        let (mut ao, mut edge, mut cover, mut shade, mut wear) = (1.0f32, 9.0f32, 0.0f32, 1.0f32, 0.0f32); let mut inside = false;
        for &i in near.at(p) {
            let it = &l.items[i as usize]; let dist = it.distance(p);
            match it.kind {
                Porch | Awning | Table | Stall | Gazebo => { if dist < 0.0 { cover = cover.max((it.y + it.h * 0.9) / 16.0); ao *= 0.72; } }
                Tree => { let r = 2.3 * it.h / 4.0; shade *= 1.0 - 0.40 * smooth(r * 1.2, r * 0.2, dist); wear = wear.max(0.55 * smooth(0.45, 0.0, dist)); edge = edge.min(dist + 0.05); ao *= 1.0 - 0.45 * smooth(0.35, 0.0, dist); }
                Bush => { shade *= 1.0 - 0.55 * smooth(0.35, -0.25, dist); edge = edge.min(dist.abs() + 0.05); }
                Car => { ao *= 1.0 - 0.78 * smooth(0.18, -0.35, dist); if dist < -0.1 { cover = cover.max(0.03); } }
                _ => {
                    let hh = (it.h * 0.55).min(1.5); ao = ao.min(1.0 - 0.72 * (-(dist.max(0.0) / (0.07 + hh * 0.20))).exp()) * (1.0 - 0.12 * (-(dist.max(0.0) / 0.5)).exp()); if matches!(it.kind, House | Fence | Wall | Hedge | Picket | Shed | Extension | Greenhouse | Planter) { edge = edge.min(dist.max(0.0)); }
                    if matches!(it.kind, House | Extension | Shed | Shop | Flats | Greenhouse) { if dist < 0.28 { cover = cover.max(it.h / 16.0); } inside |= dist < -0.12; }
                }
            }
        }
        let n = noise(p.x * 0.8, p.y * 0.8); let n2 = noise(p.x * 3.1 + 9.0, p.y * 3.1); let mut asphalt = smooth(3.22 + step * 0.5, 3.22 - step * 0.5, road); let (mut slabs, mut setts) = (if in_town { smooth(5.05, 4.98, road) * (1.0 - asphalt) } else { 0.0 }, 0.0f32); let (mut tall, mut dirt, mut gravel) = (0.0f32, 0.0f32, 0.0f32);
        if road > 4.9 { let q = p + (Vec2::new(n, noise(p.x * 0.9 + 31.0, p.y * 0.9)) - 0.5) * 0.7; for o in [Vec2::new(-0.22, -0.22), Vec2::new(0.22, -0.22), Vec2::new(-0.22, 0.22), Vec2::new(0.22, 0.22)] { let k = kinds(q + o); dirt += k[3] * 0.25; gravel += k[4] * 0.25; } for i in 0..12 { let a = i as f32 * 2.4; tall += kinds(q + Vec2::from_angle(a) * 0.85 * ((i as f32 + 0.5) / 12.0).sqrt())[0] / 12.0; } tall = smooth(0.05, 0.95, tall); let k = kinds(p); setts = k[1]; asphalt = asphalt.max(k[2]); }
        for &i in rects.at(p) { let (a, b, k) = &l.paving[i as usize]; let e = (*a - p).max(p - *b); let s = e.max(Vec2::ZERO).length() + e.max_element().min(0.0); let v = smooth(step * 0.6, -step * 0.6, s); match k { Paving::Slabs => slabs = slabs.max(v), Paving::Setts => setts = setts.max(v) } edge = edge.min(s.abs() * 1.3 + 0.03); }
        setts *= 1.0 - slabs; asphalt *= 1.0 - slabs; let hard = asphalt.max(slabs).max(setts); let mut trail = 9.0f32; for &i in worn.at(p) { let (a, b) = legs[i as usize]; trail = trail.min(seg(p, a, b)); }
        // Bare in the middle where paws land, thin at the sides, and tall grass leaning over the edge.
        wear = wear.max(smooth(0.48, 0.06, trail + (n2 - 0.5) * 0.14)); wear = wear.max(smooth(0.80, 0.95, n * 0.7 + n2 * 0.35) * 0.45).max(dirt).max(gravel * 0.9);
        let pond = l.pond_depth(p); let shore = ponds.iter().map(|i| { let q = i.local(p) / Vec2::new(i.w, i.d) * 2.0; (q.length() - 0.9) * 3.6 }).fold(9.0, f32::min);
        let mut gh = lawn * (0.75 + 0.6 * n) + (rough - lawn) * (smooth(0.34, 0.02, edge) * (0.45 + 0.75 * n2) + tall * (0.26 + 0.30 * n2)).min(1.0); gh += 0.24 * smooth(0.9, 0.1, shore) * (0.4 + n2); let near_path = trail + (n2 - 0.5) * 0.16; gh = gh.min(0.045 + lawn * 0.4 + 0.75 * (near_path - 0.10).max(0.0).powf(1.25)); gh = gh.max(0.012);
        let mut cov = (1.0 - hard) * (1.0 - 0.97 * smooth(0.18, 0.88, wear)) * (0.80 + 0.35 * n2) * (0.55 + 0.45 * shade) * (1.0 - 0.8 * gravel); if pond > 0.05 || inside || hard > 0.5 { cov = 0.0; }
        let hollow = (0.30 + 0.55 * noise(p.x * 0.55 + 40.0, p.y * 0.55) + 0.25 * noise(p.x * 1.9, p.y * 1.9 + 7.0) + 0.25 * smooth(0.3, 0.1, trail) + asphalt * 0.22 * smooth(0.7, 0.05, (road - 3.2).abs())).min(1.0);
        let t = (tint * (0.86 + 0.3 * n) * Vec3::new(1.0 + 0.18 * (n2 - 0.4) + 0.20 * tall, 1.0 + 0.05 * tall, 1.0)).map(|v| v.max(0.0).sqrt()); 
        [[u(cov), u(gh / 0.64), u(wear), 255], [u(asphalt), u((ao * shade).max(0.32)), u(hollow), ((l.height(p) + 1.0) / 0.02).round().clamp(0.0, 255.0) as u8], [u(t.x), u(t.y), u(t.z), 255], [u(cover), 0, u(setts), u(slabs)]]
    };
    let rows = |y0: usize, y1: usize| -> Vec<[[u8; 4]; 4]> { (y0..y1).flat_map(|y| (0..res).map(move |x| (x, y))).map(|(x, y)| texel(x, y)).collect() };
    // Browsers have no threads for us; there the map is made in one go.
    let n = if cfg!(target_arch = "wasm32") { 1 } else { std::thread::available_parallelism().map_or(1, usize::from).min(16) }; let part = res.div_ceil(n * 4); let next = std::sync::atomic::AtomicUsize::new(0); let done = std::sync::Mutex::new(Vec::new());
    let work = || loop { let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if k * part >= res { break; } let v = rows(k * part, ((k + 1) * part).min(res)); done.lock().unwrap().push((k * part, v)); };
    if n == 1 { work() } else { std::thread::scope(|s| for _ in 0..n { s.spawn(work); }) }
    let mut d = vec![0u8; layer * 4]; for (y0, v) in done.into_inner().unwrap() { for (i, t) in v.iter().enumerate() { let o = (y0 * res + i) * 4; for k in 0..4 { d[k * layer + o..k * layer + o + 4].copy_from_slice(&t[k]); } } }
    let mut i = Image::new(Extent3d { width: res as u32, height: res as u32, depth_or_array_layers: 4 }, TextureDimension::D2, d, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::ClampToEdge, address_mode_v: ImageAddressMode::ClampToEdge, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, ..default() }); i.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() }); i
}

/// Grid lines along one axis: closer over ponds and hills, exactly on the kerbs, and running out to the horizon.
fn lines(l: &Layout, axis: usize) -> Vec<f32> {
    let (a, b) = (l.min[axis], l.min[axis] + l.size); let mut v = vec![a - 380.0, a - 60.0]; let mut x = a; while x < b + 1e-3 { v.push(x); let fine = l.ponds().any(|p| { let (c, h) = if axis == 0 { (p.x, p.w) } else { (p.z, p.d) }; (x - c).abs() < h * 0.5 + 0.3 }); x += if fine { 0.18 } else { 0.9 }; } v.extend([b + 60.0, b + 380.0]);
    let e = if axis == 0 { l.town.grid.edge_x() } else { l.town.grid.edge_z() } as f32; let n = if axis == 0 { l.town.grid.columns } else { l.town.grid.rows }; for k in 0..=n { let c = k as f32 * catsim::town::PITCH as f32 - e; for q in [c - 3.25, c - 3.15, c + 3.15, c + 3.25] { v.retain(|x| (x - q).abs() > 0.09 || (x - q).abs() < 1e-4); v.push(q); } } v.sort_by(f32::total_cmp); v
}
pub fn terrain(l: &Layout) -> Vec<Mesh> {
    let (xs, zs) = (lines(l, 0), lines(l, 1)); let mut out = Vec::new(); let k = 40;
    for zi in (0..zs.len() - 1).step_by(k) { for xi in (0..xs.len() - 1).step_by(k) {
        let (xe, ze) = ((xi + k).min(xs.len() - 1), (zi + k).min(zs.len() - 1)); let mut b = Builder::new(); let w = (xe - xi + 1) as u32; let end = l.min + l.size;
        for z in &zs[zi..=ze] { for x in &xs[xi..=xe] { let p = Vec2::new(*x, *z); let h = |q: Vec2| l.height(q.clamp(l.min, end)); let e = 0.06; let kerb = l.road(p) < 3.5; let n = if kerb { Vec3::Y } else { Vec3::new(h(p - Vec2::X * e) - h(p + Vec2::X * e), 2.0 * e, h(p - Vec2::Y * e) - h(p + Vec2::Y * e)) }; b.vertex(V { p: Vec3::new(p.x, h(p), p.y), n, uv: p }, Vec2::ZERO, Vec4::ONE); } }
        for z in 0..(ze - zi) as u32 { for x in 0..w - 1 { let a = z * w + x; b.idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]); } } out.push(b.build());
    } } out
}
/// Kerb stones along every road, each laid a little differently.
pub fn kerbs(l: &Layout) -> Vec<Mesh> {
    let mut r = Rng::new(77); let g = &l.town.grid; let pitch = catsim::town::PITCH as f32; let mut out = Vec::new(); let len = pitch - 6.4;
    for row in 0..g.rows { for col in 0..g.columns { let (cx, cz) = g.centre(col, row); let mut b = Builder::new(); for side in 0..4 { b.moved(Vec3::new(cx as f32, 0.0, cz as f32), side as f32 * std::f32::consts::FRAC_PI_2, |b| { let n = (len / 0.915) as i32; let s = len / n as f32; for i in 0..n { let m = Mat::new(PLASTER, rgb(0xb4ada0) * r.range(0.72, 1.0), r.range(0.05, 0.35)); let p = Vec3::new(-len * 0.5 + (i as f32 + 0.5) * s, r.range(-0.004, 0.004), len * 0.5 - 0.02); b.moved(p, r.range(-0.006, 0.006), |b| b.cuboid_uv(Vec3::new(-s * 0.5 + 0.003, -0.2, -0.065), Vec3::new(s * 0.5 - 0.003, 0.008, 0.065), 0.014, m, Vec2::new(i as f32 * 1.7, r.range(0.0, 9.0)))); if r.chance(0.55) { let y = r.range(-0.1, -0.02); b.moved(p + Vec3::X * s * 0.5, 0.0, |b| b.cuboid(Vec3::new(-0.007, -0.2, -0.05), Vec3::new(0.007, y, 0.063), 0.004, Mat::new(MOSS, Vec3::new(0.40, 0.46, 0.30), 0.0))); } } }); } out.push(b.build()); } } out
}

/// One square of grass, blade by blade in tufts. The vertex shader places, bends and fades the blades.
fn patch(size: f32, density: f32, rows: usize, fade: Vec2, wide: f32, seed: u32) -> Mesh {
    let mut r = Rng::new(seed); let mut b = Builder::new(); let ts: &[f32] = [&[0.0, 1.0][..], &[0.0, 0.55, 1.0], &[0.0, 0.32, 0.6, 0.83, 1.0]][rows.min(3) - 1]; let k = ts.len(); let per = [3, 5, 8][rows.min(3) - 1]; let n = (size * size * density) as usize / per;
    for _ in 0..n {
        let at = Vec2::new(r.range(-0.5, 0.5), r.range(-0.5, 0.5)) * size; let (tall, hue, keep, spread) = (r.range(0.55, 1.0), r.next(), r.next(), r.range(0.012, 0.050));
        for i in 0..per {
            // Outer blades of a tuft lean out and are shorter, inner ones stand up.
            let out = (i as f32 + r.next()) / per as f32; let a = i as f32 * 2.4 + r.range(-0.5, 0.5); let d = Vec2::from_angle(a); let q = at + d * spread * out.sqrt(); let hh = tall * r.range(0.62, 1.08) * (1.0 - 0.30 * out); let lean = 0.16 + 0.95 * out * r.range(0.5, 1.2); let twist = r.range(-0.5, 0.5); let side = Vec2::from_angle(a + twist); let side = Vec2::new(side.y, -side.x);
            let wide = wide * r.range(0.65, 1.3); let col = Vec4::new((hue * 0.7 + r.next() * 0.3).clamp(0.0, 1.0), r.next(), fade.x, fade.y); let rnd = (keep * 0.75 + r.next() * 0.25).clamp(0.0, 1.0); let base = b.pos.len() as u32;
            for (i, t) in ts.iter().enumerate() { let ends: &[f32] = if i == k - 1 { &[0.0] } else { &[-1.0, 1.0] }; for e in ends { b.vertex(V { p: Vec3::new(q.x, *t, q.y), n: Vec3::new(side.x, side.y, 1e-6), uv: Vec2::new(e * wide, hh) }, Vec2::new(lean, rnd), col); } }
            for i in 0..k as u32 - 1 { let o = base + i * 2; b.tri(o, o + 1, o + 2); if i as usize != k - 2 { b.tri(o + 1, o + 3, o + 2); } }
        }
    } b.build()
}
#[derive(Component)] pub struct GrassPatch { ring: usize, slot: IVec2 }
struct Ring { size: f32, near: f32, far: f32 }
const RINGS: [Ring; 3] = [Ring { size: 1.0, near: 0.0, far: 3.4 }, Ring { size: 2.0, near: 3.0, far: 11.5 }, Ring { size: 4.0, near: 10.0, far: 34.0 }];
fn reach(i: usize) -> i32 { (RINGS[i].far / RINGS[i].size).ceil() as i32 }
pub fn spawn_grass(c: &mut Commands, me: &mut Assets<Mesh>, mat: Handle<SurfaceMaterial>, quality: u8) {
    let dens = [[1000.0, 230.0, 0.0], [2900.0, 620.0, 90.0], [5200.0, 1100.0, 190.0]][quality.min(2) as usize];
    for (i, ring) in RINGS.iter().enumerate() {
        if dens[i] <= 0.0 { continue; } let k = reach(i); let m: Vec<Handle<Mesh>> = (0..3).map(|s| me.add(patch(ring.size, dens[i], 3 - i, Vec2::new(ring.near, ring.far), [1.0, 1.35, 2.0][i], 100 + s + i as u32 * 10))).collect();
        for y in -k..=k { for x in -k..=k { let d = Vec2::new(x as f32, y as f32).length() * ring.size; if d - ring.size > ring.far || d + ring.size * 1.3 < ring.near { continue; } c.spawn((GrassPatch { ring: i, slot: IVec2::new(x, y) }, Mesh3d(m[((x * 7 + y * 13).rem_euclid(3)) as usize].clone()), MeshMaterial3d(mat.clone()), NotShadowCaster, Aabb { center: Vec3A::new(0.0, 1.0, 0.0), half_extents: Vec3A::new(ring.size * 0.75, 1.9, ring.size * 0.75) }, Transform::from_xyz(0.0, -99.0, 0.0))); } }
    }
}
/// Keeps the rings of patches around the camera. Each patch snaps to its world cell, so blades never slide.
pub fn follow_grass(cam: Query<&GlobalTransform, With<WorldCamera>>, mut q: Query<(&GrassPatch, &mut Transform)>) {
    let Some(p) = cam.iter().next().map(|t| t.translation()) else { return };
    for (g, mut t) in &mut q { let s = RINGS[g.ring].size; let c = (Vec2::new(p.x, p.z) / s).round().as_ivec2() + g.slot; let pos = Vec3::new(c.x as f32 * s, 0.0, c.y as f32 * s); if t.translation != pos { t.translation = pos; t.rotation = Quat::from_rotation_y((c.x * 3 + c.y * 5).rem_euclid(4) as f32 * std::f32::consts::FRAC_PI_2); } }
}
/// A pond surface: a disc whose first colour slot carries the depth below it.
pub fn water(l: &Layout, i: &Item) -> Mesh {
    let mut b = Builder::new(); let n = 72; let rings = 14; let y = WATER_Y; for r in 0..=rings { for k in 0..=n { let a = k as f32 / n as f32 * std::f32::consts::TAU; let f = 1.02 * (r as f32 / rings as f32).powf(0.6); let p = i.world(Vec2::new(a.cos() * i.w, a.sin() * i.d) * 0.5 * f); b.vertex(V { p: Vec3::new(p.x, y, p.y), n: Vec3::Y, uv: p }, Vec2::ZERO, Vec4::new(y - l.height(p), 0.0, 0.0, 1.0)); } }
    for r in 0..rings as u32 { for k in 0..n as u32 { let (a, w) = (r * (n as u32 + 1) + k, n as u32 + 1); b.idx.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]); } } b.build()
}
pub const WATER_Y: f32 = -0.13;
