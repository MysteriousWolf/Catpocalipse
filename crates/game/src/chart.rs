//! The town as a designed map. The real houses, fences, trees and trails go to the GPU once, as shapes in a
//! grid of cells, and a shader draws whatever part is asked for: sharp at every size, and nothing is painted
//! again when it turns, moves or grows. The small map in the corner and the big one share it.

use bevy::asset::{AssetPath, RenderAssetUsages, embedded_asset};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use catsim::math::Point;
use catsim::town::{BlockKind, Cover, ItemType, PITCH, Town};

/// How a piece of the world lies on the screen. Screen units are UI pixels, down is positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// What is in the middle.
    pub centre: Vec2,
    /// Which way is up, as a camera's yaw. North is [`NORTH`].
    pub yaw: f32,
    /// Metres per pixel.
    pub scale: f32,
}
/// Up is -Z.
pub const NORTH: f32 = std::f32::consts::PI;

impl Lens {
    /// Screen axes in the world: right and up.
    fn axes(&self) -> (Vec2, Vec2) {
        let (s, c) = self.yaw.sin_cos();
        (Vec2::new(-c, s), Vec2::new(s, c))
    }
    /// From the middle of the picture.
    pub fn project(&self, world: Vec2) -> Vec2 {
        let d = (world - self.centre) / self.scale;
        let (right, up) = self.axes();
        Vec2::new(d.dot(right), -d.dot(up))
    }
    pub fn unproject(&self, screen: Vec2) -> Vec2 {
        let (right, up) = self.axes();
        self.centre + (right * screen.x - up * screen.y) * self.scale
    }
    /// The same with another scale, and the spot under `screen` staying where it is.
    pub fn zoomed(&self, scale: f32, screen: Vec2) -> Self {
        let mut new = Self { scale, ..*self };
        new.centre += self.unproject(screen) - new.unproject(screen);
        new
    }
}

/// Blocks a map can tint. The biggest town so far has 16.
pub const BLOCKS: usize = 64;
/// Corners a route may have.
pub const CORNERS: usize = 64;

/// What changes from frame to frame. Mirrors `Look` in `shaders/chart.wesl`.
#[derive(Clone, ShaderType)]
pub struct Look {
    pub centre: Vec2,
    /// The world direction that is up.
    pub up: Vec2,
    /// Metres from the middle to the right and the lower edge.
    pub reach: Vec2,
    /// Half the size of the town, and of the area with streets.
    pub limit: Vec2,
    pub edge: Vec2,
    /// Columns and rows of blocks, and of cells.
    pub blocks: UVec2,
    pub cells: UVec2,
    /// 1 for the small map with its rim.
    pub round: f32,
    /// Corners in the route.
    pub corners: f32,
    /// Block under the pointer, or -1.
    pub chosen: f32,
    /// Seconds, for what moves on the map. Stands still for those who like it calm.
    pub time: f32,
    /// Health, breath, ability, and 1 while the ability can be used.
    pub bars: Vec4,
    /// Colour and strength of the health arc.
    pub health: Vec4,
    /// Red, green, blue, and: 0 nobody's, 1 held, 2 fought over.
    pub turf: [Vec4; BLOCKS],
    /// Two corners each.
    pub route: [Vec4; CORNERS / 2],
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ChartMaterial {
    #[uniform(0)]
    pub look: Look,
    #[texture(1, sample_type = "float", filterable = false)]
    shapes: Handle<Image>,
    #[texture(2, sample_type = "u_int")]
    cells: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    ground: Handle<Image>,
}
impl UiMaterial for ChartMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(AssetPath::from("embedded://game/shaders/chart.wesl"))
    }
}

pub fn install(app: &mut App) {
    embedded_asset!(app, "shaders/chart.wesl");
    app.add_plugins(UiMaterialPlugin::<ChartMaterial>::default());
}

/// Side of a cell, metres. Same in the shader.
const CELL: f64 = 2.0;
/// Shapes reach this much further than they are, for lines, shadows and soft edges.
const SPILL: f64 = 1.3;
/// Width of the textures that hold lists. Same in the shader.
const WIDTH: usize = 512;

/// Kinds of shapes, lowest first. Same numbers in the shader.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Kind {
    Trail = 0,
    Pond = 1,
    Bed = 2,
    Hedge = 3,
    Fence = 4,
    Car = 5,
    Low = 6,
    Shed = 7,
    House = 8,
    Shop = 9,
    Flats = 10,
    Tree = 11,
}

struct Piece {
    kind: Kind,
    /// Middle and half size, or both ends of a trail.
    a: [f64; 4],
    yaw: f64,
    /// Metres from the start of a trail, or something random.
    extra: f64,
}

