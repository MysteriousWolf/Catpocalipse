//! One recipe per kind of block. The order of random draws is part of the recipe: changing it moves
//! everything placed afterwards.

use super::build::{ANY_TURN, Builder, Spot, Strip};
use super::{BLOCK, BlockKind, ItemType};
use crate::collision::Material;
use crate::math::{PI, Point, hypot};

const HALF: f64 = BLOCK / 2.0;
const SIDES: [f64; 2] = [1.0, -1.0];
const O: Spot = (0.0, 0.0);

/// Yaw of something whose front looks along +Z (`side` 1) or -Z (`side` -1).
fn facing(side: f64) -> f64 {
    if side > 0.0 { 0.0 } else { PI }
}

impl Builder {
    pub fn fill(&mut self, kind: BlockKind, at: Spot) {
        match kind {
            BlockKind::Homes => self.homes(at),
            BlockKind::Park => self.park(at),
            BlockKind::Shops => self.shops(at),
            BlockKind::Flats => self.flats(at),
            BlockKind::Allotments => self.allotments(at),
            BlockKind::Scrapyard => self.scrapyard(at),
        }
    }

    /// Two rows of three houses, back garden to back garden.
    fn homes(&mut self, (x, z): Spot) {
        let lot = BLOCK / 3.0;
        for k in 0..3 {
            let lx = x - HALF + lot * (f64::from(k) + 0.5);
            self.house((lx, z + HALF / 2.0), 1.0, lot);
            self.house((lx, z - HALF / 2.0), -1.0, lot);
        }
        let gap = self.chance(0.5).then_some((lot * 1.4, lot * 1.55));
        self.strip(
            Strip::Fence,
            (x - HALF + 0.3, z),
            (x + HALF - 0.3, z),
            1.75,
            gap,
        );
        for side in SIDES {
            for k in 0..=3 {
                let fx = x - HALF + 0.3 + (lot - 0.2) * f64::from(k);
                self.strip(
                    Strip::Fence,
                    (fx, z + side * 0.4),
                    (fx, z + side * 12.0),
                    1.75,
                    None,
                );
            }
        }
    }

    /// A house on its lot. `face` says which way the street lies along Z.
    fn house(&mut self, (cx, cz): Spot, face: f64, lot: f64) {
        use ItemType::*;
        let yaw = facing(face);
        let at = |lx: f64, lz: f64| (cx + lx * face, cz + lz * face);
        let (w, d) = (self.range(7.4, 8.8), 7.6);
        let h = if self.chance(0.55) { 5.3 } else { 3.0 };
        let rise = 2.3;
        let shift = self.range(-1.0, 1.0) * ((lot - w) / 2.0 - 1.6);
        let (hx, hz) = at(shift, 2.6);
        let house = self.item(House, (hx, hz), yaw, (w, h, d), 0.0);
        let walls = if self.chance(0.5) {
            Material::Brick
        } else {
            Material::Plaster
        };
        self.slab(house, O, (-0.1, h), (w / 2.0, d / 2.0), walls);
        self.gable(house, O, (h, h + rise), (w / 2.0, d / 2.0), Material::Tile);
        self.slab(
            house,
            (w * 0.3, -0.9),
            (h + 0.6, h + rise + 0.75),
            (0.32, 0.32),
            Material::Brick,
        );

        // Ways up: a drainpipe at the front corner, ivy at the back, often a lean-to.
        let by_house = |lx: f64, lz: f64| (hx + lx * face, hz + lz * face);
        let back = -d / 2.0;
        self.round(
            Drainpipe,
            by_house(w / 2.0 - 0.35, d / 2.0 + 0.07),
            0.055,
            h + 0.03,
            Material::Wood,
        );
        let ivy = by_house(w / 2.0 - 1.1, back - 0.05);
        self.boxed(Trellis, ivy, yaw, (1.5, h + 0.03, 0.09), Material::Ivy);
        if self.chance(0.7) {
            let lean_to = by_house(-w / 2.0 + 1.9, back - 1.4);
            self.boxed(Extension, lean_to, yaw, (3.6, 2.45, 2.8), Material::Brick);
        }
        let porch = by_house(w * 0.12, d / 2.0 + 0.45);
        self.boxed_at(Porch, porch, 2.35, yaw, (1.7, 0.12, 1.0), Material::Tile);

        self.front_garden(&at, yaw, shift, w, lot);
        self.back_garden(&at, yaw, shift, lot);
    }

