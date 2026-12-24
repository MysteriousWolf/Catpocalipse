//! Our own small pictures, drawn from circles, lines and corners at the start, in white on a soft shadow, so any
//! colour can be laid over them.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Paw,
    Claw,
    Heart,
    Lungs,
    Star,
    Belly,
    Drop,
    Tick,
    Bandage,
    Fear,
    Fish,
    Bin,
    Nose,
    Cat,
    Dog,
    Eye,
    Meow,
    Hiss,
    Follow,
    Stay,
    Attack,
    Leap,
    Stalk,
    Swap,
    Pause,
    Map,
    Gear,
    Post,
    Roof,
    Job,
    Pin,
    Arrow,
    Anchor,
    Crown,
    Moon,
    Left,
    /// For the O in the name of the game.
    Ears,
}

const ALL: [Icon; 37] = {
    use Icon::*;
    [
        Paw, Claw, Heart, Lungs, Star, Belly, Drop, Tick, Bandage, Fear, Fish, Bin, Nose, Cat, Dog, Eye, Meow, Hiss, Follow, Stay, Attack, Leap, Stalk, Swap, Pause, Map, Gear, Post, Roof, Job, Pin,
        Arrow, Anchor, Crown, Moon, Left, Ears,
    ]
};

// ------------------------------------------------------------ shapes: distance to the edge, negative inside. Y is down.

pub fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn disc(p: Vec2, x: f32, y: f32, r: f32) -> f32 {
    p.distance(v(x, y)) - r
}
pub fn oval(p: Vec2, x: f32, y: f32, rx: f32, ry: f32, turn: f32) -> f32 {
    let q = Vec2::from_angle(-turn).rotate(p - v(x, y));
    let r = v(rx, ry);
    let (a, b) = ((q / r).length(), (q / (r * r)).length());
    if b < 1e-4 { -rx.min(ry) } else { a * (a - 1.0) / b }
}
/// A line with round ends that may grow thinner.
pub fn line(p: Vec2, a: Vec2, b: Vec2, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}
fn slab(p: Vec2, x: f32, y: f32, hw: f32, hh: f32, round: f32) -> f32 {
    let q = (p - v(x, y)).abs() - v(hw, hh) + round;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - round
}
pub fn poly(p: Vec2, points: &[(f32, f32)], round: f32) -> f32 {
    let at = |i: usize| v(points[i % points.len()].0, points[i % points.len()].1);
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..points.len() {
        let (a, b) = (at(i), at(i + 1));
        let e = b - a;
        d = d.min((p - a - e * ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0)).length());
        if (a.y > p.y) != (b.y > p.y) && p.x < e.x * (p.y - a.y) / e.y + a.x {
            inside = !inside;
        }
    }
    if inside { -d - round } else { d - round }
}
/// Part of a ring, `half` radians to both sides of `mid` (clockwise from right).
fn arc(p: Vec2, x: f32, y: f32, r: f32, mid: f32, half: f32, w: f32) -> f32 {
    let q = Vec2::from_angle(-mid).rotate(p - v(x, y));
    let end = v(half.cos(), half.sin()) * r;
    let q = v(q.x, q.y.abs());
    if q.to_angle().abs() < half { (q.length() - r).abs() - w } else { q.distance(end) - w }
}
pub fn any(all: &[f32]) -> f32 {
    all.iter().copied().fold(f32::MAX, f32::min)
}
/// Union that melts together.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
/// `a` without `b`.
pub fn cut(a: f32, b: f32) -> f32 {
    a.max(-b)
}
pub fn cat_head(p: Vec2) -> f32 {
    let q = v(p.x.abs(), p.y);
    let ear = poly(q, &[(0.16, -0.36), (0.58, -0.72), (0.66, 0.0)], 0.05);
    melt(oval(p, 0.0, 0.14, 0.72, 0.56, 0.0), ear, 0.12)
}