fn pieces(town: &Town) -> Vec<Piece> {
    use ItemType::*;
    let mut all = Vec::new();
    for item in &town.items {
        let grow = |by: f64| [item.x, item.z, item.w * 0.5 + by, item.d * 0.5 + by];
        let (kind, a) = match item.kind {
            House | Extension => (Kind::House, grow(0.0)),
            Shop | Stall => (Kind::Shop, grow(0.0)),
            Flats => (Kind::Flats, grow(0.0)),
            Shed | Greenhouse | Container | Gazebo => (Kind::Shed, grow(0.0)),
            Porch | Dumpster | Slide | Table => (Kind::Low, grow(0.0)),
            Planter => (Kind::Bed, grow(0.0)),
            Hedge => (Kind::Hedge, grow(0.05)),
            Bush => (Kind::Hedge, grow(0.15)),
            Fence | Picket | Wall => (Kind::Fence, grow(0.0)),
            Car => (Kind::Car, grow(0.0)),
            Pond => (Kind::Pond, grow(0.0)),
            Tree => {
                let r = 1.5 + 0.9 * item.seed;
                (Kind::Tree, [item.x, item.z, r, r])
            }
            _ => continue,
        };
        all.push(Piece { kind, a, yaw: item.yaw, extra: item.seed });
    }
    for path in &town.cat_paths {
        let mut far = 0.0;
        for w in smooth(path).windows(2) {
            let l = (w[1].x - w[0].x).hypot(w[1].z - w[0].z);
            all.push(Piece { kind: Kind::Trail, a: [w[0].x, w[0].z, w[1].x, w[1].z], yaw: 0.0, extra: far });
            far += l;
        }
    }
    all.sort_by(|a, b| a.kind.partial_cmp(&b.kind).expect("no odd numbers"));
    all
}

/// A route over a grid with its stairs taken out: as few corners as stay within three quarters of a metre.
pub fn smooth(path: &[Point]) -> Vec<Point> {
    fn keep(path: &[Point], out: &mut Vec<Point>) {
        let (a, b) = (path[0], path[path.len() - 1]);
        let l = (b.x - a.x).hypot(b.z - a.z).max(1e-9);
        let off = |p: &Point| ((p.x - a.x) * (b.z - a.z) - (p.z - a.z) * (b.x - a.x)).abs() / l;
        let worst = (1..path.len() - 1).max_by(|i, j| off(&path[*i]).total_cmp(&off(&path[*j])));
        match worst {
            Some(i) if off(&path[i]) > 0.75 => {
                keep(&path[..=i], out);
                keep(&path[i..], out);
            }
            _ => out.push(b),
        }
    }
    let Some(first) = path.first() else { return Vec::new() };
    let mut out = vec![*first];
    if path.len() > 1 {
        keep(path, &mut out);
    }
    out
}

