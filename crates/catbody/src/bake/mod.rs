//! Turns anatomy into meshes: skin at four levels of detail, teeth and claws, bone surfaces.
pub mod body;
pub mod dog;
pub mod sdf;
pub mod skeleton;
use crate::asset::{Array, Pack};
use glam::{Vec3, vec3};
use meshopt::{SimplifyOptions, simplify_decoder};
use sdf::*;
use skeleton::Group;

fn s8(v: f32) -> i8 { (v * 127.0).round().clamp(-127.0, 127.0) as i8 }
fn u8n(v: f32) -> u8 { (v * 255.0).round().clamp(0.0, 255.0) as u8 }
/// Simplifies, then numbers only the vertices still used. Returns indices and old vertex numbers.
fn reduce(idx: &[u32], pos: &[Vec3], tris: usize, err: f32) -> (Vec<u32>, Vec<usize>) {
    let p: Vec<[f32; 3]> = pos.iter().map(|p| p.to_array()).collect();
    let out = simplify_decoder(idx, &p, tris * 3, err, SimplifyOptions::None, None);
    let (mut map, mut keep) = (vec![u32::MAX; pos.len()], Vec::new());
    let idx = out.iter().map(|&i| { let i = i as usize; if map[i] == u32::MAX { map[i] = keep.len() as u32; keep.push(i); } map[i] }).collect();
    (idx, keep)
}

