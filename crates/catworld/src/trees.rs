//! Trees grown by space colonisation (Runions et al. 2007): branches reach for free light, thickness follows from
//! what each branch has to feed. A few variants per species are grown once and then instanced.
use bevy::prelude::*;
use crate::{mesher::*, region::Species, rng::Rng, textures::*};

/// Trunk height the variants are grown at; instances are scaled to the item's height.
pub const BASE_H: f32 = 4.0;
/// Detail levels: bark and leaves near, bark and leaves middle, both together far.
pub struct Tree { pub bark: [Mesh; 3], pub leaf: [Mesh; 3] }

struct Style { bark: u32, bark_tint: Vec3, leaf: u32, tint: Vec3, points: usize, radius: Vec3, centre: f32, first: f32, reach: f32, droop: f32, up: f32, trunk: f32, card: f32, per: usize }
fn style(s: Species) -> Style { match s {
    Species::Apple => Style { bark: BARK, bark_tint: Vec3::new(0.95, 0.92, 0.9), leaf: LEAF_APPLE, tint: Vec3::ONE, points: 900, radius: Vec3::new(2.5, 1.65, 2.5), centre: 3.35, first: 1.25, reach: 1.3, droop: -0.02, up: 0.05, trunk: 0.19, card: 0.27, per: 7 },
    Species::Birch => Style { bark: BIRCH, bark_tint: Vec3::splat(0.78), leaf: LEAF_BIRCH, tint: Vec3::new(1.0, 1.02, 0.95), points: 780, radius: Vec3::new(1.65, 3.0, 1.65), centre: 5.0, first: 2.1, reach: 1.1, droop: -0.10, up: 0.16, trunk: 0.135, card: 0.25, per: 7 },
    Species::Lime => Style { bark: BARK, bark_tint: Vec3::new(0.80, 0.82, 0.80), leaf: LEAF_APPLE, tint: Vec3::new(1.12, 1.10, 0.85), points: 1100, radius: Vec3::new(2.3, 2.9, 2.3), centre: 4.9, first: 1.9, reach: 1.25, droop: 0.0, up: 0.12, trunk: 0.21, card: 0.27, per: 7 },
} }
struct Node { p: Vec3, parent: usize, kids: Vec<usize>, r: f32 }

