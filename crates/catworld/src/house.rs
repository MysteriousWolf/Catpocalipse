//! Houses put together from parts: walls with real openings, windows, doors, roofs of single tiles, gutters, chimneys.
//! Local frame: x across, y up, +z the street. Walls and roof match the simulation's boxes and gable exactly.
use bevy::{math::Affine3A, prelude::*};
use crate::{layout::*, mesher::*, region::{Profile, WallKind, pick}, rng::Rng, textures::*};

pub const RISE: f32 = 2.3;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hole { Window, Door, BackDoor }
#[derive(Clone, Copy, Debug)]
pub struct Opening { pub x0: f32, pub x1: f32, pub y0: f32, pub y1: f32, pub what: Hole, pub lit: bool }

/// Everything that makes one house different from the next, drawn from its seed and its district.
pub struct Plan { pub wall: Mat, pub brick: bool, upper: Option<Mat>, pub trim: Mat, pub door: Mat, roof: Vec3, pub stone: Mat, pub wear: f32, seed: f32, near: bool, pub bars: i32, scallop: bool }
impl Plan {
    pub fn new(seed: f32, p: &Profile, near: bool) -> (Self, Rng) {
        let mut r = Rng::new((seed * 65521.0) as u32 + 11); let wear = r.range(p.wear.0, p.wear.1); let kind = pick(&p.walls, &mut r); let any = |v: &[Vec3], r: &mut Rng| v[(r.next() * v.len() as f32) as usize % v.len()];
        let render = any(&p.render, &mut r); let brick = Mat::new(BRICK, p.brick * r.range(0.85, 1.12) * Vec3::new(1.0, r.range(0.92, 1.05), r.range(0.88, 1.05)), wear); let wall = match kind { WallKind::Brick => brick, WallKind::Render => Mat::new(PLASTER, render, wear), WallKind::WhitePaint => Mat::new(PLASTER, rgb(0xe9e6dc), wear) };
        let upper = (kind == WallKind::Brick && r.chance(0.3)).then(|| Mat::new(PLASTER, render, wear)); let trim = Mat::new(PAINT, if r.chance(0.75) { rgb(0xe8e4d8) } else { any(&p.paint, &mut r) }, (wear + r.range(-0.1, 0.25)).clamp(0.05, 1.0)); let door = Mat::new(PAINT, any(&p.paint, &mut r), (wear + r.range(-0.2, 0.15)).clamp(0.05, 1.0));
        (Self { wall, brick: kind == WallKind::Brick, upper, trim, door, roof: any(&p.roof, &mut r), stone: Mat::new(PLASTER, rgb(0xbfb5a2) * r.range(0.8, 1.05), wear), wear, seed, near, bars: r.int(0, 2), scallop: r.chance(0.35) }, r)
    }
}

