//! The solid world: boxes, cylinders and gable roofs in a grid.

use crate::math::{Point, atan2, exp, hypot, hypot3, sin};
use crate::town::Grid;
use serde::{Deserialize, Serialize};

/// Surface materials. They decide how well claws hold and, in the renderer, how things look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    Bark,
    Wood,
    Ivy,
    Brick,
    Plaster,
    Stone,
    Metal,
    Glass,
    Tile,
    Fabric,
    Leaf,
}

impl Material {
    /// How well claws hold: bark and timber are easy, brick is a scramble, metal and glass are hopeless.
    pub fn grip(self) -> f64 {
        match self {
            Self::Bark | Self::Ivy => 1.0,
            Self::Wood => 0.95,
            Self::Fabric => 0.8,
            Self::Stone => 0.4,
            Self::Brick => 0.32,
            Self::Tile => 0.3,
            Self::Plaster => 0.22,
            Self::Metal | Self::Glass | Self::Leaf => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    Box,
    /// Upright, radius in `half_x`.
    Cylinder,
    /// Ridge along the shape's own X axis, eaves at `bottom`, ridge at `top`.
    Gable,
}

/// One solid piece of an item, in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Shape {
    pub id: u32,
    pub item: u32,
    pub kind: ShapeKind,
    pub x: f64,
    pub z: f64,
    pub bottom: f64,
    pub top: f64,
    pub half_x: f64,
    pub half_z: f64,
    /// Cosine and sine of the shape's yaw.
    pub cos: f64,
    pub sin: f64,
    pub material: Material,
    /// True once broken: no longer solid.
    pub gone: bool,
}

impl Shape {
    /// World point to the shape's own axes.
    pub(crate) fn local(&self, x: f64, z: f64) -> (f64, f64) {
        self.turn_in(x - self.x, z - self.z)
    }
    /// World direction to the shape's own axes.
    pub(crate) fn turn_in(&self, dx: f64, dz: f64) -> (f64, f64) {
        (dx * self.cos - dz * self.sin, dx * self.sin + dz * self.cos)
    }
    /// Direction in the shape's own axes to the world's.
    pub(crate) fn turn_out(&self, lx: f64, lz: f64) -> (f64, f64) {
        (
            lx * self.cos + lz * self.sin,
            -lx * self.sin + lz * self.cos,
        )
    }
    /// Top surface at a point, or `None` outside the footprint grown by `r`.
    pub fn top_at(&self, x: f64, z: f64, r: f64) -> Option<f64> {
        if self.kind == ShapeKind::Cylinder {
            let (dx, dz, reach) = (x - self.x, z - self.z, self.half_x + r);
            return (dx * dx + dz * dz <= reach * reach).then_some(self.top);
        }
        let (lx, lz) = self.local(x, z);
        if lx.abs() > self.half_x + r || lz.abs() > self.half_z + r {
            return None;
        }
        Some(match self.kind {
            ShapeKind::Gable => {
                self.bottom + (self.top - self.bottom) * (1.0 - (lz.abs() / self.half_z).min(1.0))
            }
            _ => self.top,
        })
    }
}

/// A push out of a wall: unit direction away from it, and how far.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub nx: f64,
    pub nz: f64,
    pub depth: f64,
    pub shape: u32,
}

/// The surface under a point. `shape` is `None` on bare terrain.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub y: f64,
    pub shape: Option<u32>,
}

/// Height of the bare ground.
#[derive(Clone, Debug, Default)]
pub enum Terrain {
    #[default]
    Flat,
    /// Blocks at height 0, roads a kerb lower, and a hill in every park.
    Town {
        grid: Grid,
        parks: Vec<Point>,
        ponds: Vec<Pond>,
    },
}

/// Water lying in a hollow. Its edge wobbles a little, exactly as the renderer draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pond {
    pub x: f64,
    pub z: f64,
    pub half_x: f64,
    pub half_z: f64,
}

impl Pond {
    /// Height of every water surface.
    pub const SURFACE: f64 = -0.13;
    /// How far the bed lies below the ground around it, in the middle.
    pub const DEPTH: f64 = 0.48;
    /// A cat in deeper water than this swims, with its back just out of it.
    const SWIMS_AT: f64 = 0.17;

