use serde::{Deserialize, Serialize};

/// Distance between the middles of two parallel roads.
pub const PITCH: f64 = 54.0;
/// Side of the built-up square between roads and pavements.
pub const BLOCK: f64 = 44.0;
/// How far beyond the outermost road the world goes on.
const MARGIN: f64 = 5.6;
const HALF_ROAD: f64 = 3.2;

/// The street grid, centred on the origin. Roads run along both sides of every block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
}

impl Grid {
    pub fn len(&self) -> usize {
        self.columns * self.rows
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// X of the outermost road. The opposite one is at minus this.
    pub fn edge_x(&self) -> f64 {
        PITCH * self.columns as f64 / 2.0
    }
    pub fn edge_z(&self) -> f64 {
        PITCH * self.rows as f64 / 2.0
    }
    /// Nothing leaves -limit..limit.
    pub fn limit_x(&self) -> f64 {
        self.edge_x() + MARGIN
    }
    pub fn limit_z(&self) -> f64 {
        self.edge_z() + MARGIN
    }
    pub fn clamp(&self, x: f64, z: f64, inset: f64) -> (f64, f64) {
        let (lx, lz) = (self.limit_x() - inset, self.limit_z() - inset);
        (x.clamp(-lx, lx), z.clamp(-lz, lz))
    }
    pub fn centre(&self, column: usize, row: usize) -> (f64, f64) {
        (
            -self.edge_x() + PITCH * (column as f64 + 0.5),
            -self.edge_z() + PITCH * (row as f64 + 0.5),
        )
    }
    pub fn block_at(&self, x: f64, z: f64) -> Option<usize> {
        let i = ((x + self.edge_x()) / PITCH).floor();
        let j = ((z + self.edge_z()) / PITCH).floor();
        let inside = i >= 0.0 && j >= 0.0 && i < self.columns as f64 && j < self.rows as f64;
        inside.then(|| j as usize * self.columns + i as usize)
    }
    /// Distance to the middle of the nearest road.
    pub fn road_distance(&self, x: f64, z: f64) -> f64 {
        let to_line = |v: f64| {
            let m = ((v % PITCH) + PITCH) % PITCH;
            m.min(PITCH - m)
        };
        to_line(x + self.edge_x()).min(to_line(z + self.edge_z()))
    }
    pub fn on_road(&self, x: f64, z: f64) -> bool {
        self.road_distance(x, z) < HALF_ROAD
    }
}