pub fn grow(sp: Species, seed: u32) -> Tree {
    let st = style(sp); let mut r = Rng::new(seed * 31 + sp as u32 * 977 + 3); let step = 0.13; let c = Vec3::Y * st.centre; let mut nodes: Vec<Node> = Vec::new();
    // Trunk with a slight lean and wobble, then the leader into the crown.
    let lean = Vec3::new(r.range(-0.05, 0.05), 0.0, r.range(-0.05, 0.05)); let mut p = Vec3::Y * -0.12; let mut dir = Vec3::Y; let leader = if sp == Species::Apple { st.first + 0.5 } else { st.centre + st.radius.y * 0.75 };
    while p.y < leader { let i = nodes.len(); nodes.push(Node { p, parent: i.max(1) - 1, kids: vec![], r: 0.0 }); dir = (dir + lean * 0.35 + Vec3::new(r.range(-0.07, 0.07), 0.05, r.range(-0.07, 0.07))).normalize(); p += dir * step; }
    let trunk_n = nodes.len();
    let mut pts: Vec<Vec3> = (0..st.points).map(|_| { loop { let q = Vec3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)); let l = q.length(); if l > 1.0 || (l < 0.45 && r.chance(0.7)) { continue; } let lump = 1.0 + 0.16 * (q.x * 5.0 + seed as f32).sin() * (q.z * 4.0 + q.y * 3.0).cos(); break c + q * st.radius * lump; } }).collect(); pts.retain(|q| q.y > st.first * 0.8);
    let mut near: Vec<(usize, f32)> = pts.iter().map(|q| nodes.iter().enumerate().filter(|n| n.1.p.y > st.first * 0.8).map(|(i, n)| (i, n.p.distance(*q))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()).collect();
    for it in 0..90 {
        let mut pull: Vec<(Vec3, u32)> = vec![(Vec3::ZERO, 0); nodes.len()]; let reach = if it < 14 { 9.0 } else { st.reach }; for (q, (i, d)) in pts.iter().zip(&near) { if *d < reach { pull[*i].0 += (*q - nodes[*i].p).normalize_or(Vec3::Y); pull[*i].1 += 1; } }
        let from = nodes.len(); for (i, (v, n)) in pull.into_iter().enumerate() { if n == 0 || nodes[i].kids.len() > 3 { continue; } let old = (nodes[i].p - nodes[nodes[i].parent].p).normalize_or(Vec3::Y); let far = (nodes[i].p - c).length() / st.radius.x; let d = (v / n as f32 + old * 0.45 + Vec3::Y * (st.up + st.droop * far * 2.0) + Vec3::new(r.range(-0.16, 0.16), r.range(-0.12, 0.12), r.range(-0.16, 0.16))).normalize_or(Vec3::Y); let p = nodes[i].p + d * step; if nodes[i].kids.iter().any(|k| nodes[*k].p.distance(p) < step * 0.5) { continue; } let id = nodes.len(); nodes.push(Node { p, parent: i, kids: vec![], r: 0.0 }); nodes[i].kids.push(id); }
        if nodes.len() == from { if it >= 14 { break; } continue; }
        for (q, n) in pts.iter().zip(near.iter_mut()) { for (i, m) in nodes.iter().enumerate().skip(from) { let d = m.p.distance(*q); if d < n.1 { *n = (i, d); } } } let mut k = 0; pts.retain(|_| { k += 1; near[k - 1].1 > 0.30 }); near.retain(|n| n.1 > 0.30); if pts.is_empty() { break; }
    }
    for i in 1..trunk_n { let q = nodes[i].parent; if !nodes[q].kids.contains(&i) { nodes[q].kids.insert(0, i); } }
    // Pipe model: a branch carries the cross-section of everything it feeds.
    let e = 2.25; let mut load = vec![0.0f32; nodes.len()]; for i in (0..nodes.len()).rev() { if load[i] == 0.0 { load[i] = 0.0048f32.powf(e); } let q = nodes[i].parent; if q != i { let l = load[i]; load[q] += l + 0.0009f32.powf(e); } nodes[i].r = load[i].powf(1.0 / e); }
    let k = st.trunk / nodes[1].r; for (i, n) in nodes.iter_mut().enumerate() { let t = (n.r / 0.03).min(1.0); n.r *= 1.0 + (k - 1.0) * t; if i < trunk_n { n.r = n.r.max(0.006); } n.r = n.r.min(st.trunk); }
    let top = nodes.iter().map(|n| n.p.y).fold(0.0, f32::max); let flex = |p: Vec3, r: f32| (p.y / top).powf(1.4) * 1.5 + (0.016 - r).max(0.0) * 14.0;
    let mut bark = [Builder::new(), Builder::new(), Builder::new()]; let m = Mat::new(st.bark, st.bark_tint, 0.5);
    // Chains follow the thickest child; the rest start new branches inside the parent.
    let mut stack = vec![(0usize, 0usize)]; while let Some((start, from)) = stack.pop() {
        let mut chain = vec![from]; if from != start { chain.push(start); } let mut i = start; while let Some(&best) = nodes[i].kids.iter().max_by(|a, b| nodes[**a].r.total_cmp(&nodes[**b].r)) { for k in &nodes[i].kids { if *k != best { stack.push((*k, i)); } } chain.push(best); i = best; }
        if chain.len() < 2 { continue; } let mut ps: Vec<Vec3> = chain.iter().map(|i| nodes[*i].p).collect(); for _ in 0..2 { let o = ps.clone(); for k in 1..ps.len() - 1 { ps[k] = o[k] * 0.5 + (o[k - 1] + o[k + 1]) * 0.25; } }
        let r1 = nodes[chain[1]].r; let mut rs: Vec<f32> = chain.iter().map(|i| nodes[*i].r).collect(); if from != start { rs[0] = r1 * 1.25; } let n = rs.len(); rs[n - 1] = 0.0015; let fl: Vec<f32> = ps.iter().zip(&rs).map(|(p, r)| flex(*p, *r)).collect(); let ao = 0.45 + 0.55 * ((ps[n / 2] - c) / st.radius).length().min(1.0); let m = m.ao(if from == start { 1.0 } else { ao });
        if start == 0 { trunk(&mut bark, &ps, &rs, &fl, m, &mut r); continue; }
        bark[0].tube(&ps, &rs, if r1 > 0.05 { 9 } else if r1 > 0.02 { 6 } else { 4 }, m, Some(&fl), false); if r1 > 0.011 { let s = |v: &[Vec3]| v.iter().step_by(2).copied().collect::<Vec<_>>(); let f = |v: &[f32]| v.iter().step_by(2).copied().collect::<Vec<_>>(); bark[1].tube(&s(&ps), &f(&rs), if r1 > 0.04 { 5 } else { 3 }, m, Some(&f(&fl)), false); if r1 > 0.04 { bark[2].tube(&s(&ps), &f(&rs), 3, m, Some(&f(&fl)), false); } }
    }
    let mut leaf = [Builder::new(), Builder::new(), Builder::new()]; let mut n = 0;
    for i in trunk_n..nodes.len() {
        let nd = &nodes[i]; if nd.r > 0.013 { continue; } let q = nd.p; let d = (q - c) / st.radius; let out = (d + Vec3::Y * 0.25).normalize_or(Vec3::Y); let along = (nd.p - nodes[nd.parent].p).normalize_or(Vec3::Y); let deep = d.length(); let ao = (0.30 + 0.70 * crate::rng::smooth(0.35, 1.0, deep)) * (0.72 + 0.28 * ((d.y + 1.0) * 0.5).clamp(0.0, 1.0));
        for k in 0..st.per + usize::from(nd.kids.is_empty()) {
            n += 1; let a = (n as f32) * 2.399 + r.range(-0.4, 0.4); let x = along.any_orthonormal_vector(); let y = along.cross(x); let up = (along * r.range(0.35, 0.9) + (x * a.cos() + y * a.sin()) * 0.75 + out * 0.45 + Vec3::Y * (0.05 + st.droop * 6.0)).normalize_or(Vec3::Y); let side = up.cross(out + Vec3::new(r.range(-0.5, 0.5), r.range(-0.5, 0.5), r.range(-0.5, 0.5))).normalize_or(x); let sz = st.card * r.range(0.72, 1.12); let nn = (out * 0.75 + up.cross(side).normalize_or(out) * up.cross(side).dot(out).signum() * 0.45 + Vec3::Y * 0.15).normalize(); let f = flex(q, 0.004); let cell = r.int(0, 3) as u32; let t = st.tint * r.range(0.85, 1.12);
            leaf[0].card(q, up * sz, side * sz * 0.5, nn, st.leaf, cell, t, ao, f, r.range(0.05, 0.30)); if n % 3 == 0 { leaf[1].flat_card(q, up * sz * 1.5, side * sz * 0.75, nn, st.leaf, cell, t, ao, f); }
            if n % 13 == 0 { leaf[2].flat_card(q - up * sz * 0.8, up * sz * 2.7, side * sz * 1.35, nn, st.leaf, cell, t, ao, f); } let _ = k;
        }
    }
    Tree { bark: bark.map(Builder::build), leaf: leaf.map(Builder::build) }
}

