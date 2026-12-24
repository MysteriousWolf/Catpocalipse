use super::Grid;
use crate::collision::Collision;
use crate::math::{Point, dist2};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

/// Coarse walkability in 1 m cells, for routes. Cost 1 is free, more is slower, 0 is blocked.
#[derive(Clone, Debug)]
pub struct Nav {
    grid: Grid,
    columns: usize,
    rows: usize,
    cost: Vec<u8>,
    /// Where to go in and out of each hole in a hedge, by cell.
    holes: BTreeMap<u32, [Point; 2]>,
    // Kept between searches to save clearing them: only cells marked with the current run count.
    best: Vec<f32>,
    from: Vec<u32>,
    mark: Vec<u32>,
    run: u32,
    open: BinaryHeap<Open>,
}

const START: u32 = u32::MAX;

/// A cell to look at, the cheapest estimate first. Ties go to the lowest cell, so searches repeat exactly.
#[derive(Clone, Copy, Debug)]
struct Open {
    estimate: f32,
    cell: u32,
}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .estimate
            .total_cmp(&self.estimate)
            .then(other.cell.cmp(&self.cell))
    }
}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Open {}

impl Nav {
    pub fn new(grid: Grid, collision: &Collision) -> Self {
        let columns = (grid.limit_x() * 2.0).ceil() as usize;
        let rows = (grid.limit_z() * 2.0).ceil() as usize;
        let n = columns * rows;
        let mut nav = Self {
            grid,
            columns,
            rows,
            cost: vec![0; n],
            holes: BTreeMap::new(),
            best: vec![0.0; n],
            from: vec![START; n],
            mark: vec![0; n],
            run: 0,
            open: BinaryHeap::new(),
        };
        for j in 0..rows {
            for i in 0..columns {
                nav.refresh(collision, i, j);
            }
        }
        nav
    }

    fn middle(&self, i: usize, j: usize) -> Point {
        Point {
            x: i as f64 - self.grid.limit_x() + 0.5,
            z: j as f64 - self.grid.limit_z() + 0.5,
        }
    }
    fn cell(&self, x: f64, z: f64) -> (usize, usize) {
        let clamp = |v: f64, n: usize| v.floor().clamp(0.0, (n - 1) as f64) as usize;
        (
            clamp(x + self.grid.limit_x(), self.columns),
            clamp(z + self.grid.limit_z(), self.rows),
        )
    }

    fn refresh(&mut self, collision: &Collision, i: usize, j: usize) {
        let Point { x, z } = self.middle(i, j);
        let top = collision
            .near(x, z, 0.55)
            .filter(|s| s.bottom <= 0.5)
            .filter_map(|s| s.top_at(x, z, 0.42))
            .fold(0.0, f64::max);
        let cell = i + j * self.columns;
        self.cost[cell] = if self.holes.contains_key(&(cell as u32)) {
            1
        } else if top > 2.15 {
            0
        } else if top > 1.0 {
            6
        } else if collision.terrain.wading(x, z) > 0.0 {
            // Cats do not see the point of water.
            7
        } else if top > 0.3 {
            4
        } else if self.grid.on_road(x, z) {
            2
        } else {
            1
        };
    }
    /// Looks again at the cells around something that broke or was put back.
    pub fn refresh_around(&mut self, collision: &Collision, x: f64, z: f64) {
        let (a, b) = self.cell(x, z);
        for j in b.saturating_sub(1)..=(b + 1).min(self.rows - 1) {
            for i in a.saturating_sub(1)..=(a + 1).min(self.columns - 1) {
                self.refresh(collision, i, j);
            }
        }
    }

    /// Lets routes through a hole in something, from one side of it to the other.
    pub(super) fn open_hole(&mut self, middle: Point, ends: [Point; 2]) {
        let (i, j) = self.cell(middle.x, middle.z);
        let cell = i + j * self.columns;
        self.holes.insert(cell as u32, ends);
        self.cost[cell] = 1;
    }
    /// Whether a point of a route is the end of a hole, which has to be met exactly.
    pub fn is_narrow(&self, p: Point) -> bool {
        self.holes.values().flatten().any(|e| *e == p)
    }