/// Where the edge of an icon is, in a square from -1 to 1.
fn shape(icon: Icon, p: Vec2) -> f32 {
    let q = v(p.x.abs(), p.y);
    match icon {
        Icon::Paw => any(&[
            melt(oval(q, 0.0, 0.34, 0.36, 0.3, 0.0), oval(q, 0.24, 0.5, 0.2, 0.16, 0.0), 0.15),
            oval(q, 0.24, -0.46, 0.165, 0.25, 0.1),
            oval(q, 0.62, -0.06, 0.15, 0.23, 0.35),
        ]),
        Icon::Claw | Icon::Attack => {
            // Three strokes, each thin at both ends.
            let one = |x: f32, l: f32| {
                let (top, mid, low) = (v(x + 0.3, -0.7 * l), v(x + 0.04, 0.0), v(x - 0.26, 0.74 * l));
                line(p, mid, top, 0.13, 0.02).min(line(p, mid, low, 0.13, 0.02))
            };
            any(&[one(-0.46, 0.8), one(0.0, 1.0), one(0.46, 0.8)])
        }
        Icon::Heart => {
            let q = v(p.x.abs(), p.y - 0.62);
            let round = q.distance(v(0.34, -0.86)) - 0.36;
            let tip = poly(v(p.x.abs(), p.y), &[(-0.1, -0.2), (0.0, -0.3), (0.6, 0.02), (0.0, 0.66)], 0.03);
            melt(round, tip, 0.05)
        }
        Icon::Lungs => {
            let lobe = poly(q, &[(0.2, -0.16), (0.42, -0.34), (0.68, 0.3), (0.62, 0.6), (0.2, 0.44)], 0.09);
            let pipe = line(p, v(0.0, -0.72), v(0.0, -0.2), 0.075, 0.075).min(line(q, v(0.0, -0.2), v(0.2, -0.02), 0.07, 0.06));
            lobe.min(pipe)
        }
        Icon::Star => {
            let star: Vec<_> = (0..10)
                .map(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::PI / 5.0).sin_cos();
                    let r = if i % 2 == 0 { 0.74 } else { 0.33 };
                    (s * r, -c * r + 0.05)
                })
                .collect();
            poly(p, &star, 0.05)
        }
        // A fish eaten down to the bone.
        Icon::Belly => {
            let head = cut(oval(p, -0.52, 0.0, 0.26, 0.32, 0.0), disc(p, -0.6, -0.07, 0.07));
            let spine = line(p, v(-0.4, 0.0), v(0.5, 0.0), 0.05, 0.05);
            let q = v(p.x, p.y.abs());
            let ribs = any(&[line(q, v(-0.1, 0.0), v(0.0, 0.32), 0.05, 0.04), line(q, v(0.13, 0.0), v(0.21, 0.26), 0.05, 0.04), line(q, v(0.34, 0.0), v(0.4, 0.18), 0.05, 0.04)]);
            let tail = poly(q, &[(0.48, 0.0), (0.76, 0.32), (0.68, 0.0)], 0.03);
            any(&[head, spine, ribs, tail])
        }
        Icon::Drop => melt(disc(p, 0.0, 0.22, 0.44), line(p, v(0.0, 0.1), v(0.0, -0.66), 0.32, 0.02), 0.1),
        Icon::Tick => {
            let body = melt(oval(p, 0.0, 0.18, 0.4, 0.46, 0.0), disc(p, 0.0, -0.4, 0.15), 0.12);
            let leg = |y: f32, far: f32| line(q, v(0.25, y), v(0.6, y + far * 0.4), 0.05, 0.05).min(line(q, v(0.6, y + far * 0.4), v(0.76, y + far), 0.05, 0.03));
            any(&[cut(body, line(p, v(0.0, -0.05), v(0.0, 0.5), 0.045, 0.045)), leg(-0.12, -0.36), leg(0.1, -0.05), leg(0.34, 0.3)])
        }
        Icon::Bandage => {
            let r = Vec2::from_angle(0.7).rotate(p);
            let strip = slab(r, 0.0, 0.0, 0.76, 0.27, 0.24);
            let dots = any(&[disc(v(r.x.abs(), r.y.abs()), 0.09, 0.09, 0.05), (v(r.x.abs(), r.y) - v(0.27, 0.0)).abs().x.max(r.y.abs() - 0.3) - 0.025]);
            cut(strip, dots)
        }
        Icon::Fear => line(p, v(0.0, -0.6), v(0.0, 0.18), 0.17, 0.09).min(disc(p, 0.0, 0.56, 0.14)),
        Icon::Fish => {
            let body = oval(p, -0.14, 0.0, 0.56, 0.32, 0.0);
            let tail = poly(p, &[(0.28, 0.0), (0.72, -0.34), (0.6, 0.0), (0.72, 0.34)], 0.04);
            cut(melt(body, tail, 0.08), any(&[disc(p, -0.42, -0.07, 0.07), arc(p, -0.52, 0.0, 0.3, 0.0, 0.6, 0.03)]))
        }
        Icon::Bin => {
            let can = poly(p, &[(-0.42, -0.3), (0.42, -0.3), (0.34, 0.66), (-0.34, 0.66)], 0.05);
            let ribs = any(&[line(p, v(0.0, -0.1), v(0.0, 0.5), 0.04, 0.04), line(q, v(0.23, -0.1), v(0.19, 0.5), 0.04, 0.04)]);
            any(&[cut(can, ribs), slab(p, 0.0, -0.5, 0.56, 0.08, 0.07), slab(p, 0.0, -0.65, 0.16, 0.07, 0.05)])
        }
        Icon::Nose => {
            let nose = poly(q, &[(-0.1, -0.42), (0.4, -0.42), (0.0, 0.1)], 0.13);
            let mouth = line(p, v(0.0, 0.1), v(0.0, 0.32), 0.055, 0.055).min(arc(q, 0.27, 0.3, 0.27, 1.57, 1.45, 0.055));
            nose.min(mouth)
        }
        Icon::Cat => cut(cat_head(p), any(&[oval(q, 0.3, 0.08, 0.13, 0.1, -0.35), poly(q, &[(-0.05, 0.32), (0.09, 0.32), (0.0, 0.41)], 0.02)])),
        Icon::Dog => {
            let head = melt(oval(p, 0.0, -0.08, 0.46, 0.5, 0.0), oval(p, 0.0, 0.4, 0.3, 0.32, 0.0), 0.15);
            let ear = oval(q, 0.6, -0.1, 0.17, 0.44, -0.22);
            let face = any(&[disc(q, 0.2, -0.06, 0.085), oval(p, 0.0, 0.3, 0.13, 0.09, 0.0)]);
            cut(head, face).min(cut(ear, head - 0.06))
        }
        // Almost closed: a slow blink.
        Icon::Eye => {
            let lid = arc(p, 0.0, -0.44, 0.72, 1.57, 0.95, 0.075);
            let lash = |a: f32| {
                let d = v(a.sin(), a.cos());
                line(q, v(0.0, -0.44) + d * 0.78, v(0.0, -0.44) + d * 1.04, 0.05, 0.04)
            };
            any(&[lid, lash(0.0), lash(0.4), lash(0.78)])
        }
        Icon::Meow => {
            let head = cat_head((p - v(-0.24, 0.14)) / 0.7) * 0.7;
            let mouth = oval(p, -0.24, 0.42, 0.1, 0.1, 0.0).min(oval(v((p.x + 0.24).abs(), p.y), 0.2, 0.17, 0.07, 0.06, 0.0));
            any(&[cut(head, mouth), arc(p, 0.22, 0.2, 0.26, -0.3, 0.7, 0.055), arc(p, 0.22, 0.2, 0.5, -0.3, 0.7, 0.055)])
        }
        Icon::Hiss => {
            let mouth = oval(p, 0.0, 0.06, 0.66, 0.6, 0.0);
            let inside = oval(p, 0.0, 0.1, 0.5, 0.45, 0.0);
            let fangs = any(&[poly(q, &[(0.14, -0.40), (0.40, -0.28), (0.26, 0.10)], 0.02), oval(p, 0.0, 0.52, 0.3, 0.22, 0.0)]);
            cut(mouth, cut(inside, fangs))
        }
        Icon::Follow => {
            let step = |x: f32, y: f32| {
                let c = p - v(x, y);
                let small = v(c.x.abs(), c.y);
                any(&[oval(c, 0.0, 0.08, 0.17, 0.13, 0.0), disc(small, 0.09, -0.15, 0.07), disc(small, 0.23, -0.02, 0.06)])
            };
            any(&[step(-0.34, 0.5), step(0.3, 0.06), step(-0.24, -0.42)])
        }
        // A cat that sits, from behind.
        Icon::Stay => {
            let body = melt(oval(p, 0.0, 0.34, 0.4, 0.42, 0.0), disc(p, 0.0, -0.3, 0.27), 0.18);
            let ear = poly(q, &[(0.03, -0.46), (0.23, -0.72), (0.26, -0.3)], 0.03);
            any(&[body, ear, arc(p, 0.36, 0.42, 0.3, 0.75, 1.0, 0.075)])
        }
        Icon::Leap => {
            let bow = arc(p, 0.0, 0.42, 0.62, -1.75, 1.05, 0.1);
            any(&[bow, poly(p, &[(0.2, 0.18), (0.76, 0.0), (0.56, 0.6)], 0.05), slab(p, -0.34, 0.68, 0.3, 0.07, 0.06)])
        }
        Icon::Stalk => {
            let back = melt(oval(p, 0.1, 0.18, 0.5, 0.24, 0.0), disc(p, -0.48, 0.14, 0.22), 0.15);
            let ears = any(&[poly(p, &[(-0.64, 0.02), (-0.66, -0.24), (-0.46, -0.04)], 0.03), poly(p, &[(-0.44, -0.02), (-0.36, -0.24), (-0.28, 0.04)], 0.03)]);
            any(&[back, ears, arc(p, 0.52, -0.12, 0.3, 0.2, 1.2, 0.07), slab(p, 0.0, 0.5, 0.74, 0.05, 0.04)])
        }
        Icon::Swap => {
            let one = |p: Vec2| arc(p, 0.0, 0.0, 0.52, -1.45, 1.0, 0.095).min(poly(p, &[(0.24, -0.2), (0.8, -0.2), (0.54, 0.2)], 0.03));
            one(p).min(one(-p))
        }
        Icon::Pause => slab(q, 0.27, 0.0, 0.13, 0.52, 0.05),
        Icon::Map => {
            let fold = |x: f32, s: f32| poly(p, &[(x - 0.24, -0.44 - s), (x + 0.2, -0.44 + s), (x + 0.2, 0.5 + s), (x - 0.24, 0.5 - s)], 0.02);
            any(&[fold(-0.46, 0.08), fold(0.02, -0.08), fold(0.5, 0.08)])
        }
        Icon::Gear => {
            let a = p.to_angle();
            let sector = std::f32::consts::FRAC_PI_4;
            let turned = Vec2::from_angle((a / sector).round() * -sector).rotate(p);
            cut(disc(p, 0.0, 0.0, 0.5).min(slab(turned, 0.56, 0.0, 0.18, 0.13, 0.04)), disc(p, 0.0, 0.0, 0.22))
        }
        Icon::Post => {
            let pole = slab(p, 0.0, 0.06, 0.2, 0.66, 0.05);
            let marks = any(&[line(p, v(-0.16, -0.2), v(0.16, -0.32), 0.035, 0.035), line(p, v(-0.16, 0.02), v(0.16, -0.1), 0.035, 0.035), line(p, v(-0.16, 0.24), v(0.16, 0.12), 0.035, 0.035)]);
            any(&[cut(pole, marks), slab(p, 0.0, 0.7, 0.46, 0.08, 0.05), slab(p, 0.0, -0.66, 0.32, 0.08, 0.05)])
        }
        Icon::Roof => {
            let roof = line(q, v(0.0, -0.56), v(0.68, 0.0), 0.1, 0.1);
            let walls = cut(poly(p, &[(-0.42, 0.0), (0.0, -0.32), (0.42, 0.0), (0.42, 0.6), (-0.42, 0.6)], 0.02), slab(p, 0.0, 0.42, 0.13, 0.24, 0.02));
            roof.min(walls)
        }
        Icon::Job => {
            let kite = poly(p, &[(0.0, -0.7), (0.7, 0.0), (0.0, 0.7), (-0.7, 0.0)], 0.05);
            cut(kite, line(p, v(0.0, -0.34), v(0.0, 0.08), 0.1, 0.07).min(disc(p, 0.0, 0.33, 0.1)))
        }
        Icon::Pin => cut(melt(disc(p, 0.0, -0.22, 0.46), line(p, v(0.0, 0.0), v(0.0, 0.74), 0.24, 0.01), 0.15), disc(p, 0.0, -0.22, 0.18)),
        Icon::Arrow => poly(p, &[(0.0, -0.72), (0.5, 0.56), (0.0, 0.3), (-0.5, 0.56)], 0.05),
        Icon::Anchor => {
            let ring = p.distance(v(0.0, -0.54)).mul_add(1.0, -0.15).abs() - 0.06;
            any(&[ring, line(p, v(0.0, -0.38), v(0.0, 0.6), 0.08, 0.08), slab(p, 0.0, -0.18, 0.32, 0.07, 0.05), arc(p, 0.0, 0.06, 0.54, 1.57, 1.25, 0.085), poly(q, &[(0.4, 0.2), (0.62, -0.04), (0.7, 0.3)], 0.03)])
        }
        Icon::Crown => {
            let points = poly(p, &[(-0.66, -0.4), (-0.3, -0.02), (0.0, -0.58), (0.3, -0.02), (0.66, -0.4), (0.52, 0.34), (-0.52, 0.34)], 0.05);
            any(&[points, slab(p, 0.0, 0.56, 0.54, 0.09, 0.05)])
        }
        Icon::Moon => cut(disc(p, -0.06, 0.0, 0.64), disc(p, 0.26, -0.16, 0.54)),
        Icon::Ears => poly(q, &[(0.1, 0.62), (0.62, -0.6), (0.74, 0.76)], 0.05),
        Icon::Left => line(v(p.x, p.y.abs()), v(-0.32, 0.0), v(0.24, 0.52), 0.12, 0.12),
    }
}