/// Everything the baker has to know about one species.
pub struct Recipe {
    pub prims: Vec<Prim>, pub hard: Vec<Group>,
    pub lo: Vec3, pub hi: Vec3,
    pub muscles: &'static [crate::muscles::Muscle],
    pub coat: fn(Vec3, Vec3, &Influence) -> body::Coat,
    /// Share of loose bones in the skin weights.
    pub loose: fn(Vec3, &[(usize, f32)]) -> [(usize, f32); 3],
    /// Face, where weights stay crisp, and the point it is enlarged about for simplification.
    pub face: fn(Vec3) -> bool, pub face_z: f32, pub face_at: Vec3,
    /// Triangles per level of detail.
    pub tris: [usize; 4],
    /// Last touch on the fine mesh, before weights.
    pub finish: fn(&mut Mesh),
    /// Share of triangles kept in teeth and claws.
    pub hard_ratio: f32,
}
fn cat() -> Recipe {
    Recipe { prims: body::skin(), hard: skeleton::hard_parts(), lo: vec3(-0.09, -0.006, -0.455), hi: vec3(0.09, 0.365, 0.3), muscles: &crate::muscles::MUSCLES, coat: body::coat, loose: body::loose, face: |p| p.z > 0.2 && p.y > 0.22, face_z: 0.2, face_at: vec3(0.0, 0.282, 0.2), tris: [17000, 6500, 1900, 620], hard_ratio: 0.12, finish: body::thin_ears }
}
pub fn skin() -> Pack { bake(cat()) }
pub fn dog() -> Pack { bake(dog::recipe()) }
/// The mesher rounds off what is smaller than its cells. This pulls the face back onto the true surface, so that
/// nostrils, lips and the rims of the eyes keep their edges.
fn refine(m: &mut Mesh, prims: &[Prim], face: fn(Vec3) -> bool) {
    m.pos = par(m.pos.len(), |i| { let (p, n) = (m.pos[i], m.nrm[i]); if !face(p) { return p; } let loc = near(prims, p, 0.004); let mut q = p; for _ in 0..3 { q -= n * evaluate(&loc, q) * 0.8; } p + (q - p).clamp_length_max(0.0007) });
}
fn bake(rc: Recipe) -> Pack {
    let prims = &rc.prims;
    let mut m = mesh(prims, rc.lo, rc.hi, 0.00165); refine(&mut m, prims, rc.face); (rc.finish)(&mut m); let m = m;
    let n = m.pos.len();
    eprintln!("skin: {n} vertices, {} triangles", m.idx.len() / 3);
    struct Vert { bones: Influence, mus: [(usize, f32); 2], coat: body::Coat, ao: f32 }
    let verts = par(n, |i| {
        let (p, nr) = (m.pos[i], m.nrm[i]);
        let ds: Vec<(&Prim, f32)> = prims.iter().filter(|q| !q.sub && p.distance(q.c) - q.r < 0.03).map(|q| (q, (q.d)(p))).collect();
        let min = ds.iter().fold(f32::MAX, |a, d| a.min(d.1));
        let sigma = if p.z > rc.face_z || p.y < 0.03 { 0.0022 } else { 0.0065 }; // tighter on face and paws
        let mut acc: Influence = Vec::new();
        for (q, d) in ds {
            let w = (-(d - min) / sigma).exp();
            if w > 0.01 { for (b, v) in (q.bone)(p) { match acc.iter_mut().find(|a| a.0 == b) { Some(a) => a.1 += w * v, None => acc.push((b, w * v)) } } }
        }
        top4(&mut acc);
        let loc: Vec<&Prim> = prims.iter().filter(|q| p.distance(q.c) - q.r < 0.05).collect();
        let ao = [0.006, 0.014, 0.03].iter().map(|s| (evaluate(&loc, p + nr * *s) / s).clamp(0.0, 1.0)).sum::<f32>() / 3.0;
        Vert { mus: body::muscle_skin(rc.muscles, p), coat: (rc.coat)(p, nr, &acc), ao, bones: acc }
    });
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for t in m.idx.chunks(3) { for k in 0..3 { adj[t[k] as usize].push(t[(k + 1) % 3]); } }
    // Relax the coat so hair tracts turn smoothly instead of snapping at bone boundaries.
    let mut fl: Vec<(Vec3, f32)> = verts.iter().map(|v| (v.coat.flow, v.coat.len)).collect();
    for it in 0..14 {
        fl = par(n, |i| {
            let c = adj[i].len() as f32 + 1.0;
            let s = adj[i].iter().fold(fl[i], |a, j| (a.0 + fl[*j as usize].0, a.1 + fl[*j as usize].1));
            (s.0 / c, if it < 5 { s.1 / c } else { fl[i].1 })
        });
    }
    // Relax skin weights too, so joints bend as folds of skin. Face, ears and toes stay crisp.
    let mut w: Vec<Influence> = verts.iter().map(|v| v.bones.clone()).collect();
    for it in 0..80 {
        w = par(n, |i| {
            let p = m.pos[i];
            if (rc.face)(p) || (p.y < 0.03 && it > 2) || (p.y < if p.z > 0.0 { 0.108 } else { 0.125 } && it > 15) || (it > 43 && p.z < 0.05) || adj[i].is_empty() { return w[i].clone(); }
            let k = 0.62 / adj[i].len() as f32;
            let mut a: Influence = w[i].iter().map(|x| (x.0, x.1 * 0.38)).collect();
            for j in &adj[i] { for (b, v) in &w[*j as usize] { match a.iter_mut().find(|a| a.0 == *b) { Some(a) => a.1 += v * k, None => a.push((*b, v * k)) } } }
            a
        });
    }
    let w: Vec<Influence> = par(n, |i| {
        let mut a = w[i].clone(); a.retain(|x| x.1 > 0.004); top4(&mut a);
        let soft = (rc.loose)(m.pos[i], &a); let total: f32 = soft.iter().map(|s| s.1).sum();
        for x in &mut a { x.1 *= 1.0 - total; }
        a.extend(soft.iter().filter(|s| s.1 > 0.01)); top4(&mut a); a
    });
    // Simplify in a space where face and paws are enlarged, so that they keep their detail.
    let warped: Vec<Vec3> = m.pos.iter().map(|p| {
        let (g, c) = if p.z > rc.face_z { (1.0 + 1.6 * ((p.z - rc.face_z) / 0.03).min(1.0), rc.face_at) } else { (if p.y < 0.022 { 1.35 } else { 1.0 }, vec3(0.0, 0.022, p.z)) };
        c + (p - c) * g
    }).collect();
    let mut pack = Pack::default();
    for (lod, tris) in rc.tris.into_iter().enumerate() {
        let (idx, keep) = reduce(&m.idx, &warped, tris, 1.0);
        let (mut nr, mut fw, mut fur, mut si, mut sw, mut mu) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for &i in &keep {
            let (n3, v) = (m.nrm[i], &verts[i]);
            nr.extend([s8(n3.x), s8(n3.y), s8(n3.z), 0]);
            let t = fl[i].0.reject_from_normalized(n3).normalize_or_zero();
            fw.extend([s8(t.x), s8(t.y), s8(t.z), 0]);
            fur.extend([u8n(fl[i].1 * (1.0 - v.coat.bare) / 0.03), u8n(v.coat.bare), u8n(v.coat.inner), u8n(v.ao)]);
            let (mut left, c) = (255u8, w[i].len());
            for k in 0..4 {
                let q = if k + 1 == c { left } else if k < c { u8n(w[i][k].1).min(left) } else { 0 };
                left -= q; si.push(if k < c { w[i][k].0 as u8 } else { 0 }); sw.push(q);
            }
            mu.extend([v.mus[0].0 as u8, v.mus[1].0 as u8, u8n(v.mus[0].1), u8n(v.mus[1].1)]);
        }
        eprintln!("lod{lod}: {} vertices, {} triangles", keep.len(), idx.len() / 3);
        let mut put = |k: &str, a: Array| pack.put(&format!("lod{lod}.{k}"), a);
        put("pos", Array::F32(keep.iter().flat_map(|&i| m.pos[i].to_array()).collect()));
        put("nrm", Array::I8(nr)); put("flow", Array::I8(fw)); put("fur", Array::U8(fur)); put("si", Array::U8(si)); put("sw", Array::U8(sw)); put("mu", Array::U8(mu));
        put("idx", Array::U16(idx.iter().map(|&i| i as u16).collect()));
    }
    rigid(&mut pack, "hard", rc.hard, 0.0004, rc.hard_ratio);
    pack
}
pub fn bones() -> Pack { let mut p = Pack::default(); rigid(&mut p, "bones", skeleton::groups(), 0.0007, 0.08); p }