    fn front_garden(
        &mut self,
        at: &impl Fn(f64, f64) -> Spot,
        yaw: f64,
        shift: f64,
        w: f64,
        lot: f64,
    ) {
        use ItemType::*;
        let (half, front) = (lot / 2.0, 11.0);
        let (low, height) = if self.chance(0.5) {
            (Strip::Picket, 0.95)
        } else {
            (Strip::Hedge, 0.8)
        };
        let gate = if self.chance(0.5) {
            (lot * 0.38, lot * 0.62)
        } else {
            (lot * 0.08, lot * 0.38)
        };
        self.strip(
            low,
            at(-half, front - 0.4),
            at(half, front - 0.4),
            height,
            Some(gate),
        );
        if self.chance(0.55) {
            let turn = if self.chance(0.5) { PI } else { 0.0 };
            self.car(at(-half + 1.5, 8.55), yaw + turn);
        } else if self.chance(0.6) {
            self.tree(at(-half + 2.4, 8.6), 0.9);
        }
        self.bin(at(shift - w / 2.0 - 0.45, 2.2), yaw);
        self.clutter(at(shift - 1.2, 7.6), 4, &[Pot, Pot, Gnome, Bottle]);
        self.boxed(
            Mailbox,
            at(half * 0.35, front - 1.1),
            yaw,
            (0.26, 1.15, 0.4),
            Material::Wood,
        );
    }

    fn back_garden(&mut self, at: &impl Fn(f64, f64) -> Spot, yaw: f64, shift: f64, lot: f64) {
        use ItemType::*;
        let half = lot / 2.0;
        if self.chance(0.8) {
            let shed = self.item(Shed, at(half - 1.7, -9.4), yaw, (2.4, 2.0, 2.0), 0.0);
            self.slab(shed, O, (0.0, 1.95), (1.2, 1.0), Material::Wood);
            self.gable(shed, O, (1.95, 2.4), (1.25, 1.05), Material::Tile);
        }
        if self.chance(0.65) {
            let tree = at(-half + 2.2 + self.range(0.0, 2.0), -8.6);
            self.tree(tree, 1.0);
        }
        if self.chance(0.4) {
            let table = self.item(Table, at(0.5, -5.6), yaw, (1.5, 0.74, 0.9), 0.0);
            self.slab(table, O, (0.66, 0.74), (0.75, 0.45), Material::Wood);
            self.pole(table, O, (0.0, 0.66), 0.08, Material::Wood);
            self.clutter(at(0.5, -7.0), 2, &[Pot, Bottle]);
        }
        if self.chance(0.3) {
            self.greenhouse(at(1.6, -8.4), yaw);
        }
        self.clutter(at(shift + 0.6, -2.2), 4, &[Pot, Box, Bottle, Pot]);
        if self.chance(0.35) {
            let bowl_at = at(shift + 1.2, -1.9);
            let bowl = self.round(Bowl, bowl_at, 0.11, 0.06, Material::Metal);
            self.food_at(bowl_at, bowl);
        }
        for _ in 0..3 {
            let spot = at(self.range(-half + 1.0, half - 1.0), self.range(-9.5, -4.0));
            if self.free(spot, (0.0, 1.0), 0.6) {
                let size = (self.range(0.7, 1.3), self.range(0.5, 0.9), 1.0);
                self.item(Bush, spot, 0.0, size, 0.0);
            }
        }
        let (x, z) = at(0.0, -6.0);
        self.lots.push(Point { x, z });
    }