const SIDE: usize = 128;

/// White on a soft shadow.
fn draw(edge: impl Fn(Vec2) -> f32) -> Image {
    paint(|p, px| {
        let d = edge(p);
        let body = (0.5 - d / px).clamp(0.0, 1.0);
        let far = (1.0 - d.max(0.0) / 0.2).clamp(0.0, 1.0);
        let alpha = body + far * far * 0.62 * (1.0 - body);
        (Vec3::splat((body / alpha.max(1e-4)).powf(1.0 / 2.2)), alpha)
    })
}

/// A square picture from a function of the place, -1 to 1, and the size of a pixel, giving colour as it looks and
/// how solid it is. Every smaller size is made ahead, so that it stays clean when drawn small.
pub fn paint(color: impl Fn(Vec2, f32) -> (Vec3, f32)) -> Image {
    let px = 2.0 / SIDE as f32;
    // Light times alpha, and alpha.
    let mut level: Vec<Vec4> = (0..SIDE * SIDE)
        .map(|i| {
            let p = (Vec2::new((i % SIDE) as f32, (i / SIDE) as f32) + 0.5) * px - 1.0;
            let (c, a) = color(p, px);
            (c.powf(2.2) * a).extend(a)
        })
        .collect();
    let (mut data, mut side) = (Vec::new(), SIDE);
    loop {
        for t in &level {
            let c = (t.truncate() / t.w.max(1e-4)).powf(1.0 / 2.2);
            data.extend([c.x, c.y, c.z, t.w].map(|x| (x * 255.0).round() as u8));
        }
        if side == 1 {
            break;
        }
        let half = side / 2;
        level = (0..half * half)
            .map(|i| {
                let at = i / half * 2 * side + i % half * 2;
                (level[at] + level[at + 1] + level[at + side] + level[at + side + 1]) * 0.25
            })
            .collect();
        side = half;
    }
    let size = Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = SIDE.ilog2() + 1;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, ..ImageSamplerDescriptor::linear() });
    image
}

