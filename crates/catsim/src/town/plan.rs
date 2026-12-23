use super::Grid;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    Homes,
    Park,
    Shops,
    Flats,
    Allotments,
    Scrapyard,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockPlan {
    pub column: usize,
    pub row: usize,
    pub kind: BlockKind,
    pub name: String,
}

/// A rival clan and the cat that leads it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClanPlan {
    pub name: String,
    /// 0xRRGGBB.
    pub color: u32,
    pub leader: String,
    pub leader_seed: u32,
    pub blurb: String,
}

/// A part of the city with its own character.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct District {
    pub name: String,
    /// Name of the mood that art, music and writing key on, such as "cozy" or "dark".
    pub mood: String,
    /// Who holds it at the start. `None` leaves it unclaimed.
    pub clan: Option<ClanPlan>,
    /// The clan's leader lives in the first one.
    pub blocks: Vec<BlockPlan>,
}

/// Everything the generator needs besides a seed. Plain data, so a city can live in a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TownPlan {
    pub grid: Grid,
    /// Together they must name every block of the grid exactly once.
    pub districts: Vec<District>,
    /// Block where a new player starts.
    pub start_block: usize,
    /// Home block of each stray at the start.
    pub strays: Vec<usize>,
}

impl TownPlan {
    /// District and block plan for every block in grid order, or what is wrong with the plan.
    pub fn layout(&self) -> Result<Vec<(usize, &BlockPlan)>, String> {
        let mut layout = vec![None; self.grid.len()];
        for (d, district) in self.districts.iter().enumerate() {
            for block in &district.blocks {
                if block.column >= self.grid.columns || block.row >= self.grid.rows {
                    return Err(format!("{} lies outside the grid", block.name));
                }
                let slot = &mut layout[block.row * self.grid.columns + block.column];
                if slot.replace((d, block)).is_some() {
                    return Err(format!(
                        "{} shares its place with another block",
                        block.name
                    ));
                }
            }
        }
        if self
            .strays
            .iter()
            .chain([&self.start_block])
            .any(|&b| b >= self.grid.len())
        {
            return Err("a start or stray block lies outside the grid".into());
        }
        layout
            .into_iter()
            .enumerate()
            .map(|(id, slot)| slot.ok_or_else(|| format!("block {id} has no plan")))
            .collect()
    }

    /// The four-by-four block town the game started with.
    pub fn first_town() -> Self {
        use BlockKind::*;
        let block = |column, row, kind, name: &str| BlockPlan {
            column,
            row,
            kind,
            name: name.into(),
        };
        let clan = |name: &str, color, leader: &str, leader_seed, blurb: &str| {
            Some(ClanPlan {
                name: name.into(),
                color,
                leader: leader.into(),
                leader_seed,
                blurb: blurb.into(),
            })
        };
        Self {
            grid: Grid {
                columns: 4,
                rows: 4,
            },
            start_block: 8,
            strays: vec![8, 4, 6, 9, 12, 13, 8, 9, 6, 13, 12],
            districts: vec![
                District {
                    name: "The Docks".into(),
                    mood: "industrial".into(),
                    clan: clan(
                        "Dockyard Toms",
                        0xc2553a,
                        "Rusty",
                        41,
                        "Big, slow, and they never forget a face.",
                    ),
                    blocks: vec![
                        block(2, 3, Scrapyard, "Old Yard"),
                        block(3, 3, Scrapyard, "The Breakers"),
                        block(3, 2, Homes, "Cooper Street"),
                    ],
                },
                District {
                    name: "Belvedere".into(),
                    mood: "smart".into(),
                    clan: clan(
                        "Velvet Paws",
                        0x8f6bb8,
                        "Duchess",
                        77,
                        "They own the balconies. Look up.",
                    ),
                    blocks: vec![
                        block(3, 0, Flats, "Belvedere Court"),
                        block(2, 0, Shops, "Fishmarket"),
                        block(3, 1, Shops, "The Parade"),
                        block(2, 2, Flats, "Harbour Heights"),
                    ],
                },
                District {
                    name: "Mallow".into(),
                    mood: "dark".into(),
                    clan: clan(
                        "Night Shift",
                        0x3f7f8c,
                        "Soot",
                        12,
                        "Quiet until dusk. Then there are nine of them.",
                    ),
                    blocks: vec![
                        block(1, 1, Park, "Mallow Park"),
                        block(0, 0, Homes, "Larch Rise"),
                        block(1, 0, Homes, "Chapel Row"),
                    ],
                },
                District {
                    name: "The Gardens".into(),
                    mood: "cozy".into(),
                    clan: None,
                    blocks: vec![
                        block(0, 2, Allotments, "The Allotments"),
                        block(0, 1, Homes, "Orchard Close"),
                        block(2, 1, Homes, "Tanner Street"),
                        block(1, 2, Homes, "Quince Lane"),
                        block(0, 3, Homes, "Bramble Way"),
                        block(1, 3, Homes, "Station Road"),
                    ],
                },
            ],
        }
    }
}