fn top4(a: &mut Influence) {
    a.sort_by(|a, b| b.1.total_cmp(&a.1)); a.truncate(4);
    let s: f32 = a.iter().map(|x| x.1).sum(); for x in a { x.1 /= s; }
}
/// Rigid parts in one mesh, with a bone index and material per vertex.
fn rigid(pack: &mut Pack, name: &str, groups: Vec<Group>, cell: f32, ratio: f32) {
    let (mut pos, mut nrm, mut bone, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for g in groups {
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for p in g.prims.iter().filter(|p| !p.sub) { let r = p.r + cell * 3.0; lo = lo.min(p.c - r); hi = hi.max(p.c + r); }
        let m = mesh(&g.prims, lo, hi, cell);
        if m.idx.is_empty() { continue; }
        let base = pos.len() as u32 / 3;
        let (ix, keep) = reduce(&m.idx, &m.pos, ((m.idx.len() as f32 * ratio / 3.0) as usize).max(24), 0.5);
        for i in keep { pos.extend(m.pos[i].to_array()); let n = m.nrm[i]; nrm.extend([s8(n.x), s8(n.y), s8(n.z), 0]); bone.extend([g.bone as u8, g.mat, 0, 0]); }
        idx.extend(ix.iter().map(|i| i + base));
    }
    eprintln!("{name}: {} vertices, {} triangles", pos.len() / 3, idx.len() / 3);
    pack.put(&format!("{name}.pos"), Array::F32(pos)); pack.put(&format!("{name}.nrm"), Array::I8(nrm)); pack.put(&format!("{name}.bone"), Array::U8(bone)); pack.put(&format!("{name}.idx"), Array::U32(idx));
}
