//! What lies on the bare ground: lawn, tall grass, bushes, and the trails cats have worn through them.
//!
//! Data and a query. Ticks wait in the thick of it, see `world::care`.

use super::{Block, BlockKind, Grid, Item, ItemType, Nav};
use crate::math::{Point, Rng, cos, hypot, lerp, sin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    Road,
    Pavement,
    /// Yards, car parks and other hard ground inside a block.
    Paving,
    Gravel,
    Soil,
    /// Kept short.
    Lawn,
    TallGrass,
    /// Under a bush or hedge.
    Bush,
    Water,
}

impl Cover {
    /// Thick growth that brushes against a cat walking through it.
    pub fn is_thick(self) -> bool {
        matches!(self, Self::TallGrass | Self::Bush)
    }
}

/// The answer for one point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footing {
    pub cover: Cover,
    pub cat_path: bool,
}

/// Cover in 0.5 m cells.
#[derive(Clone, Debug)]
pub struct CoverMap {
    grid: Grid,
    columns: usize,
    rows: usize,
    cells: Vec<Footing>,
}

const CELL: f64 = 0.5;
const PATH_HALF_WIDTH: f64 = 0.45;

impl CoverMap {
    pub(super) fn new(
        grid: Grid,
        blocks: &[Block],
        items: &[Item],
        paths: &[Vec<Point>],
        seed: u32,
    ) -> Self {
        let columns = (grid.limit_x() * 2.0 / CELL).ceil() as usize;
        let rows = (grid.limit_z() * 2.0 / CELL).ceil() as usize;
        let mut map = Self {
            grid,
            columns,
            rows,
            cells: Vec::with_capacity(columns * rows),
        };
        for j in 0..rows {
            for i in 0..columns {
                let (x, z) = map.middle(i, j);
                let cover = bare_cover(grid, blocks, x, z, seed);
                map.cells.push(Footing {
                    cover,
                    cat_path: false,
                });
            }
        }
        for item in items {
            let cover = match item.kind {
                ItemType::Bush | ItemType::Hedge => Cover::Bush,
                ItemType::Pond => Cover::Water,
                ItemType::Planter => Cover::Soil,
                _ => continue,
            };
            let (cos, sin) = (cos(item.yaw), sin(item.yaw));
            map.stamp(
                item.x,
                item.z,
                hypot(item.w, item.d) / 2.0,
                |dx, dz| {
                    let (lx, lz) = (
                        (dx * cos - dz * sin) / item.w,
                        (dx * sin + dz * cos) / item.d,
                    );
                    match item.kind {
                        ItemType::Hedge | ItemType::Planter => lx.abs() <= 0.5 && lz.abs() <= 0.5,
                        _ => lx * lx + lz * lz <= 0.25,
                    }
                },
                |cell| cell.cover = cover,
            );
        }
        for path in paths {
            for leg in path.windows(2) {
                let (a, b) = (leg[0], leg[1]);
                for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    let (x, z) = (a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t);
                    map.stamp(
                        x,
                        z,
                        PATH_HALF_WIDTH,
                        |dx, dz| hypot(dx, dz) <= PATH_HALF_WIDTH,
                        |cell| {
                            cell.cat_path =
                                !matches!(cell.cover, Cover::Road | Cover::Pavement | Cover::Water);
                        },
                    );
                }
            }
        }
        map
    }

    fn middle(&self, i: usize, j: usize) -> (f64, f64) {
        (
            (i as f64 + 0.5) * CELL - self.grid.limit_x(),
            (j as f64 + 0.5) * CELL - self.grid.limit_z(),
        )
    }
    fn cell(&self, x: f64, z: f64) -> (usize, usize) {
        let clamp = |v: f64, n: usize| (v / CELL).floor().clamp(0.0, (n - 1) as f64) as usize;
        (
            clamp(x + self.grid.limit_x(), self.columns),
            clamp(z + self.grid.limit_z(), self.rows),
        )
    }
    /// Changes the cells around a point whose middles, relative to it, are `inside`.
    fn stamp(
        &mut self,
        x: f64,
        z: f64,
        r: f64,
        inside: impl Fn(f64, f64) -> bool,
        change: impl Fn(&mut Footing),
    ) {
        let ((i0, j0), (i1, j1)) = (self.cell(x - r, z - r), self.cell(x + r, z + r));
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (cx, cz) = self.middle(i, j);
                if inside(cx - x, cz - z) {
                    change(&mut self.cells[i + j * self.columns]);
                }
            }
        }
    }

    /// Points outside the town give the nearest cell inside it.
    pub fn at(&self, x: f64, z: f64) -> Footing {
        let (i, j) = self.cell(x, z);
        self.cells[i + j * self.columns]
    }
}

/// Cover before any plant or path is added.
fn bare_cover(grid: Grid, blocks: &[Block], x: f64, z: f64, seed: u32) -> Cover {
    let road = grid.road_distance(x, z);
    if grid.on_road(x, z) {
        return Cover::Road;
    }
    let Some(block) = grid.block_at(x, z).map(|id| &blocks[id]) else {
        return Cover::TallGrass;
    };
    if road < 5.0 {
        return Cover::Pavement;
    }
    let wild = patchiness(x / 5.0, z / 5.0, seed);
    match block.kind {
        // Houses line both streets, so the wild strip is along the back fence.
        BlockKind::Homes if (z - block.z).abs() < 2.5 && wild > 0.5 => Cover::TallGrass,
        BlockKind::Homes => Cover::Lawn,
        BlockKind::Park if wild > 0.66 => Cover::TallGrass,
        BlockKind::Park => Cover::Lawn,
        BlockKind::Allotments if wild > 0.6 => Cover::TallGrass,
        BlockKind::Allotments => Cover::Lawn,
        BlockKind::Scrapyard if wild > 0.72 => Cover::TallGrass,
        BlockKind::Scrapyard => Cover::Gravel,
        BlockKind::Shops => Cover::Paving,
        BlockKind::Flats if (z - block.z).abs() > 17.5 => Cover::Lawn,
        BlockKind::Flats => Cover::Paving,
    }
}

/// Smooth 0..1 noise. Has its own source of chance, so that it never disturbs what gets built.
fn patchiness(x: f64, z: f64, seed: u32) -> f64 {
    let corner = |i: f64, j: f64| {
        let h = (i as i32 as u32).wrapping_mul(0x9e37_79b1)
            ^ (j as i32 as u32).wrapping_mul(0x85eb_ca77)
            ^ seed;
        Rng::new(h).unit()
    };
    let (i, j) = (x.floor(), z.floor());
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v) = (smooth(x - i), smooth(z - j));
    let near = lerp(corner(i, j), corner(i + 1.0, j), u);
    let far = lerp(corner(i, j + 1.0), corner(i + 1.0, j + 1.0), u);
    lerp(near, far, v)
}

/// Trails from each den to its scent posts and to the dens of the blocks right of and below it.
pub(super) fn wear_paths(grid: Grid, blocks: &[Block], nav: &mut Nav) -> Vec<Vec<Point>> {
    let mut trails = Vec::new();
    for block in blocks {
        let right = (block.column + 1 < grid.columns).then(|| blocks[block.id + 1].den);
        let below = (block.row + 1 < grid.rows).then(|| blocks[block.id + grid.columns].den);
        for goal in block.posts.into_iter().chain(right).chain(below) {
            trails.extend(nav.path(block.den, goal, 8000));
        }
    }
    trails
}
