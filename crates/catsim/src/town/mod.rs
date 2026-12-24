//! The town: what stands where, which parts are solid, and which way a cat can walk.
//!
//! A [`TownPlan`] says which districts and blocks there are. [`Town::build`] turns a plan and a seed
//! into items. The renderer reads the items, the rules read their solid shapes.

mod blocks;
mod build;
mod cover;
mod grid;
mod nav;
mod plan;

pub use cover::{Cover, CoverMap, Footing};
pub use grid::{BLOCK, Grid, PITCH};
pub use nav::Nav;
pub use plan::{BlockKind, BlockPlan, ClanPlan, District, TownPlan};

use crate::collision::{Collision, Shape};
use crate::math::Point;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemType {
    House,
    Extension,
    Shop,
    Flats,
    Balcony,
    /// Air conditioner or other roof plant.
    Ac,
    Fence,
    Picket,
    Wall,
    Tree,
    Bough,
    Hedge,
    Bush,
    Shed,
    Car,
    Bin,
    Dumpster,
    Pot,
    Bottle,
    Crate,
    Box,
    Lamp,
    Bench,
    Gnome,
    Greenhouse,
    Container,
    Tyres,
    Pallet,
    Trellis,
    Drainpipe,
    Awning,
    Mailbox,
    Table,
    Planter,
    /// A post cats scratch and mark.
    Post,
    Stall,
    Bowl,
    /// One landing of a fire escape.
    Escape,
    Gazebo,
    Slide,
    Pond,
    Porch,
}

impl ItemType {
    /// Impact speed (m/s) at which it gives way. `None` for things that never do.
    pub fn breaks_at(self) -> Option<f64> {
        Some(match self {
            Self::Bottle => 0.9,
            Self::Pot => 1.3,
            Self::Gnome => 1.8,
            Self::Box => 2.2,
            Self::Bin => 2.4,
            Self::Bowl => 3.0,
            Self::Greenhouse => 3.6,
            Self::Crate => 5.6,
            Self::Picket => 6.4,
            Self::Fence => 7.4,
            Self::Mailbox => 8.5,
            Self::Trellis => 9.5,
            _ => return None,
        })
    }
    /// Light enough to topple when a cat jumps off it.
    pub fn is_light(self) -> bool {
        matches!(self, Self::Pot | Self::Bottle | Self::Gnome | Self::Box)
    }
}

/// A gap at the foot of something, just big enough for a cat.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Hole {
    /// Middle of it along the item's own X axis.
    pub x: f64,
    pub w: f64,
    pub h: f64,
}

/// One thing standing in the town.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub id: u32,
    #[serde(rename = "type")]
    pub kind: ItemType,
    pub x: f64,
    /// Height of its underside.
    pub y: f64,
    pub z: f64,
    /// Turn around the vertical axis. Its width lies along X and its front towards +Z when this is 0.
    pub yaw: f64,
    pub w: f64,
    pub h: f64,
    pub d: f64,
    /// 0..1, for variation in looks and strength. For a bough: which one of its tree it is (0, 1, 2).
    pub seed: f64,
    /// Index in [`Town::blocks`]. `None` for things on the street between blocks.
    pub block: Option<usize>,
    /// Gaps right through it that cats have made.
    pub holes: Vec<Hole>,
    /// Ids of its solid parts in [`Town::collision`].
    pub shapes: Vec<u32>,
    /// Broken or toppled: not solid until it is put back.
    pub broken: bool,
}

impl Item {
    /// Position for rendering.
    pub fn position(&self) -> glam::Vec3 {
        glam::DVec3::new(self.x, self.y, self.z).as_vec3()
    }
    /// Width, height and depth for rendering.
    pub fn size(&self) -> glam::Vec3 {
        glam::DVec3::new(self.w, self.h, self.d).as_vec3()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Block {
    pub id: usize,
    pub column: usize,
    pub row: usize,
    /// Centre.
    pub x: f64,
    pub z: f64,
    pub kind: BlockKind,
    pub name: String,
    /// Index in [`Town::districts`].
    pub district: usize,
    /// The three scent posts that decide who owns it.
    pub posts: [Point; 3],
    /// A free spot where cats who live here come to rest.
    pub den: Point,
}

/// A place to find food, and the item that offers it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FoodSpot {
    pub x: f64,
    pub z: f64,
    pub item: u32,
}

#[derive(Clone, Debug)]
pub struct Town {
    pub seed: u32,
    pub grid: Grid,
    pub districts: Vec<District>,
    pub blocks: Vec<Block>,
    pub items: Vec<Item>,
    pub collision: Collision,
    pub nav: Nav,
    pub cover: CoverMap,
    /// Trails that cats have worn between dens and scent posts.
    pub cat_paths: Vec<Vec<Point>>,
    pub food: Vec<FoodSpot>,
    /// Centres of the back gardens.
    pub lots: Vec<Point>,
    /// Spots on open ground with a roof of some kind above.
    pub shelters: Vec<Point>,
}

impl Town {
    pub const DEFAULT_SEED: u32 = 9;

    pub fn build(plan: &TownPlan, seed: u32) -> Self {
        build::build(plan, seed)
    }
    /// The four-by-four block town the game started with.
    pub fn first(seed: u32) -> Self {
        Self::build(&TownPlan::first_town(), seed)
    }

    pub fn block_at(&self, x: f64, z: f64) -> Option<&Block> {
        self.grid.block_at(x, z).map(|id| &self.blocks[id])
    }
    pub fn district_at(&self, x: f64, z: f64) -> Option<&District> {
        self.block_at(x, z).map(|b| &self.districts[b.district])
    }
    /// What grows or lies on the bare ground at a point, and whether cats have worn a path there.
    pub fn footing(&self, x: f64, z: f64) -> Footing {
        self.cover.at(x, z)
    }
    /// The solid parts of an item, broken or not.
    pub fn shapes_of(&self, item: &Item) -> impl Iterator<Item = &Shape> {
        item.shapes
            .iter()
            .map(|&id| &self.collision.shapes[id as usize])
    }
    /// The item a shape belongs to.
    pub fn item_of(&self, shape: u32) -> &Item {
        &self.items[self.collision.shapes[shape as usize].item as usize]
    }

    /// Breaks an item or puts it back, and updates what is solid and walkable.
    pub fn set_broken(&mut self, item: u32, broken: bool) {
        let it = &mut self.items[item as usize];
        it.broken = broken;
        for &id in &it.shapes {
            self.collision.shapes[id as usize].gone = broken;
        }
        self.nav.refresh_around(&self.collision, it.x, it.z);
    }
}