/// A flat wall in the local plane z = 0 facing +z, from x = 0 to `w`, with openings cut out. `u0` continues the bond from the last wall.
pub fn wall(b: &mut Builder, w: f32, h0: f32, h1: f32, holes: &[Opening], m: Mat, u0: f32) {
    let mut xs = vec![0.0, w]; let mut ys = vec![h0, h1]; for o in holes { xs.extend([o.x0, o.x1]); ys.extend([o.y0, o.y1]); } for v in [&mut xs, &mut ys] { v.retain(|a| a.is_finite()); v.sort_by(f32::total_cmp); v.dedup_by(|a, b| (*a - *b).abs() < 1e-3); }
    ys.retain(|y| *y >= h0 && *y <= h1); let top = |x: f32, y: f32| V2(x, y);
    for j in ys.windows(2) { let mut x = 0; while x + 1 < xs.len() {
        let free = |k: usize| { let c = ((xs[k] + xs[k + 1]) * 0.5, (j[0] + j[1]) * 0.5); !holes.iter().any(|o| c.0 > o.x0 && c.0 < o.x1 && c.1 > o.y0 && c.1 < o.y1) }; if !free(x) { x += 1; continue; } let mut e = x; while e + 2 < xs.len() && free(e + 1) { e += 1; }
        let p: [V2; 4] = [top(xs[x], j[0]), top(xs[e + 1], j[0]), top(xs[e + 1], j[1]), top(xs[x], j[1])]; b.quad(std::array::from_fn(|i| Vec3::new(p[i].0, p[i].1, 0.0)), std::array::from_fn(|i| Vec2::new(u0 + p[i].0, -p[i].1)), m); x = e + 1;
    } }
}
struct V2(f32, f32);
fn glass(b: &mut Builder, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, o: Vec2, size: Vec2, seed: f32, lit: bool) {
    let c = Vec4::new(size.x, size.y, seed, if lit { 1.0 } else { 0.0 }); let i: [u32; 4] = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| b.vertex(V { p: Vec3::new(x, y, z), n: Vec3::Z, uv: Vec2::new(x, y) - o }, Vec2::new(GLASS as f32, 0.0), c)); b.idx.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
}
/// The sides of an opening, `d` deep.
fn reveal(b: &mut Builder, o: &Opening, d: f32, m: Mat, u0: f32) {
    let (a, c, e, f) = (o.x0, o.x1, o.y0, o.y1); let q = |x: f32, y: f32, z: f32| Vec3::new(x, y, z); let m = m.ao(0.72);
    b.quad([q(a, e, -d), q(a, e, 0.0), q(a, f, 0.0), q(a, f, -d)], [Vec2::new(u0 + a - d, -e), Vec2::new(u0 + a, -e), Vec2::new(u0 + a, -f), Vec2::new(u0 + a - d, -f)], m); b.quad([q(c, e, 0.0), q(c, e, -d), q(c, f, -d), q(c, f, 0.0)], [Vec2::new(u0 + c, -e), Vec2::new(u0 + c + d, -e), Vec2::new(u0 + c + d, -f), Vec2::new(u0 + c, -f)], m);
    b.quad([q(a, f, 0.0), q(c, f, 0.0), q(c, f, -d), q(a, f, -d)], [Vec2::new(u0 + a, -f), Vec2::new(u0 + c, -f), Vec2::new(u0 + c, -f - d), Vec2::new(u0 + a, -f - d)], m.ao(0.7));
}
pub fn window(b: &mut Builder, o: &Opening, pl: &Plan, m: Mat, u0: f32, r: &mut Rng) {
    let (w, h) = (o.x1 - o.x0, o.y1 - o.y0); let d = 0.105; let q = Vec3::new; reveal(b, o, d, m, u0); let bev = if pl.near { 0.004 } else { 0.0 }; let t = pl.trim;
    // Stone sill that throws the rain clear, and what carries the wall above.
    b.cuboid(q(o.x0 - 0.06, o.y0 - 0.075, -d), q(o.x1 + 0.06, o.y0, 0.055), bev * 2.0, pl.stone); if pl.brick { arch(b, o, pl, m, u0, r); } else { b.cuboid(q(o.x0 - 0.05, o.y1, -0.02), q(o.x1 + 0.05, o.y1 + 0.09, 0.022), bev * 2.0, pl.stone); }
    let (x0, x1, y0, y1, f) = (o.x0, o.x1, o.y0 + 0.002, o.y1, 0.052); let (z0, z1) = (-d, -d + 0.055);
    for (a, c) in [(q(x0, y0, z0), q(x0 + f, y1, z1)), (q(x1 - f, y0, z0), q(x1, y1, z1)), (q(x0 + f, y1 - f, z0), q(x1 - f, y1, z1)), (q(x0 + f, y0, z0), q(x1 - f, y0 + f, z1))] { b.cuboid(a, c, bev, t.ao(0.85)); }
    // Casements: two leaves with their own frames, and glazing bars in some houses.
    let leaves = if w > 0.85 { 2 } else { 1 }; let lw = (w - 2.0 * f) / leaves as f32; let g = 0.036; let gz = -d + 0.018;
    for k in 0..leaves { let a = x0 + f + lw * k as f32; let c = a + lw; let (y2, y3) = (y0 + f, y1 - f); let zf = -d + 0.043; if pl.near { for (p, s) in [(q(a + 0.002, y2, gz - 0.01), q(a + g, y3, zf)), (q(c - g, y2, gz - 0.01), q(c - 0.002, y3, zf)), (q(a + g, y3 - g, gz - 0.01), q(c - g, y3, zf)), (q(a + g, y2, gz - 0.01), q(c - g, y2 + g, zf))] { b.cuboid(p, s, 0.003, t.ao(0.9)); }
            for j in 1..=pl.bars { let y = y2 + (y3 - y2) * j as f32 / (pl.bars + 1) as f32; b.cuboid(q(a + g, y - 0.009, gz - 0.004), q(c - g, y + 0.009, zf - 0.010), 0.0, t.ao(0.9)); } if pl.bars == 2 && lw > 0.38 { let x = (a + c) * 0.5; b.cuboid(q(x - 0.009, y2 + g, gz - 0.004), q(x + 0.009, y3 - g, zf - 0.010), 0.0, t.ao(0.9)); }
            b.cuboid(q(if k == 0 && leaves == 2 { c - g * 0.7 } else { a + g * 0.35 }, y2 + (y3 - y2) * 0.42, zf), q(if k == 0 && leaves == 2 { c - g * 0.4 } else { a + g * 0.65 }, y2 + (y3 - y2) * 0.42 + 0.09, zf + 0.014), 0.002, Mat::new(METAL, rgb(0x8d8778), 0.4)); }
        glass(b, a + g * 0.5, c - g * 0.5, y2 + g * 0.5, y3 - g * 0.5, gz, Vec2::new(x0, y0), Vec2::new(w, h), (pl.seed * 7.3 + o.x0 * 0.31 + o.y0 * 0.17 + u0).fract(), o.lit); }
}
/// Bricks on end above an opening.
fn arch(b: &mut Builder, o: &Opening, pl: &Plan, m: Mat, u0: f32, r: &mut Rng) {
    let (x0, x1, h) = (o.x0 - 0.05, o.x1 + 0.05, 0.215); if !pl.near { b.cuboid_uv(Vec3::new(x0, o.y1, -0.03), Vec3::new(x1, o.y1 + h, 0.006), 0.0, m, Vec2::new(u0 + x0, 0.0)); return; } let n = ((x1 - x0) / 0.075).round() as i32; let s = (x1 - x0) / n as f32;
    b.quad([Vec3::new(x0, o.y1, 0.0025), Vec3::new(x1, o.y1, 0.0025), Vec3::new(x1, o.y1 + h, 0.0025), Vec3::new(x0, o.y1 + h, 0.0025)], [Vec2::ZERO; 4], Mat::new(PLASTER, rgb(0x9b9284), 0.6).ao(0.6));
    for i in 0..n { let c = x0 + (i as f32 + 0.5) * s; let lean = (c - (x0 + x1) * 0.5) * 0.20; let j = |y: f32, dx: f32| Vec3::new(c + dx + lean * y / h, o.y1 + y, r_z(i)); let e = s * 0.5 - 0.005; let k = r.range(0.82, 1.1); // one brick of the scan, turned upright
        let v = (r.int(0, 11) as f32) * 0.075; let u = r.range(0.0, 0.8); let uv = [Vec2::new(u, -v - 0.012), Vec2::new(u, -v - 0.065), Vec2::new(u + 0.2, -v - 0.065), Vec2::new(u + 0.2, -v - 0.012)]; let _ = &uv; b.quad([j(0.004, -e), j(0.004, e), j(h, e), j(h, -e)], uv, Mat { tint: m.tint * k, ..m }); }
}
fn r_z(i: i32) -> f32 { 0.006 + 0.0015 * ((i * 7 % 5) as f32 - 2.0) }