    /// Two terraces of four shops with a service alley between them.
    fn shops(&mut self, (x, z): Spot) {
        use ItemType::*;
        for side in SIDES {
            for k in 0..4 {
                let (w, h, d) = (10.6, self.range(5.6, 7.4), 14.0);
                let (cx, cz) = (
                    x - HALF + 5.6 + f64::from(k) * 10.9,
                    z + side * (HALF - 8.2),
                );
                let yaw = facing(side);
                let shop = self.item(Shop, (cx, cz), yaw, (w, h, d), 0.0);
                self.slab(shop, O, (-0.1, h), (w / 2.0, d / 2.0), Material::Brick);
                self.slab(
                    shop,
                    (0.0, d / 2.0 - 0.12),
                    (h, h + 0.4),
                    (w / 2.0, 0.12),
                    Material::Stone,
                );
                self.slab(
                    shop,
                    (0.0, -d / 2.0 + 0.12),
                    (h, h + 0.25),
                    (w / 2.0, 0.12),
                    Material::Stone,
                );
                let awning = (cx, cz + side * (d / 2.0 + 0.6));
                self.boxed_at(
                    Awning,
                    awning,
                    2.5,
                    yaw,
                    (w - 1.6, 0.14, 1.2),
                    Material::Fabric,
                );
                for _ in 0..2 {
                    let on_roof = (cx + self.range(-4.0, 4.0), cz + self.range(-3.0, 3.0));
                    self.boxed_at(Ac, on_roof, h, yaw, (1.1, 0.8, 0.8), Material::Metal);
                }
                if k % 2 == 0 {
                    self.fire_escape((cx, cz - side * (d / 2.0 + 0.65)), yaw, h);
                } else {
                    let pipe = (cx + 3.8, cz - side * (d / 2.0 + 0.07));
                    self.round(Drainpipe, pipe, 0.06, h + 0.27, Material::Wood);
                }
                if self.chance(0.75) {
                    let (dx, dz) = (cx + self.range(-3.0, 3.0), z + side * 1.75);
                    let dumpster =
                        self.boxed(Dumpster, (dx, dz), yaw, (1.9, 1.3, 1.05), Material::Metal);
                    self.food_at((dx, dz - side * 0.9), dumpster);
                }
                let heap = (cx + self.range(-3.0, 3.0), z + side * 0.8);
                self.clutter(heap, 5, &[Box, Crate, Bottle, Box, Crate]);
                if side > 0.0 && k == 1 {
                    let front = cz + d / 2.0;
                    let stall = self.item(Stall, (cx, front + 2.0), 0.0, (2.6, 2.3, 1.2), 0.0);
                    self.slab(stall, O, (0.0, 0.85), (1.3, 0.55), Material::Wood);
                    self.slab(stall, O, (2.2, 2.3), (1.4, 0.8), Material::Fabric);
                    self.food_at((cx, front + 3.0), stall);
                }
            }
        }
        for side in SIDES {
            let fx = x + side * (HALF - 0.4);
            let gap = self.chance(0.6).then_some((0.0, 1.7));
            self.strip(Strip::Fence, (fx, z - 1.6), (fx, z + 1.6), 1.8, gap);
        }
    }

    /// Landings zigzagging up a back wall.
    fn fire_escape(&mut self, (x, z): Spot, yaw: f64, h: f64) {
        for floor in 0..4 {
            let y = 1.5 + f64::from(floor) * 1.45;
            if y > h - 0.3 {
                break;
            }
            let lx = if floor % 2 == 1 { 1.5 } else { -1.5 };
            self.boxed_at(
                ItemType::Escape,
                (x + lx, z),
                y,
                yaw,
                (2.6, 0.07, 1.2),
                Material::Stone,
            );
        }
    }

