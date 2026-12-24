//! From the simulation's town to what the renderer needs. Items keep their index, so `items[i]` here is `town.items[i]`.
use bevy::prelude::*;
use catsim::town::{BlockKind, Town};
pub use catsim::town::ItemType as ItemKind;
use std::sync::Arc;

/// One thing. `x, z` is its centre and `y` its foot; `w, h, d` its size across, up and along; +z of the item is its front.
/// `seed` (0..1) decides every variation. `holes` are cat-sized gaps along x: (centre, width, height).
#[derive(Clone, Debug)]
pub struct Item { pub kind: ItemKind, pub x: f32, pub y: f32, pub z: f32, pub yaw: f32, pub w: f32, pub h: f32, pub d: f32, pub seed: f32, pub holes: Vec<Vec3>, /// Sine and cosine of `yaw`.
    turn: (f32, f32) }
impl Item {
    pub fn transform(&self) -> Transform { Transform::from_xyz(self.x, self.y, self.z).with_rotation(Quat::from_rotation_y(self.yaw)) }
    pub fn xz(&self) -> Vec2 { Vec2::new(self.x, self.z) }
    /// World point to item-local (x across, z towards the front).
    pub fn local(&self, p: Vec2) -> Vec2 { let (s, c) = self.turn; let d = p - self.xz(); Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c) }
    pub fn world(&self, p: Vec2) -> Vec2 { let (s, c) = self.turn; self.xz() + Vec2::new(p.x * c + p.y * s, p.y * c - p.x * s) }
    /// Distance from the footprint, negative inside.
    pub fn distance(&self, p: Vec2) -> f32 { let q = self.local(p).abs() - Vec2::new(self.w, self.d) * 0.5; q.max(Vec2::ZERO).length() + q.max_element().min(0.0) }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paving { Slabs, Setts }
#[derive(Clone)]
pub struct Layout {
    pub items: Vec<Item>,
    /// Garden paths, drives and patios: rectangles on the ground (min, max). The town itself does not list them.
    pub paving: Vec<(Vec2, Vec2, Paving)>,
    /// Trails that cats have worn.
    pub trails: Vec<Vec<Vec2>>,
    /// Area covered by the ground map; square, a little larger than the town.
    pub min: Vec2, pub size: f32,
    pub town: Arc<Town>,
    ponds: Vec<Item>,
}
impl Layout {
    pub fn new(town: Arc<Town>) -> Self {
        let items: Vec<Item> = town.items.iter().map(|i| { let (p, s) = (i.position(), i.size()); Item { kind: i.kind, x: p.x, y: p.y, z: p.z, yaw: i.yaw as f32, w: s.x, h: s.y, d: s.z, seed: if i.kind == ItemKind::Bough { i.seed as f32 } else { (i.seed as f32).clamp(0.0, 0.9999) }, holes: i.holes.iter().map(|h| Vec3::new(h.x as f32, h.w as f32, h.h as f32)).collect(), turn: (i.yaw as f32).sin_cos() } }).collect();
        let homes = |i: usize| town.items[i].block.is_some_and(|b| town.blocks[b].kind == BlockKind::Homes); let mut paving = Vec::new(); 
        let mut add = |a: Vec2, b: Vec2, k| paving.push((a.min(b), a.max(b), k));
        for (n, i) in items.iter().enumerate() {
            if i.kind == ItemKind::House {
                // From the door towards the street, along the hedge to the gate, and out.
                let (door, front, line) = (i.w * 0.12, i.d * 0.5, 8.0); let fence: Vec<(f32, f32)> = items.iter().filter(|o| matches!(o.kind, ItemKind::Picket | ItemKind::Hedge)).filter_map(|o| { let q = i.local(o.xz()); ((q.y - line).abs() < 0.5 && q.x.abs() < 14.0).then_some((q.x - o.w * 0.5, q.x + o.w * 0.5)) }).collect();
                let free = |x: f32| fence.iter().all(|(a, b)| x + 0.5 < *a || x - 0.5 > *b); let gate = (0..60).map(|k| door + (k / 2) as f32 * 0.15 * if k % 2 == 0 { 1.0 } else { -1.0 }).find(|x| free(*x)).unwrap_or(door);
                add(i.world(Vec2::new(door - 0.5, front - 0.1)), i.world(Vec2::new(door + 0.5, line - 0.95)), Paving::Slabs); add(i.world(Vec2::new(door.min(gate) - 0.5, line - 1.4)), i.world(Vec2::new(door.max(gate) + 0.5, line - 0.5)), Paving::Slabs); add(i.world(Vec2::new(gate - 0.5, line - 0.95)), i.world(Vec2::new(gate + 0.5, line + 0.5)), Paving::Slabs);
                add(i.world(Vec2::new(-i.w * 0.5 + 0.3, -front - 3.2)), i.world(Vec2::new(i.w * 0.5 - 2.0, -front + 0.1)), if i.seed < 0.5 { Paving::Setts } else { Paving::Slabs });
            }
            if i.kind == ItemKind::Car && homes(n) { let s = if (i.z - town.blocks[town.items[n].block.unwrap()].z as f32) > 0.0 { 1.0 } else { -1.0 }; let (a, b) = (Vec2::new(i.x - 1.15, i.z - s * 2.4), Vec2::new(i.x + 1.15, i.z + s * 2.6)); add(a, b, Paving::Setts); }
        }
        let half = town.grid.limit_x().max(town.grid.limit_z()) as f32 + 6.0; let trails = town.cat_paths.iter().map(|p| p.iter().map(|q| Vec2::new(q.x as f32, q.z as f32)).collect()).collect();
        let ponds = items.iter().filter(|i| i.kind == ItemKind::Pond).cloned().collect(); Self { items, paving, trails, min: Vec2::splat(-half), size: half * 2.0, town, ponds }
    }
    pub fn ponds(&self) -> impl Iterator<Item = &Item> { self.ponds.iter() }
    /// Height of the ground: the simulation's terrain, with the pond basin cut into it.
    pub fn height(&self, p: Vec2) -> f32 { self.town.collision.terrain.height(f64::from(p.x), f64::from(p.y)) as f32 - self.pond_depth(p) }
    /// How deep the pond basin is at a point; 0 outside.
    pub fn pond_depth(&self, p: Vec2) -> f32 { self.ponds().map(|i| { let q = i.local(p) / Vec2::new(i.w, i.d) * 2.0; if q.length() > 1.1 { return 0.0; } let a = q.y.atan2(q.x); let r = q.length() / (0.90 + 0.06 * (a * 3.0 + 1.0).sin() + 0.04 * (a * 5.0 + 2.0).sin()); if r >= 1.0 { 0.0 } else { 0.48 * (1.0 - r * r).powf(0.7) } }).fold(0.0, f32::max) }
    pub fn road(&self, p: Vec2) -> f32 { self.town.grid.road_distance(f64::from(p.x), f64::from(p.y)) as f32 }
}