pub fn door(b: &mut Builder, o: &Opening, pl: &Plan, m: Mat, u0: f32) {
    let q = Vec3::new; let d = 0.12; reveal(b, o, d, m, u0); let f = 0.06; let t = pl.trim; let bev = if pl.near { 0.004 } else { 0.0 }; let front = o.what == Hole::Door;
    if pl.brick { b.cuboid(q(o.x0 - 0.12, o.y1, -0.03), q(o.x1 + 0.12, o.y1 + 0.15, 0.012), bev * 2.0, pl.stone); }
    b.cuboid(q(o.x0 - 0.10, -0.14, -d), q(o.x1 + 0.10, o.y0, if front { 0.34 } else { 0.2 }), 0.014, pl.stone.wear(0.6)); // worn step
    for (a, c) in [(q(o.x0, o.y0, -d), q(o.x0 + f, o.y1, -0.04)), (q(o.x1 - f, o.y0, -d), q(o.x1, o.y1, -0.04)), (q(o.x0 + f, o.y1 - f, -d), q(o.x1 - f, o.y1, -0.04))] { b.cuboid(a, c, bev, t); }
    let (x0, x1, y0, y1) = (o.x0 + f + 0.003, o.x1 - f - 0.003, o.y0 + 0.008, o.y1 - f - 0.003); let (zb, zf) = (-d + 0.02, -d + 0.052); let w = x1 - x0; let p = pl.door; let st = 0.10; let mid = y0 + 0.92; let flap = Vec2::new((x0 + x1) * 0.5, y0 + 0.115); let (fw, fh) = (0.105, 0.24);
    // Stiles and rails stand proud of the panels.
    let rail = |b: &mut Builder, a: f32, c: f32, e: f32, g: f32| b.cuboid(q(a, e, zb), q(c, g, zf), bev, p); rail(b, x0, x0 + st, y0, y1); rail(b, x1 - st, x1, y0, y1); rail(b, x0 + st, x1 - st, y1 - st, y1); rail(b, x0 + st, x1 - st, mid - 0.09, mid + 0.09);
    let (l, rr) = (flap.x - fw, flap.x + fw); rail(b, x0 + st, x1 - st, y0, flap.y - 0.012); rail(b, x0 + st, l, flap.y - 0.012, flap.y + fh + 0.02); rail(b, rr, x1 - st, flap.y - 0.012, flap.y + fh + 0.02); rail(b, x0 + st, x1 - st, flap.y + fh + 0.02, flap.y + fh + 0.10); let zp = zf - 0.014;
    b.cuboid(q(x0 + st, flap.y + fh + 0.10, zb), q(x1 - st, mid - 0.09, zp), 0.0, p.ao(0.8));
    if front { // two panes over the middle rail
        let c = (x0 + x1) * 0.5; rail(b, c - 0.03, c + 0.03, mid + 0.09, y1 - st); for (a, e) in [(x0 + st, c - 0.03), (c + 0.03, x1 - st)] { glass(b, a, e, mid + 0.09, y1 - st, zp, Vec2::new(x0, y0 - 0.2), Vec2::new(w, y1 - y0 + 0.2), (pl.seed * 3.7).fract(), true); }
        b.cuboid(q(c - 0.13, mid - 0.025, zf), q(c + 0.13, mid + 0.025, zf + 0.008), 0.003, Mat::new(METAL, rgb(0xb08d47), 0.3)); b.cuboid(q(c - 0.10, mid - 0.008, zf + 0.008), q(c + 0.10, mid + 0.012, zf + 0.011), 0.0, Mat::new(METAL, rgb(0x6e5628), 0.3));
    } else { glass(b, x0 + st, x1 - st, mid + 0.09, y1 - st, zp, Vec2::new(x0, y0 - 0.2), Vec2::new(w, y1 - y0 + 0.2), (pl.seed * 5.1).fract(), true); }
    b.with(Affine3A::from_rotation_translation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), q(x1 - st * 0.5, mid + 0.12, zf)), |b| b.lathe(&[Vec2::new(0.011, 0.0), Vec2::new(0.011, 0.03), Vec2::new(0.026, 0.04), Vec2::new(0.030, 0.055), Vec2::new(0.020, 0.068), Vec2::new(0.0, 0.071)], 14, Mat::new(METAL, rgb(0xb08d47), 0.3)));
    // The cat flap: a frame, a smoky pane that hangs from its top edge, and a dark tunnel behind.
    let fm = Mat::new(METAL, rgb(0xd9d6cc), 0.2); let e = 0.018; for (a, c) in [(q(l, flap.y - 0.012, zf - 0.02), q(l + e, flap.y + fh + 0.02, zf + 0.012)), (q(rr - e, flap.y - 0.012, zf - 0.02), q(rr, flap.y + fh + 0.02, zf + 0.012)), (q(l + e, flap.y + fh, zf - 0.02), q(rr - e, flap.y + fh + 0.02, zf + 0.012)), (q(l + e, flap.y - 0.012, zf - 0.02), q(rr - e, flap.y + 0.012, zf + 0.012))] { b.cuboid(a, c, 0.004, fm); }
    b.quad([q(l + e, flap.y + 0.014, zf - 0.004), q(rr - e, flap.y + 0.014, zf - 0.004), q(rr - e, flap.y + fh - 0.002, zf - 0.012), q(l + e, flap.y + fh - 0.002, zf - 0.012)], [Vec2::ZERO; 4], Mat::new(FLAP, Vec3::splat(0.035), 0.0));
}