    /// How far the bed lies below the ground around it.
    fn dip(&self, x: f64, z: f64) -> f64 {
        let (qx, qz) = ((x - self.x) / self.half_x, (z - self.z) / self.half_z);
        let far = hypot(qx, qz);
        if far > 1.1 {
            return 0.0;
        }
        let a = atan2(qz, qx);
        let r = far / (0.90 + 0.06 * sin(a * 3.0 + 1.0) + 0.04 * sin(a * 5.0 + 2.0));
        if r >= 1.0 {
            return 0.0;
        }
        // To the power of 0.7, near enough, out of roots that every machine gets right to the last bit.
        let half = (1.0 - r * r).sqrt();
        let eighth = half.sqrt().sqrt();
        Self::DEPTH * half * eighth * eighth.sqrt()
    }
}

/// Height of the pavement above the road.
pub const KERB: f64 = 0.1;

impl Terrain {
    /// Where a cat's paws end up: the ground, or the bed of a pond, or just below the surface of water too
    /// deep to stand in.
    pub fn floor(&self, x: f64, z: f64) -> f64 {
        let bed = self.height(x, z) - self.dip(x, z);
        if bed < Pond::SURFACE {
            bed.max(Pond::SURFACE - Pond::SWIMS_AT)
        } else {
            bed
        }
    }
    fn dip(&self, x: f64, z: f64) -> f64 {
        let Self::Town { ponds, .. } = self else {
            return 0.0;
        };
        ponds.iter().map(|p| p.dip(x, z)).fold(0.0, f64::max)
    }
    /// 0 on dry land, 1 where a cat has to swim.
    pub fn wading(&self, x: f64, z: f64) -> f64 {
        if self.dip(x, z) == 0.0 {
            return 0.0;
        }
        ((Pond::SURFACE - self.floor(x, z)) / Pond::SWIMS_AT).clamp(0.0, 1.0)
    }

    /// The ground as if ponds were filled in. The renderer cuts their basins itself.
    pub fn height(&self, x: f64, z: f64) -> f64 {
        let Self::Town { grid, parks, .. } = self else {
            return 0.0;
        };
        let d = grid.road_distance(x, z);
        let mut h = if d > 3.25 {
            0.0
        } else if d > 3.15 {
            -KERB * (3.25 - d) * 10.0
        } else {
            -KERB
        };
        for park in parks {
            let (px, pz) = (x - park.x, z - park.z);
            if px.abs() < 22.0 && pz.abs() < 22.0 {
                let hill = 2.1 * exp(-((px - 7.0) * (px - 7.0) + (pz + 6.0) * (pz + 6.0)) / 46.0);
                let ripple = 0.12 * sin(px * 0.4) * sin(pz * 0.37);
                h += hill + ripple * (1.0 - px.abs().max(pz.abs()) / 22.0);
            }
        }
        h
    }
}

const CELL: f64 = 4.0;

/// Static collision world. Reading it never changes it, so the renderer can share it.
#[derive(Clone, Debug)]
pub struct Collision {
    pub shapes: Vec<Shape>,
    pub terrain: Terrain,
    /// Shape ids per square cell, `side` × `side`. Anything beyond the rim is kept in the rim cells.
    cells: Vec<Vec<u32>>,
    /// First cell of each shape, so that a search reports a shape spanning several cells once.
    first_cell: Vec<(i32, i32)>,
    side: i32,
}

impl Default for Collision {
    fn default() -> Self {
        Self::new(64.0, Terrain::Flat)
    }
}

impl Collision {
    /// `reach` is the distance from the centre to the farthest edge that matters.
    pub fn new(reach: f64, terrain: Terrain) -> Self {
        let side = 2 * (reach / CELL).ceil() as i32 + 2;
        Self {
            shapes: Vec::new(),
            terrain,
            cells: vec![Vec::new(); (side * side) as usize],
            first_cell: Vec::new(),
            side,
        }
    }

    fn cell(&self, v: f64) -> i32 {
        ((v / CELL).floor() as i32 + self.side / 2).clamp(0, self.side - 1)
    }
    fn span(&self, x: f64, z: f64, r: f64) -> [i32; 4] {
        [
            self.cell(x - r),
            self.cell(x + r),
            self.cell(z - r),
            self.cell(z + r),
        ]
    }