    /// Two slabs of flats with balconies, facing a car park.
    fn flats(&mut self, (x, z): Spot) {
        use ItemType::*;
        let (w, d, floors) = (30.0, 11.0, 4);
        let h = f64::from(floors) * 2.9;
        for side in SIDES {
            let cz = z + side * 11.0;
            let flats = self.item(Flats, (x, cz), facing(side), (w, h, d), 0.0);
            self.slab(flats, O, (-0.1, h), (w / 2.0, d / 2.0), Material::Plaster);
            self.slab(
                flats,
                (0.0, d / 2.0 - 0.1),
                (h, h + 0.5),
                (w / 2.0, 0.1),
                Material::Stone,
            );
            self.slab(
                flats,
                (0.0, -d / 2.0 + 0.1),
                (h, h + 0.5),
                (w / 2.0, 0.1),
                Material::Stone,
            );
            self.boxed_at(Ac, (x - 6.0, cz), h, 0.0, (2.2, 1.6, 2.2), Material::Metal);
            for k in 0..4 {
                let bx = x - 11.2 + f64::from(k) * 7.5;
                for floor in 0..floors {
                    let y = 2.9 * f64::from(floor) + 0.1;
                    if floor > 0 {
                        self.balcony((bx, cz), side, d, y);
                        self.balcony((bx, cz), -side, d, y);
                    }
                    let unit = (bx + 2.2, cz - side * (d / 2.0 + 0.26));
                    self.boxed_at(Ac, unit, y + 1.35, 0.0, (0.9, 0.6, 0.5), Material::Metal);
                }
            }
            let pipe = (x + w / 2.0 - 0.5, cz - side * (d / 2.0 + 0.07));
            self.round(Drainpipe, pipe, 0.06, h + 0.52, Material::Wood);
            for k in 0..4 {
                if self.chance(0.7) {
                    self.car(
                        (x - 13.0 + f64::from(k) * 8.0, z + side * 2.6),
                        facing(side),
                    );
                }
            }
            self.bin((x - 16.4, cz), 0.0);
            self.bin((x - 16.4, cz + 1.0), 0.0);
            for k in -1..=1 {
                let tree = (
                    x + f64::from(k) * 14.0 + self.range(-2.0, 2.0),
                    z + side * 19.4,
                );
                self.tree(tree, 1.15);
            }
            let hz = z + side * 21.3;
            self.strip(
                Strip::Hedge,
                (x - 21.0, hz),
                (x + 21.0, hz),
                0.8,
                Some((17.0, 24.0)),
            );
        }
        for side in SIDES {
            let wx = x + side * 21.5;
            self.strip(
                Strip::Wall,
                (wx, z - 20.0),
                (wx, z + 20.0),
                1.5,
                Some((17.0, 23.0)),
            );
        }
        self.clutter((x + 17.5, z), 6, &[Box, Crate, Bottle, Pot]);
    }

    fn balcony(&mut self, (x, cz): Spot, side: f64, building_depth: f64, y: f64) {
        let wall = building_depth / 2.0;
        let at = (x, cz + side * (wall + 0.6));
        let balcony = self.item(ItemType::Balcony, at, facing(side), (3.0, 1.05, 1.2), y);
        self.slab(balcony, O, (-0.14, 0.0), (1.5, 0.6), Material::Stone);
        self.slab(
            balcony,
            (0.0, 0.57),
            (0.0, 0.95),
            (1.5, 0.03),
            Material::Wood,
        );
        if self.chance(0.6) {
            let spot = (x + self.range(-1.1, 1.1), cz + side * (wall + 0.5));
            let pot = self.item(ItemType::Pot, spot, 0.0, (0.3, 0.3, 0.3), y);
            self.pole(pot, O, (0.0, 0.3), 0.15, Material::Stone);
        }
    }

