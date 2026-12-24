//! Placing things: the tools every kind of block is built with, and the walk over the whole plan.

use super::{
    Block, BlockKind, CoverMap, FoodSpot, Grid, Hole, Item, ItemType, Nav, PITCH, Town, TownPlan,
};
use crate::collision::{Collision, Material, Pond, Shape, ShapeKind, Terrain};
use crate::math::{PI, Point, Rng, atan2, cos, hypot, sin};

pub(super) type Spot = (f64, f64);
/// Upper end of a random yaw. Not quite a full circle, and kept so: more digits would move the whole town.
#[allow(clippy::approx_constant)]
pub(super) const ANY_TURN: f64 = 6.28;

pub(super) struct Builder {
    pub rng: Rng,
    pub collision: Collision,
    pub items: Vec<Item>,
    pub food: Vec<FoodSpot>,
    pub lots: Vec<Point>,
    pub block: Option<usize>,
}

/// The strips a boundary can be made of.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Strip {
    Fence,
    Picket,
    Wall,
    Hedge,
}

impl Builder {
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        self.rng.range(low, high)
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.rng.chance(p)
    }
    /// True when nothing solid is within `r` of a spot between two heights.
    pub fn free(&self, (x, z): Spot, y: (f64, f64), r: f64) -> bool {
        self.collision.overlap(x, z, y, r).is_none()
    }

    /// Places an item without solid parts. Height 0 means standing on the ground.
    pub fn item(
        &mut self,
        kind: ItemType,
        (x, z): Spot,
        yaw: f64,
        (w, h, d): (f64, f64, f64),
        y: f64,
    ) -> u32 {
        let id = self.items.len() as u32;
        let y = if y == 0.0 {
            self.collision.terrain.height(x, z).max(0.0)
        } else {
            y
        };
        let seed = self.rng.unit();
        self.items.push(Item {
            id,
            kind,
            x,
            y,
            z,
            yaw,
            w,
            h,
            d,
            seed,
            block: self.block,
            holes: Vec::new(),
            shapes: Vec::new(),
            broken: false,
        });
        id
    }

    fn part(
        &mut self,
        item: u32,
        kind: ShapeKind,
        (lx, lz): Spot,
        y: Spot,
        half: Spot,
        material: Material,
    ) {
        let it = &mut self.items[item as usize];
        let (c, s) = (cos(it.yaw), sin(it.yaw));
        it.shapes.push(self.collision.add(Shape {
            id: 0,
            item,
            kind,
            x: it.x + lx * c + lz * s,
            z: it.z - lx * s + lz * c,
            bottom: it.y + y.0,
            top: it.y + y.1,
            half_x: half.0,
            half_z: half.1,
            cos: c,
            sin: s,
            material,
            gone: false,
        }));
    }
    /// Adds a solid box: position, heights and half sizes in the item's own axes.
    pub fn slab(&mut self, item: u32, at: Spot, y: Spot, half: Spot, material: Material) {
        self.part(item, ShapeKind::Box, at, y, half, material);
    }
    pub fn gable(&mut self, item: u32, at: Spot, y: Spot, half: Spot, material: Material) {
        self.part(item, ShapeKind::Gable, at, y, half, material);
    }
    pub fn pole(&mut self, item: u32, at: Spot, y: Spot, radius: f64, material: Material) {
        self.part(item, ShapeKind::Cylinder, at, y, (radius, radius), material);
    }

    /// An item that is one solid box.
    pub fn boxed(
        &mut self,
        kind: ItemType,
        at: Spot,
        yaw: f64,
        size: (f64, f64, f64),
        material: Material,
    ) -> u32 {
        self.boxed_at(kind, at, 0.0, yaw, size, material)
    }
    pub fn boxed_at(
        &mut self,
        kind: ItemType,
        at: Spot,
        y: f64,
        yaw: f64,
        size: (f64, f64, f64),
        material: Material,
    ) -> u32 {
        let it = self.item(kind, at, yaw, size, y);
        self.slab(
            it,
            (0.0, 0.0),
            (0.0, size.1),
            (size.0 / 2.0, size.2 / 2.0),
            material,
        );
        it
    }
    /// An item that is one upright cylinder, turned at random.
    pub fn round(
        &mut self,
        kind: ItemType,
        at: Spot,
        radius: f64,
        h: f64,
        material: Material,
    ) -> u32 {
        let yaw = self.range(0.0, ANY_TURN);
        let it = self.item(kind, at, yaw, (radius * 2.0, h, radius * 2.0), 0.0);
        self.pole(it, (0.0, 0.0), (0.0, h), radius, material);
        it
    }

    /// A straight boundary in panels, leaving out those whose middle lies inside `gap`.
    pub fn strip(&mut self, strip: Strip, a: Spot, b: Spot, h: f64, gap: Option<Spot>) {
        let (kind, panel, thick, material) = match strip {
            Strip::Fence => (ItemType::Fence, 1.83, 0.07, Material::Wood),
            Strip::Picket => (ItemType::Picket, 1.83, 0.07, Material::Wood),
            Strip::Wall => (ItemType::Wall, 3.0, 0.22, Material::Brick),
            Strip::Hedge => (ItemType::Hedge, 3.0, 0.7, Material::Leaf),
        };
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let length = hypot(dx, dz);
        let n = (length / panel + 0.5).floor().max(1.0);
        let (w, yaw) = (length / n, -atan2(dz, dx));
        for k in 0..n as u32 {
            let t = (f64::from(k) + 0.5) * w;
            if gap.is_none_or(|(from, to)| t <= from || t >= to) {
                let at = (a.0 + dx * t / length, a.1 + dz * t / length);
                self.boxed(kind, at, yaw, (w, h, thick), material);
            }
        }
    }

    /// Cats have made holes in many a hedge.
    fn open_hedges(&mut self, nav: &mut Nav) {
        /// Share of hedges with a hole.
        const SHARE: f64 = 0.4;
        const WIDTH: f64 = 0.36;
        const HEIGHT: f64 = 0.4;
        /// Hedge to leave standing at either end.
        const REST: f64 = 0.3;
        for id in 0..self.items.len() {
            let it = &self.items[id];
            if it.kind != ItemType::Hedge {
                continue;
            }
            let shape = self.collision.shapes[it.shapes[0] as usize];
            let most = shape.half_x - REST - WIDTH / 2.0;
            if it.seed > SHARE || most <= 0.0 {
                continue;
            }
            let x = (it.seed / SHARE * 2.0 - 1.0) * most;
            let end = |side: f64| {
                let (dx, dz) = shape.turn_out(x, side * (shape.half_z + 0.25));
                Point {
                    x: shape.x + dx,
                    z: shape.z + dz,
                }
            };
            let ends = [end(-1.0), end(1.0)];
            if ends
                .iter()
                .any(|&p| !self.free((p.x, p.z), (0.05, 0.6), 0.15))
            {
                continue;
            }
            // One piece left of the hole, one right of it, one above.
            let (left, right) = (
                x - WIDTH / 2.0 + shape.half_x,
                shape.half_x - x - WIDTH / 2.0,
            );
            let piece = |middle: f64, half: f64, bottom: f64| {
                let (dx, dz) = shape.turn_out(middle, 0.0);
                Shape {
                    x: shape.x + dx,
                    z: shape.z + dz,
                    half_x: half,
                    bottom,
                    ..shape
                }
            };
            let foot = shape.bottom;
            self.collision.shapes[shape.id as usize] =
                piece(left / 2.0 - shape.half_x, left / 2.0, foot);
            let more = [
                piece(shape.half_x - right / 2.0, right / 2.0, foot),
                piece(x, WIDTH / 2.0, foot + HEIGHT),
            ];
            let more = more.map(|p| self.collision.add(p));
            self.items[id].shapes.extend(more);
            self.items[id].holes.push(Hole {
                x,
                w: WIDTH,
                h: HEIGHT,
            });
            let (dx, dz) = shape.turn_out(x, 0.0);
            let middle = Point {
                x: shape.x + dx,
                z: shape.z + dz,
            };
            nav.open_hole(middle, ends);
        }
    }

    /// A trunk with two or three boughs wide enough to walk on.
    pub fn tree(&mut self, at: Spot, scale: f64) {
        let h = self.range(3.2, 4.6) * scale;
        let radius = self.range(0.15, 0.24) * scale;
        let yaw = self.range(0.0, ANY_TURN);
        let trunk = self.item(
            ItemType::Tree,
            at,
            yaw,
            (radius * 2.0, h, radius * 2.0),
            0.0,
        );
        self.pole(trunk, (0.0, 0.0), (-0.1, h), radius, Material::Bark);
        let base = self.items[trunk as usize].y;
        let mut turn = self.range(0.0, ANY_TURN);
        for k in 0..self.rng.int(2, 3) {
            let length = self.range(1.5, 2.5) * scale;
            let y = base + h * self.range(0.6, 0.92);
            let middle = (
                at.0 + cos(turn) * length * 0.5,
                at.1 - sin(turn) * length * 0.5,
            );
            let size = (length, 0.14, 0.13);
            let bough = self.boxed_at(ItemType::Bough, middle, y, turn, size, Material::Bark);
            self.items[bough as usize].seed = f64::from(k);
            turn += self.range(1.7, 2.6);
        }
    }

    pub fn car(&mut self, at: Spot, yaw: f64) {
        let it = self.item(ItemType::Car, at, yaw, (1.76, 1.44, 4.2), 0.0);
        self.slab(it, (0.0, 0.0), (0.2, 0.86), (0.88, 2.1), Material::Metal);
        self.slab(
            it,
            (0.0, -0.25),
            (0.86, 1.44),
            (0.68, 1.05),
            Material::Metal,
        );
        for wheel in [(-0.72, 1.3), (0.72, 1.3), (-0.72, -1.3), (0.72, -1.3)] {
            self.slab(it, wheel, (0.0, 0.6), (0.12, 0.31), Material::Metal);
        }
    }

    pub fn bin(&mut self, at: Spot, yaw: f64) {
        let item = self.boxed(ItemType::Bin, at, yaw, (0.56, 1.05, 0.66), Material::Metal);
        self.food_at(at, item);
    }
    pub fn food_at(&mut self, (x, z): Spot, item: u32) {
        self.food.push(FoodSpot { x, z, item });
    }

    pub fn greenhouse(&mut self, at: Spot, yaw: f64) {
        let it = self.item(ItemType::Greenhouse, at, yaw, (2.0, 1.9, 2.4), 0.0);
        self.slab(it, (0.0, 0.0), (0.0, 1.55), (1.0, 1.2), Material::Glass);
        self.gable(it, (0.0, 0.0), (1.55, 2.05), (1.0, 1.2), Material::Glass);
    }

    /// Scatters up to `n` small breakable things around a spot, where there is room.
    pub fn clutter(&mut self, (x, z): Spot, n: usize, kinds: &[ItemType]) {
        for _ in 0..n {
            let kind = self.rng.pick(kinds);
            let at = (x + self.range(-1.2, 1.2), z + self.range(-1.2, 1.2));
            if !self.free(at, (0.05, 0.5), 0.3) {
                continue;
            }
            match kind {
                ItemType::Pot => {
                    let (r, h) = (self.range(0.12, 0.2), self.range(0.24, 0.38));
                    self.round(kind, at, r, h, Material::Stone);
                }
                ItemType::Bottle => {
                    self.round(kind, at, 0.038, 0.3, Material::Glass);
                }
                ItemType::Gnome => {
                    self.round(kind, at, 0.1, 0.42, Material::Stone);
                }
                ItemType::Box => {
                    let yaw = self.range(0.0, 3.0);
                    let size = (
                        self.range(0.4, 0.7),
                        self.range(0.3, 0.5),
                        self.range(0.35, 0.55),
                    );
                    self.boxed(kind, at, yaw, size, Material::Fabric);
                }
                ItemType::Crate => {
                    let yaw = self.range(0.0, 3.0);
                    self.boxed(kind, at, yaw, (0.55, 0.42, 0.42), Material::Wood);
                }
                other => unreachable!("{other:?} is not clutter"),
            }
        }
    }

    /// Lamps, a scent post and a den: what every block has.
    fn furnish(&mut self, (x, z): Spot) -> ([Point; 3], Point) {
        let mut posts = [Point::default(); 3];
        let e = PITCH / 2.0 - 4.1;
        for (post, side) in posts.iter_mut().zip([-1.0, 1.0]) {
            let at = (x + side * e, z + side * (e - 9.0));
            self.round(ItemType::Lamp, at, 0.06, 4.6, Material::Metal);
            *post = Point { x: at.0, z: at.1 };
        }
        let mut at = (x, z);
        for _ in 0..60 {
            at = (x + self.range(-9.0, 9.0), z + self.range(-9.0, 9.0));
            if self.free(at, (0.0, 1.2), 0.7) {
                break;
            }
        }
        let yaw = self.range(0.0, 3.0);
        self.boxed(ItemType::Post, at, yaw, (0.13, 0.8, 0.13), Material::Wood);
        posts[2] = Point { x: at.0, z: at.1 };
        let mut den = Point {
            x: x + 1.0,
            z: z + 2.0,
        };
        for _ in 0..80 {
            let at = (x + self.range(-14.0, 14.0), z + self.range(-14.0, 14.0));
            if self.free(at, (0.0, 1.2), 0.8) {
                den = Point { x: at.0, z: at.1 };
                break;
            }
        }
        (posts, den)
    }

    fn park_cars(&mut self, grid: Grid) {
        for line in 0..=grid.columns {
            for row in 0..grid.rows {
                for along in [-12.0, 4.0, 14.0] {
                    if self.chance(0.42) {
                        let x = -grid.edge_x() + PITCH * line as f64 + 2.35;
                        let z = grid.centre(0, row).1 + along;
                        let yaw = if self.chance(0.5) { 0.0 } else { PI };
                        self.car((x, z), yaw);
                    }
                }
            }
        }
    }
}