    /// Adds a shape; its `id` is assigned here.
    pub fn add(&mut self, shape: Shape) -> u32 {
        let id = self.shapes.len() as u32;
        let reach = match shape.kind {
            ShapeKind::Cylinder => shape.half_x,
            _ => hypot(shape.half_x, shape.half_z),
        };
        let [i0, i1, j0, j1] = self.span(shape.x, shape.z, reach);
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.cells[(i * self.side + j) as usize].push(id);
            }
        }
        self.first_cell.push((i0, j0));
        self.shapes.push(Shape { id, ..shape });
        id
    }

    /// Adds an unrotated box that belongs to no item. Handy for test courses.
    pub fn add_box(
        &mut self,
        x: f64,
        z: f64,
        half: (f64, f64),
        y: (f64, f64),
        material: Material,
    ) -> u32 {
        self.add(Shape {
            id: 0,
            item: 0,
            kind: ShapeKind::Box,
            x,
            z,
            bottom: y.0,
            top: y.1,
            half_x: half.0,
            half_z: half.1,
            cos: 1.0,
            sin: 0.0,
            material,
            gone: false,
        })
    }

    /// Solid shapes whose cells touch a square around a point, each once, always in the same order.
    pub fn near(&self, x: f64, z: f64, r: f64) -> impl Iterator<Item = &Shape> {
        let [i0, i1, j0, j1] = self.span(x, z, r);
        (i0..=i1).flat_map(move |i| {
            (j0..=j1).flat_map(move |j| {
                self.cells[(i * self.side + j) as usize]
                    .iter()
                    .filter_map(move |&id| {
                        let (si, sj) = self.first_cell[id as usize];
                        let shape = &self.shapes[id as usize];
                        (si.max(i0) == i && sj.max(j0) == j && !shape.gone).then_some(shape)
                    })
            })
        })
    }

    /// Highest surface at or below `y_max`, within `r` of a point.
    pub fn ground_within(&self, x: f64, z: f64, y_max: f64, r: f64) -> Ground {
        let mut best = Ground {
            y: self.terrain.floor(x, z),
            shape: None,
        };
        for shape in self.near(x, z, r) {
            if let Some(top) = shape.top_at(x, z, r)
                && top <= y_max
                && top > best.y
            {
                best = Ground {
                    y: top,
                    shape: Some(shape.id),
                };
            }
        }
        best
    }
    /// Highest surface at or below `y_max` that a paw at this point would touch.
    pub fn ground(&self, x: f64, z: f64, y_max: f64) -> Ground {
        self.ground_within(x, z, y_max, 0.035)
    }

    /// Lowest underside above `y`, or infinity under open sky.
    pub fn ceiling(&self, x: f64, z: f64, y: f64) -> f64 {
        let r = 0.05;
        self.near(x, z, r)
            .filter(|s| s.bottom > y && s.top_at(x, z, r).is_some())
            .fold(f64::INFINITY, |low, s| low.min(s.bottom))
    }

    /// Deepest overlap of an upright cylinder spanning `y` at a point. `None` when free.
    pub fn overlap(&self, x: f64, z: f64, y: (f64, f64), r: f64) -> Option<Contact> {
        self.overlap_gripping(x, z, y, r, 0.0)
    }
    /// As [`overlap`](Self::overlap), counting only surfaces with at least `min_grip`.
    pub fn overlap_gripping(
        &self,
        x: f64,
        z: f64,
        y: (f64, f64),
        r: f64,
        min_grip: f64,
    ) -> Option<Contact> {
        let mut best: Option<Contact> = None;
        for shape in self.near(x, z, r) {
            if shape.bottom >= y.1 || shape.top <= y.0 || shape.material.grip() < min_grip {
                continue;
            }
            if shape.kind == ShapeKind::Gable && shape.top_at(x, z, r).is_none_or(|top| top <= y.0)
            {
                continue;
            }
            if let Some(contact) = push_out(shape, x, z, r)
                && contact.depth > best.map_or(0.0, |b| b.depth)
            {
                best = Some(contact);
            }
        }
        best
    }

    /// Distance to the first obstruction along a unit direction, up to `max`. `pad` thickens the world.
    pub fn ray(&self, origin: [f64; 3], dir: [f64; 3], max: f64, pad: f64) -> f64 {
        self.ray_through(origin, dir, max, pad, |_| false)
    }
    /// As [`ray`](Self::ray), passing through every shape for which `ignore` is true.
    pub fn ray_through(
        &self,
        origin: [f64; 3],
        dir: [f64; 3],
        max: f64,
        pad: f64,
        ignore: impl Fn(&Shape) -> bool,
    ) -> f64 {
        let ([ox, oy, oz], [dx, dy, dz]) = (origin, dir);
        let mut best = max;
        let mut t = 0.0;
        while t < max {
            for shape in self.near(ox + dx * t, oz + dz * t, CELL * 0.5 + pad) {
                if !ignore(shape)
                    && let Some(hit) = ray_shape(shape, origin, dir, best, pad)
                {
                    best = best.min(hit);
                }
            }
            t += CELL * 0.9;
        }
        if dy < -1e-4 {
            let mut t = 0.1;
            while t < best {
                if oy + dy * t < self.terrain.height(ox + dx * t, oz + dz * t) + pad {
                    return t;
                }
                t += 0.35;
            }
        }
        best
    }
    /// True when nothing solid stands between two points.
    pub fn clear(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = hypot3(d[0], d[1], d[2]);
        length < 1e-6 || self.ray(a, d.map(|v| v / length), length, 0.0) > length - 0.2
    }
}