    fn park(&mut self, (x, z): Spot) {
        use ItemType::*;
        for side in SIDES {
            let (rim, gap) = (side * (HALF - 0.6), Some((18.0, 26.0)));
            let (a, b) = (-HALF + 0.5, HALF - 0.5);
            self.strip(Strip::Hedge, (x + a, z + rim), (x + b, z + rim), 0.95, gap);
            self.strip(Strip::Hedge, (x + rim, z + a), (x + rim, z + b), 0.95, gap);
        }
        let (at, size) = pond((x, z));
        self.item(Pond, at, 0.0, size, 0.0);
        for k in 0..26 {
            let (lx, lz) = (self.range(-19.0, 19.0), self.range(-19.0, 19.0));
            let spot = (x + lx, z + lz);
            let by_pond = hypot(spot.0 - x + 9.0, spot.1 - z - 9.0) < 6.5;
            let by_gazebo = hypot(spot.0 - x - 10.0, spot.1 - z - 12.0) < 5.0;
            let on_walk = (spot.0 - x).abs() < 1.6;
            if by_pond || by_gazebo || on_walk || !self.free(spot, (0.0, 2.0), 2.0) {
                continue;
            }
            if k < 17 {
                let scale = self.range(1.0, 1.4);
                self.tree(spot, scale);
            } else {
                let size = (self.range(1.0, 1.8), self.range(0.7, 1.2), 1.0);
                self.item(Bush, spot, 0.0, size, 0.0);
            }
        }
        for side in SIDES {
            let at = (x + side * 2.4, z - 3.0 * side);
            let bench = self.item(Bench, at, side * PI / 2.0 + PI, (1.6, 0.85, 0.5), 0.0);
            self.slab(bench, O, (0.4, 0.46), (0.8, 0.25), Material::Wood);
            self.slab(
                bench,
                (0.0, -0.23),
                (0.46, 0.85),
                (0.8, 0.03),
                Material::Wood,
            );
        }
        let gazebo = self.item(Gazebo, (x + 10.0, z + 12.0), 0.0, (4.0, 2.6, 4.0), 0.0);
        for corner in [(-1.8, -1.8), (-1.8, 1.8), (1.8, -1.8), (1.8, 1.8)] {
            self.slab(gazebo, corner, (0.0, 2.4), (0.07, 0.07), Material::Wood);
        }
        self.gable(gazebo, O, (2.4, 3.5), (2.2, 2.2), Material::Wood);
        self.slab(gazebo, O, (0.0, 0.14), (1.7, 1.7), Material::Wood);
        let slide = self.item(Slide, (x + 3.0, z + 14.0), 0.0, (1.2, 1.5, 3.2), 0.0);
        self.slab(slide, (0.0, -1.0), (0.0, 1.5), (0.55, 0.5), Material::Wood);
        self.slab(slide, (0.0, 0.1), (0.0, 0.8), (0.4, 0.5), Material::Metal);
        self.slab(slide, (0.0, 1.1), (0.0, 0.35), (0.4, 0.5), Material::Metal);
        self.bin((x + 2.2, z + 17.0), 0.0);
    }