/// One slope of single overlapping tiles. Local frame: x along the eaves from 0 to `w`, y up the slope from 0 to `l`, z out.
fn tiles(b: &mut Builder, w: f32, l: f32, pl: &Plan, r: &mut Rng, tw: f32, gauge: f32, skip: &dyn Fn(f32, f32) -> bool) {
    let m = Mat::new(ROOF, pl.roof, pl.wear); if !pl.near { let n = (l / (gauge * 2.0)).round() as i32; for i in 0..n { let (a, c) = (i as f32 * l / n as f32, (i + 1) as f32 * l / n as f32); let o = i as f32 * 1.7; b.quad([Vec3::new(0.0, a, 0.0), Vec3::new(w, a, 0.0), Vec3::new(w, a, 0.026), Vec3::new(0.0, a, 0.026)], [Vec2::new(0.0, o); 4], m.ao(0.5)); b.quad([Vec3::new(0.0, a, 0.026), Vec3::new(w, a, 0.026), Vec3::new(w, c, 0.004), Vec3::new(0.0, c, 0.004)], [Vec2::new(0.0, o - a), Vec2::new(w, o - a), Vec2::new(w, o - c), Vec2::new(0.0, o - c)], Mat { tint: m.tint * (0.94 + 0.12 * ((i * 7 % 5) as f32 / 4.0)), ..m }); } return; }
    let rows = (l / gauge).round() as i32; let g = l / rows as f32; let cols = (w / tw).round() as i32; let s = w / cols as f32; let len = g * 1.35; let th = 0.013;
    for j in 0..rows { let half = j % 2 == 1; for i in 0..cols + i32::from(half) { let mut x0 = i as f32 * s - if half { s * 0.5 } else { 0.0 }; let mut x1 = x0 + s; x0 = x0.max(0.0); x1 = x1.min(w); let y0 = j as f32 * g; if skip((x0 + x1) * 0.5, y0 + g * 0.5) { continue; }
        let slip = if r.chance(0.02 * pl.wear) { r.range(0.02, 0.06) } else { 0.0 }; let (dy, lift, tilt) = (r.range(-0.004, 0.004) - slip, r.range(0.0, 0.004), r.range(-0.006, 0.006)); let tint = pl.roof * r.range(0.72, 1.22) * Vec3::new(1.0, r.range(0.93, 1.05), r.range(0.9, 1.06)); let k = Mat { tint, ..m }; let (a, c) = (x0 + 0.0018, x1 - 0.0018); let y = y0 + dy; let z = |x: f32, y: f32| 0.030 + lift + (x - (x0 + x1) * 0.5) * tilt - (y - y0) / len * 0.030; let o = Vec2::new(r.range(0.0, 9.0), r.range(0.0, 9.0)); let q = |x: f32, y: f32, d: f32| Vec3::new(x, y, z(x, y) - d); let top = (y0 + len).min(l);
        // Rounded lower corners on some roofs, square on others.
        let cut = if pl.scallop { 0.035 } else { 0.004 }; let up = Vec3::Z; let uv = |x: f32, y: f32| o + Vec2::new(x - x0, -(y - y0)); let t = Vec2::new(ROOF as f32, k.wear); let col = tint.extend(1.0); let deep = tint.extend(0.55);
        let v: Vec<u32> = [(a, y + cut, col), (a + cut, y, col), (c - cut, y, col), (c, y + cut, col), (c, top, deep), (a, top, deep)].iter().map(|(x, yy, cc)| b.vertex(V { p: q(*x, *yy, 0.0), n: up, uv: uv(*x, *yy) }, t, *cc)).collect(); for n in 1..5 { b.idx.extend([v[0], v[n], v[n + 1]]); }
        for (p0, p1) in [((a, y + cut), (a + cut, y)), ((a + cut, y), (c - cut, y)), ((c - cut, y), (c, y + cut))] { b.quad([q(p0.0, p0.1, th), q(p1.0, p1.1, th), q(p1.0, p1.1, 0.0), q(p0.0, p0.1, 0.0)], [uv(p0.0, p0.1), uv(p1.0, p1.1), uv(p1.0, p1.1 + th), uv(p0.0, p0.1 + th)], Mat { wear: 0.9, ..k }.ao(0.75)); }
    } }
}
/// A gable roof: ridge along x at `h + rise`, eaves overhanging the walls. `over` is (gable end, eaves).
#[allow(clippy::too_many_arguments)]
fn roof(b: &mut Builder, w: f32, d: f32, h: f32, rise: f32, over: Vec2, pl: &Plan, r: &mut Rng, tw: f32, gauge: f32, chimney: Option<(Vec2, f32)>) {
    let run = d * 0.5; let sl = Vec2::new(run, rise).length(); let (cs, sn) = (run / sl, rise / sl); let l = sl + over.y / cs; let full = w + over.x * 2.0; let q = Vec3::new;
    for side in [1.0f32, -1.0] {
        let up = q(0.0, sn, -side * cs); let along = q(side, 0.0, 0.0); let out = along.cross(up); let foot = q(-side * full * 0.5, h - over.y * sn / cs, side * (run + over.y)); let t = Affine3A::from_mat3_translation(Mat3::from_cols(along, up, out), foot + out * 0.02);
        b.with(t, |b| { let hole = |x: f32, y: f32| chimney.is_some_and(|(c, s)| { let p = t.transform_point3(q(x, y, 0.0)); (p.x - c.x).abs() < s - 0.03 && (p.z - c.y).abs() < s - 0.03 }); tiles(b, full, l, pl, r, tw, gauge, &hole);
            // Boards under the tiles, seen from below at the eaves and gable ends.
            let m = Mat::new(PAINT, pl.trim.tint * 0.9, pl.trim.wear).ao(0.5); b.face([q(full, 0.0, -0.012), q(0.0, 0.0, -0.012), q(0.0, l, -0.012), q(full, l, -0.012)], Vec2::new(0.0, 3.0), m);
            for x in [0.0, full - 0.028] { b.cuboid(q(x - 0.002, 0.0, -0.17), q(x + 0.030, l + 0.03, 0.006), 0.003, pl.trim); } });
        if pl.near && over.y > 0.1 { let n = (w / 0.45).round() as i32; for i in 0..=n { let x = -w * 0.5 + 0.05 + (w - 0.1) * i as f32 / n as f32; b.with(Affine3A::from_mat3_translation(Mat3::from_cols(along, up, out), q(x, foot.y, foot.z)), |b| b.cuboid(q(-0.022, 0.02, -0.12), q(0.022, over.y / cs + 0.05, -0.005), 0.0, pl.trim.ao(0.5))); } }
    }
    // Half-round ridge tiles bedded in mortar.
    let n = (full / 0.32).round() as i32; let s = full / n as f32; let top = h + rise + 0.005; for i in 0..n { let x = -full * 0.5 + i as f32 * s; let m = Mat::new(ROOF, pl.roof * r.range(0.75, 1.15), (pl.wear + 0.2).min(1.0)); let lift = r.range(0.0, 0.006); let k = if pl.near { 7 } else { 3 }; let rad = 0.115; let arc = |j: usize| { let a = std::f32::consts::PI * (0.08 + 0.84 * j as f32 / k as f32); q(0.0, a.sin() * rad * 0.9 - 0.012, a.cos() * rad) }; for j in 0..k { let (p, e) = (arc(j), arc(j + 1)); let o = Vec2::new(r.next() * 5.0, 0.0); let xx = q(x, top + lift, 0.0); let len = q(s + 0.012, -0.004, 0.0); b.face([xx + p, xx + p + len, xx + e + len, xx + e], o, m); b.quad([xx + p * 0.86, xx + p, xx + e, xx + e * 0.86], [Vec2::ZERO; 4], m.ao(0.6)); b.quad([xx + len + p, xx + len + p * 0.86, xx + len + e * 0.86, xx + len + e], [Vec2::ZERO; 4], m.ao(0.6)); } }
}
/// A tiled gable roof on its own, for open buildings.
pub fn plain_roof(b: &mut Builder, it: &Item, h: f32, rise: f32, p: &Profile, r: &mut Rng) { let (pl, _) = Plan::new(it.seed, p, true); roof(b, it.w, it.d, h, rise, Vec2::ZERO, &pl, r, 0.2, 0.13, None); }
/// A half-round gutter along x with brackets, open at the top, and its outlet.
fn gutter(b: &mut Builder, w: f32, y: f32, z: f32, m: Mat, near: bool) {
    let k = if near { 8 } else { 4 }; let rad = 0.058; let n = if near { (w / 2.0).ceil() as i32 } else { 1 };
    for i in 0..n { let (a, c) = (-w * 0.5 + w * i as f32 / n as f32, -w * 0.5 + w * (i + 1) as f32 / n as f32); for j in 0..k { let f = |j: i32| { let t = std::f32::consts::PI * (1.0 + j as f32 / k as f32); Vec3::new(0.0, t.sin() * rad, t.cos() * rad) }; let (p, e) = (f(j), f(j + 1)); let o = Vec3::new(a, y, z); let l = Vec3::X * (c - a); b.face([o + e, o + p, o + p + l, o + e + l], Vec2::new(a, 0.0), m); b.face([o + p * 0.93, o + e * 0.93, o + e * 0.93 + l, o + p * 0.93 + l], Vec2::new(a, 0.0), m.ao(0.6)); if near { let s = 1.12; b.face([o + p * s + l * 0.97, o + p * s + l, o + e * s + l, o + e * s + l * 0.97], Vec2::ZERO, m); b.face([o + p * s + l * 0.97, o + e * s + l * 0.97, o + e * s + l, o + p * s + l], Vec2::ZERO, m); } } }
    if near { let k = (w / 0.8) as i32; for i in 0..=k { let x = -w * 0.5 + 0.1 + (w - 0.2) * i as f32 / k as f32; b.cuboid(Vec3::new(x - 0.011, y - rad - 0.006, z - rad - 0.05), Vec3::new(x + 0.011, y - rad + 0.002, z + rad * 0.5), 0.0, m); } }
}