fn push_out(shape: &Shape, x: f64, z: f64, r: f64) -> Option<Contact> {
    if shape.kind == ShapeKind::Cylinder {
        let (dx, dz) = (x - shape.x, z - shape.z);
        let l = hypot(dx, dz).max(1e-6);
        return Some(Contact {
            nx: dx / l,
            nz: dz / l,
            depth: shape.half_x + r - l,
            shape: shape.id,
        });
    }
    let (lx, lz) = shape.local(x, z);
    let ox = lx - lx.clamp(-shape.half_x, shape.half_x);
    let oz = lz - lz.clamp(-shape.half_z, shape.half_z);
    let l = hypot(ox, oz);
    let (ux, uz, depth) = if l > 1e-6 {
        if l >= r {
            return None;
        }
        (ox / l, oz / l, r - l)
    } else {
        // The point is inside: leave through the nearest side.
        let (ex, ez) = (shape.half_x - lx.abs(), shape.half_z - lz.abs());
        let away = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
        if ex < ez {
            (away(lx), 0.0, ex + r)
        } else {
            (0.0, away(lz), ez + r)
        }
    };
    let (nx, nz) = shape.turn_out(ux, uz);
    Some(Contact {
        nx,
        nz,
        depth,
        shape: shape.id,
    })
}

/// The part of a ray inside a shape, from `.0` to `.1`.
struct Stretch(f64, f64);

impl Stretch {
    /// Keeps the part where `o + d·t` lies in `low..high`.
    fn clip(&mut self, o: f64, d: f64, low: f64, high: f64) {
        if d.abs() < 1e-9 {
            if o < low || o > high {
                self.1 = -1.0;
            }
            return;
        }
        let (a, b) = ((low - o) / d, (high - o) / d);
        self.0 = self.0.max(a.min(b));
        self.1 = self.1.min(a.max(b));
    }
}

fn ray_shape(
    shape: &Shape,
    [ox, oy, oz]: [f64; 3],
    [dx, dy, dz]: [f64; 3],
    max: f64,
    pad: f64,
) -> Option<f64> {
    let mut s = Stretch(0.0, max);
    s.clip(oy, dy, shape.bottom - pad, shape.top + pad);
    if shape.kind == ShapeKind::Cylinder {
        let (x, z, r) = (ox - shape.x, oz - shape.z, shape.half_x + pad);
        let (a, b, c) = (dx * dx + dz * dz, x * dx + z * dz, x * x + z * z - r * r);
        let q = b * b - a * c;
        if q < 0.0 {
            return None;
        }
        if a > 1e-9 {
            s.0 = s.0.max((-b - q.sqrt()) / a);
            s.1 = s.1.min((-b + q.sqrt()) / a);
        }
    } else {
        let ((x, z), (ux, uz)) = (shape.local(ox, oz), shape.turn_in(dx, dz));
        s.clip(x, ux, -shape.half_x - pad, shape.half_x + pad);
        s.clip(z, uz, -shape.half_z - pad, shape.half_z + pad);
    }
    if s.0 > s.1 {
        return None;
    }
    if shape.kind == ShapeKind::Gable {
        return (0..=12)
            .map(|k| s.0 + (s.1 - s.0) * f64::from(k) / 12.0)
            .find(|t| {
                let top = shape.top_at(ox + dx * t, oz + dz * t, pad);
                top.is_some_and(|top| oy + dy * t < top + pad)
            });
    }
    Some(s.0)
}