    fn allotments(&mut self, (x, z): Spot) {
        use ItemType::*;
        let (a, b) = (-HALF + 0.5, HALF - 0.5);
        for rim in [HALF - 0.6, -HALF + 0.6] {
            let gate = Some((19.0, 25.0));
            self.strip(
                Strip::Picket,
                (x + a, z + rim),
                (x + b, z + rim),
                0.95,
                gate,
            );
        }
        for (rim, gate) in [(-HALF + 0.6, None), (HALF - 0.6, Some((20.0, 23.0)))] {
            let (from, to) = ((x + rim, z - HALF + 1.0), (x + rim, z + HALF - 1.0));
            self.strip(Strip::Fence, from, to, 1.75, gate);
        }
        for i in 0..4 {
            for j in 0..5 {
                let (px, pz) = (
                    x - 15.0 + f64::from(i) * 10.0,
                    z - 16.0 + f64::from(j) * 8.0,
                );
                match (i * 5 + j) % 7 {
                    3 => self.greenhouse((px, pz), 0.0),
                    5 => {
                        let yaw = if self.chance(0.5) { 0.0 } else { PI };
                        let shed = self.item(Shed, (px, pz), yaw, (2.6, 2.0, 2.2), 0.0);
                        self.slab(shed, O, (0.0, 1.95), (1.3, 1.1), Material::Wood);
                        self.gable(shed, O, (1.95, 2.45), (1.35, 1.15), Material::Tile);
                    }
                    _ => {
                        for lx in [-1.4, 1.4] {
                            self.boxed(
                                Planter,
                                (px + lx, pz),
                                0.0,
                                (1.5, 0.36, 4.4),
                                Material::Wood,
                            );
                        }
                    }
                }
                self.clutter((px + 3.2, pz), 3, &[Pot, Pot, Box, Crate, Gnome]);
            }
        }
        self.tree((x + 1.2, z - 7.0), 1.2);
        self.tree((x - 0.8, z + 11.0), 1.1);
        for k in 0..5 {
            let yaw = self.range(-0.1, 0.1);
            let y = f64::from(k) * 0.145;
            self.boxed_at(
                Pallet,
                (x + 17.5, z + 14.0),
                y,
                yaw,
                (1.2, 0.14, 1.0),
                Material::Wood,
            );
        }
    }

    fn scrapyard(&mut self, (x, z): Spot) {
        use ItemType::*;
        for side in SIDES {
            let (rim, a, b) = (side * (HALF - 0.6), -HALF + 0.6, HALF - 0.6);
            self.strip(
                Strip::Wall,
                (x + a, z + rim),
                (x + b, z + rim),
                2.1,
                Some((18.0, 26.0)),
            );
            self.strip(
                Strip::Wall,
                (x + rim, z + a),
                (x + rim, z + b),
                2.1,
                Some((19.0, 25.0)),
            );
        }
        for _ in 0..7 {
            let (cx, cz) = (x + self.range(-15.0, 15.0), z + self.range(-15.0, 15.0));
            let yaw = if self.chance(0.5) { 0.0 } else { PI / 2.0 };
            if !self.free((cx, cz), (0.0, 2.0), 4.2) {
                continue;
            }
            let size = (6.0, 2.5, 2.4);
            self.boxed(Container, (cx, cz), yaw, size, Material::Stone);
            if self.chance(0.5) {
                let upper = (cx + self.range(-1.0, 1.0), cz);
                self.boxed_at(Container, upper, 2.5, yaw, size, Material::Stone);
            }
            let step = cx + if yaw > 0.0 { 1.7 } else { 3.6 };
            self.boxed(Crate, (step, cz), 0.0, (1.1, 1.1, 1.1), Material::Wood);
        }
        for _ in 0..9 {
            let spot = (x + self.range(-18.0, 18.0), z + self.range(-18.0, 18.0));
            if self.free(spot, (0.0, 1.0), 2.6) {
                let yaw = self.range(0.0, ANY_TURN);
                self.car(spot, yaw);
            }
        }
        for _ in 0..12 {
            let spot = (x + self.range(-19.0, 19.0), z + self.range(-19.0, 19.0));
            if self.free(spot, (0.0, 1.0), 0.8) {
                let h = 0.2 * f64::from(self.rng.int(1, 5));
                self.round(Tyres, spot, 0.36, h, Material::Fabric);
            }
        }
        for _ in 0..6 {
            let spot = (x + self.range(-17.0, 17.0), z + self.range(-17.0, 17.0));
            self.clutter(spot, 4, &[Crate, Box, Bottle, Crate]);
        }
        self.bin((x + 5.0, z + 18.5), 0.0);
    }
}

/// Place and size of the pond in the park around a point.
pub(super) fn pond((x, z): Spot) -> (Spot, (f64, f64, f64)) {
    ((x - 9.0, z + 9.0), (9.0, 0.1, 7.0))
}