fn list(data: Vec<u8>, texel: usize, format: TextureFormat) -> Image {
    let rows = data.len().div_ceil(WIDTH * texel);
    let mut data = data;
    data.resize(rows * WIDTH * texel, 0);
    let size = Extent3d { width: WIDTH as u32, height: rows as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::nearest();
    image
}

/// Everything both maps are drawn from.
#[derive(Resource, Clone)]
pub struct Chart {
    blank: ChartMaterial,
}

impl Chart {
    pub fn new(town: &Town, images: &mut Assets<Image>) -> Self {
        let grid = town.grid;
        let (lx, lz) = (grid.limit_x(), grid.limit_z());
        let (columns, rows) = ((lx * 2.0 / CELL).ceil() as usize, (lz * 2.0 / CELL).ceil() as usize);
        let all = pieces(town);
        let mut cells = vec![Vec::new(); columns * rows];
        for (n, p) in all.iter().enumerate() {
            let [ax, az, bx, bz] = p.a;
            let (x0, x1, z0, z1) = if p.kind == Kind::Trail {
                (ax.min(bx), ax.max(bx), az.min(bz), az.max(bz))
            } else {
                let (s, c) = (p.yaw.sin().abs(), p.yaw.cos().abs());
                let (w, h) = (bx * c + bz * s, bx * s + bz * c);
                (ax - w, ax + w, az - h, az + h)
            };
            let cell = |v: f64, limit: f64, n: usize| (((v + limit) / CELL).floor().max(0.0) as usize).min(n - 1);
            for j in cell(z0 - SPILL, lz, rows)..=cell(z1 + SPILL, lz, rows) {
                for i in cell(x0 - SPILL, lx, columns)..=cell(x1 + SPILL, lx, columns) {
                    cells[j * columns + i].push(n as u32);
                }
            }
        }
        // First where each cell's list starts, one more than there are cells, then the lists.
        let mut index = Vec::with_capacity(columns * rows * 6);
        let mut start = (columns * rows + 1) as u32;
        for c in &cells {
            index.push(start);
            start += c.len() as u32;
        }
        index.push(start);
        index.extend(cells.iter().flatten());
        let index = index.iter().flat_map(|n| n.to_le_bytes()).collect();
        let shapes = all.iter().flat_map(|p| [p.a[0], p.a[1], p.a[2], p.a[3], p.yaw, f64::from(p.kind as u8), p.extra, 0.0]).flat_map(|v| (v as f32).to_le_bytes()).collect();
        let round = |x: f64, z: f64| Vec2::new(x as f32, z as f32);
        let look = Look {
            centre: Vec2::ZERO,
            up: Vec2::NEG_Y,
            reach: Vec2::splat(50.0),
            limit: round(lx, lz),
            edge: round(grid.edge_x(), grid.edge_z()),
            blocks: UVec2::new(grid.columns as u32, grid.rows as u32),
            cells: UVec2::new(columns as u32, rows as u32),
            round: 0.0,
            corners: 0.0,
            chosen: -1.0,
            time: 0.0,
            bars: Vec4::ONE,
            health: Vec4::ONE,
            turf: [Vec4::ZERO; BLOCKS],
            route: [Vec4::ZERO; CORNERS / 2],
        };
        Self {
            blank: ChartMaterial {
                look,
                shapes: images.add(list(shapes, 16, TextureFormat::Rgba32Float)),
                cells: images.add(list(index, 4, TextureFormat::R32Uint)),
                ground: images.add(ground(town)),
            },
        }
    }
    /// A map to point somewhere. The heavy parts are shared.
    pub fn material(&self) -> ChartMaterial {
        self.blank.clone()
    }
}

impl Look {
    /// `size` is that of the node, in UI pixels.
    pub fn aim(&mut self, lens: &Lens, size: Vec2) {
        self.centre = lens.centre;
        self.up = lens.axes().1;
        self.reach = size * 0.5 * lens.scale;
    }
    pub fn lead(&mut self, route: &[Vec2]) {
        let n = route.len().min(CORNERS);
        self.corners = n as f32;
        for (i, p) in route.iter().take(n).enumerate() {
            let pair = &mut self.route[i / 2];
            if i % 2 == 0 { (pair.x, pair.y) = (p.x, p.y) } else { (pair.z, pair.w) = (p.x, p.y) }
        }
    }
}

/// What lies on the ground, two texels a metre: red mown grass, green thick growth, blue hard ground, alpha soil.
fn ground(town: &Town) -> Image {
    let (lx, lz) = (town.grid.limit_x(), town.grid.limit_z());
    let (w, h) = ((lx * 4.0).ceil() as usize, (lz * 4.0).ceil() as usize);
    let mut data = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let (x, z) = ((i as f64 + 0.5) * 0.5 - lx, (j as f64 + 0.5) * 0.5 - lz);
            let park = town.block_at(x, z).is_some_and(|b| b.kind == BlockKind::Park);
            data.extend(match town.footing(x, z).cover {
                Cover::Lawn if park => [255, 60, 0, 0],
                Cover::Lawn => [255u8, 0, 0, 0],
                Cover::TallGrass | Cover::Bush => [0, 255, 0, 0],
                Cover::Soil => [0, 0, 0, 255],
                Cover::Gravel => [0, 0, 150, 120],
                Cover::Water => [0, 255, 0, 0],
                Cover::Road | Cover::Pavement | Cover::Paving => [0, 0, 255, 0],
            });
        }
    }
    let size = Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::linear();
    image
}

/// Side of a block with half of the streets around it, metres.
pub const PLOT: f32 = PITCH as f32;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_turns_with_the_camera_and_finds_its_way_back() {
        let north = Lens { centre: Vec2::new(10.0, -20.0), yaw: NORTH, scale: 0.5 };
        // East is right, south is down.
        assert!(north.project(Vec2::new(20.0, -20.0)).distance(Vec2::new(20.0, 0.0)) < 1e-3);
        assert!(north.project(Vec2::new(10.0, -10.0)).distance(Vec2::new(0.0, 20.0)) < 1e-3);
        for yaw in [0.0, 0.7, 2.0, NORTH, 5.5] {
            let lens = Lens { yaw, ..north };
            // What the camera looks at is above the middle.
            let ahead = lens.centre + Vec2::new(yaw.sin(), yaw.cos()) * 5.0;
            assert!(lens.project(ahead).distance(Vec2::new(0.0, -10.0)) < 1e-3);
            let spot = Vec2::new(33.0, -71.0);
            assert!(lens.unproject(lens.project(spot)).distance(spot) < 1e-3);
            let finger = Vec2::new(120.0, -45.0);
            let near = lens.zoomed(0.1, finger);
            assert!(near.unproject(finger).distance(lens.unproject(finger)) < 1e-3);
        }
    }

    #[test]
    fn stairs_become_straight_lines() {
        let path: Vec<_> = (0..20).flat_map(|i| [(i, i), (i + 1, i)]).map(|(x, z)| Point { x: f64::from(x), z: f64::from(z) }).collect();
        let short = smooth(&path);
        assert!(short.len() <= 4, "{} corners", short.len());
        assert_eq!((short[0], *short.last().unwrap()), (path[0], *path.last().unwrap()));
        assert!(smooth(&[]).is_empty());
    }
}