pub fn house(it: &Item, prof: &Profile, near: bool) -> Mesh {
    let (pl, mut r) = Plan::new(it.seed, prof, near); let mut b = Builder::new(); let (w, h, d) = (it.w, it.h, it.d); let two = h > 4.0; let dx = w * 0.12; let q = Vec3::new; let base = -0.12;
    // Which windows go where. x runs left to right as seen from outside each wall.
    let lit = |r: &mut Rng| r.chance(0.6); let win = |c: f32, y: f32, ww: f32, hh: f32, r: &mut Rng| Opening { x0: c - ww * 0.5, x1: c + ww * 0.5, y0: y, y1: y + hh, what: Hole::Window, lit: lit(r) };
    let dc = w * 0.5 + dx; let big = r.range(1.35, 1.65); let mut front = vec![Opening { x0: dc - 0.5, x1: dc + 0.5, y0: 0.05, y1: 2.12, what: Hole::Door, lit: true }]; let left = (dc - 0.95) * 0.5 + 0.1; front.push(win(left, 0.85, big, 1.2, &mut r)); if w - dc > 2.4 { front.push(win((dc + 0.8 + w - 0.55) * 0.5, 0.85, 0.95, 1.2, &mut r)); }
        if two { front.push(win(left, 3.35, big * 0.85, 1.15, &mut r)); front.push(win(dc, 3.35, 0.72, 1.15, &mut r)); if w - dc > 2.4 { front.push(win((dc + 0.8 + w - 0.55) * 0.5, 3.35, 0.95, 1.15, &mut r)); } }
    // Back wall, seen from the garden: its left is +x. The trellis takes the first 1.9 m, an extension the last 3.7 m.
    let mut back = vec![Opening { x0: 2.5, x1: 3.4, y0: 0.05, y1: 2.08, what: Hole::BackDoor, lit: true }]; if w > 7.9 || two { back.push(win(w - 1.9, if two { 3.35 } else { 2.6 }, if two { 1.2 } else { 0.0 }, if two { 1.1 } else { 0.0 }, &mut r)); }
        if two { back.push(win(3.0, 3.35, 0.9, 1.1, &mut r)); } back.retain(|o| o.x1 - o.x0 > 0.1);
    let mut side = vec![]; if r.chance(0.7) { side.push(win(d * 0.36, 1.05, 0.7, 1.0, &mut r)); }
        if two && r.chance(0.7) { side.push(win(d * 0.6, 3.45, 0.6, 0.95, &mut r)); }
    let walls = [(q(-w * 0.5, 0.0, d * 0.5), 0.0, w, front, 0.0), (q(w * 0.5, 0.0, d * 0.5), std::f32::consts::FRAC_PI_2, d, side.clone(), w), (q(w * 0.5, 0.0, -d * 0.5), std::f32::consts::PI, w, back, w + d), (q(-w * 0.5, 0.0, -d * 0.5), -std::f32::consts::FRAC_PI_2, d, side, 2.0 * w + d)];
    for (o, yaw, len, holes, u0) in walls {
        b.moved(o, yaw, |b| {
            let split = 2.78; if let (Some(m), true) = (pl.upper, two) { wall(b, len, base, split, &holes.iter().filter(|o| o.y0 < split).copied().collect::<Vec<_>>(), pl.wall, u0); wall(b, len, split, h, &holes.iter().filter(|o| o.y0 > split).copied().collect::<Vec<_>>(), m, u0); b.cuboid(q(-0.03, split - 0.07, -0.05), q(len + 0.03, split + 0.03, 0.03), if near { 0.008 } else { 0.0 }, pl.stone); } else { wall(b, len, base, h, &holes, pl.wall, u0); }
            // Plinth, standing a little proud; it stops at doors.
            let pm = if pl.brick { Mat { tint: pl.wall.tint * Vec3::new(0.62, 0.60, 0.62), ..pl.wall } } else { pl.stone.wear(0.8) }; let mut x = -0.018; let mut stops: Vec<(f32, f32)> = holes.iter().filter(|o| o.what != Hole::Window).map(|o| (o.x0 - 0.1, o.x1 + 0.1)).collect(); stops.push((len + 0.018, len)); for (a, c) in stops { b.quad([q(x, base, 0.018), q(a, base, 0.018), q(a, 0.255, 0.018), q(x, 0.255, 0.018)], [Vec2::new(u0 + x, -base), Vec2::new(u0 + a, -base), Vec2::new(u0 + a, -0.255), Vec2::new(u0 + x, -0.255)], pm); b.quad([q(x, 0.255, 0.018), q(a, 0.255, 0.018), q(a, 0.275, 0.0), q(x, 0.275, 0.0)], [Vec2::new(u0 + x, -0.255), Vec2::new(u0 + a, -0.255), Vec2::new(u0 + a, -0.28), Vec2::new(u0 + x, -0.28)], pm); x = c; }
            for o in &holes { let m = if o.y0 > split { pl.upper.unwrap_or(pl.wall) } else { pl.wall }; match o.what { Hole::Window => window(b, o, &pl, m, u0, &mut r), _ => door(b, o, &pl, m, u0) } }
            if near { let m = Mat::new(METAL, rgb(0x55504a), 0.6); for x in [0.9, len - 1.3] { let (y, k) = (0.32, 5); if holes.iter().any(|o| x + 0.25 > o.x0 && x < o.x1 && o.y0 < 0.6) { continue; } b.cuboid(q(x, y, -0.01), q(x + 0.22, y + 0.075, 0.004), 0.0, m.ao(0.35)); for i in 0..=k { let a = x + 0.22 * i as f32 / k as f32; b.cuboid(q(a - 0.007, y, 0.0), q(a + 0.007, y + 0.075, 0.010), 0.0, m); } } } // air bricks
        });
    }
    // Gable triangles, in courses that carry on from the wall below.
    let gm = pl.upper.unwrap_or(pl.wall); for (sx, u0) in [(1.0f32, w), (-1.0, 2.0 * w + d)] { let p = |z: f32, y: f32| q(sx * w * 0.5, y, -sx * z); let v = [(-d * 0.5, h), (d * 0.5, h), (0.0, h + RISE)]; let i = v.map(|(z, y)| b.vertex(V { p: p(z, y), n: Vec3::X * sx, uv: Vec2::new(u0 + d * 0.5 + z, -y) }, Vec2::new(gm.layer as f32, gm.wear), gm.tint.extend(1.0))); b.tri(i[0], i[1], i[2]); }
    let cx = w * 0.3; let ch = Vec2::new(cx, -0.9); roof(&mut b, w, d, h, RISE, Vec2::new(0.16, 0.24), &pl, &mut r, 0.235, 0.155, Some((ch, 0.32)));
    let gm = Mat::new(METAL, if r.chance(0.6) { rgb(0x33363a) } else { rgb(0xd8d4c8) }, pl.wear); let gy = h - 0.24 * RISE / (d * 0.5) + 0.01; for s in [1.0f32, -1.0] { b.cuboid(q(-w * 0.5 - 0.13, gy - 0.12, if s > 0.0 { d * 0.5 + 0.21 } else { -d * 0.5 - 0.235 }), q(w * 0.5 + 0.13, gy + 0.05, if s > 0.0 { d * 0.5 + 0.235 } else { -d * 0.5 - 0.21 }), 0.0, pl.trim); b.moved(Vec3::ZERO, if s > 0.0 { 0.0 } else { std::f32::consts::PI }, |b| gutter(b, w + 0.3, gy + 0.02, d * 0.5 + 0.30, gm, near)); b.cuboid(q(-w * 0.5, gy - 0.135, if s > 0.0 { d * 0.5 } else { -d * 0.5 - 0.22 }), q(w * 0.5, gy - 0.12, if s > 0.0 { d * 0.5 + 0.22 } else { -d * 0.5 }), 0.0, pl.trim.ao(0.5)); }
    // Chimney with a corbelled head, mortar cap and pots.
    let bm = Mat { ..Mat::new(BRICK, prof.brick * Vec3::new(0.92, 0.86, 0.84), (pl.wear + 0.25).min(1.0)) }; let top = h + RISE + 0.75; let c = |b: &mut Builder, e: f32, y0: f32, y1: f32| b.moved(q(cx, 0.0, -0.9), 0.0, |b| for i in 0..4 { let t = i as f32 * std::f32::consts::FRAC_PI_2; b.moved(Vec3::ZERO, t, |b| b.quad([q(-e, y0, e), q(e, y0, e), q(e, y1, e), q(-e, y1, e)], [Vec2::new(i as f32 * 2.0 * e, -y0), Vec2::new((i + 1) as f32 * 2.0 * e, -y0), Vec2::new((i + 1) as f32 * 2.0 * e, -y1), Vec2::new(i as f32 * 2.0 * e, -y1)], bm)); }); 
    c(&mut b, 0.30, h + 0.6, top - 0.24); for (e, a, z) in [(0.32, top - 0.24, top - 0.165), (0.345, top - 0.165, top - 0.02)] { c(&mut b, e, a, z); b.quad([q(cx - e, a, -0.9 - e), q(cx + e, a, -0.9 - e), q(cx + e, a, -0.9 + e), q(cx - e, a, -0.9 + e)], [Vec2::ZERO, Vec2::X * 0.6, Vec2::new(0.6, 0.6), Vec2::Y * 0.6], bm.ao(0.5)); } let e = 0.345; let cap = Mat::new(PLASTER, rgb(0x9d968a), 0.9); b.cuboid(q(cx - e, top - 0.03, -0.9 - e), q(cx + e, top + 0.02, -0.9 + e), 0.02, cap);
    for s in if r.chance(0.6) { vec![-0.15, 0.15] } else { vec![0.0] } { b.moved(q(cx + s, top, -0.9), 0.0, |b| b.lathe(&[Vec2::new(0.115, 0.0), Vec2::new(0.095, 0.05), Vec2::new(0.085, 0.24), Vec2::new(0.105, 0.26), Vec2::new(0.105, 0.30), Vec2::new(0.075, 0.30), Vec2::new(0.07, 0.10), Vec2::new(0.0, 0.09)], if near { 14 } else { 7 }, Mat::new(ROOF, rgb(0xa8593a), 0.7))); }
    let slope = RISE / (d * 0.5); let lead = Mat::new(METAL, rgb(0x6f7378), 0.7); for s in [1.0f32, -1.0] { let (z0, z1) = (-0.9 - 0.33, -0.9 + 0.33); let y = |z: f32| h + RISE - z.abs() * slope; let x = cx + s * 0.309; let p = [q(x, y(z0) + 0.02, z0), q(x, y(z1) + 0.02, z1), q(x, y(z1) + 0.19, z1), q(x, y(z0) + 0.19, z0)]; if s > 0.0 { b.face([p[1], p[0], p[3], p[2]], Vec2::ZERO, lead); } else { b.face(p, Vec2::ZERO, lead); } }
    b.build()
}
/// The flat-roofed kitchen at the back, in the same style as its house.
pub fn extension(it: &Item, prof: &Profile, near: bool) -> Mesh {
    let (pl, mut r) = Plan::new(it.seed, prof, near); let mut b = Builder::new(); let (w, h, d) = (it.w, it.h, it.d); let q = Vec3::new; let top = h - 0.12; let win = |c: f32, y: f32, ww: f32, hh: f32| Opening { x0: c - ww * 0.5, x1: c + ww * 0.5, y0: y, y1: y + hh, what: Hole::Window, lit: true };
    for (o, yaw, len, holes, u0) in [(q(w * 0.5, 0.0, d * 0.5), std::f32::consts::FRAC_PI_2, d, vec![win(d * 0.5, 1.0, 0.8, 1.0)], 0.0), (q(w * 0.5, 0.0, -d * 0.5), std::f32::consts::PI, w, vec![win(w * 0.36, 0.95, 1.5, 1.05), Opening { x0: w - 1.15, x1: w - 0.25, y0: 0.05, y1: 2.08, what: Hole::BackDoor, lit: true }], d), (q(-w * 0.5, 0.0, -d * 0.5), -std::f32::consts::FRAC_PI_2, d, vec![], d + w)] { b.moved(o, yaw, |b| { wall(b, len, -0.12, top, &holes, pl.wall, u0); for o in &holes { if o.what == Hole::Window { window(b, o, &pl, pl.wall, u0, &mut r) } else { door(b, o, &pl, pl.wall, u0) } } }); }
    let (x, z) = (w * 0.5 + 0.09, d * 0.5 + 0.09); b.cuboid(q(-x, top - 0.10, -z), q(x, top + 0.03, d * 0.5), 0.006, pl.trim); b.cuboid(q(-x - 0.02, top + 0.03, -z - 0.02), q(x + 0.02, h, d * 0.5), 0.02, Mat::new(FELT, Vec3::splat(1.15), 0.7)); b.moved(Vec3::ZERO, std::f32::consts::PI, |b| gutter(b, w + 0.2, top - 0.03, z + 0.062, Mat::new(METAL, rgb(0x33363a), pl.wear), near)); b.build()
}
pub fn porch(it: &Item, prof: &Profile, near: bool) -> Mesh {
    let (mut pl, mut r) = Plan::new(it.seed, prof, near); pl.scallop = false; let mut b = Builder::new(); let q = Vec3::new; let (w, h, d) = (it.w, it.h, it.d); b.cuboid(q(-w * 0.5, 0.0, -d * 0.5), q(w * 0.5, h * 0.45, d * 0.5 - 0.02), 0.008, pl.trim);
    let l = d + 0.06; let t = (0.05f32).atan2(l); b.with(Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::X, q(0.0, t.sin(), -t.cos()), q(0.0, t.cos(), t.sin())), q(-w * 0.5 - 0.04, h * 0.45, d * 0.5 + 0.04)), |b| tiles(b, w + 0.08, l, &pl, &mut r, 0.235, 0.155, &|_, _| false));
    for s in [-1.0f32, 1.0] { let x = s * (w * 0.5 - 0.10); let n = 8; let z0 = -d * 0.5; let pts: Vec<Vec3> = (0..=n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::FRAC_PI_2; q(x, -0.62 * (1.0 - a.sin()), z0 + 0.05 + (d * 0.62) * (1.0 - a.cos())) }).collect(); b.tube(&pts, &vec![0.027; n + 1], 6, pl.trim, None, false); b.cuboid(q(x - 0.03, -0.66, z0), q(x + 0.03, 0.0, z0 + 0.05), 0.004, pl.trim); } b.build()
}
pub fn shed(it: &Item, near: bool) -> Mesh {
    let mut r = Rng::new((it.seed * 9973.0) as u32); let wear = r.range(0.45, 1.0); let mut b = Builder::new(); let q = Vec3::new; let (w, d) = (it.w, it.d); let h = it.h - 0.05; let painted = r.chance(0.4); let col = [rgb(0x4d6a58), rgb(0x6f8391), rgb(0x7a4a34)][r.int(0, 2) as usize]; let m = if painted { Mat::new(PAINT, col, wear) } else { Mat::new(WOOD, Vec3::splat(r.range(0.95, 1.35)), wear) }; let rise = 0.45;
    let bh = 0.135; // overlapping boards
    for (o, yaw, len, gable, dr) in [(q(-w * 0.5, 0.0, d * 0.5), 0.0, w, false, true), (q(w * 0.5, 0.0, d * 0.5), std::f32::consts::FRAC_PI_2, d, true, false), (q(w * 0.5, 0.0, -d * 0.5), std::f32::consts::PI, w, false, false), (q(-w * 0.5, 0.0, -d * 0.5), -std::f32::consts::FRAC_PI_2, d, true, false)] { b.moved(o, yaw, |b| {
        let n = ((h + if gable { rise } else { 0.0 } - 0.06) / bh) as i32; for i in 0..n { let y0 = 0.06 + i as f32 * bh; let y1 = (y0 + bh * 1.03).min(h + rise); let cut = |y: f32| if y > h { (y - h) / rise * len * 0.5 } else { 0.0 }; let o = Vec2::new(r.range(0.0, 9.0), r.range(0.0, 9.0)); let k = Mat { tint: m.tint * r.range(0.86, 1.1), ..m }; let mut segs: Vec<(f32, f32)> = vec![(0.0, len)]; if dr && y0 < 1.86 { segs = vec![(0.0, 0.72), (1.60, len)]; } else if yaw > 3.0 && y0 > 0.95 && y0 < 1.5 { segs = vec![(0.0, 0.5), (1.2, len)]; } for (a, c) in segs { let (a0, c0, a1, c1) = (a.max(cut(y0)), c.min(len - cut(y0)), a.max(cut(y1)), c.min(len - cut(y1))); if c0 <= a0 { continue; } b.quad([q(a0, y0, 0.018), q(c0, y0, 0.018), q(c1, y1, 0.002), q(a1, y1, 0.002)], [o + Vec2::new(a0, 0.0), o + Vec2::new(c0, 0.0), o + Vec2::new(c1, -bh), o + Vec2::new(a1, -bh)], k); b.quad([q(a0, y0, 0.0), q(c0, y0, 0.0), q(c0, y0, 0.018), q(a0, y0, 0.018)], [o; 4], k.ao(0.35)); } }
        b.cuboid(q(-0.012, 0.0, -0.03), q(0.035, h, 0.024), 0.003, m); b.cuboid(q(len - 0.035, 0.0, -0.03), q(len + 0.012, h, 0.0235), 0.003, m);
        if dr { let (a, c) = (0.72, 1.60); b.cuboid(q(a, 0.05, -0.03), q(c, 1.9, -0.005), 0.0, m.ao(0.6)); let n = 7; for i in 0..n { let x = a + 0.008 + (c - a - 0.016) * i as f32 / n as f32; b.cuboid(q(x + 0.002, 0.07 + r.range(0.0, 0.012), -0.005), q(x + (c - a - 0.016) / n as f32 - 0.002, 1.87, 0.014), 0.002, Mat { tint: m.tint * r.range(0.85, 1.1), ..m }); } for y in [0.28, 1.55] { b.cuboid(q(a + 0.03, y, 0.014), q(c - 0.03, y + 0.09, 0.032), 0.003, m); b.cuboid(q(a - 0.03, y + 0.025, 0.032), q(a + 0.30, y + 0.06, 0.037), 0.0, Mat::new(METAL, rgb(0x26241f), 0.8)); } b.cuboid(q(c - 0.14, 0.93, 0.014), q(c + 0.06, 0.965, 0.026), 0.0, Mat::new(METAL, rgb(0x57524a), 0.8)); }
        if yaw > 3.0 { let o = Opening { x0: 0.5, x1: 1.2, y0: 0.98, y1: 1.5, what: Hole::Window, lit: false }; for (a, c) in [(q(0.46, 0.94, 0.0), q(0.5, 1.54, 0.032)), (q(1.2, 0.94, 0.0), q(1.24, 1.54, 0.032)), (q(0.5, 1.5, 0.0), q(1.2, 1.54, 0.032)), (q(0.44, 0.94, 0.0), q(1.26, 0.98, 0.045)), (q(0.84, 0.98, 0.0), q(0.86, 1.5, 0.02))] { b.cuboid(a, c, 0.003, m); } glass(b, o.x0, o.x1, o.y0, o.y1, 0.006, Vec2::new(0.5, 0.98), Vec2::new(0.7, 0.52), it.seed, false); }
    }); }
    for x in [-w * 0.35, 0.0, w * 0.35] { b.cuboid(q(x - 0.04, -0.06, -d * 0.5), q(x + 0.04, 0.06, d * 0.5), 0.004, Mat::new(WOOD, Vec3::splat(0.6), 1.0)); }
    // Felt in three overlapping widths, folded over at the edges.
    let run = d * 0.5; let sl = (run * run + rise * rise).sqrt(); let (cs, sn) = (run / sl, rise / sl); let f = Mat::new(FELT, Vec3::splat(1.05), 0.8); for s in [1.0f32, -1.0] { let up = q(0.0, sn, -s * cs); let al = q(s, 0.0, 0.0); let out = al.cross(up); let l = sl + 0.09; let foot = q(-s * (w * 0.5 + 0.08), h, s * run) - up * 0.09 + out * 0.012; b.with(Affine3A::from_mat3_translation(Mat3::from_cols(al, up, out), foot), |b| { let full = w + 0.16; b.cuboid(q(0.0, 0.0, 0.0), q(full, l, 0.016), 0.0, m.ao(0.6)); let n = if near { 8 } else { 1 }; for k in 0..2 { let (y0, y1) = (k as f32 * l * 0.5 - 0.012, ((k + 1) as f32 * l * 0.5 + 0.03).min(l + 0.004)); for i in 0..n { let (a, c) = (full * i as f32 / n as f32, full * (i + 1) as f32 / n as f32); let sag = |x: f32| 0.003 * (x * 9.0 + k as f32 * 3.0).sin(); let z = 0.020 + 0.004 * (1 - k) as f32; let z1 = z - 0.0; b.quad([q(a, y0, z + sag(a)), q(c, y0, z + sag(c)), q(c, y1, z1), q(a, y1, z1)], [Vec2::new(a, -y0), Vec2::new(c, -y0), Vec2::new(c, -y1), Vec2::new(a, -y1)], f); b.quad([q(a, y0, z - 0.045 * (1 - k) as f32 - 0.004), q(c, y0, z - 0.045 * (1 - k) as f32 - 0.004), q(c, y0, z + sag(c)), q(a, y0, z + sag(a))], [Vec2::ZERO; 4], f.ao(0.7)); } } for x in [-0.006, full - 0.016] { b.cuboid(q(x, -0.01, -0.09), q(x + 0.022, l, 0.012), 0.002, m); } }); } b.build()
}
