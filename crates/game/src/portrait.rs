//! A small painted head of one certain cat, in the colours of its real coat. For corners and lists.

use crate::icons::paint;
use bevy::prelude::*;

/// Colours as they look, 0..1.
struct Face {
    fur: Vec3,
    dark: Vec3,
    light: Vec3,
    white: f32,
    tabby: f32,
    points: bool,
    iris: Vec3,
    nose: Vec3,
}

#[cfg(feature = "fur")]
fn face(seed: u32) -> Face {
    let c = crate::looks::coat::coat(seed);
    let look = |l: LinearRgba| Srgba::from(l).to_vec3();
    // Real fur is darker than a small picture can afford.
    let lift = |v: Vec3| (v * 1.25 + 0.05).min(Vec3::ONE);
    Face { fur: lift(look(c.base)), dark: look(c.stripe), light: lift(look(c.band)), white: c.white, tabby: c.tabby, points: c.point, iris: (look(c.iris) * 1.5).min(Vec3::ONE), nose: look(c.nose) }
}
#[cfg(not(feature = "fur"))]
fn face(seed: u32) -> Face {
    let k = (seed % 7) as f32 / 7.0;
    Face { fur: Vec3::new(0.5 + 0.3 * k, 0.45, 0.36), dark: Vec3::splat(0.12), light: Vec3::splat(0.75), white: k, tabby: 1.0, points: false, iris: Vec3::new(0.75, 0.75, 0.3), nose: Vec3::new(0.7, 0.45, 0.42) }
}

pub fn of(seed: u32) -> Image {
    use crate::icons::{any, cat_head, cut, line, oval, poly, v};
    let f = face(seed);
    let shy = Vec3::new(0.78, 0.55, 0.52);
    let snow = Vec3::new(0.95, 0.93, 0.89);
    let ink = Vec3::splat(0.07);
    paint(move |p, px| {
        let on = |d: f32| (0.5 - d / px).clamp(0.0, 1.0);
        // A little below the middle, chest and all.
        let p = p * 1.06 - v(0.0, 0.02);
        let q = v(p.x.abs(), p.y);
        let head = cat_head(p);
        let chest = oval(p, 0.0, 1.05, 0.62, 0.5, 0.0);
        let mut col = f.fur;
        let mut lay = |c: Vec3, a: f32| col = col.lerp(c, a);
        lay(f.fur * 0.72, on(chest) * on(-head));
        let ear = cut(poly(q, &[(0.16, -0.36), (0.58, -0.72), (0.66, 0.0)], 0.05), oval(p, 0.0, 0.14, 0.7, 0.54, 0.0));
        lay(if f.points { f.dark } else { f.fur * 0.8 }, on(ear));
        lay(shy, on(poly(q, &[(0.3, -0.36), (0.53, -0.58), (0.58, -0.2)], 0.02)) * 0.8);
        if f.points {
            lay(f.dark, (1.0 - (p.distance(v(0.0, 0.3)) / 0.5)).clamp(0.0, 1.0));
        }
        // An M on the forehead, and stripes on the cheeks.
        let brow = any(&[line(q, v(0.0, -0.4), v(0.0, -0.14), 0.045, 0.02), line(q, v(0.15, -0.4), v(0.12, -0.16), 0.05, 0.02), line(q, v(0.32, -0.34), v(0.27, -0.14), 0.045, 0.02)]);
        let cheek = any(&[line(q, v(0.72, 0.12), v(0.5, 0.18), 0.04, 0.01), line(q, v(0.68, 0.34), v(0.47, 0.32), 0.04, 0.01)]);
        lay(f.dark, on(brow.min(cheek)) * f.tabby * 0.85);
        lay(f.light, on(oval(q, 0.28, -0.03, 0.2, 0.13, -0.3)) * 0.45 * f.tabby);
        let muzzle = any(&[oval(q, 0.13, 0.42, 0.2, 0.16, 0.0), oval(p, 0.0, 0.62, 0.2, 0.12, 0.0)]);
        lay(if f.white > 0.05 { snow } else { f.light }, on(muzzle) * if f.white > 0.05 { 1.0 } else { 0.4 });
        if f.white > 0.4 {
            lay(snow, on(poly(q, &[(-0.1, -0.3), (0.02, -0.34), (0.2, 0.4), (-0.1, 0.5)], 0.02)));
        }
        // Eyes with dark rims, half open: unimpressed.
        let eye = oval(q, 0.3, 0.08, 0.165, 0.135, -0.3);
        let lid = p.y - (-0.005 + 0.12 * (q.x - 0.3));
        lay(ink, on(eye - 0.035));
        lay(f.iris, on(eye.max(-lid)));
        lay(ink, on(oval(q, 0.29, 0.1, 0.045, 0.12, 0.0).max(eye)));
        lay(Vec3::ONE, on(p.distance(v(-0.25, 0.05)).min(p.distance(v(0.34, 0.05))) - 0.025));
        lay(f.nose, on(poly(q, &[(-0.05, 0.28), (0.08, 0.28), (0.0, 0.36)], 0.02)));
        lay(ink, on(line(p, v(0.0, 0.37), v(0.0, 0.44), 0.012, 0.012).min(line(q, v(0.0, 0.44), v(0.13, 0.49), 0.012, 0.01))) * 0.8);
        // Light from above.
        let shade = 1.06 - 0.22 * (p.y - 0.1).max(0.0);
        let round = 1.0 - ((p - v(0.0, 0.02)).length() - 0.98).max(0.0) / px;
        ((col * shade).min(Vec3::ONE), on(head.min(chest)) * round.clamp(0.0, 1.0))
    })
}