pub(super) fn build(plan: &TownPlan, seed: u32) -> Town {
    let layout = plan
        .layout()
        .unwrap_or_else(|why| panic!("cannot build this town: {why}"));
    let grid = plan.grid;
    let place = |id: usize| grid.centre(id % grid.columns, id / grid.columns);
    let parks = layout
        .iter()
        .enumerate()
        .filter(|(_, (_, b))| b.kind == BlockKind::Park);
    let parks: Vec<Point> = parks
        .map(|(id, _)| place(id))
        .map(|(x, z)| Point { x, z })
        .collect();
    let ponds = parks.iter().map(|p| {
        let ((x, z), (w, _, d)) = super::blocks::pond((p.x, p.z));
        Pond {
            x,
            z,
            half_x: w / 2.0,
            half_z: d / 2.0,
        }
    });
    let ponds = ponds.collect();
    let mut b = Builder {
        rng: Rng::new(seed),
        collision: Collision::new(
            grid.limit_x().max(grid.limit_z()),
            Terrain::Town { grid, parks, ponds },
        ),
        items: Vec::new(),
        food: Vec::new(),
        lots: Vec::new(),
        block: None,
    };
    let mut blocks = Vec::with_capacity(layout.len());
    for (id, (district, block)) in layout.into_iter().enumerate() {
        b.block = Some(id);
        let (x, z) = place(id);
        b.fill(block.kind, (x, z));
        let (posts, den) = b.furnish((x, z));
        blocks.push(Block {
            id,
            column: block.column,
            row: block.row,
            x,
            z,
            kind: block.kind,
            name: block.name.clone(),
            district,
            posts,
            den,
        });
    }
    b.block = None;
    b.park_cars(grid);

    let mut nav = Nav::new(grid, &b.collision);
    b.open_hedges(&mut nav);
    let cat_paths = super::cover::wear_paths(grid, &blocks, &mut nav);
    let shelters = find_shelters(&b.collision, &nav);
    let cover = CoverMap::new(grid, &blocks, &b.items, &cat_paths, seed);
    Town {
        seed,
        grid,
        districts: plan.districts.clone(),
        blocks,
        items: b.items,
        collision: b.collision,
        nav,
        cover,
        cat_paths,
        food: b.food,
        lots: b.lots,
        shelters,
    }
}

/// Places where a cat fits under something: awnings, porches, balconies, benches.
fn find_shelters(collision: &Collision, nav: &Nav) -> Vec<Point> {
    let mut found = Vec::new();
    for shape in &collision.shapes {
        let (x, z) = (shape.x, shape.z);
        let floor = collision.terrain.height(x, z);
        let clearance = shape.bottom - floor;
        let wide = shape.half_x > 0.3 && (shape.half_z > 0.3 || shape.kind == ShapeKind::Cylinder);
        let fits = (0.32..4.5).contains(&clearance) && wide && nav.cost_at(x, z) == 1;
        if fits
            && collision
                .overlap(x, z, (floor + 0.02, floor + 0.3), 0.12)
                .is_none()
        {
            found.push(Point { x, z });
        }
    }
    found
}