#[derive(Resource)]
pub struct Icons(Vec<Handle<Image>>);
impl FromWorld for Icons {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(ALL.iter().map(|icon| images.add(draw(|p| shape(*icon, p)))).collect())
    }
}
impl Icons {
    pub fn get(&self, icon: Icon) -> Handle<Image> {
        self.0[icon as usize].clone()
    }
    /// The picture alone, to put on a node of any size.
    pub fn on(&self, icon: Icon, color: Color) -> ImageNode {
        ImageNode::new(self.get(icon)).with_color(color)
    }
    pub fn node(&self, icon: Icon, size: f32, color: Color) -> (Node, ImageNode) {
        (Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() }, self.on(icon, color))
    }
}

/// The mark of a clan. Those with a street of their own have one that suits them.
/// What a player's clan may put on its flag.
pub const MARKS: [Icon; 8] = [Icon::Paw, Icon::Fish, Icon::Claw, Icon::Heart, Icon::Star, Icon::Drop, Icon::Eye, Icon::Tick];

/// The clans of the story have marks of their own. Those of players carry a number in the top byte of the colour.
pub fn mark_of(clan: &str, color: u32) -> Icon {
    match clan {
        "Dockyard Toms" => Icon::Anchor,
        "Velvet Paws" => Icon::Crown,
        "Night Shift" => Icon::Moon,
        "Brick’s gang" => Icon::Bin,
        _ => MARKS[(color >> 24) as usize % MARKS.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_its_place_and_fits_its_square() {
        for (i, icon) in ALL.iter().enumerate() {
            assert_eq!(*icon as usize, i);
            let spots = (0..1600).map(|k| Vec2::new((k % 40) as f32, (k / 40) as f32) / 19.5 - 1.0);
            let inside: Vec<_> = spots.filter(|p| shape(*icon, *p) < 0.0).collect();
            assert!((60..1100).contains(&inside.len()), "{icon:?} covers {}", inside.len());
            assert!(inside.iter().all(|p| p.abs().max_element() < 0.9), "{icon:?} runs over the edge");
        }
    }

    /// `ICONS=/some/file.ppm cargo test icons` draws them all, to look at.
    #[test]
    fn sheet() {
        let Ok(path) = std::env::var("ICONS") else { return };
        let (cell, across) = (96, 9);
        let (w, h) = (cell * across, cell * ALL.len().div_ceil(across));
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        for y in 0..h {
            for x in 0..w {
                let icon = ALL.get(y / cell * across + x / cell);
                let p = (Vec2::new((x % cell) as f32, (y % cell) as f32) + 0.5) / cell as f32 * 2.0 - 1.0;
                let a = icon.map_or(0.0, |i| (0.5 - shape(*i, p) * cell as f32 * 0.5).clamp(0.0, 1.0));
                out.extend([(40.0 + a * 210.0) as u8; 3]);
            }
        }
        std::fs::write(path, out).unwrap();
    }
}