/// The trunk foot swells into roots that run out and dip into the soil.
fn trunk(out: &mut [Builder; 3], ps: &[Vec3], rs: &[f32], fl: &[f32], m: Mat, r: &mut Rng) {
    let lobes = r.int(4, 6) as usize; let ph: Vec<f32> = (0..lobes).map(|i| (i as f32 + r.range(-0.25, 0.25)) / lobes as f32 * std::f32::consts::TAU).collect(); let big = r.range(0.8, 1.25);
    for (lod, sides) in [(0usize, 22usize), (1, 10), (2, 6)] {
        let b = &mut out[lod]; let mut pts = Vec::new(); let mut k = 0; while k < ps.len() { let n = if lod == 0 && ps[k].y < 0.6 { 3 } else { 1 }; if k + 1 < ps.len() { for j in 0..n { let t = j as f32 / n as f32; pts.push((ps[k].lerp(ps[k + 1], t), rs[k] + (rs[k + 1] - rs[k]) * t, fl[k])); } } else { pts.push((ps[k], rs[k], fl[k])); } k += 1 + lod; }
        let start = b.pos.len() as u32; let w = sides as u32 + 1; let r0 = pts[0].1; let mut run = 0.0; let reps = (r0 * std::f32::consts::TAU).max(0.4);
        for (i, (p, rad, f)) in pts.iter().enumerate() { if i > 0 { run += p.distance(pts[i - 1].0); } let y = p.y.max(0.0); let near = (-y / 0.13).exp();
            let shape = |a: f32| { let l: f32 = ph.iter().map(|q| (0.5 + 0.5 * (a - q).cos()).powf(7.0)).sum(); rad * (1.0 + near * (0.16 + 0.95 * big * l) + 0.05 * (a * 3.0 + y * 1.3).sin() + 0.03 * (a * 7.0 - y * 2.0).sin()) };
            for s in 0..=sides { let a = s as f32 / sides as f32 * std::f32::consts::TAU; let e = 0.05; let (d0, d1) = (shape(a - e), shape(a + e)); let rr = shape(a); let rd = Vec3::new(a.cos(), 0.0, -a.sin()); let tg = Vec3::new(-a.sin(), 0.0, -a.cos()); let n = (rd - tg * ((d1 - d0) / (2.0 * e * rr)) + Vec3::Y * near * 0.75).normalize(); b.vertex(V { p: *p + rd * rr, n, uv: Vec2::new(s as f32 / sides as f32 * reps, -run) }, Vec2::new(m.layer as f32, *f), m.tint.extend(m.ao * (0.55 + 0.45 * crate::rng::smooth(0.0, 0.25, y)))); }
            if i > 0 { let (x, y) = (start + (i as u32 - 1) * w, start + i as u32 * w); for s in 0..sides as u32 { b.idx.extend([x + s, x + s + 1, y + s + 1, x + s, y + s + 1, y + s]); } } }
        if lod == 0 { for q in &ph { let l = r.range(0.35, 0.8) * big; let turn = r.range(-0.7, 0.7); let mut pp = Vec::new(); let mut rr = Vec::new(); let base = r0 * 1.25; for j in 0..8 { let t = j as f32 / 7.0; let a = q + turn * t * t; pp.push(Vec3::new(a.cos(), 0.0, -a.sin()) * (base + l * t) + Vec3::Y * (0.045 - 0.085 * t + 0.012 * (t * 9.0 + q).sin())); rr.push(r0 * 0.27 * (1.0 - 0.75 * t)); } b.tube(&pp, &rr, 7, m.ao(0.75), Some(&[0.0; 8]), false); } }
    }
}