    /// Cost of the cell at a point: 1 free, 2 road, 4 and 6 need a jump, 7 is water, 0 blocked.
    pub fn cost_at(&self, x: f64, z: f64) -> u8 {
        let (i, j) = self.cell(x, z);
        self.cost[i + j * self.columns]
    }

    /// The open cell nearest to a blocked one, within four cells.
    fn open_near(&self, gi: usize, gj: usize) -> Option<(usize, usize)> {
        let mut best = None;
        let mut nearest = i32::MAX;
        for j in -4i32..=4 {
            for i in -4i32..=4 {
                let (x, z) = (gi as i32 + i, gj as i32 + j);
                let inside = x >= 0 && z >= 0 && x < self.columns as i32 && z < self.rows as i32;
                let d = i * i + j * j;
                if inside && d < nearest && self.cost[x as usize + z as usize * self.columns] > 0 {
                    nearest = d;
                    best = Some((x as usize, z as usize));
                }
            }
        }
        best
    }

    /// Route from `a` to `b` as cell middles (A*). Gives up after looking at `limit` cells.
    pub fn path(&mut self, a: Point, b: Point, limit: usize) -> Option<Vec<Point>> {
        let n = self.columns;
        let (si, sj) = self.cell(a.x, a.z);
        let (mut gi, mut gj) = self.cell(b.x, b.z);
        if self.cost[gi + gj * n] == 0 {
            (gi, gj) = self.open_near(gi, gj)?;
        }
        let goal = (gi + gj * n) as u32;
        let left = |i: usize, j: usize| {
            let (dx, dz) = (i as f32 - gi as f32, j as f32 - gj as f32);
            (dx * dx + dz * dz).sqrt()
        };
        self.run += 1;
        self.open.clear();
        let start = si + sj * n;
        self.best[start] = 0.0;
        self.mark[start] = self.run;
        self.from[start] = START;
        self.open.push(Open {
            estimate: left(si, sj),
            cell: start as u32,
        });
        for _ in 0..limit {
            let cell = self.open.pop()?.cell;
            if cell == goal {
                return Some(self.trace(cell));
            }
            let (i, j) = (cell as usize % n, cell as usize / n);
            for z in j.saturating_sub(1)..=(j + 1).min(self.rows - 1) {
                for x in i.saturating_sub(1)..=(i + 1).min(n - 1) {
                    let next = x + z * n;
                    let step = f32::from(self.cost[next]);
                    let diagonal = x != i && z != j;
                    let cuts_corner =
                        diagonal && (self.cost[x + j * n] == 0 || self.cost[i + z * n] == 0);
                    if next == cell as usize || step == 0.0 || cuts_corner {
                        continue;
                    }
                    let total =
                        self.best[cell as usize] + step * if diagonal { 1.414 } else { 1.0 };
                    if self.mark[next] != self.run || total < self.best[next] {
                        self.mark[next] = self.run;
                        self.best[next] = total;
                        self.from[next] = cell;
                        self.open.push(Open {
                            estimate: total + left(x, z),
                            cell: next as u32,
                        });
                    }
                }
            }
        }
        None
    }

    fn trace(&self, goal: u32) -> Vec<Point> {
        let mut route = Vec::new();
        let mut cell = goal;
        while cell != START {
            let middle = self.middle(cell as usize % self.columns, cell as usize / self.columns);
            let after: Option<&Point> = route.last();
            match self.holes.get(&cell) {
                Some(&[a, b]) => {
                    // Backwards: first the end nearer to where it leads.
                    let far = |p: Point| after.map_or(0.0, |o| dist2(o.x, o.z, p.x, p.z));
                    let ends = if far(a) <= far(b) { [a, b] } else { [b, a] };
                    route.extend(ends);
                }
                None => route.push(middle),
            }
            cell = self.from[cell as usize];
        }
        route.reverse();
        route
    }
}
